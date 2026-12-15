#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod win_uninstall;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

struct UninstallerState {
    uninstalling: AtomicBool,
    pending_self_delete: Mutex<Option<(PathBuf, PathBuf)>>,
}

impl UninstallerState {
    fn trigger_pending_self_delete(&self) {
        if let Ok(mut guard) = self.pending_self_delete.lock() {
            if let Some((exe, dir)) = guard.take() {
                win_uninstall::spawn_deferred_self_delete(&exe, &dir);
            }
        }
    }
}

struct UninstallGuard {
    state: Arc<UninstallerState>,
}

impl UninstallGuard {
    fn acquire(state: Arc<UninstallerState>) -> Result<Self, String> {
        if state
            .uninstalling
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("Удаление уже выполняется.".to_string());
        }
        Ok(Self { state })
    }
}

impl Drop for UninstallGuard {
    fn drop(&mut self) {
        self.state.uninstalling.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
struct UninstallerMeta {
    version: String,
    install_dir: String,
    user_data_dir: String,
    platform: String,
}

#[derive(Debug, Clone, Deserialize)]
struct UninstallOptions {
    remove_shortcuts: bool,
    remove_user_data: bool,
}

#[derive(Debug, Clone, Serialize)]
struct UninstallProgressPayload {
    percent: u8,
    stage_key: String,
    stage_label: String,
    detail: String,
}

#[derive(Debug, Clone, Serialize)]
struct UninstallResult {
    install_dir: String,
    files_removed: bool,
    registry_cleaned: bool,
    shortcuts_removed: Vec<String>,
    user_data_removed: bool,
    scheduled_self_delete: bool,
}

fn emit_progress(app: &AppHandle, percent: u8, stage_key: &str, stage_label: &str, detail: &str) {
    let _ = app.emit(
        "uninstall-progress",
        UninstallProgressPayload {
            percent,
            stage_key: stage_key.to_string(),
            stage_label: stage_label.to_string(),
            detail: detail.to_string(),
        },
    );
}

#[tauri::command]
fn get_uninstaller_meta() -> UninstallerMeta {
    let (install_dir, reg_ver) = win_uninstall::detect_install_info();
    let user_data_dir = win_uninstall::primary_user_data_dir();
    UninstallerMeta {
        version: reg_ver.unwrap_or_else(|| LAUNCHER_VERSION.to_string()),
        install_dir: install_dir.to_string_lossy().into_owned(),
        user_data_dir: user_data_dir.to_string_lossy().into_owned(),
        platform: std::env::consts::OS.to_string(),
    }
}

#[tauri::command]
async fn run_uninstall(
    app: AppHandle,
    state: State<'_, Arc<UninstallerState>>,
    options: UninstallOptions,
) -> Result<UninstallResult, String> {
    let _guard = UninstallGuard::acquire(Arc::clone(state.inner()))?;

    let (install_dir, _) = win_uninstall::detect_install_info();

    emit_progress(
        &app,
        10,
        "files",
        "Завершение запущенных процессов…",
        "Проверка активного процесса void-launcher.exe",
    );
    win_uninstall::terminate_running_launcher().await;

    emit_progress(
        &app,
        20,
        "files",
        "Удаление файлов…",
        &format!("Каталог: {}", install_dir.display()),
    );

    let dir_clone = install_dir.clone();
    let app_clone = app.clone();
    let files_outcome = tokio::task::spawn_blocking(move || {
        win_uninstall::remove_installed_files_sync(&dir_clone, |idx, total, name| {
            let frac = ((idx as u64) * 30) / (total.max(1) as u64);
            let pct = (20 + frac as u8).min(52);
            emit_progress(&app_clone, pct, "files", "Удаление файлов…", name);
        })
    })
    .await
    .map_err(|e| format!("Сбой фонового удаления файлов: {e}"))??;

    let mut user_data_removed = false;
    if options.remove_user_data {
        emit_progress(
            &app,
            56,
            "files",
            "Удаление данных пользователя…",
            &win_uninstall::primary_user_data_dir()
                .to_string_lossy(),
        );
        user_data_removed = tokio::task::spawn_blocking(win_uninstall::remove_user_data_sync)
            .await
            .unwrap_or(false);
    }

    // Stage 2: Clean Windows Registry
    emit_progress(
        &app,
        72,
        "registry",
        "Очистка реестра Windows…",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\VoidLauncher",
    );
    let registry_cleaned = tokio::task::spawn_blocking(win_uninstall::remove_registry_entry)
        .await
        .unwrap_or(false);

    // Stage 3: Remove shortcuts
    emit_progress(
        &app,
        88,
        "shortcuts",
        "Удаление ярлыков…",
        "Очистка рабочего стола и меню Пуск",
    );
    let shortcuts_removed = if options.remove_shortcuts {
        tokio::task::spawn_blocking(win_uninstall::remove_shortcuts)
            .await
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let scheduled_self_delete =
        if files_outcome.needs_self_delete {
            if let Some(self_exe) = files_outcome.self_exe {
                if let Ok(mut guard) = state.pending_self_delete.lock() {
                    *guard = Some((self_exe, install_dir.clone()));
                }
                true
            } else {
                false
            }
        } else {
            false
        };

    emit_progress(
        &app,
        100,
        "shortcuts",
        "Удаление завершено!",
        "Void Launcher удалён с компьютера",
    );

    Ok(UninstallResult {
        install_dir: install_dir.to_string_lossy().into_owned(),
        files_removed: files_outcome.files_removed,
        registry_cleaned,
        shortcuts_removed,
        user_data_removed,
        scheduled_self_delete,
    })
}

#[tauri::command]
fn finish_and_close(app: AppHandle, state: State<'_, Arc<UninstallerState>>) {
    state.trigger_pending_self_delete();
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.close();
    } else {
        app.exit(0);
    }
}

fn run_quiet_uninstall() -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Ошибка инициализации tokio: {e}"))?;

    rt.block_on(async {
        win_uninstall::terminate_running_launcher().await;
    });

    let (install_dir, _) = win_uninstall::detect_install_info();
    let _ = win_uninstall::remove_shortcuts();
    let _ = win_uninstall::remove_registry_entry();
    let outcome = win_uninstall::remove_installed_files_sync(&install_dir, |_, _, _| {})?;
    if outcome.needs_self_delete {
        if let Some(exe) = outcome.self_exe {
            win_uninstall::spawn_deferred_self_delete(&exe, &install_dir);
        }
    }
    Ok(())
}

fn main() {
    if std::env::args().any(|a| a == "--quiet" || a == "--silent") {
        if let Err(err) = run_quiet_uninstall() {
            eprintln!("Void Launcher quiet uninstall error: {err}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(windows)]
    if !win_uninstall::ensure_webview2_or_prompt() {
        std::process::exit(1);
    }

    let state = Arc::new(UninstallerState {
        uninstalling: AtomicBool::new(false),
        pending_self_delete: Mutex::new(None),
    });

    let state_window = Arc::clone(&state);
    let state_exit = Arc::clone(&state);

    let app = tauri::Builder::default()
        .manage(Arc::clone(&state))
        .on_window_event(move |window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                if state_window.uninstalling.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.emit("uninstall-close-blocked", ());
                } else {
                    state_window.trigger_pending_self_delete();
                }
            }
            WindowEvent::Destroyed => {
                state_window.trigger_pending_self_delete();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_uninstaller_meta,
            run_uninstall,
            finish_and_close
        ])
        .build(tauri::generate_context!())
        .expect("error while building Void Launcher Uninstaller");

    app.run(move |_app_handle, event| {
        if matches!(event, RunEvent::Exit) {
            state_exit.trigger_pending_self_delete();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn uninstall_dir_guard_blocks_roots_and_system_dirs() {
        assert!(!win_uninstall::is_safe_uninstall_dir(Path::new("/")));
        assert!(!win_uninstall::is_safe_uninstall_dir(Path::new("")));
        assert!(!win_uninstall::is_safe_uninstall_dir(Path::new(
            "C:\\Windows"
        )));
        assert!(!win_uninstall::is_safe_uninstall_dir(Path::new(
            "C:\\Program Files"
        )));
        assert!(win_uninstall::is_safe_uninstall_dir(Path::new(
            "/tmp/VoidLauncher"
        )));
    }
}
