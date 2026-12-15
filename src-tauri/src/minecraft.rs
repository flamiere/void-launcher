use crate::models::{
    GameProfile, IntegrityReport, LaunchProgress, LoaderType, LoaderVersionEntry, McVersionEntry,
};
use crate::utils::{
    base_dir, configure_no_window, current_arch, current_os, download_file, join_native_rel_path,
    launch_trace, read_lossy_line, verify_file_hashes_streaming, CancelToken,
};
use futures_util::stream::{self, StreamExt};
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::fs;
use tokio::sync::Mutex;

#[derive(Deserialize)]
struct ManifestV2 {
    versions: Vec<ManifestVersion>,
}

#[derive(Deserialize)]
struct ManifestVersion {
    id: String,
    #[serde(rename = "type")]
    version_type: String,
    url: String,
    sha1: String,
    #[serde(rename = "releaseTime", default)]
    release_time: String,
}

#[derive(Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
}

#[derive(Deserialize)]
struct AssetObject {
    hash: String,
    #[serde(default)]
    size: Option<u64>,
}

fn file_matches_expected_size(path: &Path, expected_size: Option<u64>) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    match expected_size {
        Some(sz) if sz > 0 => meta.len() == sz,
        _ => true,
    }
}

async fn file_matches_expected_size_async(path: &Path, expected_size: Option<u64>) -> bool {
    let Ok(meta) = fs::metadata(path).await else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    match expected_size {
        Some(sz) if sz > 0 => meta.len() == sz,
        _ => true,
    }
}

type LibDownloadTask = (String, PathBuf, Option<String>, Option<u64>, bool);
type McVersionsCache = Option<(Instant, Vec<McVersionEntry>)>;
type LoaderVersionsCache = HashMap<String, (Instant, Vec<LoaderVersionEntry>)>;

static MC_VERSIONS_CACHE: OnceLock<Mutex<McVersionsCache>> = OnceLock::new();
static LOADER_VERSIONS_CACHE: OnceLock<Mutex<LoaderVersionsCache>> = OnceLock::new();

pub async fn fetch_mc_versions(client: &Client) -> Result<Vec<McVersionEntry>, String> {
    let lock = MC_VERSIONS_CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = lock.lock().await;
        if let Some((ts, ref list)) = *guard {
            if ts.elapsed() < Duration::from_secs(600) {
                return Ok(list.clone());
            }
        }
    }

    let manifest: ManifestV2 = client
        .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки списка версий Mojang: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let list: Vec<McVersionEntry> = manifest
        .versions
        .into_iter()
        .map(|v| McVersionEntry {
            id: v.id,
            version_type: v.version_type,
            release_time: v.release_time,
        })
        .collect();

    let mut guard = lock.lock().await;
    *guard = Some((Instant::now(), list.clone()));
    Ok(list)
}

pub async fn fetch_loader_versions(
    client: &Client,
    loader: &LoaderType,
    mc_version: &str,
) -> Result<Vec<LoaderVersionEntry>, String> {
    if *loader == LoaderType::Vanilla || mc_version.trim().is_empty() {
        return Ok(Vec::new());
    }

    let cache_key = format!("{loader:?}:{mc_version}");
    let lock = LOADER_VERSIONS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let guard = lock.lock().await;
        if let Some((ts, ref list)) = guard.get(&cache_key) {
            if ts.elapsed() < Duration::from_secs(600) {
                return Ok(list.clone());
            }
        }
    }

    let result: Vec<LoaderVersionEntry> = match loader {
        LoaderType::Vanilla => Vec::new(),
        LoaderType::Fabric => {
            let url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}");
            let resp = client
                .get(&url)
                .send()
                .await
                .map_err(|e| format!("Ошибка Fabric Meta API: {e}"))?;
            if !resp.status().is_success() {
                return Ok(Vec::new());
            }
            let arr: Value = resp.json().await.map_err(|e| e.to_string())?;
            arr.as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            let ver = item["loader"]["version"].as_str()?.to_string();
                            let stable = item["loader"]["stable"].as_bool().unwrap_or(true);
                            Some(LoaderVersionEntry {
                                version: ver,
                                stable,
                            })
                        })
                        .take(40)
                        .collect()
                })
                .unwrap_or_default()
        }
        LoaderType::NeoForge => {
            let resp = client
                .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
                .send()
                .await
                .map_err(|e| format!("Ошибка NeoForge API: {e}"))?;
            if !resp.status().is_success() {
                return Ok(Vec::new());
            }
            let meta: Value = resp.json().await.map_err(|e| e.to_string())?;
            let mc_short = mc_version.strip_prefix("1.").unwrap_or(mc_version);
            let mut list: Vec<LoaderVersionEntry> = meta["versions"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .filter(|v| v.starts_with(mc_short))
                        .map(|v| LoaderVersionEntry {
                            version: v.to_string(),
                            stable: !v.contains("beta") && !v.contains("alpha"),
                        })
                        .collect()
                })
                .unwrap_or_default();
            list.reverse();
            list.truncate(40);
            list
        }
        LoaderType::Forge => {
            let promos: Value = client
                .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
                .send()
                .await
                .map_err(|e| format!("Ошибка Forge API: {e}"))?
                .json()
                .await
                .map_err(|e| e.to_string())?;
            let mut list = Vec::new();
            let key_rec = format!("{mc_version}-recommended");
            let key_lat = format!("{mc_version}-latest");
            if let Some(rec) = promos["promos"][&key_rec].as_str() {
                list.push(LoaderVersionEntry {
                    version: format!("{mc_version}-{rec}"),
                    stable: true,
                });
            }
            if let Some(lat) = promos["promos"][&key_lat].as_str() {
                let full = format!("{mc_version}-{lat}");
                if !list.iter().any(|e| e.version == full) {
                    list.push(LoaderVersionEntry {
                        version: full,
                        stable: false,
                    });
                }
            }
            list
        }
    };

    let mut guard = lock.lock().await;
    guard.insert(cache_key, (Instant::now(), result.clone()));
    Ok(result)
}

