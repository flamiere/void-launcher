use crate::models::LaunchProgress;
use crate::utils::{base_dir, current_arch, safe_join_archive_path, CancelToken, TempFileGuard};
use futures_util::StreamExt;
use reqwest::Client;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tokio::fs;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

pub fn required_java_major(mc_version: &str) -> u8 {
    let parts: Vec<u32> = mc_version
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    if parts.len() < 2 {
        return 21;
    }
    let minor = parts[1];
    let patch = parts.get(2).copied().unwrap_or(0);

    if minor <= 16 {
        8
    } else if minor < 20 || (minor == 20 && patch < 5) {
        17
    } else {
        21
    }
}

pub fn required_java_major_from_json(vanilla_json: &serde_json::Value, mc_version: &str) -> u8 {
    if let Some(major) = vanilla_json["javaVersion"]["majorVersion"].as_u64() {
        if (8..=32).contains(&major) {
            return major as u8;
        }
    }
    required_java_major(mc_version)
}

fn parse_jdk_release_major(jdk_root: &Path) -> Option<u8> {
    let release_path = jdk_root.join("release");
    let raw = std::fs::read_to_string(release_path).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("JAVA_VERSION=") {
            let ver = rest.trim_matches('"').trim();
            if let Some(after_one) = ver.strip_prefix("1.") {
                let minor = after_one.split('.').next()?.parse::<u8>().ok()?;
                return Some(minor);
            }
            let major_part = ver.split(['.', '-', '_', '+']).next()?;
            return major_part.parse::<u8>().ok();
        }
    }
    None
}

fn find_java_binary(dir: &Path) -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    };
    const MAX_DEPTH: usize = 6;
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((curr, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(&curr) {
            for entry in entries.flatten() {
                let path = entry.path();
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    if depth < MAX_DEPTH {
                        stack.push((path, depth + 1));
                    }
                } else if meta.is_file()
                    && path.file_name().and_then(|n| n.to_str()) == Some(bin_name)
                    && path
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        == Some("bin")
                {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn check_jdk_dir(jdk_dir: &Path, expected_major: u8) -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    };
    let candidates = [
        jdk_dir.to_path_buf(),
        jdk_dir.join("Contents").join("Home"),
    ];
    for root in candidates {
        let bin = root.join("bin").join(bin_name);
        if bin.is_file() {
            if let Some(actual_major) = parse_jdk_release_major(&root) {
                if actual_major == expected_major {
                    return Some(bin);
                }
            }
        }
    }
    None
}

fn find_system_java(major: u8) -> Option<PathBuf> {
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        if let Some(bin) = check_jdk_dir(Path::new(&java_home), major) {
            return Some(bin);
        }
    }

    let mut search_roots: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "linux")]
    {
        search_roots.push(PathBuf::from("/usr/lib/jvm"));
        search_roots.push(PathBuf::from("/usr/java"));
    }
    #[cfg(target_os = "macos")]
    {
        search_roots.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
    }
    #[cfg(target_os = "windows")]
    {
        search_roots.push(PathBuf::from("C:\\Program Files\\Java"));
        search_roots.push(PathBuf::from("C:\\Program Files\\Eclipse Adoptium"));
        search_roots.push(PathBuf::from("C:\\Program Files\\Microsoft"));
        search_roots.push(PathBuf::from("C:\\Program Files\\Zulu"));
    }

    for root in search_roots {
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if let Some(bin) = check_jdk_dir(&p, major) {
                        return Some(bin);
                    }
                }
            }
        }
    }
    None
}

