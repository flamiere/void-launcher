use std::path::{Path, PathBuf};

#[cfg(windows)]
pub const UNINSTALL_REG_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VoidLauncher";

#[cfg(windows)]
pub const SHORTCUT_FILE_NAME: &str = "Void Launcher.lnk";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn default_install_dir() -> PathBuf {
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

pub fn primary_user_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VoidLauncher")
}

pub fn all_user_data_dirs() -> Vec<PathBuf> {
    let mut dirs_to_clean = Vec::new();
    if let Some(roaming) = dirs::data_dir() {
        dirs_to_clean.push(roaming.join("VoidLauncher"));
        dirs_to_clean.push(roaming.join("VanillaBloom"));
    }
    if let Some(local) = dirs::data_local_dir() {
        dirs_to_clean.push(local.join("app.void.launcher"));
    }
    dirs_to_clean
}

/// Checks that a directory is safe to remove during uninstallation
/// (refuses filesystem roots, system directories, or user profile root directories).
pub fn is_safe_uninstall_dir(dir: &Path) -> bool {
    if dir.as_os_str().is_empty() || dir.parent().is_none() {
        return false;
    }
    for protected in [
        dirs::home_dir(),
        dirs::data_local_dir(),
        dirs::data_dir(),
        dirs::desktop_dir(),
    ]
    .into_iter()
    .flatten()
    {
        if dir == protected {
            return false;
        }
    }

    if let Some(fname) = dir.file_name().and_then(|n| n.to_str()) {
        let lower = fname.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "windows" | "program files" | "program files (x86)" | "users" | "appdata" | "local" | "roaming"
        ) {
            return false;
        }
    }

    let name_matches = dir
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("VoidLauncher") || n.eq_ignore_ascii_case("void-launcher"))
        .unwrap_or(false);
    let has_marker = dir.join("void-launcher.exe").is_file()
        || dir.join("uninstall.exe").is_file()
        || dir.join("VoidLauncher-Uninstall.exe").is_file();
    name_matches || has_marker
}

#[cfg(windows)]
pub fn detect_install_info() -> (PathBuf, Option<String>) {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (reg_dir, reg_ver) = hkcu
        .open_subkey(UNINSTALL_REG_PATH)
        .ok()
        .map(|k| {
            let loc = k
                .get_value::<String, _>("InstallLocation")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from);
            let ver = k
                .get_value::<String, _>("DisplayVersion")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            (loc, ver)
        })
        .unwrap_or((None, None));

    if let Some(dir) = reg_dir {
        return (dir, reg_ver);
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let is_uninst = exe
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| {
                    n.eq_ignore_ascii_case("uninstall.exe")
                        || n.eq_ignore_ascii_case("VoidLauncher-Uninstall.exe")
                })
                .unwrap_or(false);
            if is_uninst && is_safe_uninstall_dir(parent) {
                return (parent.to_path_buf(), reg_ver);
            }
        }
    }

    (default_install_dir(), reg_ver)
}

#[cfg(not(windows))]
pub fn detect_install_info() -> (PathBuf, Option<String>) {
    (default_install_dir(), None)
}

#[cfg(windows)]
pub fn desktop_shortcut_path() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join(SHORTCUT_FILE_NAME))
}

#[cfg(windows)]
pub fn start_menu_shortcut_path() -> Option<PathBuf> {
    dirs::config_dir().map(|roaming| {
        roaming
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(SHORTCUT_FILE_NAME)
    })
}

