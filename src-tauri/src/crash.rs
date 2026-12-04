use crate::models::CrashDiagnosis;
use reqwest::Client;
use serde::Deserialize;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tokio::fs;

#[derive(Deserialize)]
struct MclogsResponse {
    success: bool,
    url: Option<String>,
    error: Option<String>,
}

#[derive(Clone, Default)]
pub struct CrashContext {
    pub profile_name: String,
    pub mc_version: String,
    pub loader: String,
    pub ram_mb: u32,
    pub java_major: u8,
}

fn find_crash_report_in_dir(game_dir: &Path, max_age_secs: Option<u64>) -> Option<(String, String)> {
    let crash_dir = game_dir.join("crash-reports");
    let entries = std::fs::read_dir(crash_dir).ok()?;
    let now = SystemTime::now();
    let mut newest: Option<(SystemTime, std::path::PathBuf)> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with("crash-") || !name.ends_with(".txt") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                if let Some(limit) = max_age_secs {
                    let ok_age = now
                        .duration_since(modified)
                        .map(|age| age <= Duration::from_secs(limit))
                        .unwrap_or(false);
                    if !ok_age {
                        continue;
                    }
                }
                if newest.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
                    newest = Some((modified, path));
                }
            }
        }
    }

    let (_, path) = newest?;
    let content = std::fs::read_to_string(&path).ok()?;
    Some((path.to_string_lossy().to_string(), content))
}

fn find_recent_crash_report(game_dir: &Path) -> Option<(String, String)> {
    find_crash_report_in_dir(game_dir, Some(300))
}

pub fn find_latest_crash_report_any_age(game_dir: &Path) -> Option<(String, String)> {
    find_crash_report_in_dir(game_dir, None)
}

async fn check_free_disk_mb(dir: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        let out = tokio::process::Command::new("df")
            .arg("-Pm")
            .arg(dir)
            .output()
            .await
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let second_line = text.lines().nth(1)?;
        let cols: Vec<&str> = second_line.split_whitespace().collect();
        cols.get(3)?.parse::<u64>().ok()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        None
    }
}

fn extract_suspects(text: &str) -> Vec<String> {
    let mut suspects = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.contains("requires any version of")
            || trimmed.contains("Missing or unsupported mandatory dependencies")
            || trimmed.contains("Mod ID:")
            || trimmed.contains("Mixin apply for mod")
            || trimmed.contains("Suspected Mods:")
        {
            if let Some(after) = trimmed.split("Suspected Mods:").nth(1) {
                for part in after.split(',') {
                    let clean = part.trim().trim_matches(|c| c == '(' || c == ')').to_string();
                    if !clean.is_empty() && !clean.eq_ignore_ascii_case("none") && !suspects.contains(&clean) {
                        suspects.push(clean);
                    }
                }
            }
            if let Some(after) = trimmed.split("Mixin apply for mod ").nth(1) {
                if let Some(mod_id) = after.split_whitespace().next() {
                    let clean = mod_id.trim_end_matches(':').to_string();
                    if !clean.is_empty() && !suspects.contains(&clean) {
                        suspects.push(clean);
                    }
                }
            }
            if let Some(after) = trimmed.split("Mod '").nth(1) {
                if let Some(mod_name) = after.split('\'').next() {
                    let clean = mod_name.trim().to_string();
                    if !clean.is_empty() && !suspects.contains(&clean) {
                        suspects.push(clean);
                    }
                }
            }
            if let Some(after) = trimmed.split("Mod ID: '").nth(1) {
                if let Some(mod_id) = after.split('\'').next() {
                    let clean = mod_id.trim().to_string();
                    if !clean.is_empty() && !suspects.contains(&clean) {
                        suspects.push(clean);
                    }
                }
            }
        }
    }
    suspects.truncate(6);
    suspects
}