pub fn maven_to_path(coord: &str) -> String {
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() < 3 {
        return coord.to_string();
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version_and_ext: Vec<&str> = parts[2].split('@').collect();
    let version = version_and_ext[0];
    let ext = if version_and_ext.len() > 1 {
        version_and_ext[1]
    } else if parts.len() > 3 && parts[3].contains('@') {
        parts[3].split('@').nth(1).unwrap_or("jar")
    } else {
        "jar"
    };
    let classifier = if parts.len() > 3 {
        let c = parts[3].split('@').next().unwrap_or("");
        if c.is_empty() {
            String::new()
        } else {
            format!("-{c}")
        }
    } else {
        String::new()
    };
    format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.{ext}")
}

pub fn rules_allow(rules: Option<&Value>) -> bool {
    let Some(arr) = rules.and_then(|r| r.as_array()) else {
        return true;
    };
    let os_name = current_os();
    let arch_name = current_arch();
    let mut allowed = false;

    for rule in arr {
        let action = rule["action"].as_str().unwrap_or("allow");
        let mut matches = true;

        if let Some(os) = rule.get("os") {
            if let Some(name) = os["name"].as_str() {
                if name != os_name {
                    matches = false;
                }
            }
            if let Some(arch) = os["arch"].as_str() {
                if (arch == "x86" && arch_name != "x86")
                    || (arch == "arm64" && arch_name != "arm64")
                {
                    matches = false;
                }
            }
        }
        if rule.get("features").is_some() {
            matches = false;
        }
        if matches {
            allowed = action == "allow";
        }
    }
    allowed
}

pub struct PreparedLaunch {
    pub main_class: String,
    pub classpath: Vec<PathBuf>,
    pub game_args: Vec<String>,
    pub jvm_args: Vec<String>,
    pub asset_index: String,
    pub natives_dir: PathBuf,
}

fn emit_progress(app: &AppHandle, stage: &str, percent: u8, detail: &str) {
    let _ = app.emit(
        "launch-progress",
        LaunchProgress {
            stage: stage.to_string(),
            percent,
            detail: detail.to_string(),
        },
    );
}

pub async fn fetch_vanilla_json(
    client: &Client,
    mc_version: &str,
    token: &CancelToken,
) -> Result<Value, String> {
    if token.is_cancelled() {
        return Err("Запуск отменён пользователем".to_string());
    }
    let root = base_dir();
    let versions_dir = root.join("versions");
    let vanilla_json_path = versions_dir
        .join(mc_version)
        .join(format!("{mc_version}.json"));

    if let Ok(cached_raw) = fs::read_to_string(&vanilla_json_path).await {
        if let Ok(parsed) = serde_json::from_str::<Value>(&cached_raw) {
            let has_client = parsed["downloads"]["client"]["url"]
                .as_str()
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            let has_asset_index = parsed["assetIndex"]["url"]
                .as_str()
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            if has_client && has_asset_index {
                launch_trace("fetch_vanilla_json: using cached local json");
                return Ok(parsed);
            }
        }
    }

    let manifest_res: Result<ManifestV2, String> = async {
        let resp = tokio::select! {
            r = client.get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").send() => {
                r.map_err(|e| format!("Ошибка манифеста Mojang: {e}"))?
            }
            _ = token.cancelled() => return Err("Запуск отменён пользователем".to_string()),
        };
        resp.json::<ManifestV2>().await.map_err(|e| e.to_string())
    }
    .await;

    match manifest_res {
        Ok(manifest) => {
            let v_entry = manifest
                .versions
                .into_iter()
                .find(|v| v.id == mc_version)
                .ok_or_else(|| format!("Версия {mc_version} не найдена у Mojang"))?;
            download_file(
                client,
                &v_entry.url,
                &vanilla_json_path,
                Some(&v_entry.sha1),
                None,
                Some(token),
            )
            .await?;
        }
        Err(e) => {
            if !fs::try_exists(&vanilla_json_path).await.unwrap_or(false) {
                return Err(e);
            }
        }
    }

    let vanilla_raw = fs::read_to_string(&vanilla_json_path)
        .await
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&vanilla_raw).map_err(|e| e.to_string())
}

