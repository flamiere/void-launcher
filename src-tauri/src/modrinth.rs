use crate::models::{
    ContentItem, GameProfile, LauncherSettings, LoaderType, ModConflictWarning, ModUpdateEntry,
    ModpackUpdateInfo, ModrinthHit, ModrinthProjectDetails, ModrinthVersionInfo, ProfileDetails,
    ProfileTelemetry, WorldBackupInfo,
};
use crate::utils::{
    atomic_write_bytes, base_dir, download_file, download_file_mirrors, mrpack_track_finish,
    mrpack_track_set_total, mrpack_track_stage, mrpack_track_start, safe_join_archive_path,
    sanitize_single_segment, CancelToken, MrpackTrackGuard,
};
use futures_util::stream::{self, StreamExt};
use reqwest::Client;
use serde::Deserialize;
use sha1::{Digest as Sha1Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::fs;
use uuid::Uuid;

#[derive(Deserialize)]
struct SearchResponse {
    hits: Vec<ModrinthHit>,
}

#[derive(Deserialize)]
struct ProjectVersion {
    id: String,
    #[serde(default)]
    version_type: String,
    files: Vec<VersionFile>,
    dependencies: Option<Vec<VersionDependency>>,
}

#[derive(Deserialize)]
struct VersionFile {
    url: String,
    filename: String,
    primary: bool,
    hashes: HashMap<String, String>,
}

#[derive(Deserialize)]
struct VersionDependency {
    project_id: Option<String>,
    version_id: Option<String>,
    dependency_type: String,
}

#[derive(Deserialize)]
struct MrpackIndex {
    name: String,
    #[serde(default)]
    version_id: Option<String>,
    dependencies: HashMap<String, String>,
    files: Vec<MrpackFile>,
}

#[derive(Deserialize)]
struct MrpackFile {
    path: String,
    hashes: HashMap<String, String>,
    downloads: Vec<String>,
    env: Option<HashMap<String, String>>,
    #[serde(default)]
    file_size: Option<u64>,
}

#[allow(clippy::too_many_arguments)]
pub async fn search_projects(
    client: &Client,
    query: &str,
    project_type: &str,
    mc_version: &str,
    loader: &LoaderType,
    offset: Option<u32>,
    index: Option<&str>,
    category: Option<&str>,
    environment: Option<&str>,
) -> Result<Vec<ModrinthHit>, String> {
    let loader_str = match loader {
        LoaderType::Vanilla => "",
        LoaderType::Fabric => "fabric",
        LoaderType::Forge => "forge",
        LoaderType::NeoForge => "neoforge",
    };

    let mut facets = vec![format!(r#"["project_type:{}"]"#, project_type)];
    if !mc_version.is_empty() {
        facets.push(format!(r#"["versions:{}"]"#, mc_version));
    }
    if project_type == "mod" && !loader_str.is_empty() {
        facets.push(format!(r#"["categories:{}"]"#, loader_str));
    }
    if let Some(cat) = category {
        let trimmed = cat.trim();
        if !trimmed.is_empty() && trimmed != "all" {
            facets.push(format!(r#"["categories:{}"]"#, trimmed));
        }
    }
    if let Some(env) = environment {
        match env.trim() {
            "client" => facets.push(r#"["client_side:required","client_side:optional"]"#.to_string()),
            "server" => facets.push(r#"["server_side:required","server_side:optional"]"#.to_string()),
            "both" => {
                facets.push(r#"["client_side:required"]"#.to_string());
                facets.push(r#"["server_side:required"]"#.to_string());
            }
            _ => {}
        }
    }

    let sort_index = match index.unwrap_or("relevance").trim() {
        "downloads" => "downloads",
        "follows" => "follows",
        "updated" => "updated",
        "newest" => "newest",
        _ => "relevance",
    };
    let page_offset = offset.unwrap_or(0);

    let facets_param = format!("[{}]", facets.join(","));
    let url = format!(
        "https://api.modrinth.com/v2/search?query={}&facets={}&index={}&offset={}&limit=24",
        urlencoding::encode(query),
        urlencoding::encode(&facets_param),
        urlencoding::encode(sort_index),
        page_offset
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Ошибка поиска Modrinth: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Modrinth API вернул HTTP {}", resp.status()));
    }

    let data: SearchResponse = resp.json().await.map_err(|e| e.to_string())?;
    Ok(data.hits)
}

fn version_type_rank(vt: &str) -> u8 {
    match vt {
        "release" => 0,
        "beta" => 1,
        "alpha" => 2,
        _ => 3,
    }
}

async fn collect_installed_project_ids(profile_id: &str, folder: &str) -> HashMap<String, Vec<String>> {
    let dir = base_dir().join("instances").join(profile_id).join(folder);
    let mut files = Vec::new();
    if let Ok(mut entries) = fs::read_dir(&dir).await {
        while let Ok(Some(e)) = entries.next_entry().await {
            if e.file_type().await.map(|ft| ft.is_file()).unwrap_or(false) {
                let p = e.path();
                let fname = e.file_name().to_string_lossy().to_string();
                files.push((fname, p));
            }
        }
    }
    let (resolved, _) = resolve_modrinth_hashes(files, false, None).await;
    let mut by_pid: HashMap<String, Vec<String>> = HashMap::new();
    for (fname, meta) in resolved {
        if let Some(pid) = meta.project_id {
            by_pid.entry(pid).or_default().push(fname);
        }
    }
    by_pid
}

pub async fn install_project(
    client: &Client,
    profile: &GameProfile,
    project_id: &str,
    project_type: &str,
) -> Result<String, String> {
    let mut visited = HashSet::new();
    let folder = match project_type {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    };
    let installed_map = collect_installed_project_ids(&profile.id, folder).await;
    install_project_inner(
        client,
        profile,
        project_id,
        None,
        project_type,
        0,
        &mut visited,
        &installed_map,
    )
    .await
}

#[async_recursion::async_recursion]
#[allow(clippy::too_many_arguments)]
async fn install_project_inner(
    client: &Client,
    profile: &GameProfile,
    project_id: &str,
    specific_version_id: Option<String>,
    project_type: &str,
    depth: u8,
    visited: &mut HashSet<String>,
    installed_map: &HashMap<String, Vec<String>>,
) -> Result<String, String> {
    if depth > 5 || !visited.insert(project_id.to_string()) {
        return Ok(String::new());
    }

    let ver: ProjectVersion = if let Some(ref vid) = specific_version_id {
        let url = format!("https://api.modrinth.com/v2/version/{vid}");
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Ошибка загрузки версии {vid}: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Modrinth API вернул HTTP {}", resp.status()));
        }
        resp.json().await.map_err(|e| e.to_string())?
    } else {
        let loader_str = match profile.loader {
            LoaderType::Vanilla => "minecraft",
            LoaderType::Fabric => "fabric",
            LoaderType::Forge => "forge",
            LoaderType::NeoForge => "neoforge",
        };
        let url = if project_type == "mod" {
            format!(
                "https://api.modrinth.com/v2/project/{}/version?loaders=[\"{}\"]&game_versions=[\"{}\"]",
                project_id, loader_str, profile.mc_version
            )
        } else {
            format!(
                "https://api.modrinth.com/v2/project/{}/version?game_versions=[\"{}\"]",
                project_id, profile.mc_version
            )
        };

        let mut versions: Vec<ProjectVersion> = client
            .get(&url)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;

        if versions.is_empty() {
            return Err(format!(
                "Нет совместимой версии {project_id} для {} ({})",
                profile.mc_version, loader_str
            ));
        }

        versions.sort_by_key(|v| version_type_rank(&v.version_type));
        versions.into_iter().next().unwrap()
    };

    if let Some(ref deps) = ver.dependencies {
        for dep in deps {
            if dep.dependency_type == "incompatible" {
                if let Some(ref incomp_id) = dep.project_id {
                    if let Some(existing_files) = installed_map.get(incomp_id) {
                        return Err(format!(
                            "Конфликт: выбранный мод несовместим с уже установленным модом ({incomp_id}: {})",
                            existing_files.join(", ")
                        ));
                    }
                }
            }
        }
    }

    let file = ver
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| ver.files.first())
        .ok_or("У версии отсутствуют файлы")?;

    let folder = match project_type {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    };
    let target_dir = base_dir().join("instances").join(&profile.id).join(folder);

    if let Some(old_files) = installed_map.get(project_id) {
        for old_fname in old_files {
            if old_fname != &file.filename {
                let _ = fs::remove_file(target_dir.join(old_fname)).await;
            }
        }
    }

    let dest = target_dir.join(&file.filename);
    download_file(
        client,
        &file.url,
        &dest,
        file.hashes.get("sha1").map(|s| s.as_str()),
        file.hashes.get("sha512").map(|s| s.as_str()),
        None,
    )
    .await?;

    if let Some(deps) = ver.dependencies {
        for dep in deps {
            if dep.dependency_type == "required" {
                if let Some(dep_id) = dep.project_id {
                    if !installed_map.contains_key(&dep_id) {
                        install_project_inner(
                            client,
                            profile,
                            &dep_id,
                            dep.version_id,
                            "mod",
                            depth + 1,
                            visited,
                            installed_map,
                        )
                        .await?;
                    }
                }
            }
        }
    }

    let _ = &ver.id;
    Ok(file.filename.clone())
}

pub async fn install_specific_version(
    client: &Client,
    profile: &GameProfile,
    version_id: &str,
    project_type: &str,
) -> Result<String, String> {
    let url = format!("https://api.modrinth.com/v2/version/{version_id}");
    let ver: VbFullVersion = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки версии: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора версии: {e}"))?;

    let folder = match project_type {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    };
    let installed_map = collect_installed_project_ids(&profile.id, folder).await;

    let mut visited = HashSet::new();
    if let Some(ref pid) = ver.project_id {
        return install_project_inner(
            client,
            profile,
            pid,
            Some(ver.id),
            project_type,
            0,
            &mut visited,
            &installed_map,
        )
        .await;
    }

    let file = ver
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| ver.files.first())
        .ok_or("У версии отсутствуют файлы")?;
    let dest = base_dir()
        .join("instances")
        .join(&profile.id)
        .join(folder)
        .join(&file.filename);
    download_file(
        client,
        &file.url,
        &dest,
        file.hashes.get("sha1").map(|s| s.as_str()),
        file.hashes.get("sha512").map(|s| s.as_str()),
        None,
    )
    .await?;
    Ok(file.filename.clone())
}

fn extract_mrpack_archive(
    mrpack_path: &Path,
    instance_dir: &Path,
) -> Result<(MrpackIndex, Vec<String>), String> {
    let file = std::fs::File::open(mrpack_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut index_str = String::new();
    let mut extracted_overrides = Vec::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        mrpack_track_stage("overrides", "Распаковка архива и overrides...", 15);
        if name == "modrinth.index.json" {
            use std::io::Read;
            entry
                .read_to_string(&mut index_str)
                .map_err(|e| e.to_string())?;
        } else if let Some(rel) = name
            .strip_prefix("overrides/")
            .or_else(|| name.strip_prefix("client-overrides/"))
        {
            if rel.is_empty() {
                continue;
            }
            let Some(out_path) = safe_join_archive_path(instance_dir, rel) else {
                continue;
            };
            if entry.is_dir() {
                std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
            } else {
                if let Some(p) = out_path.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
                extracted_overrides.push(rel.replace('\\', "/"));
            }
        }
    }
    if index_str.is_empty() {
        return Err("Внутри .mrpack не найден modrinth.index.json".into());
    }
    let index: MrpackIndex = serde_json::from_str(&index_str).map_err(|e| e.to_string())?;
    Ok((index, extracted_overrides))
}

fn parse_mrpack_loader(deps: &HashMap<String, String>) -> (String, LoaderType, Option<String>) {
    let mc_version = deps
        .get("minecraft")
        .cloned()
        .unwrap_or_else(|| "1.21.4".to_string());
    let (loader, loader_version) = if let Some(v) = deps.get("fabric-loader") {
        (LoaderType::Fabric, Some(v.clone()))
    } else if let Some(v) = deps.get("neoforge") {
        (LoaderType::NeoForge, Some(v.clone()))
    } else if let Some(v) = deps.get("forge") {
        (LoaderType::Forge, Some(v.clone()))
    } else {
        (LoaderType::Vanilla, None)
    };
    (mc_version, loader, loader_version)
}

async fn apply_mrpack_to_instance(
    client: &Client,
    mrpack_path: &Path,
    instance_dir: &Path,
    token: &CancelToken,
) -> Result<(MrpackIndex, Vec<String>), String> {
    let p_clone = mrpack_path.to_path_buf();
    let inst_clone = instance_dir.to_path_buf();
    let (index, mut managed_files) =
        tokio::task::spawn_blocking(move || extract_mrpack_archive(&p_clone, &inst_clone))
            .await
            .map_err(|e| e.to_string())??;

    let tasks: Vec<MrpackFile> = index
        .files
        .iter()
        .filter(|f| {
            f.env
                .as_ref()
                .and_then(|e| e.get("client"))
                .map(|v| v != "unsupported")
                .unwrap_or(true)
        })
        .map(|f| MrpackFile {
            path: f.path.clone(),
            hashes: f.hashes.clone(),
            downloads: f.downloads.clone(),
            env: f.env.clone(),
            file_size: f.file_size,
        })
        .collect();

    mrpack_track_set_total(tasks.len());

    let mut dl_targets = Vec::with_capacity(tasks.len());
    for f in tasks {
        let Some(dest) = safe_join_archive_path(instance_dir, &f.path) else {
            return Err(format!("Небезопасный путь в .mrpack: {}", f.path));
        };
        managed_files.push(f.path.replace('\\', "/"));
        dl_targets.push((f, dest));
    }

    let results = stream::iter(dl_targets)
        .map(|(f, dest)| {
            let client = client.clone();
            let token = token.clone();
            async move {
                download_file_mirrors(
                    &client,
                    &f.downloads,
                    &dest,
                    f.hashes.get("sha1").map(|s| s.as_str()),
                    f.hashes.get("sha512").map(|s| s.as_str()),
                    Some(&token),
                    true,
                )
                .await
            }
        })
        .buffer_unordered(8)
        .collect::<Vec<_>>()
        .await;

    for res in results {
        res?;
    }

    if token.is_cancelled() {
        return Err("Установка отменена пользователем".to_string());
    }

    Ok((index, managed_files))
}

pub async fn import_mrpack_file(
    app: &tauri::AppHandle,
    client: &Client,
    mrpack_path: &Path,
    token: &CancelToken,
) -> Result<GameProfile, String> {
    mrpack_track_start(app);
    let mut guard = MrpackTrackGuard::new();

    let profile_id = Uuid::new_v4().to_string();
    let instance_dir = base_dir().join("instances").join(&profile_id);
    fs::create_dir_all(&instance_dir)
        .await
        .map_err(|e| e.to_string())?;

    let res = apply_mrpack_to_instance(client, mrpack_path, &instance_dir, token).await;
    let (index, managed_files) = match res {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_dir_all(&instance_dir).await;
            return Err(e);
        }
    };

    let (mc_version, loader, loader_version) = parse_mrpack_loader(&index.dependencies);
    guard.complete();

    Ok(GameProfile {
        id: profile_id,
        name: index.name,
        mc_version,
        loader,
        loader_version,
        icon: "void".to_string(),
        modrinth_project_id: None,
        modrinth_version_id: index.version_id,
        modrinth_version_number: None,
        instance_settings: None,
        managed_files,
    })
}

pub async fn install_modrinth_modpack(
    app: &tauri::AppHandle,
    client: &Client,
    project_id: &str,
    version_id: Option<&str>,
    token: &CancelToken,
) -> Result<GameProfile, String> {
    mrpack_track_start(app);
    let mut guard = MrpackTrackGuard::new();

    let project = get_project_details(client, project_id).await?;

    let target_version: VbFullVersion = if let Some(vid) = version_id.filter(|s| !s.is_empty()) {
        let url = format!("https://api.modrinth.com/v2/version/{vid}");
        client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Ошибка загрузки версии модпака: {e}"))?
            .json()
            .await
            .map_err(|e| e.to_string())?
    } else {
        let url = format!("https://api.modrinth.com/v2/project/{project_id}/version");
        let mut versions: Vec<VbFullVersion> = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Ошибка списка версий модпака: {e}"))?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        versions.sort_by_key(|v| version_type_rank(&v.version_type));
        versions
            .into_iter()
            .next()
            .ok_or("У модпака нет доступных версий")?
    };

    let file = target_version
        .files
        .iter()
        .find(|f| f.primary || f.filename.ends_with(".mrpack"))
        .or_else(|| target_version.files.first())
        .ok_or("В релизе модпака отсутствует .mrpack файл")?;

    let tmp_mrpack = base_dir()
        .join("tools")
        .join(format!("pack_{}.mrpack", Uuid::new_v4()));
    download_file(
        client,
        &file.url,
        &tmp_mrpack,
        file.hashes.get("sha1").map(|s| s.as_str()),
        file.hashes.get("sha512").map(|s| s.as_str()),
        Some(token),
    )
    .await?;

    let profile_id = Uuid::new_v4().to_string();
    let instance_dir = base_dir().join("instances").join(&profile_id);
    fs::create_dir_all(&instance_dir)
        .await
        .map_err(|e| e.to_string())?;

    let res = apply_mrpack_to_instance(client, &tmp_mrpack, &instance_dir, token).await;
    let _ = fs::remove_file(&tmp_mrpack).await;

    let (index, managed_files) = match res {
        Ok(v) => v,
        Err(e) => {
            let _ = fs::remove_dir_all(&instance_dir).await;
            return Err(e);
        }
    };

    let (mc_version, loader, loader_version) = parse_mrpack_loader(&index.dependencies);
    guard.complete();

    Ok(GameProfile {
        id: profile_id,
        name: if project.title.is_empty() {
            index.name
        } else {
            project.title
        },
        mc_version,
        loader,
        loader_version,
        icon: "layers".to_string(),
        modrinth_project_id: Some(project.id),
        modrinth_version_id: Some(target_version.id),
        modrinth_version_number: Some(target_version.version_number),
        instance_settings: None,
        managed_files,
    })
}

fn extract_modrinth_slug(slug_or_url: &str) -> String {
    let trimmed = slug_or_url.trim().trim_end_matches('/');
    if let Some(idx) = trimmed.rfind('/') {
        let tail = &trimmed[idx + 1..];
        if let Some(q) = tail.split(['?', '#']).next() {
            return q.to_string();
        }
    }
    trimmed.to_string()
}

pub async fn link_modpack_modrinth(
    client: &Client,
    mut profile: GameProfile,
    slug_or_url: &str,
) -> Result<GameProfile, String> {
    let slug = extract_modrinth_slug(slug_or_url);
    if slug.is_empty() {
        return Err("Укажите ссылку или slug модпака на Modrinth".to_string());
    }
    let details = get_project_details(client, &slug).await?;
    profile.modrinth_project_id = Some(details.id);
    Ok(profile)
}

pub async fn check_modpack_update(
    client: &Client,
    profile: &GameProfile,
) -> Result<ModpackUpdateInfo, String> {
    let pid = profile
        .modrinth_project_id
        .as_deref()
        .ok_or("Сборка не привязана к Modrinth")?;

    let url = format!("https://api.modrinth.com/v2/project/{pid}/version");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Ошибка проверки обновлений Modrinth: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Modrinth API вернул HTTP {}", resp.status()));
    }
    let mut versions: Vec<VbFullVersion> = resp.json().await.map_err(|e| e.to_string())?;
    versions.sort_by_key(|v| version_type_rank(&v.version_type));
    let latest = versions
        .into_iter()
        .next()
        .ok_or("Не найдено версий модпака на Modrinth")?;

    let has_update = match (&profile.modrinth_version_id, &profile.modrinth_version_number) {
        (Some(cur_id), _) => cur_id != &latest.id,
        (None, Some(cur_num)) => cur_num != &latest.version_number,
        (None, None) => true,
    };

    Ok(ModpackUpdateInfo {
        has_update,
        current_version_id: profile.modrinth_version_id.clone(),
        current_version_number: profile.modrinth_version_number.clone(),
        latest_version_id: latest.id,
        latest_name: latest.name,
        latest_version_number: latest.version_number,
        changelog: latest.changelog,
        mc_version: latest.game_versions.first().cloned(),
    })
}

pub async fn update_modpack(
    app: &tauri::AppHandle,
    client: &Client,
    mut profile: GameProfile,
    token: &CancelToken,
) -> Result<GameProfile, String> {
    let pid = profile
        .modrinth_project_id
        .clone()
        .ok_or("Сборка не привязана к Modrinth")?;

    let info = check_modpack_update(client, &profile).await?;
    let _ = backup_all_worlds(&profile.id).await;

    mrpack_track_start(app);
    let mut guard = MrpackTrackGuard::new();

    let url = format!("https://api.modrinth.com/v2/version/{}", info.latest_version_id);
    let target_version: VbFullVersion = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки версии {}: {e}", info.latest_version_id))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let file = target_version
        .files
        .iter()
        .find(|f| f.primary || f.filename.ends_with(".mrpack"))
        .or_else(|| target_version.files.first())
        .ok_or("В обновлении отсутствует .mrpack файл")?;

    let tmp_mrpack = base_dir()
        .join("tools")
        .join(format!("update_{}_{}.mrpack", pid, Uuid::new_v4()));
    download_file(
        client,
        &file.url,
        &tmp_mrpack,
        file.hashes.get("sha1").map(|s| s.as_str()),
        file.hashes.get("sha512").map(|s| s.as_str()),
        Some(token),
    )
    .await?;

    let instance_dir = base_dir().join("instances").join(&profile.id);
    for rel in &profile.managed_files {
        if rel.starts_with("saves/") || rel == "options.txt" {
            continue;
        }
        if let Some(old_path) = safe_join_archive_path(&instance_dir, rel) {
            if fs::metadata(&old_path)
                .await
                .map(|m| m.is_file())
                .unwrap_or(false)
            {
                let _ = fs::remove_file(old_path).await;
            }
        }
    }

    let res = apply_mrpack_to_instance(client, &tmp_mrpack, &instance_dir, token).await;
    let _ = fs::remove_file(&tmp_mrpack).await;
    let (index, managed_files) = res?;

    let (mc_version, loader, loader_version) = parse_mrpack_loader(&index.dependencies);
    profile.mc_version = mc_version;
    profile.loader = loader;
    profile.loader_version = loader_version;
    profile.modrinth_version_id = Some(target_version.id);
    profile.modrinth_version_number = Some(target_version.version_number);
    profile.managed_files = managed_files;

    guard.complete();
    let _ = mrpack_track_finish;
    Ok(profile)
}

#[derive(Deserialize)]
struct CfManifest {
    name: String,
    #[serde(default)]
    version: String,
    minecraft: CfMinecraft,
    #[serde(default)]
    files: Vec<CfManifestFile>,
    #[serde(default = "default_cf_overrides")]
    overrides: String,
}

fn default_cf_overrides() -> String {
    "overrides".to_string()
}

#[derive(Deserialize)]
struct CfMinecraft {
    version: String,
    #[serde(rename = "modLoaders", default)]
    mod_loaders: Vec<CfModLoader>,
}

#[derive(Deserialize)]
struct CfModLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
struct CfManifestFile {
    #[serde(rename = "projectID")]
    project_id: u64,
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default = "default_true")]
    required: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct CfWidgetProject {
    #[serde(default)]
    files: Vec<CfWidgetFile>,
}

#[derive(Deserialize)]
struct CfWidgetFile {
    id: u64,
    name: String,
    #[serde(default)]
    url: String,
}

pub async fn import_curseforge_zip(
    app: &tauri::AppHandle,
    client: &Client,
    zip_path: &Path,
    token: &CancelToken,
) -> Result<GameProfile, String> {
    mrpack_track_start(app);
    let mut guard = MrpackTrackGuard::new();

    let profile_id = Uuid::new_v4().to_string();
    let instance_dir = base_dir().join("instances").join(&profile_id);
    fs::create_dir_all(&instance_dir)
        .await
        .map_err(|e| e.to_string())?;

    let zp = zip_path.to_path_buf();
    let inst_clone = instance_dir.clone();
    let manifest: CfManifest = tokio::task::spawn_blocking(move || -> Result<CfManifest, String> {
        let file = std::fs::File::open(&zp).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let mut manifest_str = String::new();

        {
            let mut m_entry = archive
                .by_name("manifest.json")
                .map_err(|_| "Внутри архива не найден manifest.json (это не сборка CurseForge)")?;
            use std::io::Read;
            m_entry
                .read_to_string(&mut manifest_str)
                .map_err(|e| e.to_string())?;
        }
        let manifest: CfManifest = serde_json::from_str(&manifest_str)
            .map_err(|e| format!("Ошибка разбора manifest.json: {e}"))?;

        let ov_prefix = format!("{}/", manifest.overrides.trim_end_matches('/'));
        mrpack_track_stage("overrides", "Распаковка CurseForge overrides...", 15);

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().to_string();
            if let Some(rel) = name.strip_prefix(&ov_prefix) {
                if rel.is_empty() {
                    continue;
                }
                let Some(out_path) = safe_join_archive_path(&inst_clone, rel) else {
                    continue;
                };
                if entry.is_dir() {
                    std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                } else {
                    if let Some(p) = out_path.parent() {
                        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                    }
                    let mut out_file =
                        std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(manifest)
    })
    .await
    .map_err(|e| e.to_string())??;

    let mods_dir = instance_dir.join("mods");
    fs::create_dir_all(&mods_dir)
        .await
        .map_err(|e| e.to_string())?;

    let req_files: Vec<CfManifestFile> = manifest.files.into_iter().filter(|f| f.required).collect();
    mrpack_track_set_total(req_files.len());

    let results = stream::iter(req_files)
        .map(|cf| {
            let client = client.clone();
            let mods_dir = mods_dir.clone();
            let token = token.clone();
            async move {
                if token.is_cancelled() {
                    return Err("Установка отменена пользователем".to_string());
                }
                let resolved = crate::providers::resolve_cf_file_info(
                    &client,
                    None,
                    cf.project_id,
                    cf.file_id,
                )
                .await;

                let (fname, direct_url, sha1) = if let Some((n, u, h)) = resolved {
                    (n, u, h)
                } else {
                    let widget_url = format!("https://api.cfwidget.com/{}", cf.project_id);
                    let Ok(resp) = client.get(&widget_url).send().await else {
                        return Ok(());
                    };
                    let Ok(proj) = resp.json::<CfWidgetProject>().await else {
                        return Ok(());
                    };
                    let Some(f) = proj.files.into_iter().find(|x| x.id == cf.file_id) else {
                        return Ok(());
                    };
                    let u = (!f.url.is_empty()).then_some(f.url);
                    (f.name, u, None)
                };

                let hi = cf.file_id / 1000;
                let lo = cf.file_id % 1000;
                let cdn_url = format!(
                    "https://mediafilez.forgecdn.net/files/{}/{}/{}",
                    hi,
                    lo,
                    urlencoding::encode(&fname)
                );
                let mut urls = Vec::new();
                if let Some(u) = direct_url.filter(|s| !s.trim().is_empty()) {
                    urls.push(u);
                }
                urls.push(cdn_url);
                let dest = mods_dir.join(&fname);
                let _ = download_file_mirrors(
                    &client,
                    &urls,
                    &dest,
                    sha1.as_deref(),
                    None,
                    Some(&token),
                    true,
                )
                .await;
                Ok(())
            }
        })
        .buffer_unordered(6)
        .collect::<Vec<_>>()
        .await;

    for r in results {
        r?;
    }

    let primary_loader = manifest
        .minecraft
        .mod_loaders
        .iter()
        .find(|m| m.primary)
        .or_else(|| manifest.minecraft.mod_loaders.first());

    let (loader, loader_version) = match primary_loader {
        Some(m) if m.id.starts_with("fabric-") => (
            LoaderType::Fabric,
            Some(m.id.trim_start_matches("fabric-").to_string()),
        ),
        Some(m) if m.id.starts_with("neoforge-") => (
            LoaderType::NeoForge,
            Some(m.id.trim_start_matches("neoforge-").to_string()),
        ),
        Some(m) if m.id.starts_with("forge-") => (
            LoaderType::Forge,
            Some(m.id.trim_start_matches("forge-").to_string()),
        ),
        _ => (LoaderType::Vanilla, None),
    };

    guard.complete();

    Ok(GameProfile {
        id: profile_id,
        name: manifest.name,
        mc_version: manifest.minecraft.version,
        loader,
        loader_version,
        icon: "cube".to_string(),
        modrinth_project_id: None,
        modrinth_version_id: None,
        modrinth_version_number: if manifest.version.is_empty() {
            None
        } else {
            Some(manifest.version)
        },
        instance_settings: None,
        managed_files: Vec::new(),
    })
}

pub async fn export_mrpack(profile: &GameProfile, output_path: &Path) -> Result<String, String> {
    let instance_dir = base_dir().join("instances").join(&profile.id);
    let out_clone = output_path.to_path_buf();
    let prof_clone = profile.clone();

    tokio::task::spawn_blocking(move || -> Result<String, String> {
        let mut deps = serde_json::Map::new();
        deps.insert(
            "minecraft".to_string(),
            serde_json::Value::String(prof_clone.mc_version.clone()),
        );
        if let Some(ref lv) = prof_clone.loader_version {
            let key = match prof_clone.loader {
                LoaderType::Fabric => Some("fabric-loader"),
                LoaderType::NeoForge => Some("neoforge"),
                LoaderType::Forge => Some("forge"),
                LoaderType::Vanilla => None,
            };
            if let Some(k) = key {
                deps.insert(k.to_string(), serde_json::Value::String(lv.clone()));
            }
        }

        let index_json = serde_json::json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": prof_clone.modrinth_version_number.clone().unwrap_or_else(|| "1.0.0".to_string()),
            "name": prof_clone.name,
            "dependencies": deps,
            "files": []
        });

        let file = std::fs::File::create(&out_clone)
            .map_err(|e| format!("Не удалось создать файл экспорта: {e}"))?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        zip.start_file("modrinth.index.json", opts)
            .map_err(|e| e.to_string())?;
        use std::io::Write;
        zip.write_all(serde_json::to_string_pretty(&index_json).unwrap().as_bytes())
            .map_err(|e| e.to_string())?;

        if instance_dir.exists() {
            let mut stack = vec![instance_dir.clone()];
            while let Some(curr) = stack.pop() {
                if let Ok(entries) = std::fs::read_dir(&curr) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        let rel = p.strip_prefix(&instance_dir).unwrap_or(&p);
                        let rel_str = rel.to_string_lossy().replace('\\', "/");
                        if rel_str.starts_with("saves")
                            || rel_str.starts_with("logs")
                            || rel_str.starts_with("crash-reports")
                            || rel_str.starts_with("backups")
                        {
                            continue;
                        }
                        if p.is_dir() {
                            stack.push(p);
                        } else if p.is_file() {
                            let zip_entry_name = format!("overrides/{rel_str}");
                            zip.start_file(zip_entry_name, opts)
                                .map_err(|e| e.to_string())?;
                            let mut f = std::fs::File::open(&p).map_err(|e| e.to_string())?;
                            std::io::copy(&mut f, &mut zip).map_err(|e| e.to_string())?;
                        }
                    }
                }
            }
        }

        zip.finish().map_err(|e| e.to_string())?;
        Ok(out_clone.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn dir_size_bytes(path: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(curr) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&curr) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(meta) = entry.metadata() {
                    total += meta.len();
                }
            }
        }
    }
    total
}

fn category_folder(category: &str) -> &str {
    match category {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        "world" => "saves",
        _ => "mods",
    }
}

pub async fn list_category_items(profile_id: &str, category: &str) -> Vec<ContentItem> {
    let dir = base_dir()
        .join("instances")
        .join(profile_id)
        .join(category_folder(category));
    let mut items = Vec::new();
    if let Ok(mut entries) = fs::read_dir(&dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let fname = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            let is_dir = entry
                .file_type()
                .await
                .map(|ft| ft.is_dir())
                .unwrap_or(false);

            if category == "world" {
                if is_dir {
                    let p_clone = path.clone();
                    let bytes = tokio::task::spawn_blocking(move || dir_size_bytes(&p_clone))
                        .await
                        .unwrap_or(0);
                    let mtime = entry
                        .metadata()
                        .await
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_millis() as u64);
                    items.push(ContentItem {
                        filename: fname.clone(),
                        name: fname,
                        category: category.to_string(),
                        enabled: true,
                        size_kb: bytes / 1024,
                        title: None,
                        icon_url: None,
                        project_id: None,
                        version_id: None,
                        last_modified_ms: mtime,
                    });
                }
                continue;
            }

            let valid = if category == "mod" {
                fname.ends_with(".jar") || fname.ends_with(".jar.disabled")
            } else {
                fname.ends_with(".zip") || fname.ends_with(".zip.disabled") || is_dir
            };

            if valid {
                let enabled = !fname.ends_with(".disabled");
                let clean = fname
                    .trim_end_matches(".disabled")
                    .trim_end_matches(".jar")
                    .trim_end_matches(".zip")
                    .to_string();
                let size_kb = if is_dir {
                    let p_clone = path.clone();
                    tokio::task::spawn_blocking(move || dir_size_bytes(&p_clone) / 1024)
                        .await
                        .unwrap_or(0)
                } else {
                    entry.metadata().await.map(|m| m.len() / 1024).unwrap_or(0)
                };
                items.push(ContentItem {
                    filename: fname,
                    name: clean,
                    category: category.to_string(),
                    enabled,
                    size_kb,
                    title: None,
                    icon_url: None,
                    project_id: None,
                    version_id: None,
                    last_modified_ms: None,
                });
            }
        }
    }
    enrich_content_items(profile_id, category, &mut items, false, None).await;
    items.sort_by_key(|a| a.name.to_lowercase());
    items
}

pub async fn get_profile_details_data(profile: GameProfile) -> ProfileDetails {
    let inst_dir = base_dir().join("instances").join(&profile.id);
    let (mods, shaders, resourcepacks, worlds) = tokio::join!(
        list_category_items(&profile.id, "mod"),
        list_category_items(&profile.id, "shader"),
        list_category_items(&profile.id, "resourcepack"),
        list_category_items(&profile.id, "world"),
    );

    let approx_kb: u64 = mods.iter().map(|i| i.size_kb).sum::<u64>()
        + shaders.iter().map(|i| i.size_kb).sum::<u64>()
        + resourcepacks.iter().map(|i| i.size_kb).sum::<u64>()
        + worlds.iter().map(|i| i.size_kb).sum::<u64>();
    let total_size_mb = ((approx_kb as f64 / 1024.0) * 10.0).round() / 10.0;

    ProfileDetails {
        profile,
        instance_path: inst_dir.to_string_lossy().to_string(),
        total_size_mb,
        mods,
        shaders,
        resourcepacks,
        worlds,
    }
}

pub async fn toggle_content_item(
    profile_id: &str,
    category: &str,
    filename: &str,
) -> Result<String, String> {
    let profile_id = sanitize_single_segment(profile_id)?;
    let filename = sanitize_single_segment(filename)?;
    let dir = base_dir()
        .join("instances")
        .join(profile_id)
        .join(category_folder(category));
    let src = dir.join(filename);
    let dst_name = if filename.ends_with(".disabled") {
        filename.trim_end_matches(".disabled").to_string()
    } else {
        format!("{filename}.disabled")
    };
    fs::rename(src, dir.join(&dst_name))
        .await
        .map_err(|e| format!("Не удалось переключить файл: {e}"))?;
    Ok(dst_name)
}

pub async fn delete_content_item(
    profile_id: &str,
    category: &str,
    filename: &str,
) -> Result<(), String> {
    let profile_id = sanitize_single_segment(profile_id)?;
    let filename = sanitize_single_segment(filename)?;
    let target = base_dir()
        .join("instances")
        .join(profile_id)
        .join(category_folder(category))
        .join(filename);
    if let Ok(meta) = fs::metadata(&target).await {
        if meta.is_dir() {
            fs::remove_dir_all(&target)
                .await
                .map_err(|e| format!("Не удалось удалить папку: {e}"))
        } else {
            fs::remove_file(&target)
                .await
                .map_err(|e| format!("Не удалось удалить файл: {e}"))
        }
    } else {
        Ok(())
    }
}

pub async fn resolve_mod_conflict(
    profile_id: &str,
    action: &str,
    filename: &str,
) -> Result<String, String> {
    let profile_id = sanitize_single_segment(profile_id)?;
    let filename = sanitize_single_segment(filename)?;
    match action {
        "disable" => {
            if filename.ends_with(".disabled") {
                return Ok(filename.to_string());
            }
            toggle_content_item(profile_id, "mod", filename).await
        }
        "delete" => {
            delete_content_item(profile_id, "mod", filename).await?;
            Ok(String::new())
        }
        _ => Err(format!("Неизвестное действие над конфликтом: {action}")),
    }
}

pub async fn install_local_file(
    profile_id: &str,
    source_path: &Path,
    category: Option<&str>,
) -> Result<String, String> {
    if !fs::metadata(source_path)
        .await
        .map(|m| m.is_file())
        .unwrap_or(false)
    {
        return Err("Перетащенный путь не является файлом".to_string());
    }
    let fname = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Некорректное имя файла")?
        .to_string();
    let lower = fname.to_lowercase();
    let cat = match category {
        Some(c) => c,
        None if lower.ends_with(".jar") => "mod",
        None if lower.contains("shader") || lower.contains("iris") || lower.contains("bsl") => {
            "shader"
        }
        None if lower.ends_with(".zip") => "resourcepack",
        _ => return Err("Неподдерживаемый формат файла".to_string()),
    };

    let dest_dir = base_dir()
        .join("instances")
        .join(profile_id)
        .join(category_folder(cat));
    fs::create_dir_all(&dest_dir)
        .await
        .map_err(|e| e.to_string())?;
    let dest = dest_dir.join(&fname);
    fs::copy(source_path, &dest)
        .await
        .map_err(|e| format!("Ошибка копирования файла: {e}"))?;
    Ok(format!("{cat}:{fname}"))
}

// --- Бэкап и восстановление миров ---

pub async fn backup_world(profile_id: &str, world_name: &str) -> Result<WorldBackupInfo, String> {
    let profile_id = sanitize_single_segment(profile_id)?;
    let world_name = sanitize_single_segment(world_name)?;
    let world_dir = base_dir()
        .join("instances")
        .join(profile_id)
        .join("saves")
        .join(world_name);
    let meta = fs::metadata(&world_dir)
        .await
        .map_err(|_| format!("Мир «{world_name}» не найден"))?;
    if !meta.is_dir() {
        return Err(format!("Мир «{world_name}» не найден"));
    }

    let backups_dir = base_dir().join("backups").join(profile_id);
    fs::create_dir_all(&backups_dir)
        .await
        .map_err(|e| e.to_string())?;

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let safe_world = world_name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    let backup_fname = format!("{safe_world}__{now_ms}.zip");
    let backup_path = backups_dir.join(&backup_fname);

    let wd = world_dir.clone();
    let bp = backup_path.clone();
    let wn = world_name.to_string();
    let size_kb = tokio::task::spawn_blocking(move || -> Result<u64, String> {
        let f = std::fs::File::create(&bp).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        let mut stack = vec![wd.clone()];
        while let Some(curr) = stack.pop() {
            if let Ok(entries) = std::fs::read_dir(&curr) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    let rel = p.strip_prefix(&wd).unwrap_or(&p);
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.is_file() {
                        zip.start_file(&rel_str, opts).map_err(|e| e.to_string())?;
                        let mut src = std::fs::File::open(&p).map_err(|e| e.to_string())?;
                        std::io::copy(&mut src, &mut zip).map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        zip.finish().map_err(|e| e.to_string())?;
        let kb = std::fs::metadata(&bp).map(|m| m.len() / 1024).unwrap_or(0);
        Ok(kb)
    })
    .await
    .map_err(|e| e.to_string())??;

    // Ротация: оставляем 5 последних бэкапов для этого мира
    let prefix = format!("{safe_world}__");
    let mut same_world = Vec::new();
    if let Ok(mut entries) = fs::read_dir(&backups_dir).await {
        while let Ok(Some(e)) = entries.next_entry().await {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(&prefix) && name.ends_with(".zip") {
                same_world.push((name, e.path()));
            }
        }
    }
    same_world.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old_path) in same_world.into_iter().skip(5) {
        let _ = fs::remove_file(old_path).await;
    }

    Ok(WorldBackupInfo {
        filename: backup_fname,
        world_name: wn,
        created_ms: now_ms,
        size_kb,
    })
}

pub async fn backup_all_worlds(profile_id: &str) -> Result<usize, String> {
    let saves_dir = base_dir().join("instances").join(profile_id).join("saves");
    if !fs::metadata(&saves_dir)
        .await
        .map(|m| m.is_dir())
        .unwrap_or(false)
    {
        return Ok(0);
    }
    let mut count = 0usize;
    if let Ok(mut entries) = fs::read_dir(&saves_dir).await {
        while let Ok(Some(e)) = entries.next_entry().await {
            if e.file_type().await.map(|ft| ft.is_dir()).unwrap_or(false) {
                let wname = e.file_name().to_string_lossy().to_string();
                if backup_world(profile_id, &wname).await.is_ok() {
                    count += 1;
                }
            }
        }
    }
    Ok(count)
}

pub async fn list_world_backups(profile_id: &str) -> Vec<WorldBackupInfo> {
    let backups_dir = base_dir().join("backups").join(profile_id);
    let mut list = Vec::new();
    if let Ok(mut entries) = fs::read_dir(&backups_dir).await {
        while let Ok(Some(e)) = entries.next_entry().await {
            if !e.file_type().await.map(|ft| ft.is_file()).unwrap_or(false) {
                continue;
            }
            let fname = e.file_name().to_string_lossy().to_string();
            if !fname.ends_with(".zip") {
                continue;
            }
            let stem = fname.trim_end_matches(".zip");
            let (world_name, created_ms) = if let Some((w, ts)) = stem.rsplit_once("__") {
                (w.to_string(), ts.parse::<u64>().unwrap_or(0))
            } else {
                (stem.to_string(), 0)
            };
            let size_kb = e.metadata().await.map(|m| m.len() / 1024).unwrap_or(0);
            list.push(WorldBackupInfo {
                filename: fname,
                world_name,
                created_ms,
                size_kb,
            });
        }
    }
    list.sort_by_key(|a| std::cmp::Reverse(a.created_ms));
    list
}

pub async fn restore_world_backup(profile_id: &str, backup_filename: &str) -> Result<String, String> {
    let profile_id = sanitize_single_segment(profile_id)?;
    let backup_filename = sanitize_single_segment(backup_filename)?;
    let backups_dir = base_dir().join("backups").join(profile_id);
    let backup_path = backups_dir.join(backup_filename);
    if !fs::metadata(&backup_path).await.map(|m| m.is_file()).unwrap_or(false) {
        return Err("Файл бэкапа не найден".to_string());
    }

    let world_name = backup_filename
        .trim_end_matches(".zip")
        .rsplit_once("__")
        .map(|(w, _)| w.to_string())
        .unwrap_or_else(|| "restored_world".to_string());

    let saves_dir = base_dir().join("instances").join(profile_id).join("saves");
    fs::create_dir_all(&saves_dir)
        .await
        .map_err(|e| e.to_string())?;
    let target_world_dir = saves_dir.join(&world_name);
    let tmp_restore_dir = saves_dir.join(format!(".restore_{}_{}", world_name, Uuid::new_v4()));

    let bp = backup_path.clone();
    let tr = tmp_restore_dir.clone();
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        std::fs::create_dir_all(&tr).map_err(|e| e.to_string())?;
        let f = std::fs::File::open(&bp).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let Some(out_path) = safe_join_archive_path(&tr, entry.name()) else {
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
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;

    if fs::try_exists(&target_world_dir).await.unwrap_or(false) {
        let _ = fs::remove_dir_all(&target_world_dir).await;
    }
    fs::rename(&tmp_restore_dir, &target_world_dir)
        .await
        .map_err(|e| format!("Не удалось восстановить мир: {e}"))?;

    Ok(world_name)
}

// --- Сканер конфликтов модов ---

#[derive(Deserialize)]
struct FabricModJson {
    id: String,
    #[serde(default)]
    name: Option<String>,
}

fn parse_fabric_mod_json(raw: &str) -> Option<(String, String)> {
    let parsed: FabricModJson = serde_json::from_str(raw).ok()?;
    let id = parsed.id.trim().to_string();
    if id.is_empty() || id.contains("${") {
        return None;
    }
    Some((id.clone(), parsed.name.unwrap_or(id)))
}

fn parse_toml_mod_ids(raw: &str) -> Vec<(String, String)> {
    let mut ids = Vec::new();
    let mut current_id: Option<String> = None;
    let mut current_name: Option<String> = None;
    let mut in_mods_section = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("[[mods]]") {
            if let Some(id) = current_id.take() {
                ids.push((id.clone(), current_name.take().unwrap_or(id)));
            }
            in_mods_section = true;
            continue;
        }
        if trimmed.starts_with('[') && !trimmed.starts_with("[[mods]]") {
            if in_mods_section {
                if let Some(id) = current_id.take() {
                    ids.push((id.clone(), current_name.take().unwrap_or(id)));
                }
                in_mods_section = false;
            }
            continue;
        }
        if in_mods_section {
            if let Some(val) = trimmed.strip_prefix("modId") {
                if let Some(eq) = val.split('=').nth(1) {
                    let clean = eq.split('#').next().unwrap_or("").trim().trim_matches(['"', '\'']);
                    if !clean.is_empty() && !clean.contains("${") {
                        current_id = Some(clean.to_string());
                    }
                }
            } else if let Some(val) = trimmed.strip_prefix("displayName") {
                if let Some(eq) = val.split('=').nth(1) {
                    let clean = eq.split('#').next().unwrap_or("").trim().trim_matches(['"', '\'']);
                    if !clean.is_empty() && !clean.contains("${") {
                        current_name = Some(clean.to_string());
                    }
                }
            }
        }
    }
    if let Some(id) = current_id {
        ids.push((id.clone(), current_name.unwrap_or(id)));
    }
    ids
}

fn scan_mods_dir_sync(mods_dir: &Path, expected_loader: &LoaderType) -> Vec<ModConflictWarning> {
    let mut warnings = Vec::new();
    if !mods_dir.is_dir() {
        return warnings;
    }

    let mut by_mod_id: HashMap<String, Vec<String>> = HashMap::new();
    let mut fabric_only_files = Vec::new();
    let mut forge_only_files = Vec::new();

    if let Ok(entries) = std::fs::read_dir(mods_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.ends_with(".jar") {
                continue;
            }
            let Ok(file) = std::fs::File::open(&p) else {
                continue;
            };
            let Ok(mut zip) = zip::ZipArchive::new(file) else {
                continue;
            };

            let mut jar_mod_ids: HashSet<String> = HashSet::new();
            let mut has_fabric_json = false;
            let mut has_neoforge_toml = false;
            let mut has_forge_toml = false;

            if let Ok(mut entry) = zip.by_name("fabric.mod.json") {
                has_fabric_json = true;
                use std::io::Read;
                let mut raw = String::new();
                if entry.read_to_string(&mut raw).is_ok() {
                    if let Some((id, _)) = parse_fabric_mod_json(&raw) {
                        jar_mod_ids.insert(id);
                    }
                }
            }

            if let Ok(mut entry) = zip.by_name("META-INF/neoforge.mods.toml") {
                has_neoforge_toml = true;
                use std::io::Read;
                let mut raw = String::new();
                if entry.read_to_string(&mut raw).is_ok() {
                    for (id, _) in parse_toml_mod_ids(&raw) {
                        jar_mod_ids.insert(id);
                    }
                }
            }

            if let Ok(mut entry) = zip.by_name("META-INF/mods.toml") {
                has_forge_toml = true;
                use std::io::Read;
                let mut raw = String::new();
                if entry.read_to_string(&mut raw).is_ok() {
                    for (id, _) in parse_toml_mod_ids(&raw) {
                        jar_mod_ids.insert(id);
                    }
                }
            }

            for id in jar_mod_ids {
                let list = by_mod_id.entry(id).or_default();
                if !list.contains(&fname) {
                    list.push(fname.clone());
                }
            }

            let has_forge_or_neo = has_neoforge_toml || has_forge_toml;
            if has_fabric_json && !has_forge_or_neo {
                fabric_only_files.push(fname);
            } else if has_forge_or_neo && !has_fabric_json {
                forge_only_files.push(fname);
            }
        }
    }

    for (mod_id, files) in by_mod_id {
        if files.len() > 1 {
            warnings.push(ModConflictWarning {
                severity: "error".to_string(),
                code: "duplicate_mod_id".to_string(),
                title: format!("Дубликат мода: {mod_id}"),
                detail: format!("Найдено несколько JAR с одинаковым ID: {}", files.join(", ")),
                files,
            });
        }
    }

    match expected_loader {
        LoaderType::Fabric if !forge_only_files.is_empty() => {
            warnings.push(ModConflictWarning {
                severity: "warning".to_string(),
                code: "loader_mismatch".to_string(),
                title: "Моды Forge/NeoForge в сборке Fabric".to_string(),
                detail: format!(
                    "Эти файлы несовместимы с Fabric: {}",
                    forge_only_files.join(", ")
                ),
                files: forge_only_files,
            });
        }
        LoaderType::Forge | LoaderType::NeoForge if !fabric_only_files.is_empty() => {
            warnings.push(ModConflictWarning {
                severity: "warning".to_string(),
                code: "loader_mismatch".to_string(),
                title: "Моды Fabric в сборке Forge/NeoForge".to_string(),
                detail: format!(
                    "Могут потребовать Sinytra Connector или вызвать краш: {}",
                    fabric_only_files.join(", ")
                ),
                files: fabric_only_files,
            });
        }
        LoaderType::Vanilla if !fabric_only_files.is_empty() || !forge_only_files.is_empty() => {
            let mut all = fabric_only_files;
            all.extend(forge_only_files);
            warnings.push(ModConflictWarning {
                severity: "warning".to_string(),
                code: "loader_mismatch".to_string(),
                title: "Моды в профиле Vanilla".to_string(),
                detail: "Vanilla игнорирует моды в папке mods/.".to_string(),
                files: all,
            });
        }
        _ => {}
    }

    warnings
}

pub async fn scan_profile_conflicts(profile: &GameProfile) -> Vec<ModConflictWarning> {
    let mods_dir = base_dir().join("instances").join(&profile.id).join("mods");
    let loader = profile.loader.clone();
    tokio::task::spawn_blocking(move || scan_mods_dir_sync(&mods_dir, &loader))
        .await
        .unwrap_or_default()
}

fn pick_latest_screenshot_data_url(screenshots_dir: &Path) -> Option<String> {
    use base64::Engine;
    if !screenshots_dir.is_dir() {
        return None;
    }
    const MAX_SCREENSHOT_BYTES: u64 = 8 * 1024 * 1024;
    let mut candidates: Vec<(std::time::SystemTime, String, PathBuf, &'static str)> = Vec::new();
    let entries = std::fs::read_dir(screenshots_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let mime = match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            _ => continue,
        };
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        let len = meta.len();
        if len == 0 || len > MAX_SCREENSHOT_BYTES {
            continue;
        }
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        candidates.push((modified, name, path, mime));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let (_, _, best_path, mime) = candidates.into_iter().next()?;
    let bytes = std::fs::read(&best_path).ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

fn count_dir_items(dir: &Path, enabled_ext: &str, count_dirs: bool) -> (usize, usize) {
    if !dir.is_dir() {
        return (0, 0);
    }
    let disabled_ext = format!("{enabled_ext}.disabled");
    let mut total = 0usize;
    let mut enabled = 0usize;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if count_dirs {
                    total += 1;
                    enabled += 1;
                }
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let lower = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if lower.ends_with(enabled_ext) {
                total += 1;
                enabled += 1;
            } else if lower.ends_with(&disabled_ext) {
                total += 1;
            }
        }
    }
    (total, enabled)
}

pub async fn get_profile_telemetry(
    profile: &GameProfile,
    settings: &LauncherSettings,
) -> ProfileTelemetry {
    let profile_id = profile.id.clone();
    let loader = profile.loader.clone();
    let java_major = crate::java::required_java_major(&profile.mc_version);
    let custom_ram = profile.instance_settings.as_ref().and_then(|s| s.ram_mb);
    let ram_is_custom = custom_ram.is_some();
    let ram_mb = custom_ram.unwrap_or(settings.ram_mb);
    let custom_java_path = profile
        .instance_settings
        .as_ref()
        .and_then(|s| s.java_path.clone());

    tokio::task::spawn_blocking(move || {
        let inst_dir = base_dir().join("instances").join(&profile_id);
        let (mods_count, enabled_mods_count) = count_dir_items(&inst_dir.join("mods"), ".jar", false);
        let (shaders_count, _) = count_dir_items(&inst_dir.join("shaderpacks"), ".zip", true);
        let (resourcepacks_count, _) =
            count_dir_items(&inst_dir.join("resourcepacks"), ".zip", true);
        let worlds_count = std::fs::read_dir(inst_dir.join("saves"))
            .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).count())
            .unwrap_or(0);
        let disk_size_bytes = dir_size_bytes(&inst_dir);
        let conflicts = scan_mods_dir_sync(&inst_dir.join("mods"), &loader);
        let conflicts_count = conflicts.len();
        let has_conflict_errors = conflicts.iter().any(|c| c.severity == "error");
        let (java_ready, java_source) =
            crate::java::check_java_status(java_major, custom_java_path.as_deref());
        let latest_screenshot_data_url =
            pick_latest_screenshot_data_url(&inst_dir.join("screenshots"));

        ProfileTelemetry {
            profile_id,
            mods_count,
            enabled_mods_count,
            shaders_count,
            resourcepacks_count,
            worlds_count,
            disk_size_bytes,
            java_major,
            java_ready,
            java_source,
            ram_mb,
            ram_is_custom,
            conflicts_count,
            has_conflict_errors,
            latest_screenshot_data_url,
        }
    })
    .await
    .unwrap_or_else(|_| ProfileTelemetry {
        profile_id: profile.id.clone(),
        mods_count: 0,
        enabled_mods_count: 0,
        shaders_count: 0,
        resourcepacks_count: 0,
        worlds_count: 0,
        disk_size_bytes: 0,
        java_major,
        java_ready: false,
        java_source: "Неизвестно".to_string(),
        ram_mb,
        ram_is_custom,
        conflicts_count: 0,
        has_conflict_errors: false,
        latest_screenshot_data_url: None,
    })
}

// --- Детали проектов и версий Modrinth ---

#[derive(serde::Deserialize)]
struct VbFullVersion {
    id: String,
    #[serde(default)]
    project_id: Option<String>,
    name: String,
    version_number: String,
    #[serde(default)]
    version_type: String,
    #[serde(default)]
    date_published: String,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    changelog: String,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    files: Vec<VbVersionFile>,
}

#[derive(serde::Deserialize)]
struct VbVersionFile {
    url: String,
    filename: String,
    primary: bool,
    #[serde(default)]
    size: u64,
    hashes: HashMap<String, String>,
}

pub async fn check_profile_mod_updates(
    client: &Client,
    profile: &GameProfile,
) -> Result<Vec<ModUpdateEntry>, String> {
    let mods = list_category_items(&profile.id, "mod").await;
    let candidates: Vec<(String, String, Option<String>)> = mods
        .into_iter()
        .filter_map(|m| {
            let pid = m.project_id?;
            // Пропускаем числовые ID CurseForge без привязки к Modrinth
            if pid.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            Some((m.filename, pid, m.version_id))
        })
        .collect();

    if candidates.is_empty() {
        return Ok(Vec::new());
    }

    let mc_ver = profile.mc_version.clone();
    let loader = profile.loader.clone();

    let results: Vec<Option<ModUpdateEntry>> = stream::iter(candidates)
        .map(|(filename, pid, current_vid)| {
            let client = client.clone();
            let mc_ver = mc_ver.clone();
            let loader = loader.clone();
            async move {
                let versions = get_project_versions(&client, &pid, "mod", &mc_ver, &loader)
                    .await
                    .ok()?;
                let latest = versions.into_iter().next()?;
                if current_vid.as_deref() == Some(latest.id.as_str()) {
                    return None;
                }
                Some(ModUpdateEntry {
                    filename,
                    project_id: pid,
                    current_version_id: current_vid,
                    latest_version_id: latest.id,
                    latest_version_number: latest.version_number,
                })
            }
        })
        .buffer_unordered(6)
        .collect()
        .await;

    Ok(results.into_iter().flatten().collect())
}

pub async fn get_project_details(
    client: &Client,
    project_id: &str,
) -> Result<ModrinthProjectDetails, String> {
    let url = format!("https://api.modrinth.com/v2/project/{project_id}");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки страницы проекта: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Modrinth API вернул HTTP {}", resp.status()));
    }
    resp.json::<ModrinthProjectDetails>()
        .await
        .map_err(|e| format!("Ошибка разбора данных проекта: {e}"))
}

