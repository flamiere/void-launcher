use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

#[cfg(windows)]
pub const UNINSTALL_REG_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VoidLauncher";

#[cfg(windows)]
pub const UNINSTALLER_EXE_NAME: &str = "VoidLauncher-Uninstall.exe";

#[cfg(windows)]
pub const SHORTCUT_FILE_NAME: &str = "Void Launcher.lnk";

/// Checks that a directory is safe to remove during `--uninstall`
/// (refuses filesystem roots or user profile root directories).
pub fn is_safe_uninstall_dir(dir: &Path) -> bool {
    if dir.as_os_str().is_empty() || dir.parent().is_none() {
        return false;
    }
    if let Some(home) = dirs::home_dir() {
        if dir == home {
            return false;
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        if dir == local {
            return false;
        }
    }
    let name_matches = dir
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("VoidLauncher") || n.eq_ignore_ascii_case("void-launcher"))
        .unwrap_or(false);
    let has_marker = dir.join("void-launcher.exe").is_file()
        || dir.join("VoidLauncher-Uninstall.exe").is_file();
    name_matches || has_marker
}

#[cfg(windows)]
pub fn create_shortcut_lnk(
    lnk_path: &Path,
    target_exe: &Path,
    working_dir: &Path,
    description: &str,
    icon_path: &Path,
) -> Result<(), String> {
    use windows::core::{HSTRING, Interface};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize, IPersistFile,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    if let Some(parent) = lnk_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку для ярлыка: {e}"))?;
    }

    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = com_hr.is_ok();
        let result = (|| -> Result<(), String> {
            let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("Ошибка инициализации COM IShellLinkW: {e}"))?;

            shell_link
                .SetPath(&HSTRING::from(target_exe))
                .map_err(|e| format!("IShellLinkW::SetPath error: {e}"))?;
            shell_link
                .SetWorkingDirectory(&HSTRING::from(working_dir))
                .map_err(|e| format!("IShellLinkW::SetWorkingDirectory error: {e}"))?;
            shell_link
                .SetDescription(&HSTRING::from(description))
                .map_err(|e| format!("IShellLinkW::SetDescription error: {e}"))?;
            shell_link
                .SetIconLocation(&HSTRING::from(icon_path), 0)
                .map_err(|e| format!("IShellLinkW::SetIconLocation error: {e}"))?;

            let persist: IPersistFile = shell_link
                .cast()
                .map_err(|e| format!("IPersistFile cast error: {e}"))?;
            persist
                .Save(&HSTRING::from(lnk_path), true)
                .map_err(|e| format!("IPersistFile::Save error: {e}"))?;
            Ok(())
        })();
        if should_uninit {
            CoUninitialize();
        }
        result
    }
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

#[cfg(windows)]
pub fn copy_uninstaller_binary(install_dir: &Path) -> Result<PathBuf, String> {
    let dest = install_dir.join(UNINSTALLER_EXE_NAME);
    let current = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь установщика: {e}"))?;
    if current != dest {
        std::fs::copy(&current, &dest)
            .map_err(|e| format!("Не удалось сохранить деинсталлятор: {e}"))?;
    }
    Ok(dest)
}

#[cfg(windows)]
pub fn register_uninstaller(
    install_dir: &Path,
    main_exe: &Path,
    uninstaller_exe: &Path,
    version: &str,
) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(UNINSTALL_REG_PATH)
        .map_err(|e| format!("Не удалось создать ключ реестра HKCU Uninstall: {e}"))?;

    let display_icon = format!("{},0", main_exe.display());
    let install_loc = install_dir.to_string_lossy().into_owned();
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_exe.display());

    key.set_value("DisplayName", &"Void Launcher")
        .map_err(|e| format!("Ошибка записи DisplayName: {e}"))?;
    key.set_value("DisplayIcon", &display_icon)
        .map_err(|e| format!("Ошибка записи DisplayIcon: {e}"))?;
    key.set_value("DisplayVersion", &version)
        .map_err(|e| format!("Ошибка записи DisplayVersion: {e}"))?;
    key.set_value("Publisher", &"Void Launcher")
        .map_err(|e| format!("Ошибка записи Publisher: {e}"))?;
    key.set_value("InstallLocation", &install_loc)
        .map_err(|e| format!("Ошибка записи InstallLocation: {e}"))?;
    key.set_value("UninstallString", &uninstall_cmd)
        .map_err(|e| format!("Ошибка записи UninstallString: {e}"))?;
    key.set_value("QuietUninstallString", &uninstall_cmd)
        .map_err(|e| format!("Ошибка записи QuietUninstallString: {e}"))?;
    key.set_value("NoModify", &1u32)
        .map_err(|e| format!("Ошибка записи NoModify: {e}"))?;
    key.set_value("NoRepair", &1u32)
        .map_err(|e| format!("Ошибка записи NoRepair: {e}"))?;

    Ok(())
}

