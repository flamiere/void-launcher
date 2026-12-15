#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod win_integration;

include!(concat!(env!("OUT_DIR"), "/payload_embed.rs"));

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

struct InstallerState {
    installing: AtomicBool,
}

struct InstallGuard {
    state: Arc<InstallerState>,
}

impl InstallGuard {
    fn acquire(state: Arc<InstallerState>) -> Result<Self, String> {
        if state
            .installing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("Установка уже выполняется.".to_string());
        }
        Ok(Self { state })
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
        self.state.installing.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Serialize)]
struct InstallerMeta {
    version: String,
    default_install_dir: String,
    has_embedded_payload: bool,
    github_repo: String,
    platform: String,
}

#[derive(Debug, Clone, Deserialize)]
struct InstallOptions {
    install_dir: String,
    create_desktop_shortcut: bool,
    create_start_menu_shortcut: bool,
}

#[derive(Debug, Clone, Serialize)]
struct InstallProgressPayload {
    percent: u8,
    stage_key: String,
    stage_label: String,
    detail: String,
}

#[derive(Debug, Clone, Serialize)]
struct InstallResult {
    install_dir: String,
    executable_path: String,
    shortcuts_created: Vec<String>,
    registered_in_windows: bool,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

fn default_install_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("VoidLauncher");
            }
        }
    }
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VoidLauncher")
}

fn emit_progress(app: &AppHandle, percent: u8, stage_key: &str, stage_label: &str, detail: &str) {
    let _ = app.emit(
        "install-progress",
        InstallProgressPayload {
            percent,
            stage_key: stage_key.to_string(),
            stage_label: stage_label.to_string(),
            detail: detail.to_string(),
        },
    );
}

fn extract_payload_zip<F>(
    bytes: &[u8],
    dest_dir: &Path,
    mut on_entry: F,
) -> Result<PathBuf, String>
where
    F: FnMut(usize, usize, &str),
{
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Не удалось создать папку установки: {e}"))?;

    let cursor = Cursor::new(bytes);
    let mut archive =
        zip::ZipArchive::new(cursor).map_err(|e| format!("Повреждённый архив установки: {e}"))?;
    let total = archive.len().max(1);
    let mut detected_exe: Option<PathBuf> = None;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Ошибка чтения файла #{i} из архива: {e}"))?;
        let Some(rel_path) = entry.enclosed_name() else {
            return Err("Обнаружен небезопасный путь внутри архива (path traversal).".to_string());
        };
        let label = rel_path.to_string_lossy().into_owned();
        on_entry(i + 1, total, &label);

        let out_path = dest_dir.join(&rel_path);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("Не удалось создать каталог {label}: {e}"))?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать каталог для {label}: {e}"))?;
        }

        let mut out_file = std::fs::File::create(&out_path)
            .map_err(|e| format!("Не удалось создать файл {label}: {e}"))?;
        let mut buf = [0u8; 65536];
        loop {
            let read = entry
                .read(&mut buf)
                .map_err(|e| format!("Ошибка чтения {label}: {e}"))?;
            if read == 0 {
                break;
            }
            std::io::Write::write_all(&mut out_file, &buf[..read])
                .map_err(|e| format!("Ошибка записи {label}: {e}"))?;
        }

        if let Some(fname) = out_path.file_name().and_then(|n| n.to_str()) {
            let lower = fname.to_ascii_lowercase();
            let is_uninstaller = lower == "uninstall.exe" || lower == "voidlauncher-uninstall.exe";
            if !is_uninstaller
                && (lower == "void-launcher.exe"
                    || lower == "voidlauncher.exe"
                    || (detected_exe.is_none() && lower.ends_with(".exe")))
            {
                detected_exe = Some(out_path.clone());
            }
        }
    }

    Ok(detected_exe.unwrap_or_else(|| dest_dir.join("void-launcher.exe")))
}