pub async fn get_project_versions(
    client: &Client,
    project_id: &str,
    project_type: &str,
    mc_version: &str,
    loader: &LoaderType,
) -> Result<Vec<ModrinthVersionInfo>, String> {
    let loader_str = match loader {
        LoaderType::Vanilla => "",
        LoaderType::Fabric => "fabric",
        LoaderType::Forge => "forge",
        LoaderType::NeoForge => "neoforge",
    };

    let url = if project_type == "modpack" || mc_version.trim().is_empty() {
        format!("https://api.modrinth.com/v2/project/{project_id}/version")
    } else if project_type == "mod" && !loader_str.is_empty() {
        format!(
            r#"https://api.modrinth.com/v2/project/{}/version?loaders=["{}"]&game_versions=["{}"]"#,
            project_id, loader_str, mc_version
        )
    } else {
        format!(
            r#"https://api.modrinth.com/v2/project/{}/version?game_versions=["{}"]"#,
            project_id, mc_version
        )
    };

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки версий: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Modrinth API вернул HTTP {}", resp.status()));
    }

    let raw_versions: Vec<VbFullVersion> = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора списка версий: {e}"))?;

    let mut out = Vec::new();
    for v in raw_versions {
        if let Some(f) = v.files.iter().find(|f| f.primary).or_else(|| v.files.first()) {
            out.push(ModrinthVersionInfo {
                id: v.id,
                name: v.name,
                version_number: v.version_number,
                version_type: if v.version_type.is_empty() {
                    "release".to_string()
                } else {
                    v.version_type
                },
                date_published: v.date_published,
                downloads: v.downloads,
                game_versions: v.game_versions,
                loaders: v.loaders,
                filename: f.filename.clone(),
                size_bytes: f.size,
            });
        }
    }
    Ok(out)
}