pub async fn prepare_minecraft(
    app: &AppHandle,
    client: &Client,
    profile: &GameProfile,
    vanilla_json: &Value,
    java_bin: &Path,
    token: &CancelToken,
) -> Result<PreparedLaunch, String> {
    let root = base_dir();
    let versions_dir = root.join("versions");
    let libraries_dir = root.join("libraries");
    let assets_dir = root.join("assets");

    launch_trace("prepare_minecraft: start (checking client.jar)");
    emit_progress(app, "Клиент Minecraft", 20, "Проверка client.jar");
    let client_url = vanilla_json["downloads"]["client"]["url"]
        .as_str()
        .ok_or("Нет ссылки на client.jar")?;
    let client_sha1 = vanilla_json["downloads"]["client"]["sha1"].as_str();
    let client_size = vanilla_json["downloads"]["client"]["size"].as_u64();
    let client_jar = versions_dir
        .join(&profile.mc_version)
        .join(format!("{}.jar", profile.mc_version));
    if !file_matches_expected_size_async(&client_jar, client_size).await {
        download_file(client, client_url, &client_jar, client_sha1, None, Some(token)).await?;
    }
    launch_trace("prepare_minecraft: client.jar ready");

    if token.is_cancelled() {
        return Err("Запуск отменён пользователем".to_string());
    }

    launch_trace(&format!("prepare_minecraft: resolving loader {:?}", profile.loader));
    let mut loader_json: Option<Value> = None;
    match profile.loader {
        LoaderType::Vanilla => {}
        LoaderType::Fabric => {
            emit_progress(app, "Fabric Loader", 30, "Получение профиля Fabric");
            let l_ver = match &profile.loader_version {
                Some(v) if !v.is_empty() => v.clone(),
                _ => {
                    let list: Value = client
                        .get(format!(
                            "https://meta.fabricmc.net/v2/versions/loader/{}",
                            profile.mc_version
                        ))
                        .send()
                        .await
                        .map_err(|e| e.to_string())?
                        .json()
                        .await
                        .map_err(|e| e.to_string())?;
                    list[0]["loader"]["version"]
                        .as_str()
                        .ok_or("Fabric не поддерживает эту версию MC")?
                        .to_string()
                }
            };
            let f_url = format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}/{}/profile/json",
                profile.mc_version, l_ver
            );
            let f_val: Value = client
                .get(&f_url)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .json()
                .await
                .map_err(|e| e.to_string())?;
            loader_json = Some(f_val);
        }
        LoaderType::NeoForge | LoaderType::Forge => {
            emit_progress(app, "Modloader", 30, "Проверка кэша загрузчика");
            loader_json = Some(
                Box::pin(install_forge_or_neoforge(app, client, profile, java_bin, &root, token))
                    .await?,
            );
        }
    }
    launch_trace("prepare_minecraft: loader resolved");

    emit_progress(
        app,
        "Библиотеки JVM",
        45,
        "Скачивание зависимостей и нативных библиотек",
    );
    let mut classpath: Vec<PathBuf> = Vec::new();
    let natives_dir = versions_dir.join(&profile.mc_version).join("natives");
    fs::create_dir_all(&natives_dir)
        .await
        .map_err(|e| e.to_string())?;

    let mut all_libs: Vec<Value> = Vec::new();
    if let Some(ref lj) = loader_json {
        if let Some(arr) = lj["libraries"].as_array() {
            all_libs.extend(arr.clone());
        }
    }
    if let Some(arr) = vanilla_json["libraries"].as_array() {
        all_libs.extend(arr.clone());
    }

    let mut dl_tasks: Vec<LibDownloadTask> = Vec::new();
    for lib in &all_libs {
        if !rules_allow(lib.get("rules")) {
            continue;
        }
        if let Some(art) = lib["downloads"].get("artifact") {
            let path_rel = art["path"].as_str().unwrap_or("");
            let url = art["url"].as_str().unwrap_or("");
            let sha1 = art["sha1"].as_str().map(|s| s.to_string());
            let size = art["size"].as_u64();
            let dest = join_native_rel_path(&libraries_dir, path_rel);
            if !url.is_empty() {
                dl_tasks.push((url.to_string(), dest.clone(), sha1, size, false));
            }
            if !classpath.contains(&dest) {
                classpath.push(dest);
            }
        } else if let Some(name) = lib["name"].as_str() {
            let rel = maven_to_path(name);
            let base_url = lib["url"]
                .as_str()
                .unwrap_or("https://libraries.minecraft.net/");
            let full_url = format!("{}/{rel}", base_url.trim_end_matches('/'));
            let dest = join_native_rel_path(&libraries_dir, &rel);
            dl_tasks.push((full_url, dest.clone(), None, None, false));
            if !classpath.contains(&dest) {
                classpath.push(dest);
            }
        }

        if let Some(natives_map) = lib.get("natives") {
            if let Some(classifier_tpl) = natives_map[current_os()].as_str() {
                let arch_bits = if cfg!(target_pointer_width = "64") {
                    "64"
                } else {
                    "32"
                };
                let classifier = classifier_tpl.replace("${arch}", arch_bits);
                if let Some(n_art) = lib["downloads"]["classifiers"].get(&classifier) {
                    if let (Some(url), Some(rel)) =
                        (n_art["url"].as_str(), n_art["path"].as_str())
                    {
                        let dest = join_native_rel_path(&libraries_dir, rel);
                        let sha1 = n_art["sha1"].as_str().map(|s| s.to_string());
                        let size = n_art["size"].as_u64();
                        dl_tasks.push((url.to_string(), dest, sha1, size, true));
                    }
                }
            }
        }
    }

    let dl_tasks = tokio::task::spawn_blocking(move || {
        dl_tasks
            .into_iter()
            .filter(|(_, dest, _, size, is_native)| {
                *is_native || !file_matches_expected_size(dest, *size)
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;
    launch_trace(&format!("prepare_minecraft: libraries to download/extract = {}", dl_tasks.len()));

    let total_libs = dl_tasks.len().max(1);
    let done_libs = Arc::new(AtomicUsize::new(0));
    let last_lib_emit = Arc::new(std::sync::Mutex::new(Instant::now() - Duration::from_secs(1)));

    let lib_results = stream::iter(dl_tasks)
        .map(|(url, dest, sha1, size, is_native)| {
            let client = client.clone();
            let nat_dir = natives_dir.clone();
            let token = token.clone();
            let done_libs = Arc::clone(&done_libs);
            let last_emit = Arc::clone(&last_lib_emit);
            let app = app.clone();
            async move {
                if !file_matches_expected_size_async(&dest, size).await {
                    download_file(&client, &url, &dest, sha1.as_deref(), None, Some(&token)).await?;
                }
                if is_native && fs::try_exists(&dest).await.unwrap_or(false) {
                    let d = dest.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        if let Ok(f) = std::fs::File::open(&d) {
                            if let Ok(mut zip) = zip::ZipArchive::new(f) {
                                for i in 0..zip.len() {
                                    if let Ok(mut entry) = zip.by_index(i) {
                                        let name = entry.name().to_string();
                                        if name.ends_with(".so")
                                            || name.ends_with(".dll")
                                            || name.ends_with(".dylib")
                                        {
                                            if let Some(fname) = Path::new(&name).file_name() {
                                                if let Ok(mut out) =
                                                    std::fs::File::create(nat_dir.join(fname))
                                                {
                                                    let _ = std::io::copy(&mut entry, &mut out);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    })
                    .await;
                }
                let curr = done_libs.fetch_add(1, Ordering::Relaxed) + 1;
                if let Ok(mut ts) = last_emit.try_lock() {
                    if ts.elapsed() >= Duration::from_millis(120) || curr == total_libs {
                        *ts = Instant::now();
                        let pct = 45 + ((curr * 25) / total_libs).min(25) as u8;
                        emit_progress(
                            &app,
                            "Библиотеки JVM",
                            pct,
                            &format!("Библиотеки: {curr} / {total_libs}"),
                        );
                    }
                }
                Ok::<(), String>(())
            }
        })
        .buffer_unordered(12)
        .collect::<Vec<_>>()
        .await;

    for r in lib_results {
        r?;
    }
    launch_trace("prepare_minecraft: libraries ready");

    classpath.push(client_jar);

    emit_progress(app, "Ассеты игры", 70, "Проверка звуков и ресурсов");
    let asset_index_id = vanilla_json["assetIndex"]["id"]
        .as_str()
        .unwrap_or("17")
        .to_string();
    let asset_index_url = vanilla_json["assetIndex"]["url"]
        .as_str()
        .ok_or("Нет ссылки на assetIndex")?;
    let asset_index_sha1 = vanilla_json["assetIndex"]["sha1"].as_str();
    let index_path = assets_dir
        .join("indexes")
        .join(format!("{asset_index_id}.json"));
    download_file(
        client,
        asset_index_url,
        &index_path,
        asset_index_sha1,
        None,
        Some(token),
    )
    .await?;

    let mut idx_raw = fs::read_to_string(&index_path)
        .await
        .map_err(|e| format!("Ошибка чтения {}: {e}", index_path.display()))?;
    if idx_raw.trim().is_empty() {
        let _ = fs::remove_file(&index_path).await;
        download_file(
            client,
            asset_index_url,
            &index_path,
            asset_index_sha1,
            None,
            Some(token),
        )
        .await?;
        idx_raw = fs::read_to_string(&index_path)
            .await
            .map_err(|e| format!("Ошибка повторного чтения {}: {e}", index_path.display()))?;
    }
    let idx_data: AssetIndex = serde_json::from_str(&idx_raw).map_err(|e| {
        format!(
            "Ошибка JSON в {} ({} байт): {e}",
            index_path.display(),
            idx_raw.len()
        )
    })?;

    let all_assets: Vec<(String, PathBuf, String, Option<u64>)> = idx_data
        .objects
        .into_values()
        .map(|obj| {
            let prefix = &obj.hash[0..2];
            let url = format!("https://resources.download.minecraft.net/{prefix}/{}", obj.hash);
            let dest = assets_dir.join("objects").join(prefix).join(&obj.hash);
            (url, dest, obj.hash, obj.size)
        })
        .collect();

    let asset_tasks = tokio::task::spawn_blocking(move || {
        all_assets
            .into_iter()
            .filter(|(_, dest, _, size)| !file_matches_expected_size(dest, *size))
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;
    launch_trace(&format!("prepare_minecraft: assets to download = {}", asset_tasks.len()));

    if asset_tasks.is_empty() {
        emit_progress(app, "Ассеты игры", 93, "Ассеты на месте");
    }

    let total_assets = asset_tasks.len().max(1);
    let done_assets = Arc::new(AtomicUsize::new(0));
    let last_asset_emit = Arc::new(std::sync::Mutex::new(Instant::now() - Duration::from_secs(1)));

    let asset_res = stream::iter(asset_tasks)
        .map(|(url, dest, sha1, _)| {
            let client = client.clone();
            let token = token.clone();
            let done_assets = Arc::clone(&done_assets);
            let last_emit = Arc::clone(&last_asset_emit);
            let app = app.clone();
            async move {
                download_file(&client, &url, &dest, Some(&sha1), None, Some(&token)).await?;
                let curr = done_assets.fetch_add(1, Ordering::Relaxed) + 1;
                if let Ok(mut ts) = last_emit.try_lock() {
                    if ts.elapsed() >= Duration::from_millis(120) || curr == total_assets {
                        *ts = Instant::now();
                        let pct = 70 + ((curr * 23) / total_assets).min(23) as u8;
                        emit_progress(
                            &app,
                            "Ассеты игры",
                            pct,
                            &format!("Ассеты: {curr} / {total_assets}"),
                        );
                    }
                }
                Ok::<(), String>(())
            }
        })
        .buffer_unordered(20)
        .collect::<Vec<_>>()
        .await;

    for r in asset_res {
        r?;
    }
    launch_trace("prepare_minecraft: assets ready");

    let main_class = loader_json
        .as_ref()
        .and_then(|l| l["mainClass"].as_str())
        .or_else(|| vanilla_json["mainClass"].as_str())
        .unwrap_or("net.minecraft.client.main.Main")
        .to_string();

    let mut game_args = extract_args(vanilla_json, "game");
    let mut jvm_args = extract_args(vanilla_json, "jvm");

    if let Some(ref lj) = loader_json {
        game_args.extend(extract_args(lj, "game"));
        jvm_args.extend(extract_args(lj, "jvm"));
    }

    if !jvm_args.iter().any(|a| a.starts_with("-Djava.library.path=")) {
        jvm_args.push("-Djava.library.path=${natives_directory}".to_string());
    }
    if !jvm_args.iter().any(|a| a == "-cp" || a == "-classpath") {
        jvm_args.push("-cp".to_string());
        jvm_args.push("${classpath}".to_string());
    }

    emit_progress(app, "Запуск JVM", 95, "Запуск игрового процесса");
    launch_trace("prepare_minecraft: complete");

    Ok(PreparedLaunch {
        main_class,
        classpath,
        game_args,
        jvm_args,
        asset_index: asset_index_id,
        natives_dir,
    })
}

fn extract_args(json: &Value, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    if key == "game" {
        if let Some(legacy) = json["minecraftArguments"].as_str() {
            return legacy.split_whitespace().map(|s| s.to_string()).collect();
        }
    }
    if let Some(arr) = json["arguments"][key].as_array() {
        for item in arr {
            if let Some(s) = item.as_str() {
                out.push(s.to_string());
            } else if item.is_object() && rules_allow(item.get("rules")) {
                if let Some(v) = item["value"].as_str() {
                    out.push(v.to_string());
                } else if let Some(varr) = item["value"].as_array() {
                    for v in varr {
                        if let Some(vs) = v.as_str() {
                            out.push(vs.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

async fn install_forge_or_neoforge(
    app: &AppHandle,
    client: &Client,
    profile: &GameProfile,
    java_bin: &Path,
    root: &Path,
    token: &CancelToken,
) -> Result<Value, String> {
    let versions_dir = root.join("versions");
    let prefix = if profile.loader == LoaderType::NeoForge {
        "neoforge"
    } else {
        "forge"
    };

    let mc_short = profile
        .mc_version
        .strip_prefix("1.")
        .unwrap_or(&profile.mc_version);
    if let Ok(mut entries) = fs::read_dir(&versions_dir).await {
        while let Ok(Some(e)) = entries.next_entry().await {
            let name = e.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let is_match = if let Some(ref lv) = profile.loader_version {
                !lv.is_empty() && name.contains(lv)
            } else if profile.loader == LoaderType::NeoForge {
                lower.contains("neoforge")
                    && (name.contains(&format!("neoforge-{mc_short}"))
                        || name.contains(&profile.mc_version))
            } else {
                lower.contains("forge")
                    && !lower.contains("neoforge")
                    && name.contains(&profile.mc_version)
            };
            if is_match {
                let jpath = e.path().join(format!("{name}.json"));
                if fs::try_exists(&jpath).await.unwrap_or(false) {
                    let _ = app.emit(
                        "game-log",
                        format!("[Void Launcher] Найден установленный загрузчик: {name}"),
                    );
                    let raw = fs::read_to_string(jpath).await.map_err(|e| e.to_string())?;
                    return serde_json::from_str(&raw).map_err(|e| e.to_string());
                }
            }
        }
    }
    emit_progress(app, "Modloader", 32, &format!("Установка {prefix}..."));

    let (installer_url, ver_str) = if profile.loader == LoaderType::NeoForge {
        let ver = match &profile.loader_version {
            Some(v) if !v.is_empty() => v.clone(),
            _ => {
                let meta: Value = client
                    .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
                    .send()
                    .await
                    .map_err(|e| e.to_string())?
                    .json()
                    .await
                    .map_err(|e| e.to_string())?;
                meta["versions"]
                    .as_array()
                    .and_then(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str())
                            .rfind(|v| v.starts_with(mc_short))
                    })
                    .ok_or("NeoForge не найден для этой версии MC")?
                    .to_string()
            }
        };
        let url = format!(
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/{ver}/neoforge-{ver}-installer.jar"
        );
        (url, ver)
    } else {
        let ver = match &profile.loader_version {
            Some(v) if !v.is_empty() => v.clone(),
            _ => {
                let promos: Value = client
                    .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
                    .send()
                    .await
                    .map_err(|e| e.to_string())?
                    .json()
                    .await
                    .map_err(|e| e.to_string())?;
                let key_rec = format!("{}-recommended", profile.mc_version);
                let key_lat = format!("{}-latest", profile.mc_version);
                let forge_build = promos["promos"][&key_rec]
                    .as_str()
                    .or_else(|| promos["promos"][&key_lat].as_str())
                    .ok_or("Forge не найден для этой версии MC")?;
                format!("{}-{forge_build}", profile.mc_version)
            }
        };
        let url = format!(
            "https://maven.minecraftforge.net/net/minecraftforge/forge/{ver}/forge-{ver}-installer.jar"
        );
        (url, ver)
    };

    let installer_jar = root
        .join("tools")
        .join(format!("{prefix}-{ver_str}-installer.jar"));
    download_file(client, &installer_url, &installer_jar, None, None, Some(token)).await?;

    let launcher_profiles = root.join("launcher_profiles.json");
    if !fs::try_exists(&launcher_profiles).await.unwrap_or(false) {
        fs::write(&launcher_profiles, r#"{"profiles":{}}"#)
            .await
            .map_err(|e| e.to_string())?;
    }

    let tools_dir = root.join("tools");
    let _ = app.emit(
        "game-log",
        format!(
            "[Void Launcher] Запуск установщика {prefix} {ver_str} в {}...",
            tools_dir.display()
        ),
    );
    let mut inst_cmd = tokio::process::Command::new(java_bin);
    configure_no_window(&mut inst_cmd);
    inst_cmd.current_dir(&tools_dir);
    #[cfg(target_os = "windows")]
    {
        inst_cmd.arg("-Dfile.encoding=UTF-8");
        inst_cmd.arg("-Dstdout.encoding=UTF-8");
        inst_cmd.arg("-Dstderr.encoding=UTF-8");
    }
    inst_cmd
        .arg("-jar")
        .arg(&installer_jar)
        .arg("--installClient")
        .arg(root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let mut child = inst_cmd
        .spawn()
        .map_err(|e| format!("Ошибка запуска установщика {prefix}: {e}"))?;

    let (inst_tx, mut inst_rx) = tokio::sync::mpsc::channel::<String>(1024);

    if let Some(stdout) = child.stdout.take() {
        let tx = inst_tx.clone();
        let prefix_c = prefix.to_string();
        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stdout);
            let mut raw_buf = Vec::with_capacity(512);
            let mut class_count: usize = 0;
            while let Ok(Some(line)) = read_lossy_line(&mut reader, &mut raw_buf).await {
                if line.ends_with(".class") || line.ends_with('/') {
                    class_count += 1;
                    if class_count.is_multiple_of(300) {
                        let _ = tx.try_send(format!("[{prefix_c}] Распаковано классов: {class_count}..."));
                    }
                } else {
                    let _ = tx.try_send(line);
                }
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let tx = inst_tx.clone();
        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stderr);
            let mut raw_buf = Vec::with_capacity(512);
            while let Ok(Some(line)) = read_lossy_line(&mut reader, &mut raw_buf).await {
                let _ = tx.try_send(format!("[STDERR] {line}"));
            }
        });
    }
    drop(inst_tx);

    let app_inst = app.clone();
    tokio::spawn(async move {
        let mut buf: Vec<String> = Vec::with_capacity(128);
        let mut interval = tokio::time::interval(Duration::from_millis(150));
        loop {
            tokio::select! {
                maybe_line = inst_rx.recv() => {
                    match maybe_line {
                        Some(line) => {
                            buf.push(line);
                            if buf.len() >= 128 {
                                let batch = std::mem::replace(&mut buf, Vec::with_capacity(128));
                                let _ = app_inst.emit("game-log-batch", batch);
                            }
                        }
                        None => {
                            if !buf.is_empty() {
                                let _ = app_inst.emit("game-log-batch", std::mem::take(&mut buf));
                            }
                            break;
                        }
                    }
                }
                _ = interval.tick() => {
                    if !buf.is_empty() {
                        let batch = std::mem::replace(&mut buf, Vec::with_capacity(128));
                        let _ = app_inst.emit("game-log-batch", batch);
                    }
                }
            }
        }
    });

    let inst_pid = child.id();
    let status = tokio::select! {
        res = child.wait() => res.map_err(|e| e.to_string())?,
        _ = token.cancelled() => {
            #[cfg(target_os = "windows")]
            if let Some(p) = inst_pid {
                let mut tk = tokio::process::Command::new("taskkill");
                configure_no_window(&mut tk);
                let _ = tk
                    .args(["/F", "/T", "/PID", &p.to_string()])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .await;
            }
            #[cfg(not(target_os = "windows"))]
            let _ = inst_pid;
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err("Запуск отменён пользователем".to_string());
        }
    };
    if !status.success() {
        return Err(format!("Установщик {prefix} завершился с кодом {status}"));
    }

    let mut entries = fs::read_dir(&versions_dir).await.map_err(|e| e.to_string())?;
    while let Ok(Some(e)) = entries.next_entry().await {
        let name = e.file_name().to_string_lossy().to_string();
        if name.to_lowercase().contains(prefix) && name.contains(&ver_str) {
            let jpath = e.path().join(format!("{name}.json"));
            if fs::try_exists(&jpath).await.unwrap_or(false) {
                let raw = fs::read_to_string(jpath).await.map_err(|e| e.to_string())?;
                return serde_json::from_str(&raw).map_err(|e| e.to_string());
            }
        }
    }

    Err(format!("Не найден профиль JSON после установки {prefix}"))
}

pub async fn verify_and_repair_profile(
    app: &AppHandle,
    client: &Client,
    profile: &GameProfile,
    token: &CancelToken,
) -> Result<IntegrityReport, String> {
    let root = base_dir();
    let versions_dir = root.join("versions");
    let libraries_dir = root.join("libraries");
    let assets_dir = root.join("assets");

    let mut checked_files = 0usize;
    let mut repaired_files = 0usize;
    let mut issues = Vec::new();

    emit_progress(app, "Проверка целостности", 10, "Проверка манифеста версии...");
    let vanilla_json = fetch_vanilla_json(client, &profile.mc_version, token).await?;

    if let (Some(c_url), c_sha1) = (
        vanilla_json["downloads"]["client"]["url"].as_str(),
        vanilla_json["downloads"]["client"]["sha1"].as_str(),
    ) {
        let client_jar = versions_dir
            .join(&profile.mc_version)
            .join(format!("{}.jar", profile.mc_version));
        checked_files += 1;
        if !verify_file_hashes_streaming(&client_jar, c_sha1, None).await {
            download_file(client, c_url, &client_jar, c_sha1, None, Some(token)).await?;
            repaired_files += 1;
            issues.push("Восстановлен client.jar".to_string());
        }
    }

    emit_progress(app, "Проверка целостности", 35, "Проверка библиотек JVM...");
    if let Some(arr) = vanilla_json["libraries"].as_array() {
        let mut tasks = Vec::new();
        for lib in arr {
            if !rules_allow(lib.get("rules")) {
                continue;
            }
            if let Some(art) = lib["downloads"].get("artifact") {
                if let (Some(url), Some(rel)) = (art["url"].as_str(), art["path"].as_str()) {
                    let sha1 = art["sha1"].as_str().map(|s| s.to_string());
                    tasks.push((url.to_string(), join_native_rel_path(&libraries_dir, rel), sha1));
                }
            }
        }
        checked_files += tasks.len();
        let repaired_libs = Arc::new(AtomicUsize::new(0));
        let lib_res = stream::iter(tasks)
            .map(|(url, dest, sha1)| {
                let client = client.clone();
                let token = token.clone();
                let repaired_libs = Arc::clone(&repaired_libs);
                async move {
                    if !verify_file_hashes_streaming(&dest, sha1.as_deref(), None).await {
                        download_file(&client, &url, &dest, sha1.as_deref(), None, Some(&token))
                            .await?;
                        repaired_libs.fetch_add(1, Ordering::Relaxed);
                    }
                    Ok::<(), String>(())
                }
            })
            .buffer_unordered(12)
            .collect::<Vec<_>>()
            .await;
        for r in lib_res {
            r?;
        }
        repaired_files += repaired_libs.load(Ordering::Relaxed);
    }

    emit_progress(app, "Проверка целостности", 65, "Проверка ассетов игры...");
    let asset_index_id = vanilla_json["assetIndex"]["id"].as_str().unwrap_or("17");
    if let Some(asset_url) = vanilla_json["assetIndex"]["url"].as_str() {
        let asset_sha1 = vanilla_json["assetIndex"]["sha1"].as_str();
        let index_path = assets_dir
            .join("indexes")
            .join(format!("{asset_index_id}.json"));
        checked_files += 1;
        if !verify_file_hashes_streaming(&index_path, asset_sha1, None).await {
            download_file(client, asset_url, &index_path, asset_sha1, None, Some(token)).await?;
            repaired_files += 1;
        }
        if let Ok(idx_raw) = fs::read_to_string(&index_path).await {
            if let Ok(idx_data) = serde_json::from_str::<AssetIndex>(&idx_raw) {
                let asset_tasks: Vec<(String, PathBuf, String)> = idx_data
                    .objects
                    .into_values()
                    .map(|obj| {
                        let prefix = &obj.hash[0..2];
                        let url = format!("https://resources.download.minecraft.net/{prefix}/{}", obj.hash);
                        let dest = assets_dir.join("objects").join(prefix).join(&obj.hash);
                        (url, dest, obj.hash)
                    })
                    .collect();
                checked_files += asset_tasks.len();

                let repaired = Arc::new(AtomicUsize::new(0));
                let results = stream::iter(asset_tasks)
                    .map(|(url, dest, sha1)| {
                        let client = client.clone();
                        let token = token.clone();
                        let repaired = Arc::clone(&repaired);
                        async move {
                            if !verify_file_hashes_streaming(&dest, Some(&sha1), None).await {
                                download_file(&client, &url, &dest, Some(&sha1), None, Some(&token)).await?;
                                repaired.fetch_add(1, Ordering::Relaxed);
                            }
                            Ok::<(), String>(())
                        }
                    })
                    .buffer_unordered(20)
                    .collect::<Vec<_>>()
                    .await;
                for r in results {
                    r?;
                }
                let r_cnt = repaired.load(Ordering::Relaxed);
                if r_cnt > 0 {
                    repaired_files += r_cnt;
                    issues.push(format!("Восстановлено ассетов: {r_cnt}"));
                }
            }
        }
    }

    emit_progress(app, "Проверка целостности", 90, "Проверка JAR-файлов модов...");
    let mods_dir = root.join("instances").join(&profile.id).join("mods");
    let (mods_checked, corrupted_mods) = tokio::task::spawn_blocking(move || {
        let mut cnt = 0usize;
        let mut bad = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&mods_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.ends_with(".jar") {
                        cnt += 1;
                        let valid = std::fs::File::open(&p)
                            .ok()
                            .and_then(|f| zip::ZipArchive::new(f).ok())
                            .is_some();
                        if !valid {
                            bad.push(fname);
                        }
                    }
                }
            }
        }
        (cnt, bad)
    })
    .await
    .unwrap_or((0, Vec::new()));

    checked_files += mods_checked;
    for bad in &corrupted_mods {
        issues.push(format!("Битый архив мода: {bad}"));
    }

    emit_progress(app, "Проверка завершена", 100, "Готово");
    Ok(IntegrityReport {
        ok: corrupted_mods.is_empty(),
        checked_files,
        repaired_files,
        corrupted_mods,
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_matches_expected_size() {
        let dir = std::env::temp_dir().join(format!("vb_mc_size_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("asset.bin");
        assert!(!file_matches_expected_size(&f, Some(5)));
        std::fs::write(&f, b"hello").unwrap();
        assert!(file_matches_expected_size(&f, Some(5)));
        assert!(file_matches_expected_size(&f, None));
        assert!(!file_matches_expected_size(&f, Some(10)));
        std::fs::write(&f, b"").unwrap();
        assert!(!file_matches_expected_size(&f, None));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