pub fn build_compact_report(
    ctx: &CrashContext,
    exit_code: Option<i32>,
    free_disk_mb: Option<u64>,
    summary: &str,
    suspects: &[String],
    log_excerpt: &str,
) -> String {
    let code_str = exit_code
        .map(|c| c.to_string())
        .unwrap_or_else(|| "signal".to_string());
    let disk_str = free_disk_mb
        .map(|mb| format!("{mb} МБ"))
        .unwrap_or_else(|| "н/д".to_string());
    let suspects_str = if suspects.is_empty() {
        "не определены".to_string()
    } else {
        suspects.join(", ")
    };

    let tail_lines: Vec<&str> = log_excerpt.lines().collect();
    let start = tail_lines.len().saturating_sub(25);
    let short_tail = tail_lines[start..].join("\n");

    format!(
        "=== Void Launcher Crash Report ===\n\
         Сборка: {} (MC {} / {})\n\
         Java: {} | RAM: {} МБ | Свободно на диске: {}\n\
         Код выхода: {}\n\
         Диагноз: {}\n\
         Подозреваемые моды: {}\n\
         --- Последние строки лога ---\n\
         {}",
        ctx.profile_name,
        ctx.mc_version,
        ctx.loader,
        ctx.java_major,
        ctx.ram_mb,
        disk_str,
        code_str,
        summary,
        suspects_str,
        short_tail
    )
}

pub fn diagnose_log_text_with_context(
    text: &str,
    exit_code: Option<i32>,
    crash_report_path: Option<String>,
    free_disk_mb: Option<u64>,
    ctx: &CrashContext,
) -> CrashDiagnosis {
    let lower = text.to_lowercase();
    let suspects = extract_suspects(text);
    let is_silent_crash = crash_report_path.is_none();

    let lines: Vec<&str> = text.lines().collect();
    let tail_start = lines.len().saturating_sub(45);
    let log_excerpt = lines[tail_start..].join("\n");

    let (summary, cause_code, advice) = if free_disk_mb.map(|mb| mb < 256).unwrap_or(false)
        || lower.contains("no space left on device")
    {
        (
            "Закончилось свободное место на диске".to_string(),
            "disk_full".to_string(),
            "Освободите место на диске (осталось менее 256 МБ) и повторите запуск.".to_string(),
        )
    } else if lower.contains("outofmemoryerror")
        || lower.contains("gc overhead limit exceeded")
        || exit_code == Some(137)
    {
        (
            if exit_code == Some(137) && !lower.contains("outofmemoryerror") {
                "Процесс убит системой из-за нехватки памяти (SIGKILL / код 137)".to_string()
            } else {
                "Нехватка оперативной памяти (OutOfMemoryError)".to_string()
            },
            "oom".to_string(),
            "Увеличьте выделенную RAM (ОЗУ) в настройках сборки или закройте тяжёлые фоновые программы.".to_string(),
        )
    } else if lower.contains("duplicate mods found") || lower.contains("found duplicate mod") {
        (
            "Обнаружены дубликаты модов в папке mods/".to_string(),
            "incompatible_mods".to_string(),
            "В папке mods/ установлено несколько версий одного и того же мода. Откройте «Настроить» → «Моды» и удалите дубликат.".to_string(),
        )
    } else if lower.contains("incompatible mod set")
        || lower.contains("mod resolution failed")
        || lower.contains("missing or unsupported mandatory dependencies")
        || lower.contains("requires any version of")
        || (lower.contains("uncaught exception in thread \"main\"") && lower.contains("fabricloader"))
    {
        (
            "Конфликт или нехватка обязательных зависимостей модов".to_string(),
            "missing_dependency".to_string(),
            "Проверьте недостающие библиотеки (Fabric API, Architectury, Cloth Config и т.п.) или несовместимые версии модов.".to_string(),
        )
    } else if lower.contains("unsupportedclassversionerror")
        || lower.contains("has been compiled by a more recent version of the java runtime")
    {
        (
            "Неподходящая версия Java (UnsupportedClassVersionError)".to_string(),
            "java_version".to_string(),
            "Для этой версии игры или одного из модов требуется более новая Java (17 или 21). Проверьте настройки Java у сборки.".to_string(),
        )
    } else if lower.contains("mixinapplyerror")
        || lower.contains("mixintransformererror")
        || lower.contains("mixin apply for mod")
    {
        (
            "Ошибка инъекции Mixin в одном из модов".to_string(),
            "mixin_error".to_string(),
            "Один из модов конфликтует с версией Minecraft или другим модом. Попробуйте временно отключить подозреваемый мод.".to_string(),
        )
    } else if lower.contains("exception_access_violation")
        || lower.contains("glfw error")
        || lower.contains("pixel format not accelerated")
        || lower.contains("nvoglv64")
        || lower.contains("atio6axx")
        || matches!(exit_code, Some(139) | Some(134) | Some(-1073741819) | Some(-1073740791))
    {
        (
            "Нативный сбой JVM / графического драйвера (SIGSEGV / Access Violation)".to_string(),
            "gpu_driver".to_string(),
            "Обновите драйверы видеокарты (NVIDIA/AMD/Intel) или отключите оверлеи (Discord, RivaTuner). При использовании шейдеров/Vulkan проверьте совместимость модов.".to_string(),
        )
    } else if is_silent_crash {
        let code_str = exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "неизвестен".to_string());
        (
            format!("Тихое падение без crash-report (код выхода: {code_str})"),
            "silent_crash".to_string(),
            "Minecraft закрылся до формирования crash-report. Проверьте целостность сборки в «Настроить» → «Проверить целостность» и хвост консоли.".to_string(),
        )
    } else {
        let code_str = exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "неизвестен".to_string());
        (
            format!("Игра завершилась с ошибкой (код выхода: {code_str})"),
            "unknown".to_string(),
            "Изучите фрагмент лога ниже или загрузите полный отчёт на mclo.gs для анализа.".to_string(),
        )
    };

    let compact_report = build_compact_report(
        ctx,
        exit_code,
        free_disk_mb,
        &summary,
        &suspects,
        &log_excerpt,
    );

    CrashDiagnosis {
        summary,
        cause_code,
        advice,
        suspects,
        crash_report_path,
        log_excerpt,
        is_silent_crash,
        free_disk_mb,
        compact_report,
    }
}