// --- Оптимизированный SHA-1 кэш и метаданные Modrinth ---

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct CachedModrinthMeta {
    found: bool,
    project_id: Option<String>,
    title: Option<String>,
    icon_url: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct FileStatSha1 {
    size: u64,
    mtime_ms: u128,
    sha1: String,
}

#[derive(Debug, serde::Deserialize)]
struct MrVersionFileResp {
    project_id: String,
}

#[derive(Debug, serde::Deserialize)]
struct MrProjectResp {
    id: String,
    title: String,
    icon_url: Option<String>,
}

static STAT_CACHE: OnceLock<RwLock<Option<HashMap<String, FileStatSha1>>>> = OnceLock::new();
static MR_META_CACHE: OnceLock<RwLock<Option<HashMap<String, CachedModrinthMeta>>>> =
    OnceLock::new();

fn file_sig(path: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let size = meta.len();
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    Some((size, mtime_ms))
}

fn ensure_stat_cache_loaded() -> &'static RwLock<Option<HashMap<String, FileStatSha1>>> {
    let lock = STAT_CACHE.get_or_init(|| RwLock::new(None));
    {
        if let Ok(guard) = lock.read() {
            if guard.is_some() {
                return lock;
            }
        }
    }
    let path = base_dir().join("modrinth_file_sha1_cache.json");
    let loaded: HashMap<String, FileStatSha1> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    if let Ok(mut guard) = lock.write() {
        if guard.is_none() {
            *guard = Some(loaded);
        }
    }
    lock
}