async fn download_latest_release_payload(app: &AppHandle) -> Result<(Vec<u8>, bool), String> {
    let repo = std::env::var("VOID_GITHUB_REPO")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_GITHUB_REPO.to_string());

    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    emit_progress(
        app,
        6,
        "files",
        "Поиск последнего релиза…",
        &format!("Запрос к GitHub Releases ({repo})"),
    );

    let client = reqwest::Client::builder()
        .user_agent(format!("VoidLauncher-Setup/{LAUNCHER_VERSION}"))
        .build()
        .map_err(|e| format!("Ошибка инициализации HTTP-клиента: {e}"))?;

    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Не удалось подключиться к GitHub Releases: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub Releases вернул статус {} для {repo}",
            resp.status()
        ));
    }

    let meta_bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения ответа GitHub API: {e}"))?;
    let release: GithubRelease = serde_json::from_slice(&meta_bytes)
        .map_err(|e| format!("Ошибка разбора JSON GitHub Releases: {e}"))?;

    let asset = release
        .assets
        .iter()
        .find(|a| {
            let l = a.name.to_ascii_lowercase();
            l.ends_with(".zip") && (l.contains("win") || l.contains("launcher"))
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        })
        .or_else(|| {
            release.assets.iter().find(|a| {
                let l = a.name.to_ascii_lowercase();
                l.ends_with(".exe") && !l.contains("setup")
            })
        })
        .ok_or_else(|| "В последнем релизе GitHub не найден Windows-архив лаунчера.".to_string())?;

    let is_zip = asset.name.to_ascii_lowercase().ends_with(".zip");
    emit_progress(
        app,
        12,
        "files",
        "Загрузка релиза…",
        &format!("Скачивание {}", asset.name),
    );

    let dl_resp = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка скачивания {}: {e}", asset.name))?;

    if !dl_resp.status().is_success() {
        return Err(format!(
            "Не удалось скачать {} (HTTP {})",
            asset.name,
            dl_resp.status()
        ));
    }

    let total_size = dl_resp.content_length().unwrap_or(0);
    let mut stream = dl_resp.bytes_stream();
    let mut out = Vec::with_capacity(total_size as usize);
    let mut downloaded: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Сбой загрузки потока: {e}"))?;
        out.extend_from_slice(&chunk);
        downloaded += chunk.len() as u64;
        if let Some(ratio) = downloaded.saturating_mul(36).checked_div(total_size) {
            let pct = 12 + ratio.min(36) as u8;
            emit_progress(
                app,
                pct,
                "files",
                "Загрузка релиза…",
                &format!(
                    "{} ({:.1} / {:.1} МБ)",
                    asset.name,
                    downloaded as f64 / 1_048_576.0,
                    total_size as f64 / 1_048_576.0
                ),
            );
        }
    }

    Ok((out, is_zip))
}

#[tauri::command]
fn get_installer_meta() -> InstallerMeta {
    InstallerMeta {
        version: LAUNCHER_VERSION.to_string(),
        default_install_dir: default_install_dir().to_string_lossy().into_owned(),
        has_embedded_payload: EMBEDDED_PAYLOAD.is_some(),
        github_repo: DEFAULT_GITHUB_REPO.to_string(),
        platform: std::env::consts::OS.to_string(),
    }
}

#[tauri::command]
async fn run_installation(
    app: AppHandle,
    state: State<'_, Arc<InstallerState>>,
    options: InstallOptions,
) -> Result<InstallResult, String> {
    let _guard = InstallGuard::acquire(Arc::clone(state.inner()))?;

    let trimmed_dir = options.install_dir.trim();
    if trimmed_dir.is_empty() {
        return Err("Укажите корректную папку установки.".to_string());
    }
    let install_dir = PathBuf::from(trimmed_dir);
    tokio::fs::create_dir_all(&install_dir)
        .await
        .map_err(|e| format!("Не удалось создать папку установки: {e}"))?;

    emit_progress(
        &app,
        5,
        "files",
        "Подготовка к установке…",
        &format!("Каталог: {}", install_dir.display()),
    );

    // Stage 1: Obtain & unpack payload (embedded bytes or GitHub Releases fallback)
    let (payload_bytes, is_zip, base_pct): (Vec<u8>, bool, u8) =
        if let Some(embedded) = EMBEDDED_PAYLOAD {
            emit_progress(
                &app,
                15,
                "files",
                "Распаковка файлов…",
                "Используется встроенный релизный архив",
            );
            (embedded.to_vec(), true, 15)
        } else {
            let (downloaded, zip_flag) = download_latest_release_payload(&app).await?;
            (downloaded, zip_flag, 48)
        };

    let main_exe = if is_zip {
        let app_clone = app.clone();
        let dir_clone = install_dir.clone();
        tokio::task::spawn_blocking(move || {
            let span = 72u8.saturating_sub(base_pct);
            extract_payload_zip(&payload_bytes, &dir_clone, |idx, total, name| {
                let frac = ((idx as u64) * u64::from(span)) / (total.max(1) as u64);
                let pct = (base_pct + frac as u8).min(72);
                emit_progress(&app_clone, pct, "files", "Распаковка файлов…", name);
            })
        })
        .await
        .map_err(|e| format!("Сбой фоновой распаковки: {e}"))??
    } else {
        let exe_path = install_dir.join("void-launcher.exe");
        emit_progress(
            &app,
            64,
            "files",
            "Запись исполняемого файла…",
            "void-launcher.exe",
        );
        tokio::fs::write(&exe_path, &payload_bytes)
            .await
            .map_err(|e| format!("Не удалось записать void-launcher.exe: {e}"))?;
        exe_path
    };

    // Stage 2: Register in Windows HKCU\...\Uninstall\VoidLauncher
    emit_progress(
        &app,
        78,
        "registry",
        "Регистрация в системе…",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\VoidLauncher",
    );

    #[cfg(windows)]
    let registered_in_windows = {
        let uninstaller_exe =
            win_integration::install_uninstaller_binary(&install_dir, EMBEDDED_UNINSTALLER)?;
        win_integration::register_uninstaller(
            &install_dir,
            &main_exe,
            &uninstaller_exe,
            LAUNCHER_VERSION,
        )?;
        true
    };

    #[cfg(not(windows))]
    let registered_in_windows = {
        let _ = EMBEDDED_UNINSTALLER;
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
        false
    };

    // Stage 3: Create Desktop & Start Menu shortcuts
    emit_progress(
        &app,
        90,
        "shortcuts",
        "Создание ярлыков…",
        "Настройка быстрого доступа к Void Launcher",
    );

    #[cfg(windows)]
    let shortcuts_created = win_integration::create_requested_shortcuts(
        &install_dir,
        &main_exe,
        options.create_desktop_shortcut,
        options.create_start_menu_shortcut,
    )?;

    #[cfg(not(windows))]
    let shortcuts_created = win_integration::register_system_stub(
        &install_dir,
        &main_exe,
        options.create_desktop_shortcut,
        options.create_start_menu_shortcut,
    );

    emit_progress(
        &app,
        100,
        "shortcuts",
        "Установка завершена!",
        "Void Launcher готов к запуску",
    );

    Ok(InstallResult {
        install_dir: install_dir.to_string_lossy().into_owned(),
        executable_path: main_exe.to_string_lossy().into_owned(),
        shortcuts_created,
        registered_in_windows,
    })
}