#[cfg(test)]
pub fn diagnose_log_text(
    text: &str,
    exit_code: Option<i32>,
    crash_report_path: Option<String>,
) -> CrashDiagnosis {
    diagnose_log_text_with_context(text, exit_code, crash_report_path, None, &CrashContext::default())
}

pub async fn analyze_crash(
    game_dir: &Path,
    recent_logs: &[String],
    exit_code: Option<i32>,
    ctx: CrashContext,
    username: &str,
    access_token: &str,
) -> CrashDiagnosis {
    let dir_clone = game_dir.to_path_buf();
    let (report, free_disk_mb) = tokio::join!(
        tokio::task::spawn_blocking(move || find_recent_crash_report(&dir_clone)),
        check_free_disk_mb(game_dir)
    );
    let report = report.ok().flatten();

    let mut combined = String::new();
    let mut crash_path = None;

    if let Some((path, content)) = report {
        crash_path = Some(path);
        combined.push_str(&content);
        combined.push('\n');
    }

    let latest_log = game_dir.join("logs").join("latest.log");
    if let Ok(raw_log) = fs::read_to_string(&latest_log).await {
        let lines: Vec<&str> = raw_log.lines().collect();
        let start = lines.len().saturating_sub(120);
        combined.push_str(&lines[start..].join("\n"));
        combined.push('\n');
    }

    if !recent_logs.is_empty() {
        combined.push_str(&recent_logs.join("\n"));
    }

    let redacted = redact_sensitive_log(&combined, username, access_token);
    diagnose_log_text_with_context(&redacted, exit_code, crash_path, free_disk_mb, &ctx)
}

pub async fn analyze_profile_on_demand(
    game_dir: &Path,
    recent_logs: &[String],
    ctx: CrashContext,
    username: &str,
    access_token: &str,
) -> CrashDiagnosis {
    let dir_clone = game_dir.to_path_buf();
    let (report, free_disk_mb) = tokio::join!(
        tokio::task::spawn_blocking(move || find_latest_crash_report_any_age(&dir_clone)),
        check_free_disk_mb(game_dir)
    );
    let report = report.ok().flatten();

    let mut combined = String::new();
    let mut crash_path = None;
    if let Some((path, content)) = report {
        crash_path = Some(path);
        combined.push_str(&content);
        combined.push('\n');
    }
    let latest_log = game_dir.join("logs").join("latest.log");
    if let Ok(raw_log) = fs::read_to_string(&latest_log).await {
        let lines: Vec<&str> = raw_log.lines().collect();
        let start = lines.len().saturating_sub(150);
        combined.push_str(&lines[start..].join("\n"));
        combined.push('\n');
    }
    if !recent_logs.is_empty() {
        combined.push_str(&recent_logs.join("\n"));
    }

    let redacted = redact_sensitive_log(&combined, username, access_token);
    diagnose_log_text_with_context(&redacted, None, crash_path, free_disk_mb, &ctx)
}