fn ensure_mr_cache_loaded() -> &'static RwLock<Option<HashMap<String, CachedModrinthMeta>>> {
    let lock = MR_META_CACHE.get_or_init(|| RwLock::new(None));
    {
        if let Ok(guard) = lock.read() {
            if guard.is_some() {
                return lock;
            }
        }
    }
    let path = base_dir().join("modrinth_hash_cache.json");
    let loaded: HashMap<String, CachedModrinthMeta> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    if let Ok(mut guard) = lock.write() {
        if guard.is_none() {
            *guard = Some(loaded);
        }
    }
    lock
}

async fn persist_stat_cache(updates: Vec<(String, FileStatSha1)>) {
    if updates.is_empty() {
        return;
    }
    let Ok(lock) = tokio::task::spawn_blocking(ensure_stat_cache_loaded).await else {
        return;
    };
    let json_bytes = {
        let Ok(mut guard) = lock.write() else {
            return;
        };
        let map = guard.get_or_insert_with(HashMap::new);
        for (k, v) in updates {
            map.insert(k, v);
        }
        serde_json::to_vec(map).ok()
    };
    if let Some(bytes) = json_bytes {
        let path = base_dir().join("modrinth_file_sha1_cache.json");
        let _ = atomic_write_bytes(&path, &bytes).await;
    }
}