#[cfg(windows)]
pub fn create_requested_shortcuts(
    install_dir: &Path,
    main_exe: &Path,
    desktop: bool,
    start_menu: bool,
) -> Result<Vec<String>, String> {
    let mut created = Vec::new();
    let desc = "Void Launcher — Minecraft Launcher";

    if desktop {
        if let Some(lnk) = desktop_shortcut_path() {
            create_shortcut_lnk(&lnk, main_exe, install_dir, desc, main_exe)?;
            created.push("Рабочий стол".to_string());
        }
    }

    if start_menu {
        if let Some(lnk) = start_menu_shortcut_path() {
            create_shortcut_lnk(&lnk, main_exe, install_dir, desc, main_exe)?;
            created.push("Меню Пуск".to_string());
        }
    }

    Ok(created)
}

#[cfg(windows)]
pub fn run_uninstall_cli() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let reg_install_dir = hkcu
        .open_subkey(UNINSTALL_REG_PATH)
        .ok()
        .and_then(|k| k.get_value::<String, _>("InstallLocation").ok())
        .map(PathBuf::from);

    let current_exe = std::env::current_exe().ok();
    let fallback_dir = current_exe
        .as_ref()
        .and_then(|p| {
            let is_uninstaller = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case(UNINSTALLER_EXE_NAME))
                .unwrap_or(false);
            if is_uninstaller {
                p.parent().map(Path::to_path_buf)
            } else {
                None
            }
        })
        .or_else(|| dirs::data_local_dir().map(|d| d.join("VoidLauncher")));

    let install_dir = reg_install_dir.or(fallback_dir);

    // 1. Remove shortcuts
    if let Some(lnk) = desktop_shortcut_path() {
        let _ = std::fs::remove_file(lnk);
    }
    if let Some(lnk) = start_menu_shortcut_path() {
        let _ = std::fs::remove_file(&lnk);
        if let Some(folder) = lnk.parent().map(|p| p.join("Void Launcher")) {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    // 2. Remove HKCU Uninstall registry key
    let _ = hkcu.delete_subkey_all(UNINSTALL_REG_PATH);

    // 3. Remove installed files (scheduling self-deletion if running from install_dir)
    if let Some(dir) = install_dir {
        if dir.exists() && is_safe_uninstall_dir(&dir) {
            let mut self_inside = false;
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if current_exe.as_ref().map(|c| c == &path).unwrap_or(false) {
                        self_inside = true;
                        continue;
                    }
                    if path.is_dir() {
                        let _ = std::fs::remove_dir_all(&path);
                    } else {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }

            if self_inside {
                if let Some(exe) = current_exe {
                    let exe_str = exe.to_string_lossy().replace('"', "");
                    let dir_str = dir.to_string_lossy().replace('"', "");
                    let cmd_script = format!(
                        "ping 127.0.0.1 -n 2 > nul & del /f /q \"{exe_str}\" & rmdir /s /q \"{dir_str}\""
                    );
                    let _ = std::process::Command::new("cmd.exe")
                        .args(["/C", &cmd_script])
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                }
            } else {
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn register_system_stub(
    _install_dir: &Path,
    _main_exe: &Path,
    desktop: bool,
    start_menu: bool,
) -> Vec<String> {
    let mut created = Vec::new();
    if desktop {
        created.push("Рабочий стол (Windows)".to_string());
    }
    if start_menu {
        created.push("Меню Пуск (Windows)".to_string());
    }
    created
}

#[cfg(not(windows))]
pub fn run_uninstall_cli() -> Result<(), String> {
    if let Some(dir) = dirs::data_local_dir().map(|d| d.join("VoidLauncher")) {
        if dir.exists() && is_safe_uninstall_dir(&dir) {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| format!("Не удалось удалить каталог установки: {e}"))?;
        }
    }
    Ok(())
}