pub async fn terminate_running_launcher() {
    #[cfg(windows)]
    {
        use std::process::Stdio;
        let mut graceful = tokio::process::Command::new("taskkill");
        graceful
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/IM", "void-launcher.exe", "/T"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let sent_graceful = graceful
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);

        if sent_graceful {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        }

        let mut force = tokio::process::Command::new("taskkill");
        force
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/F", "/T", "/IM", "void-launcher.exe"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let _ = force.status().await;
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }

    #[cfg(not(windows))]
    {
        use std::process::Stdio;
        let _ = tokio::process::Command::new("pkill")
            .args(["-TERM", "-x", "void-launcher"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }
}

fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

pub struct FilesCleanupOutcome {
    pub files_removed: bool,
    pub needs_self_delete: bool,
    pub self_exe: Option<PathBuf>,
}

pub fn remove_installed_files_sync<F>(
    install_dir: &Path,
    mut on_entry: F,
) -> Result<FilesCleanupOutcome, String>
where
    F: FnMut(usize, usize, &str),
{
    if !install_dir.exists() {
        return Ok(FilesCleanupOutcome {
            files_removed: false,
            needs_self_delete: false,
            self_exe: None,
        });
    }

    if !is_safe_uninstall_dir(install_dir) {
        return Err(format!(
            "Отказ в удалении небезопасного каталога: {}",
            install_dir.display()
        ));
    }

    let current_exe = std::env::current_exe().ok();
    let entries: Vec<PathBuf> = std::fs::read_dir(install_dir)
        .map_err(|e| format!("Не удалось прочитать каталог установки: {e}"))?
        .flatten()
        .map(|e| e.path())
        .collect();

    let total = entries.len().max(1);
    let mut self_inside = false;
    let mut removed_any = false;

    for (idx, path) in entries.iter().enumerate() {
        let label = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("файл");
        on_entry(idx + 1, total, label);

        if let Some(ref cur) = current_exe {
            if paths_refer_to_same_file(cur, path) {
                self_inside = true;
                continue;
            }
        }

        if path.is_dir() {
            if std::fs::remove_dir_all(path).is_ok() {
                removed_any = true;
            }
        } else if std::fs::remove_file(path).is_ok() {
            removed_any = true;
        } else if label.eq_ignore_ascii_case("WebView2Loader.dll") {
            // May be held open by the running uninstaller process; deferred cleanup handles it.
            self_inside = true;
        }
    }

    if !self_inside {
        let _ = std::fs::remove_dir(install_dir);
    }

    Ok(FilesCleanupOutcome {
        files_removed: removed_any || self_inside,
        needs_self_delete: self_inside,
        self_exe: if self_inside { current_exe } else { None },
    })
}

pub fn remove_user_data_sync() -> bool {
    let mut removed = false;
    for dir in all_user_data_dirs() {
        if dir.exists() && std::fs::remove_dir_all(&dir).is_ok() {
            removed = true;
        }
    }
    removed
}

#[cfg(windows)]
pub fn remove_registry_entry() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.delete_subkey_all(UNINSTALL_REG_PATH) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

#[cfg(not(windows))]
pub fn remove_registry_entry() -> bool {
    false
}

#[cfg(windows)]
pub fn remove_shortcuts() -> Vec<String> {
    let mut removed = Vec::new();
    if let Some(lnk) = desktop_shortcut_path() {
        if lnk.exists() && std::fs::remove_file(&lnk).is_ok() {
            removed.push("Рабочий стол".to_string());
        }
    }
    if let Some(lnk) = start_menu_shortcut_path() {
        let mut sm_removed = false;
        if lnk.exists() && std::fs::remove_file(&lnk).is_ok() {
            sm_removed = true;
        }
        if let Some(folder) = lnk.parent().map(|p| p.join("Void Launcher")) {
            if folder.exists() && std::fs::remove_dir_all(&folder).is_ok() {
                sm_removed = true;
            }
        }
        if sm_removed {
            removed.push("Меню Пуск".to_string());
        }
    }
    removed
}

#[cfg(not(windows))]
pub fn remove_shortcuts() -> Vec<String> {
    Vec::new()
}

/// Spawns a hidden `cmd.exe` process (CREATE_NO_WINDOW) whose working directory is `%TEMP%`
/// so it does not lock `install_dir`. It waits for the running uninstaller process to exit,
/// deletes `uninstall.exe` (and `WebView2Loader.dll` if present), and removes the empty
/// installation directory.
#[cfg(windows)]
pub fn spawn_deferred_self_delete(self_exe: &Path, install_dir: &Path) {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;

    let exe_str = self_exe.to_string_lossy().replace('"', "");
    let dir_str = install_dir.to_string_lossy().replace('"', "");
    let wv2_str = install_dir
        .join("WebView2Loader.dll")
        .to_string_lossy()
        .replace('"', "");

    let script = format!(
        "for /L %i in (1,1,15) do (del /f /q \"{exe_str}\" >nul 2>&1 & del /f /q \"{wv2_str}\" >nul 2>&1 & if not exist \"{exe_str}\" (rmdir /q \"{dir_str}\" >nul 2>&1 & exit) & ping 127.0.0.1 -n 2 >nul)"
    );

    let _ = std::process::Command::new("cmd.exe")
        .current_dir(std::env::temp_dir())
        .raw_arg(format!("/C \"{script}\""))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[cfg(not(windows))]
pub fn spawn_deferred_self_delete(_self_exe: &Path, _install_dir: &Path) {}

#[cfg(windows)]
pub fn is_webview2_installed() -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const WEBVIEW2_CLIENT_GUID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let hklm_wow64 =
        format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT_GUID}");
    let hklm_native = format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT_GUID}");
    let hkcu_path = format!(r"Software\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLIENT_GUID}");

    let has_valid_pv = |root: winreg::HKEY, subkey: &str| -> bool {
        RegKey::predef(root)
            .open_subkey(subkey)
            .ok()
            .and_then(|k| k.get_value::<String, _>("pv").ok())
            .map(|pv| {
                let trimmed = pv.trim();
                !trimmed.is_empty() && trimmed != "0.0.0.0"
            })
            .unwrap_or(false)
    };

    has_valid_pv(HKEY_LOCAL_MACHINE, &hklm_wow64)
        || has_valid_pv(HKEY_LOCAL_MACHINE, &hklm_native)
        || has_valid_pv(HKEY_CURRENT_USER, &hkcu_path)
}

#[cfg(windows)]
pub fn ensure_webview2_or_prompt() -> bool {
    if is_webview2_installed() {
        return true;
    }

    use windows::core::{w, HSTRING};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MB_ICONWARNING, MB_YESNO, SW_SHOWNORMAL,
    };

    let title = w!("Void Launcher — Требуется WebView2 Runtime");
    let message = HSTRING::from(
        "Для запуска графического деинсталлятора Void Launcher требуется Microsoft Edge WebView2 Runtime.\n\n\
         Открыть страницу загрузки WebView2 Runtime сейчас?\n\
         (https://go.microsoft.com/fwlink/p/?LinkId=2124703)",
    );

    let choice = unsafe { MessageBoxW(None, &message, title, MB_YESNO | MB_ICONWARNING) };
    if choice == IDYES {
        unsafe {
            let _ = ShellExecuteW(
                None,
                w!("open"),
                w!("https://go.microsoft.com/fwlink/p/?LinkId=2124703"),
                None,
                None,
                SW_SHOWNORMAL,
            );
        }
    }
    false
}
