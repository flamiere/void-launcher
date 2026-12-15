use futures_util::StreamExt;
use reqwest::Client;
use sha1::{Digest as Sha1Digest, Sha1};
use sha2::Sha512;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use tokio::fs;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;
use uuid::Uuid;

pub const USER_AGENT: &str = "VoidLauncher/1.0.0 (https://github.com/voidlauncher)";

#[derive(Clone, Default)]
pub struct CancelToken {
    inner: Arc<CancelInner>,
}

#[derive(Default)]
struct CancelInner {
    cancelled: AtomicBool,
    notify: Notify,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.inner.cancelled.store(true, Ordering::SeqCst);
        self.inner.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.inner.cancelled.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        loop {
            let notified = self.inner.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
            if self.is_cancelled() {
                return;
            }
        }
    }
}

pub fn http_client() -> Client {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(30))
        .pool_max_idle_per_host(16)
        .build()
        .expect("Failed to build HTTP client")
}

static BASE_DIR_CACHE: OnceLock<PathBuf> = OnceLock::new();

pub fn base_dir() -> PathBuf {
    BASE_DIR_CACHE
        .get_or_init(|| {
            let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
            let new_dir = base.join("VoidLauncher");
            let old_dir = base.join("VanillaBloom");
            if !new_dir.exists() && old_dir.exists() {
                let _ = std::fs::rename(&old_dir, &new_dir);
            }
            new_dir
        })
        .clone()
}

pub fn configure_no_window(cmd: &mut tokio::process::Command) {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
}

pub async fn read_lossy_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    buf: &mut Vec<u8>,
) -> std::io::Result<Option<String>> {
    buf.clear();
    let n = reader.read_until(b'\n', buf).await?;
    if n == 0 {
        return Ok(None);
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    let line = String::from_utf8_lossy(buf).into_owned();
    if buf.capacity() > 65_536 {
        buf.clear();
        buf.shrink_to(4096);
    }
    Ok(Some(line))
}

pub fn join_native_rel_path(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for seg in rel.split(['/', '\\']) {
        if !seg.is_empty() && seg != "." {
            out.push(seg);
        }
    }
    out
}

pub fn split_jvm_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut in_token = false;

    for ch in input.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    in_token = true;
                }
                c if c.is_whitespace() => {
                    if in_token {
                        args.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                }
                _ => {
                    current.push(ch);
                    in_token = true;
                }
            },
        }
    }
    if in_token {
        args.push(current);
    }
    args
}