#[tauri::command]
async fn launch_installed_app(app: AppHandle, executable_path: String) -> Result<(), String> {
    let exe = PathBuf::from(executable_path.trim());
    if !exe.is_file() {
        return Err(format!("Исполняемый файл не найден: {}", exe.display()));
    }

    let mut cmd = tokio::process::Command::new(&exe);
    if let Some(parent) = exe.parent() {
        cmd.current_dir(parent);
    }
    cmd.spawn()
        .map_err(|e| format!("Не удалось запустить Void Launcher: {e}"))?;

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.close();
    }
    Ok(())
}

fn main() {
    if std::env::args().any(|arg| arg == "--uninstall") {
        if let Err(err) = win_integration::run_uninstall_cli() {
            eprintln!("Void Launcher uninstall error: {err}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(windows)]
    if !win_integration::ensure_webview2_or_prompt() {
        std::process::exit(1);
    }

    let state = Arc::new(InstallerState {
        installing: AtomicBool::new(false),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::clone(&state))
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if state.installing.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.emit("install-close-blocked", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_installer_meta,
            run_installation,
            launch_installed_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running Void Launcher Setup");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn build_test_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default();
            for (name, data) in entries {
                writer.start_file(*name, options).unwrap();
                writer.write_all(data).unwrap();
            }
            writer.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn extracts_zip_and_detects_main_exe() {
        let zip_bytes = build_test_zip(&[
            ("void-launcher.exe", b"MZ-dummy-binary"),
            ("resources/readme.txt", b"hello void"),
        ]);
        let temp_dir =
            std::env::temp_dir().join(format!("void-installer-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);

        let mut seen = Vec::new();
        let exe = extract_payload_zip(&zip_bytes, &temp_dir, |i, total, name| {
            seen.push((i, total, name.to_string()));
        })
        .expect("extraction should succeed");

        assert_eq!(exe, temp_dir.join("void-launcher.exe"));
        assert_eq!(
            std::fs::read(temp_dir.join("resources/readme.txt")).unwrap(),
            b"hello void"
        );
        assert_eq!(seen.len(), 2);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn rejects_zip_path_traversal() {
        let zip_bytes = build_test_zip(&[("../escape.txt", b"evil")]);
        let temp_dir =
            std::env::temp_dir().join(format!("void-installer-trav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);

        let err = extract_payload_zip(&zip_bytes, &temp_dir, |_, _, _| {}).unwrap_err();
        assert!(err.contains("path traversal"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn uninstall_dir_guard_blocks_roots() {
        assert!(!win_integration::is_safe_uninstall_dir(Path::new("/")));
        assert!(!win_integration::is_safe_uninstall_dir(Path::new("")));
        assert!(win_integration::is_safe_uninstall_dir(Path::new(
            "/tmp/VoidLauncher"
        )));
    }
}