async fn persist_mr_cache(updates: Vec<(String, CachedModrinthMeta)>) {
    if updates.is_empty() {
        return;
    }
    let Ok(lock) = tokio::task::spawn_blocking(ensure_mr_cache_loaded).await else {
        return;
    };
    let json_bytes = {
        let Ok(mut guard) = lock.write() else {
            return;
        };
        let map = guard.get_or_insert_with(HashMap::new);
        for (k, v) in updates {
            map.insert(k, v);
        }
        serde_json::to_vec(map).ok()
    };
    if let Some(bytes) = json_bytes {
        let path = base_dir().join("modrinth_hash_cache.json");
        let _ = atomic_write_bytes(&path, &bytes).await;
    }
}

fn compute_sha1_sync_streaming(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

type Sha1Split = (Vec<(String, String)>, Vec<(String, FileStatSha1)>);

fn compute_files_sha1(files: Vec<(String, PathBuf)>) -> Sha1Split {
    let lock = ensure_stat_cache_loaded();
    let mut already_known = Vec::with_capacity(files.len());
    let mut need_hash: Vec<(String, PathBuf, String, u64, u128)> = Vec::new();

    {
        let guard = lock.read().ok();
        let stat_map = guard.as_ref().and_then(|g| g.as_ref());
        for (fname, path) in files {
            if let Some((size, mtime_ms)) = file_sig(&path) {
                let pkey = path.to_string_lossy().to_string();
                if let Some(entry) = stat_map.and_then(|m| m.get(&pkey)) {
                    if entry.size == size && entry.mtime_ms == mtime_ms {
                        already_known.push((fname, entry.sha1.clone()));
                        continue;
                    }
                }
                need_hash.push((fname, path, pkey, size, mtime_ms));
            }
        }
    }

    let mut new_stat_entries = Vec::new();
    if !need_hash.is_empty() {
        let idx = std::sync::atomic::AtomicUsize::new(0);
        let workers = std::thread::available_parallelism()
            .map(|n| n.get().min(6))
            .unwrap_or(4)
            .min(need_hash.len());
        let results_lock = std::sync::Mutex::new((
            Vec::with_capacity(need_hash.len()),
            Vec::with_capacity(need_hash.len()),
        ));

        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| loop {
                    let i = idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= need_hash.len() {
                        break;
                    }
                    let (ref fname, ref path, ref pkey, size, mtime_ms) = need_hash[i];
                    if let Some(sha1) = compute_sha1_sync_streaming(path) {
                        let mut g = results_lock.lock().unwrap_or_else(|e| e.into_inner());
                        g.0.push((fname.clone(), sha1.clone()));
                        g.1.push((
                            pkey.clone(),
                            FileStatSha1 {
                                size,
                                mtime_ms,
                                sha1,
                            },
                        ));
                    }
                });
            }
        });

        let (fresh_pairs, updates) =
            results_lock.into_inner().unwrap_or_else(|e| e.into_inner());
        already_known.extend(fresh_pairs);
        new_stat_entries = updates;
    }

    (already_known, new_stat_entries)
}