pub async fn compute_file_sha1_streaming(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path)
        .await
        .map_err(|e| format!("Ошибка открытия {}: {e}", path.display()))?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 65536];
    loop {
        let n = file
            .read(&mut buf)
            .await
            .map_err(|e| format!("Ошибка чтения {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub async fn compute_file_sha512_streaming(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path)
        .await
        .map_err(|e| format!("Ошибка открытия {}: {e}", path.display()))?;
    let mut hasher = Sha512::new();
    let mut buf = vec![0u8; 65536];
    loop {
        let n = file
            .read(&mut buf)
            .await
            .map_err(|e| format!("Ошибка чтения {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub async fn verify_file_hashes_streaming(
    path: &Path,
    expected_sha1: Option<&str>,
    expected_sha512: Option<&str>,
) -> bool {
    let Ok(meta) = fs::metadata(path).await else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    match (expected_sha1, expected_sha512) {
        (Some(h1), Some(h5)) => {
            let ok1 = compute_file_sha1_streaming(path)
                .await
                .map(|actual| actual.eq_ignore_ascii_case(h1))
                .unwrap_or(false);
            if !ok1 {
                return false;
            }
            compute_file_sha512_streaming(path)
                .await
                .map(|actual| actual.eq_ignore_ascii_case(h5))
                .unwrap_or(false)
        }
        (Some(h1), None) => compute_file_sha1_streaming(path)
            .await
            .map(|actual| actual.eq_ignore_ascii_case(h1))
            .unwrap_or(false),
        (None, Some(h5)) => compute_file_sha512_streaming(path)
            .await
            .map(|actual| actual.eq_ignore_ascii_case(h5))
            .unwrap_or(false),
        (None, None) => true,
    }
}

pub fn sanitize_single_segment(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err(format!("Недопустимое имя пути: «{name}»"));
    }
    Ok(trimmed)
}

pub struct TempFileGuard {
    path: PathBuf,
    keep: bool,
}

impl TempFileGuard {
    pub fn new(path: PathBuf) -> Self {
        Self { path, keep: false }
    }

    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn disarm(&mut self) {
        self.keep = true;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

pub fn cleanup_stale_part_files() {
    let root = base_dir();
    if !root.exists() {
        return;
    }
    let cutoff = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(60))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    let mut stack = vec![root];
    while let Some(curr) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&curr) {
            for entry in entries.flatten() {
                let p = entry.path();
                let Ok(meta) = std::fs::symlink_metadata(&p) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    stack.push(p);
                } else if meta.is_file() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.contains(".part.") || fname.contains(".tmp.") {
                        let is_old = meta
                            .modified()
                            .ok()
                            .map(|m| m < cutoff)
                            .unwrap_or(true);
                        if is_old {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
            }
        }
    }
}

static LAUNCH_TRACE_START_MS: AtomicU64 = AtomicU64::new(0);

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn reset_launch_trace() {
    let now = now_epoch_ms();
    LAUNCH_TRACE_START_MS.store(now, Ordering::Relaxed);
    let log_path = base_dir().join("launch_trace.log");
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let header = format!("[Void Launch +0ms] === launch_trace started (epoch_ms={now}) ===\n");
    if cfg!(debug_assertions) {
        eprint!("{header}");
    }
    let _ = std::fs::write(&log_path, header.as_bytes());
}

pub fn launch_trace(msg: &str) {
    let now = now_epoch_ms();
    let start = LAUNCH_TRACE_START_MS.load(Ordering::Relaxed);
    let elapsed = if start == 0 { 0 } else { now.saturating_sub(start) };
    let line = format!("[Void Launch +{elapsed}ms] {msg}\n");
    if cfg!(debug_assertions) {
        eprint!("{line}");
    }
    let log_path = base_dir().join("launch_trace.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        use std::io::Write;
        let _ = f.write_all(line.as_bytes());
    }
}

pub async fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Ошибка создания папки {}: {e}", parent.display()))?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp_path = path.with_file_name(format!("{file_name}.tmp.{}", Uuid::new_v4()));
    let mut guard = TempFileGuard::new(tmp_path.clone());
    let mut file = fs::File::create(&tmp_path)
        .await
        .map_err(|e| format!("Ошибка создания {}: {e}", tmp_path.display()))?;
    file.write_all(bytes)
        .await
        .map_err(|e| format!("Ошибка записи {}: {e}", tmp_path.display()))?;
    file.flush()
        .await
        .map_err(|e| format!("Ошибка сброса буфера {}: {e}", tmp_path.display()))?;
    drop(file);
    if let Err(e) = fs::rename(&tmp_path, path).await {
        let _ = fs::remove_file(path).await;
        if let Err(e2) = fs::rename(&tmp_path, path).await {
            return Err(format!(
                "Ошибка переименования {} -> {}: {e} / {e2}",
                tmp_path.display(),
                path.display()
            ));
        }
    }
    guard.disarm();
    Ok(())
}

pub fn safe_join_archive_path(root: &Path, rel: &str) -> Option<PathBuf> {
    let cleaned = rel.replace('\\', "/");
    let mut out = root.to_path_buf();
    let mut has_normal = false;
    for comp in Path::new(&cleaned).components() {
        match comp {
            Component::Normal(seg) => {
                if seg.is_empty() {
                    continue;
                }
                out.push(seg);
                has_normal = true;
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if has_normal {
        Some(out)
    } else {
        None
    }
}

pub fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

fn parse_retry_after_secs(resp: &reqwest::Response) -> Option<u64> {
    resp.headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|s| s.clamp(1, 15))
}

async fn cancel_check(token: Option<&CancelToken>) -> Result<(), String> {
    if let Some(t) = token {
        if t.is_cancelled() {
            return Err("Операция отменена пользователем".to_string());
        }
    }
    Ok(())
}

async fn wait_cancelled(token: Option<&CancelToken>) {
    if let Some(t) = token {
        t.cancelled().await;
    } else {
        std::future::pending::<()>().await;
    }
}

async fn stream_single_attempt(
    client: &Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
    expected_sha512: Option<&str>,
    token: Option<&CancelToken>,
) -> Result<(), Option<u64>> {
    let resp = tokio::select! {
        res = client.get(url).send() => res.map_err(|_| None)?,
        _ = wait_cancelled(token) => return Err(None),
    };

    let status = resp.status();
    if !status.is_success() {
        if status.as_u16() == 429 || status.as_u16() == 503 {
            return Err(parse_retry_after_secs(&resp));
        }
        return Err(None);
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).await.map_err(|_| None)?;
    }

    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp_path = dest.with_file_name(format!("{file_name}.part.{}", Uuid::new_v4()));
    let mut tmp_guard = TempFileGuard::new(tmp_path.clone());

    let mut file = fs::File::create(&tmp_path).await.map_err(|_| None)?;
    let mut stream = resp.bytes_stream();
    let mut sha1_hasher = expected_sha1.map(|_| Sha1::new());
    let mut sha512_hasher = expected_sha512.map(|_| Sha512::new());
    let mut total_bytes: u64 = 0;

    loop {
        let next_chunk = tokio::select! {
            chunk = stream.next() => chunk,
            _ = wait_cancelled(token) => {
                drop(file);
                return Err(None);
            }
        };
        match next_chunk {
            Some(Ok(bytes)) => {
                if bytes.is_empty() {
                    continue;
                }
                total_bytes += bytes.len() as u64;
                if let Some(ref mut h) = sha1_hasher {
                    h.update(&bytes);
                }
                if let Some(ref mut h) = sha512_hasher {
                    h.update(&bytes);
                }
                if file.write_all(&bytes).await.is_err() {
                    drop(file);
                    return Err(None);
                }
            }
            Some(Err(_)) => {
                drop(file);
                return Err(None);
            }
            None => break,
        }
    }

    if total_bytes == 0 || file.flush().await.is_err() {
        drop(file);
        return Err(None);
    }
    drop(file);

    if let (Some(expected), Some(hasher)) = (expected_sha1, sha1_hasher) {
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(None);
        }
    }
    if let (Some(expected), Some(hasher)) = (expected_sha512, sha512_hasher) {
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(None);
        }
    }

    if fs::rename(&tmp_path, dest).await.is_err() {
        let _ = fs::remove_file(dest).await;
        if fs::rename(&tmp_path, dest).await.is_err() {
            return Err(None);
        }
    }
    tmp_guard.disarm();

    Ok(())
}

pub async fn download_file_mirrors(
    client: &Client,
    urls: &[String],
    dest: &Path,
    expected_sha1: Option<&str>,
    expected_sha512: Option<&str>,
    token: Option<&CancelToken>,
    track_mrpack: bool,
) -> Result<(), String> {
    cancel_check(token).await?;
    if track_mrpack {
        mrpack_track_file_start(dest);
    }

    if Box::pin(verify_file_hashes_streaming(dest, expected_sha1, expected_sha512)).await {
        if track_mrpack {
            mrpack_track_file_done(dest);
        }
        return Ok(());
    }

    if urls.is_empty() {
        return Err(format!("Отсутствует URL для загрузки {}", dest.display()));
    }

    let mut last_err = String::new();
    for url in urls {
        for attempt in 1..=3u64 {
            cancel_check(token).await?;
            match Box::pin(stream_single_attempt(client, url, dest, expected_sha1, expected_sha512, token)).await {
                Ok(()) => {
                    if track_mrpack {
                        mrpack_track_file_done(dest);
                    }
                    return Ok(());
                }
                Err(retry_after_secs) => {
                    cancel_check(token).await?;
                    last_err = format!("Не удалось скачать {} (попытка {attempt}/3)", url);
                    if attempt < 3 {
                        let delay_ms = retry_after_secs
                            .map(|s| s * 1000)
                            .unwrap_or_else(|| 500 * attempt);
                        tokio::select! {
                            _ = tokio::time::sleep(std::time::Duration::from_millis(delay_ms)) => {}
                            _ = wait_cancelled(token) => {
                                return Err("Операция отменена пользователем".to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    Err(if last_err.is_empty() {
        format!("Ошибка загрузки {}", dest.display())
    } else {
        last_err
    })
}

pub async fn download_file(
    client: &Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
    expected_sha512: Option<&str>,
    token: Option<&CancelToken>,
) -> Result<(), String> {
    let urls = vec![url.to_string()];
    Box::pin(download_file_mirrors(client, &urls, dest, expected_sha1, expected_sha512, token, false)).await
}

pub fn current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub fn current_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86_64"
    }
}

#[derive(Clone, serde::Serialize)]
pub struct MrpackProgressPayload {
    pub stage: String,
    pub message: String,
    pub current: usize,
    pub total: usize,
    pub percent: u32,
}

struct MrpackTrackState {
    app: tauri::AppHandle,
    current: usize,
    total: usize,
    cancelled: bool,
}

static MRPACK_TRACKER: std::sync::Mutex<Option<MrpackTrackState>> = std::sync::Mutex::new(None);

pub fn mrpack_cancel_emit() {
    if let Ok(mut guard) = MRPACK_TRACKER.lock() {
        if let Some(st) = guard.as_mut() {
            st.cancelled = true;
            emit_mrpack_event(
                &st.app,
                "cancelling",
                "Отмена установки...",
                st.current,
                st.total,
                0,
            );
        }
    }
}

fn emit_mrpack_event(
    app: &tauri::AppHandle,
    stage: &str,
    message: &str,
    current: usize,
    total: usize,
    percent: u32,
) {
    use tauri::Emitter;
    let _ = app.emit(
        "mrpack-install-progress",
        MrpackProgressPayload {
            stage: stage.to_string(),
            message: message.to_string(),
            current,
            total,
            percent,
        },
    );
}

pub fn mrpack_track_start(app: &tauri::AppHandle) {
    if let Ok(mut guard) = MRPACK_TRACKER.lock() {
        *guard = Some(MrpackTrackState {
            app: app.clone(),
            current: 0,
            total: 0,
            cancelled: false,
        });
    }
    emit_mrpack_event(app, "fetch", "Чтение манифеста сборки...", 0, 0, 5);
}

pub fn mrpack_track_stage(stage: &str, message: &str, percent: u32) {
    if let Ok(guard) = MRPACK_TRACKER.lock() {
        if let Some(st) = guard.as_ref() {
            if st.cancelled {
                return;
            }
            emit_mrpack_event(&st.app, stage, message, st.current, st.total, percent);
        }
    }
}

pub fn mrpack_track_set_total(total: usize) {
    if let Ok(mut guard) = MRPACK_TRACKER.lock() {
        if let Some(st) = guard.as_mut() {
            st.total = total;
            st.current = 0;
            emit_mrpack_event(
                &st.app,
                "files",
                &format!("Найдено файлов для загрузки: {}", total),
                0,
                total,
                18,
            );
        }
    }
}

pub fn mrpack_track_file_start(dest: &Path) {
    if let Ok(guard) = MRPACK_TRACKER.lock() {
        if let Some(st) = guard.as_ref() {
            if st.cancelled {
                return;
            }
            let fname = dest.file_name().and_then(|n| n.to_str()).unwrap_or("файл");
            let pct = if st.total > 0 {
                18 + ((st.current as f64 / st.total as f64) * 78.0).round() as u32
            } else {
                (18 + (st.current.min(60) as u32)).min(90)
            };
            emit_mrpack_event(
                &st.app,
                "files",
                &format!("Скачивание: {}", fname),
                st.current,
                st.total,
                pct.min(96),
            );
        }
    }
}

pub fn mrpack_track_file_done(dest: &Path) {
    if let Ok(mut guard) = MRPACK_TRACKER.lock() {
        if let Some(st) = guard.as_mut() {
            if st.cancelled {
                return;
            }
            st.current += 1;
            let fname = dest.file_name().and_then(|n| n.to_str()).unwrap_or("файл");
            let pct = if st.total > 0 {
                18 + ((st.current as f64 / st.total as f64) * 78.0).round() as u32
            } else {
                (18 + (st.current.min(60) as u32)).min(92)
            };
            emit_mrpack_event(
                &st.app,
                "files",
                &format!("Загружено: {}", fname),
                st.current,
                st.total,
                pct.min(96),
            );
        }
    }
}

pub fn mrpack_track_finish(success: bool) {
    if let Ok(mut guard) = MRPACK_TRACKER.lock() {
        if let Some(st) = guard.take() {
            if success && !st.cancelled {
                let msg = if st.total == 0 && st.current == 0 {
                    "Сборка установлена!".to_string()
                } else {
                    format!("Сборка установлена (файлов: {})", st.total.max(st.current))
                };
                emit_mrpack_event(
                    &st.app,
                    "done",
                    &msg,
                    st.total.max(st.current),
                    st.total.max(st.current),
                    100,
                );
            }
        }
    }
}

pub struct MrpackTrackGuard {
    completed: bool,
}

impl MrpackTrackGuard {
    pub fn new() -> Self {
        Self { completed: false }
    }
    pub fn complete(&mut self) {
        self.completed = true;
        mrpack_track_finish(true);
    }
}

impl Drop for MrpackTrackGuard {
    fn drop(&mut self) {
        if !self.completed {
            mrpack_track_finish(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_join_archive_path_blocks_traversal() {
        let root = Path::new("/tmp/instance");
        assert!(safe_join_archive_path(root, "../evil.jar").is_none());
        assert!(safe_join_archive_path(root, "mods/../../evil.jar").is_none());
        assert!(safe_join_archive_path(root, "/etc/passwd").is_none());
        assert!(safe_join_archive_path(root, "").is_none());
        assert_eq!(
            safe_join_archive_path(root, "mods/sodium.jar"),
            Some(root.join("mods").join("sodium.jar"))
        );
    }

    #[test]
    fn test_is_safe_http_url() {
        assert!(is_safe_http_url("https://modrinth.com/mod/sodium"));
        assert!(is_safe_http_url("http://localhost:8080/test"));
        assert!(!is_safe_http_url("file:///etc/passwd"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("https://example.com\nrm -rf /"));
    }

    #[tokio::test]
    async fn test_cancel_token_no_race() {
        let tok = CancelToken::new();
        assert!(!tok.is_cancelled());
        tok.cancel();
        assert!(tok.is_cancelled());
        tok.cancelled().await;
    }

    #[tokio::test]
    async fn test_streaming_hashes() {
        let tmp = std::env::temp_dir().join(format!("vb_hash_test_{}.bin", Uuid::new_v4()));
        atomic_write_bytes(&tmp, b"hello void launcher")
            .await
            .unwrap();
        let sha1 = compute_file_sha1_streaming(&tmp).await.unwrap();
        let sha512 = compute_file_sha512_streaming(&tmp).await.unwrap();
        assert!(verify_file_hashes_streaming(&tmp, Some(&sha1), Some(&sha512)).await);
        assert!(!verify_file_hashes_streaming(&tmp, Some("0000"), None).await);
        let _ = fs::remove_file(&tmp).await;
    }

    #[test]
    fn test_sanitize_single_segment() {
        assert!(sanitize_single_segment("my_world").is_ok());
        assert!(sanitize_single_segment("").is_err());
        assert!(sanitize_single_segment(".").is_err());
        assert!(sanitize_single_segment("..").is_err());
        assert!(sanitize_single_segment("../evil").is_err());
        assert!(sanitize_single_segment("a\\b").is_err());
    }

    #[test]
    fn test_temp_file_guard_cleans_on_drop() {
        let tmp = std::env::temp_dir().join(format!("vb_guard_{}.part.test", Uuid::new_v4()));
        {
            let guard = TempFileGuard::new(tmp.clone());
            std::fs::write(guard.path(), b"partial").unwrap();
            assert!(tmp.exists());
        }
        assert!(!tmp.exists());
    }

    #[tokio::test]
    async fn test_read_lossy_line_handles_crlf_and_invalid_utf8() {
        let data: &[u8] = b"hello world\r\n\xd0\x9f\xd1\x80\xd0\xb8\xd0\xb2\xd0\xb5\xd1\x82\nraw-\xff\xfe-bytes\r\n";
        let mut reader = tokio::io::BufReader::new(data);
        let mut buf = Vec::new();
        assert_eq!(
            read_lossy_line(&mut reader, &mut buf).await.unwrap().as_deref(),
            Some("hello world")
        );
        assert_eq!(
            read_lossy_line(&mut reader, &mut buf).await.unwrap().as_deref(),
            Some("Привет")
        );
        let lossy = read_lossy_line(&mut reader, &mut buf).await.unwrap().unwrap();
        assert!(lossy.starts_with("raw-"));
        assert!(lossy.ends_with("-bytes"));
        assert!(lossy.contains('\u{FFFD}'));
        assert!(read_lossy_line(&mut reader, &mut buf).await.unwrap().is_none());
    }

    #[test]
    fn test_split_jvm_args_preserves_quoted_windows_paths() {
        let parsed = split_jvm_args(
            r#"-XX:+UseG1GC -javaagent:"C:\Users\Иван Петров\agent.jar" "-Dfoo=bar baz""#,
        );
        assert_eq!(
            parsed,
            vec![
                "-XX:+UseG1GC",
                r#"-javaagent:C:\Users\Иван Петров\agent.jar"#,
                "-Dfoo=bar baz",
            ]
        );
    }

    #[test]
    fn test_join_native_rel_path() {
        let root = Path::new("libs");
        assert_eq!(
            join_native_rel_path(root, "com/mojang/authlib/authlib.jar"),
            root.join("com").join("mojang").join("authlib").join("authlib.jar")
        );
    }
}