pub fn redact_sensitive_log(raw: &str, username: &str, access_token: &str) -> String {
    let mut out = raw.to_string();
    if access_token.len() > 4 && access_token != "0" {
        out = out.replace(access_token, "[REDACTED_TOKEN]");
    }
    if !username.trim().is_empty() && username != "Player" {
        out = out.replace(&format!("/home/{username}"), "/home/[USER]");
        out = out.replace(&format!("C:\\Users\\{username}"), "C:\\Users\\[USER]");
    }
    if let Ok(home) = std::env::var("HOME") {
        if home.len() > 2 {
            out = out.replace(&home, "[HOME_DIR]");
        }
    }
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        if userprofile.len() > 3 {
            out = out.replace(&userprofile, "[USER_DIR]");
        }
    }
    out
}

pub async fn upload_log_to_mclogs(client: &Client, content: &str) -> Result<String, String> {
    if content.trim().is_empty() {
        return Err("Лог пуст — нечего загружать".to_string());
    }
    let resp = client
        .post("https://api.mclo.gs/1/log")
        .form(&[("content", content)])
        .send()
        .await
        .map_err(|e| format!("Ошибка сети при загрузке на mclo.gs: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("mclo.gs вернул HTTP {}", resp.status()));
    }

    let parsed: MclogsResponse = resp
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ mclo.gs: {e}"))?;

    if parsed.success {
        parsed
            .url
            .ok_or_else(|| "mclo.gs не вернул ссылку".to_string())
    } else {
        Err(parsed
            .error
            .unwrap_or_else(|| "mclo.gs отклонил загрузку лога".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_diagnose_oom() {
        let diag = diagnose_log_text(
            "Exception in thread \"Server thread\" java.lang.OutOfMemoryError: Java heap space",
            Some(1),
            None,
        );
        assert_eq!(diag.cause_code, "oom");
    }

    #[test]
    fn test_diagnose_silent_sigkill_137() {
        let diag = diagnose_log_text("Initializing...", Some(137), None);
        assert!(diag.is_silent_crash);
        assert_eq!(diag.cause_code, "oom");
    }

    #[test]
    fn test_diagnose_silent_native_crash() {
        let diag = diagnose_log_text("", Some(-1073741819), None);
        assert!(diag.is_silent_crash);
        assert_eq!(diag.cause_code, "gpu_driver");
    }

    #[test]
    fn test_diagnose_disk_full() {
        let ctx = CrashContext {
            profile_name: "Test".to_string(),
            mc_version: "1.21.4".to_string(),
            loader: "neoforge".to_string(),
            ram_mb: 4096,
            java_major: 21,
        };
        let diag = diagnose_log_text_with_context("Init", Some(1), None, Some(100), &ctx);
        assert_eq!(diag.cause_code, "disk_full");
        assert!(diag.compact_report.contains("Void Launcher Crash Report"));
    }

    #[test]
    fn test_diagnose_fabric_missing_dep() {
        let log = "Incompatible mod set!\nnet.fabricmc.loader.impl.FormattedException: Mod resolution failed\n\t - Mod 'Sodium' (sodium) 0.6.0 requires any version of fabric-api";
        let diag = diagnose_log_text(log, Some(1), None);
        assert_eq!(diag.cause_code, "missing_dependency");
        assert!(diag.suspects.contains(&"Sodium".to_string()));
    }

    #[test]
    fn test_diagnose_duplicate_mods() {
        let diag = diagnose_log_text("Duplicate mods found: iris-1.7.jar", Some(1), None);
        assert_eq!(diag.cause_code, "incompatible_mods");
    }

    #[test]
    fn test_diagnose_java_version() {
        let diag = diagnose_log_text(
            "java.lang.UnsupportedClassVersionError: class file version 65.0",
            Some(1),
            None,
        );
        assert_eq!(diag.cause_code, "java_version");
    }

    #[test]
    fn test_diagnose_mixin_error() {
        let log = "org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: Mixin apply for mod create failed";
        let diag = diagnose_log_text(log, Some(1), None);
        assert_eq!(diag.cause_code, "mixin_error");
        assert!(diag.suspects.contains(&"create".to_string()));
    }

    #[test]
    fn test_redact_sensitive_log() {
        let raw = "Launching /home/steve/.local/share/VoidLauncher --accessToken secret_jwt_token_123";
        let clean = redact_sensitive_log(raw, "steve", "secret_jwt_token_123");
        assert!(!clean.contains("secret_jwt_token_123"));
        assert!(!clean.contains("/home/steve"));
        assert!(clean.contains("[REDACTED_TOKEN]"));
    }
}