async fn resolve_modrinth_hashes(
    files: Vec<(String, PathBuf)>,
    allow_network: bool,
    ext_client: Option<&Client>,
) -> (HashMap<String, CachedModrinthMeta>, bool) {
    let mut result = HashMap::new();
    if files.is_empty() {
        return (result, false);
    }

    let (hashed, new_stat_entries) =
        tokio::task::spawn_blocking(move || compute_files_sha1(files))
            .await
            .unwrap_or_default();

    persist_stat_cache(new_stat_entries).await;

    if hashed.is_empty() {
        return (result, false);
    }

    let mr_lock = tokio::task::spawn_blocking(ensure_mr_cache_loaded)
        .await
        .ok();

    let mut missing_hashes: Vec<String> = Vec::new();
    if let Some(lock) = mr_lock {
        if let Ok(guard) = lock.read() {
            if let Some(ref map) = *guard {
                for (_, sha1) in &hashed {
                    if !map.contains_key(sha1) && !missing_hashes.contains(sha1) {
                        missing_hashes.push(sha1.clone());
                    }
                }
            }
        }
    }

    let mut fetched_new_found = false;
    if allow_network && !missing_hashes.is_empty() {
        let owned_client = if ext_client.is_none() {
            Client::builder()
                .user_agent(crate::utils::USER_AGENT)
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .ok()
        } else {
            None
        };

        if let Some(client) = ext_client.or(owned_client.as_ref()) {
            let mut new_updates: Vec<(String, CachedModrinthMeta)> = Vec::new();

            for batch in missing_hashes.chunks(100) {
                let body = serde_json::json!({
                    "hashes": batch,
                    "algorithm": "sha1"
                });
                let resp = client
                    .post("https://api.modrinth.com/v2/version_files")
                    .json(&body)
                    .send()
                    .await;

                if let Ok(r) = resp {
                    if r.status().is_success() {
                        if let Ok(found_map) = r.json::<HashMap<String, MrVersionFileResp>>().await {
                            let mut project_ids: Vec<String> = Vec::new();
                            for v in found_map.values() {
                                if !project_ids.contains(&v.project_id) {
                                    project_ids.push(v.project_id.clone());
                                }
                            }

                            let mut projects_by_id: HashMap<String, MrProjectResp> = HashMap::new();
                            if !project_ids.is_empty() {
                                if let Ok(ids_json) = serde_json::to_string(&project_ids) {
                                    if let Ok(pr) = client
                                        .get("https://api.modrinth.com/v2/projects")
                                        .query(&[("ids", ids_json)])
                                        .send()
                                        .await
                                    {
                                        if pr.status().is_success() {
                                            if let Ok(plist) = pr.json::<Vec<MrProjectResp>>().await {
                                                for p in plist {
                                                    projects_by_id.insert(p.id.clone(), p);
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            for h in batch {
                                let meta = if let Some(ver_info) = found_map.get(h) {
                                    if let Some(proj) = projects_by_id.get(&ver_info.project_id) {
                                        fetched_new_found = true;
                                        CachedModrinthMeta {
                                            found: true,
                                            project_id: Some(proj.id.clone()),
                                            title: Some(proj.title.clone()),
                                            icon_url: proj.icon_url.clone(),
                                        }
                                    } else {
                                        CachedModrinthMeta {
                                            found: false,
                                            project_id: None,
                                            title: None,
                                            icon_url: None,
                                        }
                                    }
                                } else {
                                    CachedModrinthMeta {
                                        found: false,
                                        project_id: None,
                                        title: None,
                                        icon_url: None,
                                    }
                                };
                                new_updates.push((h.clone(), meta));
                            }
                        }
                    }
                }
            }

            persist_mr_cache(new_updates).await;
        }
    }

    if let Some(lock) = mr_lock {
        if let Ok(guard) = lock.read() {
            if let Some(ref map) = *guard {
                for (fname, sha1) in hashed {
                    if let Some(meta) = map.get(&sha1) {
                        if meta.found {
                            result.insert(fname, meta.clone());
                        }
                    }
                }
            }
        }
    }

    (result, fetched_new_found)
}

async fn enrich_content_items(
    profile_id: &str,
    category: &str,
    items: &mut [ContentItem],
    allow_network: bool,
    client: Option<&Client>,
) {
    if items.is_empty() || category == "world" {
        return;
    }
    let dir = base_dir()
        .join("instances")
        .join(profile_id)
        .join(category_folder(category));
    let files: Vec<(String, PathBuf)> = items
        .iter()
        .map(|it| (it.filename.clone(), dir.join(&it.filename)))
        .collect();

    let (resolved, _) = resolve_modrinth_hashes(files, allow_network, client).await;
    for item in items.iter_mut() {
        if let Some(meta) = resolved.get(&item.filename) {
            if let Some(ref t) = meta.title {
                item.name = t.clone();
                item.title = Some(t.clone());
            }
            item.icon_url = meta.icon_url.clone();
            item.project_id = meta.project_id.clone();
        }
    }
}

pub async fn sync_profile_modrinth_metadata(
    client: &Client,
    profile_id: &str,
    category: Option<&str>,
) -> bool {
    let cats: Vec<&str> = match category {
        Some(c) if c != "world" => vec![c],
        Some(_) => return false,
        None => vec!["mod", "shader", "resourcepack"],
    };

    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for cat in cats {
        let dir = base_dir()
            .join("instances")
            .join(profile_id)
            .join(category_folder(cat));
        if let Ok(mut entries) = fs::read_dir(&dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                if entry.file_type().await.map(|ft| ft.is_file()).unwrap_or(false) {
                    let path = entry.path();
                    let fname = entry.file_name().to_string_lossy().to_string();
                    files.push((fname, path));
                }
            }
        }
    }

    let (_, fetched_new) = resolve_modrinth_hashes(files, true, Some(client)).await;
    fetched_new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_fabric_mod_json() {
        let raw = r#"{"schemaVersion": 1, "id": "sodium", "name": "Sodium"}"#;
        assert_eq!(
            parse_fabric_mod_json(raw),
            Some(("sodium".to_string(), "Sodium".to_string()))
        );
    }

    #[test]
    fn test_parse_toml_mod_ids() {
        let raw = r#"
modLoader="javafml"
[[mods]]
modId="create"
displayName="Create"
[[mods]]
modId="flywheel"
"#;
        let ids = parse_toml_mod_ids(raw);
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0].0, "create");
        assert_eq!(ids[0].1, "Create");
        assert_eq!(ids[1].0, "flywheel");
    }

    #[test]
    fn test_scan_duplicate_mods_in_dir() {
        let dir = std::env::temp_dir().join(format!("vb_modscan_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["sodium-1.jar", "sodium-2.jar"] {
            let f = std::fs::File::create(dir.join(name)).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("fabric.mod.json", opts).unwrap();
            use std::io::Write;
            z.write_all(br#"{"id":"sodium","name":"Sodium"}"#).unwrap();
            z.finish().unwrap();
        }
        let warnings = scan_mods_dir_sync(&dir, &LoaderType::Fabric);
        assert!(warnings.iter().any(|w| w.code == "duplicate_mod_id"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_multiloader_jar_not_self_duplicated_or_mismatched() {
        let dir = std::env::temp_dir().join(format!("vb_multiloader_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = std::fs::File::create(dir.join("BadOptimizations-2.2.1.jar")).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        use std::io::Write;
        z.start_file("fabric.mod.json", opts).unwrap();
        z.write_all(br#"{"id":"badoptimizations","name":"BadOptimizations"}"#)
            .unwrap();
        z.start_file("META-INF/neoforge.mods.toml", opts).unwrap();
        z.write_all(b"[[mods]]\nmodId=\"badoptimizations\"\n")
            .unwrap();
        z.start_file("META-INF/mods.toml", opts).unwrap();
        z.write_all(b"[[mods]]\nmodId=\"badoptimizations\"\n")
            .unwrap();
        z.finish().unwrap();

        let warnings = scan_mods_dir_sync(&dir, &LoaderType::NeoForge);
        assert!(
            warnings.is_empty(),
            "Expected no warnings for multi-loader jar, got: {warnings:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_unofficial_neoforge_port_with_placeholders_not_flagged_as_fabric() {
        let dir = std::env::temp_dir().join(format!("vb_voxy_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = std::fs::File::create(dir.join("voxy-neoforge-port.jar")).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        use std::io::Write;
        z.start_file("fabric.mod.json", opts).unwrap();
        z.write_all(br#"{"id":"voxy","name":"Voxy"}"#).unwrap();
        z.start_file("META-INF/neoforge.mods.toml", opts).unwrap();
        z.write_all(b"[[mods]]\nmodId=\"${mod_id}\"\n").unwrap();
        z.finish().unwrap();

        let warnings = scan_mods_dir_sync(&dir, &LoaderType::NeoForge);
        assert!(
            warnings.is_empty(),
            "Expected no mismatch warning for unofficial port with neoforge.mods.toml, got: {warnings:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_pick_latest_screenshot_data_url() {
        let dir = std::env::temp_dir().join(format!("vb_shots_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("readme.txt"), b"ignore me").unwrap();
        std::fs::write(dir.join("empty.png"), b"").unwrap();
        std::fs::write(dir.join("shot_a.png"), b"\x89PNG\r\n\x1a\nold").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("shot_b.png"), b"\x89PNG\r\n\x1a\nnew").unwrap();

        let data_url = pick_latest_screenshot_data_url(&dir).expect("should find latest png");
        assert!(data_url.starts_with("data:image/png;base64,"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