pub async fn ensure_java(
    app: &AppHandle,
    client: &Client,
    major: u8,
    custom_java_path: Option<&str>,
    token: &CancelToken,
) -> Result<PathBuf, String> {
    if let Some(custom) = custom_java_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        #[cfg(target_os = "windows")]
        let p = if p
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case("javaw.exe"))
            .unwrap_or(false)
        {
            let sibling_java = p.with_file_name("java.exe");
            if fs::metadata(&sibling_java)
                .await
                .map(|m| m.is_file())
                .unwrap_or(false)
            {
                sibling_java
            } else {
                p
            }
        } else {
            p
        };
        if fs::metadata(&p).await.map(|m| m.is_file()).unwrap_or(false) {
            let _ = app.emit(
                "game-log",
                format!("[Void Launcher] Используется пользовательская Java: {}", p.display()),
            );
            return Ok(p);
        }
        return Err(format!(
            "Указанный путь к Java не найден: {}",
            p.display()
        ));
    }

    let runtime_dir = base_dir().join("runtime").join(format!("java-{major}"));
    let rt_clone = runtime_dir.clone();
    if let Some(bin) = tokio::task::spawn_blocking(move || find_java_binary(&rt_clone))
        .await
        .ok()
        .flatten()
    {
        return Ok(bin);
    }
    if let Some(sys_bin) = tokio::task::spawn_blocking(move || find_system_java(major))
        .await
        .ok()
        .flatten()
    {
        let _ = app.emit(
            "game-log",
            format!(
                "[Void Launcher] Найдена системная Java {major}: {}",
                sys_bin.display()
            ),
        );
        return Ok(sys_bin);
    }

    if token.is_cancelled() {
        return Err("Запуск отменён пользователем".to_string());
    }

    fs::create_dir_all(&runtime_dir)
        .await
        .map_err(|e| format!("Не удалось создать папку runtime: {e}"))?;

    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let arch = if current_arch() == "arm64" {
        "aarch64"
    } else {
        "x64"
    };
    let ext = if os == "windows" { "zip" } else { "tar.gz" };

    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major}/ga/{os}/{arch}/jdk/hotspot/normal/eclipse"
    );
    let archive_path = runtime_dir.join(format!("temurin-{major}.{ext}.part.{}", Uuid::new_v4()));
    let mut archive_guard = TempFileGuard::new(archive_path.clone());

    let _ = app.emit(
        "game-log",
        format!("[Void Launcher] Скачивание Java {major} с Adoptium (~200 МБ)..."),
    );

    let resp = tokio::select! {
        r = client.get(&url).send() => r.map_err(|e| format!("Ошибка подключения к Adoptium: {e}"))?,
        _ = token.cancelled() => return Err("Запуск отменён пользователем".to_string()),
    };

    if !resp.status().is_success() {
        return Err(format!("Adoptium вернул HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(200_000_000);
    let mut file = fs::File::create(&archive_path)
        .await
        .map_err(|e| format!("Ошибка создания архива Java: {e}"))?;
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_mb: u64 = 0;

    loop {
        let next_chunk = tokio::select! {
            chunk = stream.next() => chunk,
            _ = token.cancelled() => {
                drop(file);
                let _ = fs::remove_file(&archive_path).await;
                return Err("Запуск отменён пользователем".to_string());
            }
        };
        match next_chunk {
            Some(Ok(data)) => {
                file.write_all(&data).await.map_err(|e| e.to_string())?;
                downloaded += data.len() as u64;
                let mb = downloaded / (1024 * 1024);
                if mb >= last_mb + 10 {
                    last_mb = mb;
                    let pct = ((downloaded * 100) / total.max(1)).min(99) as u8;
                    let _ = app.emit(
                        "launch-progress",
                        LaunchProgress {
                            stage: format!("Загрузка Java {major}"),
                            percent: pct,
                            detail: format!("{mb} МБ / ~{} МБ", total / (1024 * 1024)),
                        },
                    );
                }
            }
            Some(Err(e)) => {
                drop(file);
                let _ = fs::remove_file(&archive_path).await;
                return Err(format!("Ошибка загрузки Java: {e}"));
            }
            None => break,
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    if token.is_cancelled() {
        return Err("Запуск отменён пользователем".to_string());
    }
    archive_guard.disarm();

    let _ = app.emit(
        "game-log",
        format!("[Void Launcher] Распаковка Java {major}..."),
    );
    let archive_clone = archive_path.clone();
    let dest_clone = runtime_dir.clone();
    let is_zip = ext == "zip";
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        if is_zip {
            let file = std::fs::File::open(&archive_clone).map_err(|e| e.to_string())?;
            let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
                let Some(out_path) = safe_join_archive_path(&dest_clone, entry.name()) else {
                    continue;
                };
                if entry.is_dir() {
                    std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                } else {
                    if let Some(p) = out_path.parent() {
                        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                    }
                    let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                }
            }
        } else {
            let file = std::fs::File::open(&archive_clone).map_err(|e| e.to_string())?;
            let tar_gz = flate2::read::GzDecoder::new(file);
            let mut archive = tar::Archive::new(tar_gz);
            archive.unpack(&dest_clone).map_err(|e| e.to_string())?;
        }
        let _ = std::fs::remove_file(&archive_clone);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;

    let rt_after = runtime_dir.clone();
    let bin = tokio::task::spawn_blocking(move || find_java_binary(&rt_after))
        .await
        .ok()
        .flatten()
        .ok_or_else(|| format!("Java {major} распакована, но бинарник не найден"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&bin).await {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&bin, perms).await;
        }
    }

    Ok(bin)
}

pub fn check_java_status(major: u8, custom_java_path: Option<&str>) -> (bool, String) {
    if let Some(custom) = custom_java_path.map(str::trim).filter(|s| !s.is_empty()) {
        if Path::new(custom).is_file() {
            return (true, "Своя Java".to_string());
        }
        return (false, "Путь не найден".to_string());
    }

    let runtime_dir = base_dir().join("runtime").join(format!("java-{major}"));
    if find_java_binary(&runtime_dir).is_some() {
        return (true, "Готова".to_string());
    }

    if find_system_java(major).is_some() {
        return (true, "Системная".to_string());
    }

    (false, "Требует загрузки".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_java_status_custom_path() {
        let missing = check_java_status(21, Some("/nonexistent/path/to/java-bin"));
        assert!(!missing.0);
        assert_eq!(missing.1, "Путь не найден");

        let tmp = std::env::temp_dir().join(format!("vb_java_test_{}", Uuid::new_v4()));
        std::fs::write(&tmp, b"mock-java").unwrap();
        let found = check_java_status(21, tmp.to_str());
        assert!(found.0);
        assert_eq!(found.1, "Своя Java");
        let _ = std::fs::remove_file(&tmp);
    }
}
