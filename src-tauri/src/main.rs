#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod crash;
mod java;
mod minecraft;
mod modrinth;
mod models;
mod providers;
mod utils;

use auth::{
    authenticate_elyby, complete_ms_device_code, create_offline_account,
    ensure_authlib_injector, refresh_microsoft_account, start_ms_device_code,
};
use crash::CrashContext;
use java::{ensure_java, required_java_major_from_json};
use minecraft::{
    fetch_loader_versions, fetch_mc_versions, fetch_vanilla_json, prepare_minecraft,
    verify_and_repair_profile,
};
use models::{
    Account, AccountType, CrashDiagnosis, DownloadsDetectedPayload, GameExitPayload, GameProfile,
    InstallOutcome, InstanceSettings, IntegrityReport, LauncherSettings, LauncherState, LoaderType,
    LoaderVersionEntry, McVersionEntry, ModConflictWarning, ModpackUpdateInfo, ModrinthHit,
    MsDeviceCodeInfo, ProfileDetails, ProviderSource, UnifiedProjectDetails, UnifiedProjectHit,
    UnifiedVersionInfo, WorldBackupInfo,
};
use std::path::Path;
use modrinth::{
    backup_world, check_modpack_update, delete_content_item, export_mrpack,
    get_profile_details_data, import_curseforge_zip, import_mrpack_file, install_local_file,
    install_modrinth_modpack, install_project, link_modpack_modrinth, list_world_backups,
    resolve_mod_conflict, restore_world_backup, scan_profile_conflicts, search_projects,
    toggle_content_item, update_modpack,
};
use providers::{
    get_provider_project, get_provider_versions, install_provider_content, search_unified,
    CurseForgeProvider, SearchParams,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::fs;
use tokio::io::BufReader;
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot, Mutex};
use utils::{
    atomic_write_bytes, base_dir, cleanup_stale_part_files, configure_no_window, http_client,
    is_safe_http_url, launch_trace, read_lossy_line, reset_launch_trace, sanitize_single_segment,
    split_jvm_args, CancelToken,
};
use uuid::Uuid;

struct RunningProcess {
    pid: Option<u32>,
    stop_tx: Option<oneshot::Sender<()>>,
    stopped_by_user: Arc<AtomicBool>,
}

struct PendingDownloadWatch {
    profile_id: String,
    expected_filename: String,
    created_at: Instant,
}

struct AppState {
    client: reqwest::Client,
    state: Mutex<LauncherState>,
    curseforge_api_key: Mutex<Option<String>>,
    running_instances: Mutex<HashMap<String, RunningProcess>>,
    launch_token: Mutex<Option<CancelToken>>,
    mrpack_token: Mutex<Option<CancelToken>>,
    ms_auth_cancel: Arc<AtomicBool>,
    last_log_tail: Mutex<VecDeque<String>>,
    pending_watches: Mutex<Vec<PendingDownloadWatch>>,
    watcher_active: AtomicBool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct AccountSecret {
    access_token: String,
    client_token: Option<String>,
    refresh_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CredentialsFile {
    #[serde(default)]
    accounts: HashMap<String, AccountSecret>,
    #[serde(default)]
    curseforge_api_key: Option<String>,
}

fn state_path() -> PathBuf {
    base_dir().join("launcher_state.json")
}

fn credentials_path() -> PathBuf {
    base_dir().join("credentials.json")
}

async fn save_state_to_disk(mut st: LauncherState, curseforge_api_key: Option<String>) {
    let mut accounts: HashMap<String, AccountSecret> = HashMap::new();
    for acc in &mut st.accounts {
        if acc.account_type != AccountType::Offline {
            accounts.insert(
                acc.id.clone(),
                AccountSecret {
                    access_token: std::mem::take(&mut acc.access_token),
                    client_token: acc.client_token.take(),
                    refresh_token: acc.refresh_token.take(),
                },
            );
        }
    }

    let creds = CredentialsFile {
        accounts,
        curseforge_api_key,
    };

    if let Ok(creds_bytes) = serde_json::to_vec_pretty(&creds) {
        let cpath = credentials_path();
        if atomic_write_bytes(&cpath, &creds_bytes).await.is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&cpath, std::fs::Permissions::from_mode(0o600)).await;
            }
        }
    }

    if let Ok(state_bytes) = serde_json::to_vec_pretty(&st) {
        let _ = atomic_write_bytes(&state_path(), &state_bytes).await;
    }
}

impl AppState {
    async fn save_snapshot(&self, st: LauncherState) {
        let cf_key = self.curseforge_api_key.lock().await.clone();
        save_state_to_disk(st, cf_key).await;
    }
}

fn load_initial_state() -> (LauncherState, Option<String>) {
    let mut st = if let Ok(raw) = std::fs::read_to_string(state_path()) {
        serde_json::from_str::<LauncherState>(&raw).unwrap_or_else(|_| default_state())
    } else {
        default_state()
    };

    let creds: CredentialsFile = std::fs::read_to_string(credentials_path())
        .ok()
        .and_then(|raw| {
            serde_json::from_str::<CredentialsFile>(&raw)
                .ok()
                .filter(|c| !c.accounts.is_empty() || c.curseforge_api_key.is_some())
                .or_else(|| {
                    serde_json::from_str::<HashMap<String, AccountSecret>>(&raw)
                        .ok()
                        .map(|accounts| CredentialsFile {
                            accounts,
                            curseforge_api_key: None,
                        })
                })
        })
        .unwrap_or_default();

    let mut seen_ids = HashSet::new();
    for acc in &mut st.accounts {
        if acc.id.trim().is_empty() || !seen_ids.insert(acc.id.clone()) {
            acc.id = Uuid::new_v4().to_string();
            seen_ids.insert(acc.id.clone());
        }
        if let Some(sec) = creds.accounts.get(&acc.id) {
            if !sec.access_token.is_empty() {
                acc.access_token = sec.access_token.clone();
            }
            if sec.client_token.is_some() {
                acc.client_token = sec.client_token.clone();
            }
            if sec.refresh_token.is_some() {
                acc.refresh_token = sec.refresh_token.clone();
            }
        }
    }
    (st, creds.curseforge_api_key)
}

fn upsert_account(st: &mut LauncherState, acc: Account) {
    if let Some(existing) = st
        .accounts
        .iter_mut()
        .find(|a| a.account_type == acc.account_type && a.username.eq_ignore_ascii_case(&acc.username))
    {
        let kept_id = existing.id.clone();
        *existing = acc;
        existing.id = kept_id.clone();
        st.active_account_id = kept_id;
    } else {
        st.active_account_id = acc.id.clone();
        st.accounts.push(acc);
    }
}

fn default_state() -> LauncherState {
    let default_profile = GameProfile {
        id: "fabric-1-21-4".to_string(),
        name: "Void Fabric 1.21.4".to_string(),
        mc_version: "1.21.4".to_string(),
        loader: LoaderType::Fabric,
        loader_version: None,
        icon: "void".to_string(),
        modrinth_project_id: None,
        modrinth_version_id: None,
        modrinth_version_number: None,
        instance_settings: None,
        managed_files: Vec::new(),
    };
    let vanilla_profile = GameProfile {
        id: "vanilla-1-21-4".to_string(),
        name: "Чистая Vanilla 1.21.4".to_string(),
        mc_version: "1.21.4".to_string(),
        loader: LoaderType::Vanilla,
        loader_version: None,
        icon: "cube".to_string(),
        modrinth_project_id: None,
        modrinth_version_id: None,
        modrinth_version_number: None,
        instance_settings: None,
        managed_files: Vec::new(),
    };
    let acc = create_offline_account("Player");
    let acc_id = acc.id.clone();

    LauncherState {
        profiles: vec![default_profile, vanilla_profile],
        active_profile_id: "fabric-1-21-4".to_string(),
        accounts: vec![acc],
        active_account_id: acc_id,
        settings: LauncherSettings::default(),
    }
}

#[tauri::command]
async fn get_state(state: State<'_, Arc<AppState>>) -> Result<LauncherState, String> {
    Ok(state.state.lock().await.clone())
}

#[tauri::command]
async fn select_profile(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<LauncherState, String> {
    let snapshot = {
        let mut st = state.state.lock().await;
        st.active_profile_id = profile_id;
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

const OPTION_FILES: &[&str] = &["options.txt", "optionsof.txt", "optionsshaders.txt"];

async fn copy_profile_options(source_profile_id: &str, target_profile_id: &str) -> Result<(), String> {
    if source_profile_id == target_profile_id {
        return Ok(());
    }
    let src_dir = base_dir().join("instances").join(source_profile_id);
    let dst_dir = base_dir().join("instances").join(target_profile_id);

    if !fs::try_exists(src_dir.join("options.txt"))
        .await
        .unwrap_or(false)
    {
        return Err("В выбранной сборке не найден файл options.txt".to_string());
    }

    fs::create_dir_all(&dst_dir)
        .await
        .map_err(|e| format!("Не удалось создать папку новой сборки: {e}"))?;

    for file in OPTION_FILES {
        let src_file = src_dir.join(file);
        if fs::try_exists(&src_file).await.unwrap_or(false) {
            let dst_file = dst_dir.join(file);
            fs::copy(&src_file, &dst_file)
                .await
                .map_err(|e| format!("Ошибка копирования {file}: {e}"))?;
        }
    }
    Ok(())
}

#[tauri::command]
async fn get_profiles_with_options(state: State<'_, Arc<AppState>>) -> Result<Vec<String>, String> {
    let profile_ids: Vec<String> = {
        let st = state.state.lock().await;
        st.profiles.iter().map(|p| p.id.clone()).collect()
    };
    let instances_dir = base_dir().join("instances");
    let mut with_options = Vec::new();
    for id in profile_ids {
        if fs::try_exists(instances_dir.join(&id).join("options.txt"))
            .await
            .unwrap_or(false)
        {
            with_options.push(id);
        }
    }
    Ok(with_options)
}

#[tauri::command]
async fn create_profile(
    state: State<'_, Arc<AppState>>,
    name: String,
    mc_version: String,
    loader: LoaderType,
    loader_version: Option<String>,
    copy_options_from: Option<String>,
) -> Result<LauncherState, String> {
    let id = Uuid::new_v4().to_string();
    if let Some(src_id) = copy_options_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        copy_profile_options(src_id, &id).await?;
    }

    let snapshot = {
        let mut st = state.state.lock().await;
        let profile = GameProfile {
            id: id.clone(),
            name,
            mc_version,
            loader,
            loader_version: loader_version.filter(|s| !s.trim().is_empty()),
            icon: "layers".to_string(),
            modrinth_project_id: None,
            modrinth_version_id: None,
            modrinth_version_number: None,
            instance_settings: None,
            managed_files: Vec::new(),
        };
        st.profiles.push(profile);
        st.active_profile_id = id;
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn update_profile_settings(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    instance_settings: InstanceSettings,
) -> Result<LauncherState, String> {
    let snapshot = {
        let mut st = state.state.lock().await;
        let prof = st
            .profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or("Сборка не найдена")?;
        prof.instance_settings = Some(instance_settings);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn delete_profile(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<LauncherState, String> {
    let safe_id = sanitize_single_segment(&profile_id)?.to_string();
    let inst_dir = base_dir().join("instances").join(&safe_id);
    if fs::try_exists(&inst_dir).await.unwrap_or(false) {
        fs::remove_dir_all(&inst_dir)
            .await
            .map_err(|e| format!("Ошибка удаления папки сборки: {e}"))?;
    }

    let snapshot = {
        let mut st = state.state.lock().await;
        st.profiles.retain(|p| p.id != profile_id);
        if st.profiles.is_empty() {
            st.profiles.push(GameProfile {
                id: "vanilla-1-21-4".to_string(),
                name: "Чистая Vanilla 1.21.4".to_string(),
                mc_version: "1.21.4".to_string(),
                loader: LoaderType::Vanilla,
                loader_version: None,
                icon: "cube".to_string(),
                modrinth_project_id: None,
                modrinth_version_id: None,
                modrinth_version_number: None,
                instance_settings: None,
                managed_files: Vec::new(),
            });
        }
        if st.active_profile_id == profile_id
            || !st.profiles.iter().any(|p| p.id == st.active_profile_id)
        {
            st.active_profile_id = st.profiles[0].id.clone();
        }
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn inspect_profile(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<ProfileDetails, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Сборка не найдена")?
    };
    Ok(get_profile_details_data(profile).await)
}

#[tauri::command]
async fn toggle_profile_item(
    profile_id: String,
    category: String,
    filename: String,
) -> Result<String, String> {
    toggle_content_item(&profile_id, &category, &filename).await
}

#[tauri::command]
async fn delete_profile_item(
    profile_id: String,
    category: String,
    filename: String,
) -> Result<(), String> {
    delete_content_item(&profile_id, &category, &filename).await
}

#[tauri::command]
async fn install_local_file_cmd(
    profile_id: String,
    path: String,
    category: Option<String>,
) -> Result<String, String> {
    install_local_file(&profile_id, std::path::Path::new(&path), category.as_deref()).await
}

#[tauri::command]
async fn open_profile_folder(profile_id: String, subfolder: Option<String>) -> Result<(), String> {
    let safe_id = sanitize_single_segment(&profile_id)?;
    let mut dir = base_dir().join("instances").join(safe_id);
    if let Some(sub) = subfolder.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        const ALLOWED: &[&str] = &[
            "mods",
            "shaderpacks",
            "resourcepacks",
            "saves",
            "screenshots",
            "logs",
            "crash-reports",
        ];
        if !ALLOWED.contains(&sub) {
            return Err("Недопустимая подпапка профиля".to_string());
        }
        dir = dir.join(sub);
    }
    fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    let opener = "explorer";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let opener = "xdg-open";

    std::process::Command::new(opener)
        .arg(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Не удалось открыть папку: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    if !is_safe_http_url(&url) {
        return Err("Разрешены только безопасные HTTP/HTTPS ссылки".to_string());
    }
    #[cfg(target_os = "windows")]
    let opener = "explorer";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let opener = "xdg-open";

    std::process::Command::new(opener)
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Не удалось открыть ссылку: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn start_microsoft_auth(
    state: State<'_, Arc<AppState>>,
    custom_client_id: Option<String>,
) -> Result<MsDeviceCodeInfo, String> {
    state.ms_auth_cancel.store(false, Ordering::Relaxed);
    start_ms_device_code(&state.client, custom_client_id).await
}

#[tauri::command]
async fn finish_microsoft_auth(
    state: State<'_, Arc<AppState>>,
    device_code: String,
    client_id: String,
    interval: u64,
) -> Result<LauncherState, String> {
    let cancel_flag = Arc::clone(&state.ms_auth_cancel);
    let acc =
        complete_ms_device_code(&state.client, &device_code, &client_id, interval, cancel_flag)
            .await?;
    let snapshot = {
        let mut st = state.state.lock().await;
        upsert_account(&mut st, acc);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn cancel_microsoft_auth(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.ms_auth_cancel.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
async fn refresh_account(
    state: State<'_, Arc<AppState>>,
    account_id: String,
) -> Result<LauncherState, String> {
    let target = {
        let st = state.state.lock().await;
        st.accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or("Аккаунт не найден")?
    };

    if target.account_type == AccountType::ElyBy {
        let (resolved_url, _) = auth::fetch_elyby_skin_info(&state.client, &target.username).await;
        let snapshot = {
            let mut st = state.state.lock().await;
            if let Some(slot) = st.accounts.iter_mut().find(|a| a.id == account_id) {
                if let Some(u) = resolved_url {
                    slot.skin_url = Some(u);
                }
            }
            st.clone()
        };
        state.save_snapshot(snapshot.clone()).await;
        return Ok(snapshot);
    }

    if target.account_type != AccountType::Microsoft {
        return Err("Обновление токена доступно только для аккаунтов Microsoft и Ely.by".into());
    }

    let refreshed = refresh_microsoft_account(&state.client, &target).await?;
    let snapshot = {
        let mut st = state.state.lock().await;
        if let Some(slot) = st.accounts.iter_mut().find(|a| a.id == account_id) {
            *slot = refreshed;
        }
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn delete_account(
    state: State<'_, Arc<AppState>>,
    account_id: String,
) -> Result<LauncherState, String> {
    let snapshot = {
        let mut st = state.state.lock().await;
        st.accounts.retain(|a| a.id != account_id);
        if st.accounts.is_empty() {
            st.active_account_id.clear();
        } else if st.active_account_id == account_id
            || !st.accounts.iter().any(|a| a.id == st.active_account_id)
        {
            st.active_account_id = st.accounts[0].id.clone();
        }
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn login_elyby(
    state: State<'_, Arc<AppState>>,
    login: String,
    password: String,
) -> Result<LauncherState, String> {
    let acc = authenticate_elyby(&state.client, &login, &password).await?;
    let snapshot = {
        let mut st = state.state.lock().await;
        upsert_account(&mut st, acc);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn login_offline(
    state: State<'_, Arc<AppState>>,
    username: String,
) -> Result<LauncherState, String> {
    let acc = create_offline_account(&username);
    let snapshot = {
        let mut st = state.state.lock().await;
        upsert_account(&mut st, acc);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn select_account(
    state: State<'_, Arc<AppState>>,
    account_id: String,
) -> Result<LauncherState, String> {
    let snapshot = {
        let mut st = state.state.lock().await;
        st.active_account_id = account_id;
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn update_settings(
    state: State<'_, Arc<AppState>>,
    settings: LauncherSettings,
) -> Result<LauncherState, String> {
    let snapshot = {
        let mut st = state.state.lock().await;
        st.settings = settings;
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn search_modrinth(
    state: State<'_, Arc<AppState>>,
    query: String,
    project_type: String,
    mc_version: String,
    loader: LoaderType,
    offset: Option<u32>,
    index: Option<String>,
    category: Option<String>,
    environment: Option<String>,
) -> Result<Vec<ModrinthHit>, String> {
    search_projects(
        &state.client,
        &query,
        &project_type,
        &mc_version,
        &loader,
        offset,
        index.as_deref(),
        category.as_deref(),
        environment.as_deref(),
    )
    .await
}

#[tauri::command]
async fn install_modrinth_project(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    project_id: String,
    project_type: String,
) -> Result<String, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Профиль не найден")?
    };
    install_project(&state.client, &profile, &project_id, &project_type).await
}

#[tauri::command]
async fn install_modrinth_modpack_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    project_id: String,
    version_id: Option<String>,
) -> Result<LauncherState, String> {
    let token = CancelToken::new();
    *state.mrpack_token.lock().await = Some(token.clone());
    let res = install_modrinth_modpack(
        &app,
        &state.client,
        &project_id,
        version_id.as_deref(),
        &token,
    )
    .await;
    *state.mrpack_token.lock().await = None;
    let new_profile = res?;

    let snapshot = {
        let mut st = state.state.lock().await;
        st.active_profile_id = new_profile.id.clone();
        st.profiles.push(new_profile);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn install_curseforge_modpack_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    project_id: String,
    version_id: Option<String>,
) -> Result<LauncherState, String> {
    let token = CancelToken::new();
    *state.mrpack_token.lock().await = Some(token.clone());
    let cf_key = state.curseforge_api_key.lock().await.clone();

    let zip_res = Box::pin(providers::download_curseforge_modpack_zip(
        &state.client,
        cf_key,
        &project_id,
        version_id.as_deref(),
        &token,
    ))
    .await;

    let res = match zip_res {
        Ok(zip_path) => {
            let imp = Box::pin(import_curseforge_zip(&app, &state.client, &zip_path, &token)).await;
            let _ = fs::remove_file(&zip_path).await;
            imp
        }
        Err(e) => Err(e),
    };
    *state.mrpack_token.lock().await = None;
    let new_profile = res?;

    let snapshot = {
        let mut st = state.state.lock().await;
        st.active_profile_id = new_profile.id.clone();
        st.profiles.push(new_profile);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn link_modpack_modrinth_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    slug_or_url: String,
) -> Result<LauncherState, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Сборка не найдена")?
    };
    let updated = link_modpack_modrinth(&state.client, profile, &slug_or_url).await?;
    let snapshot = {
        let mut st = state.state.lock().await;
        if let Some(slot) = st.profiles.iter_mut().find(|p| p.id == profile_id) {
            *slot = updated;
        }
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn check_modpack_update_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<ModpackUpdateInfo, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Сборка не найдена")?
    };
    check_modpack_update(&state.client, &profile).await
}

#[tauri::command]
async fn update_modpack_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<LauncherState, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Сборка не найдена")?
    };
    let token = CancelToken::new();
    *state.mrpack_token.lock().await = Some(token.clone());
    let res = update_modpack(&app, &state.client, profile, &token).await;
    *state.mrpack_token.lock().await = None;
    let updated = res?;

    let snapshot = {
        let mut st = state.state.lock().await;
        if let Some(slot) = st.profiles.iter_mut().find(|p| p.id == profile_id) {
            *slot = updated;
        }
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn import_mrpack(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
    copy_options_from: Option<String>,
) -> Result<LauncherState, String> {
    let token = CancelToken::new();
    *state.mrpack_token.lock().await = Some(token.clone());
    let res = import_mrpack_file(&app, &state.client, std::path::Path::new(&path), &token).await;
    *state.mrpack_token.lock().await = None;
    let new_profile = res?;

    if let Some(src_id) = copy_options_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        copy_profile_options(src_id, &new_profile.id).await?;
    }
    let snapshot = {
        let mut st = state.state.lock().await;
        st.active_profile_id = new_profile.id.clone();
        st.profiles.push(new_profile);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn import_curseforge_zip_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
    copy_options_from: Option<String>,
) -> Result<LauncherState, String> {
    let token = CancelToken::new();
    *state.mrpack_token.lock().await = Some(token.clone());
    let res =
        import_curseforge_zip(&app, &state.client, std::path::Path::new(&path), &token).await;
    *state.mrpack_token.lock().await = None;
    let new_profile = res?;

    if let Some(src_id) = copy_options_from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        copy_profile_options(src_id, &new_profile.id).await?;
    }
    let snapshot = {
        let mut st = state.state.lock().await;
        st.active_profile_id = new_profile.id.clone();
        st.profiles.push(new_profile);
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn export_mrpack_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    output_path: String,
) -> Result<String, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Сборка не найдена")?
    };
    export_mrpack(&profile, std::path::Path::new(&output_path)).await
}

#[tauri::command]
async fn scan_profile_conflicts_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<ModConflictWarning>, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Сборка не найдена")?
    };
    Ok(scan_profile_conflicts(&profile).await)
}

#[tauri::command]
async fn list_world_backups_cmd(profile_id: String) -> Result<Vec<WorldBackupInfo>, String> {
    Ok(list_world_backups(&profile_id).await)
}

#[tauri::command]
async fn backup_world_cmd(
    profile_id: String,
    world_name: String,
) -> Result<WorldBackupInfo, String> {
    backup_world(&profile_id, &world_name).await
}

#[tauri::command]
async fn restore_world_backup_cmd(
    profile_id: String,
    backup_filename: String,
) -> Result<String, String> {
    restore_world_backup(&profile_id, &backup_filename).await
}

#[tauri::command]
async fn resolve_profile_modrinth_meta(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    category: Option<String>,
) -> Result<bool, String> {
    Ok(crate::modrinth::sync_profile_modrinth_metadata(
        &state.client,
        &profile_id,
        category.as_deref(),
    )
    .await)
}

#[tauri::command]
async fn get_mc_versions(state: State<'_, Arc<AppState>>) -> Result<Vec<McVersionEntry>, String> {
    fetch_mc_versions(&state.client).await
}

#[tauri::command]
async fn get_loader_versions(
    state: State<'_, Arc<AppState>>,
    loader: LoaderType,
    mc_version: String,
) -> Result<Vec<LoaderVersionEntry>, String> {
    fetch_loader_versions(&state.client, &loader, &mc_version).await
}

#[tauri::command]
async fn upload_crash_log(
    state: State<'_, Arc<AppState>>,
    raw_log: String,
) -> Result<String, String> {
    let (username, access_token) = {
        let st = state.state.lock().await;
        st.accounts
            .iter()
            .find(|a| a.id == st.active_account_id)
            .map(|a| (a.username.clone(), a.access_token.clone()))
            .unwrap_or_else(|| ("Player".to_string(), "0".to_string()))
    };
    let clean = crash::redact_sensitive_log(&raw_log, &username, &access_token);
    crash::upload_log_to_mclogs(&state.client, &clean).await
}

fn truncate_log_line(mut s: String, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s;
    }
    let mut idx = max_bytes;
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    s.truncate(idx);
    s.push_str("… [truncated]");
    s
}

#[tauri::command]
async fn launch_game(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    reset_launch_trace();
    launch_trace("launch_game: start");
    let (profile, mut account, settings) = {
        let st = state.state.lock().await;
        let prof = st
            .profiles
            .iter()
            .find(|p| p.id == st.active_profile_id)
            .cloned()
            .ok_or("Активный профиль не выбран")?;
        let acc = st
            .accounts
            .iter()
            .find(|a| a.id == st.active_account_id)
            .cloned()
            .unwrap_or_else(|| create_offline_account("Player"));
        (prof, acc, st.settings.clone())
    };
    launch_trace(&format!(
        "launch_game: profile={} loader={:?} mc={} account_type={:?} ram_mb={} close_on_launch={}",
        profile.id, profile.loader, profile.mc_version, account.account_type, settings.ram_mb, settings.close_on_launch
    ));

    {
        let running = state.running_instances.lock().await;
        if running.contains_key(&profile.id) {
            return Err(format!("Сборка «{}» уже запущена!", profile.name));
        }
    }

    let token = CancelToken::new();
    *state.launch_token.lock().await = Some(token.clone());
    state.last_log_tail.lock().await.clear();

    if account.account_type == AccountType::Microsoft && account.refresh_token.is_some() {
        let _ = app.emit(
            "game-log",
            "[Void Launcher] Проверка и обновление сессии Microsoft...",
        );
        match refresh_microsoft_account(&state.client, &account).await {
            Ok(refreshed) => {
                account = refreshed.clone();
                let snapshot = {
                    let mut st = state.state.lock().await;
                    if let Some(slot) = st.accounts.iter_mut().find(|a| a.id == account.id) {
                        *slot = refreshed;
                    }
                    st.clone()
                };
                state.save_snapshot(snapshot).await;
            }
            Err(e) => {
                let msg = format!(
                    "Не удалось обновить сессию Microsoft ({e}). Повторите вход в менеджере аккаунтов или выберите Offline-профиль."
                );
                let _ = app.emit("game-log", format!("[Void Launcher] [ОШИБКА] {msg}"));
                return Err(msg);
            }
        }
    }

    let _ = app.emit(
        "game-log",
        format!(
            "[Void Launcher] Подготовка сборки: {} (MC {})",
            profile.name, profile.mc_version
        ),
    );

    launch_trace("launch_game: before fetch_vanilla_json");
    let vanilla_json =
        Box::pin(fetch_vanilla_json(&state.client, &profile.mc_version, &token)).await?;
    launch_trace("launch_game: after fetch_vanilla_json");
    let java_major = required_java_major_from_json(&vanilla_json, &profile.mc_version);
    let custom_java = profile
        .instance_settings
        .as_ref()
        .and_then(|s| s.java_path.as_deref());

    let _ = app.emit(
        "game-log",
        format!("[Void Launcher] Проверка Java {java_major} (Adoptium Temurin)..."),
    );
    launch_trace(&format!("launch_game: before ensure_java (major={java_major})"));
    let java_bin =
        Box::pin(ensure_java(&app, &state.client, java_major, custom_java, &token)).await?;
    launch_trace(&format!("launch_game: after ensure_java ({})", java_bin.display()));

    launch_trace("launch_game: before prepare_minecraft");
    let prep = Box::pin(prepare_minecraft(
        &app,
        &state.client,
        &profile,
        &vanilla_json,
        &java_bin,
        &token,
    ))
    .await?;
    launch_trace("launch_game: after prepare_minecraft");

    let game_dir = base_dir().join("instances").join(&profile.id);
    fs::create_dir_all(&game_dir)
        .await
        .map_err(|e| e.to_string())?;

    let sep = if cfg!(target_os = "windows") {
        ";"
    } else {
        ":"
    };
    let cp_str = prep
        .classpath
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(sep);

    let inst_cfg = profile.instance_settings.as_ref();
    let ram_mb = inst_cfg.and_then(|s| s.ram_mb).unwrap_or(settings.ram_mb);
    let win_w = inst_cfg.and_then(|s| s.width).unwrap_or(settings.width);
    let win_h = inst_cfg.and_then(|s| s.height).unwrap_or(settings.height);
    let fullscreen = inst_cfg.and_then(|s| s.fullscreen).unwrap_or(settings.fullscreen);

    let mut cmd = Command::new(&java_bin);
    configure_no_window(&mut cmd);
    cmd.current_dir(&game_dir);
    #[cfg(target_os = "windows")]
    {
        cmd.arg("-Dfile.encoding=UTF-8");
        cmd.arg("-Dstdout.encoding=UTF-8");
        cmd.arg("-Dstderr.encoding=UTF-8");
    }
    cmd.arg(format!("-Xmx{ram_mb}M"));
    cmd.arg("-Xms512M");

    if let Some(extra_jvm) = inst_cfg.and_then(|s| s.jvm_args.as_deref()) {
        for flag in split_jvm_args(extra_jvm) {
            cmd.arg(flag);
        }
    }

    let user_type_str = match account.account_type {
        AccountType::Microsoft => {
            let _ = app.emit(
                "game-log",
                format!(
                    "[Void Launcher] Лицензионная сессия Microsoft: {}",
                    account.username
                ),
            );
            "msa"
        }
        AccountType::ElyBy => {
            launch_trace("launch_game: before ensure_authlib_injector");
            let injector = Box::pin(ensure_authlib_injector(&state.client)).await?;
            launch_trace(&format!("launch_game: after ensure_authlib_injector ({})", injector.display()));
            cmd.arg(format!("-javaagent:{}=ely.by", injector.to_string_lossy()));
            let _ = app.emit(
                "game-log",
                "[Void Launcher] Подключён authlib-injector для Ely.by",
            );
            "mojang"
        }
        AccountType::Offline => "mojang",
    };

    let replace_vars = |s: &str| -> String {
        s.replace("${auth_player_name}", &account.username)
            .replace("${version_name}", &profile.mc_version)
            .replace("${game_directory}", &game_dir.to_string_lossy())
            .replace("${assets_root}", &base_dir().join("assets").to_string_lossy())
            .replace("${assets_index_name}", &prep.asset_index)
            .replace("${auth_uuid}", &account.uuid)
            .replace("${auth_access_token}", &account.access_token)
            .replace("${user_type}", user_type_str)
            .replace("${version_type}", "VoidLauncher")
            .replace("${natives_directory}", &prep.natives_dir.to_string_lossy())
            .replace("${launcher_name}", "VoidLauncher")
            .replace("${launcher_version}", env!("CARGO_PKG_VERSION"))
            .replace("${classpath}", &cp_str)
            .replace("${library_directory}", &base_dir().join("libraries").to_string_lossy())
            .replace("${classpath_separator}", sep)
    };

    for arg in &prep.jvm_args {
        cmd.arg(replace_vars(arg));
    }

    cmd.arg(&prep.main_class);

    for arg in &prep.game_args {
        cmd.arg(replace_vars(arg));
    }
    cmd.arg("--width").arg(win_w.to_string());
    cmd.arg("--height").arg(win_h.to_string());
    if fullscreen {
        cmd.arg("--fullscreen");
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if token.is_cancelled() {
        return Err("Запуск отменён пользователем".to_string());
    }

    launch_trace(&format!(
        "launch_game: before cmd.spawn() (classpath_entries={})",
        prep.classpath.len()
    ));
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить JVM: {e}"))?;
    launch_trace(&format!("launch_game: after cmd.spawn() (pid={:?})", child.id()));

    let (log_tx, mut log_rx) = mpsc::channel::<String>(2048);

    if let Some(stdout) = child.stdout.take() {
        let tx = log_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            let mut raw_buf = Vec::with_capacity(512);
            while let Ok(Some(line)) = read_lossy_line(&mut reader, &mut raw_buf).await {
                let _ = tx.try_send(truncate_log_line(line, 2048));
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let tx = log_tx.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr);
            let mut raw_buf = Vec::with_capacity(512);
            while let Ok(Some(line)) = read_lossy_line(&mut reader, &mut raw_buf).await {
                let _ = tx.try_send(truncate_log_line(format!("[STDERR] {line}"), 2048));
            }
        });
    }
    drop(log_tx);

    let app_log = app.clone();
    let state_log = Arc::clone(state.inner());
    tokio::spawn(async move {
        let mut buf: Vec<String> = Vec::with_capacity(128);
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(120));
        loop {
            tokio::select! {
                maybe_line = log_rx.recv() => {
                    match maybe_line {
                        Some(line) => {
                            {
                                let mut tail = state_log.last_log_tail.lock().await;
                                if tail.len() >= 250 {
                                    tail.pop_front();
                                }
                                tail.push_back(line.clone());
                            }
                            buf.push(line);
                            if buf.len() >= 128 {
                                let batch = std::mem::replace(&mut buf, Vec::with_capacity(128));
                                let _ = app_log.emit("game-log-batch", batch);
                            }
                        }
                        None => {
                            if !buf.is_empty() {
                                let _ = app_log.emit("game-log-batch", std::mem::take(&mut buf));
                            }
                            break;
                        }
                    }
                }
                _ = interval.tick() => {
                    if !buf.is_empty() {
                        let batch = std::mem::replace(&mut buf, Vec::with_capacity(128));
                        let _ = app_log.emit("game-log-batch", batch);
                    }
                }
            }
        }
    });

    let pid = child.id();
    let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
    let stopped_by_user = Arc::new(AtomicBool::new(false));
    {
        let mut running = state.running_instances.lock().await;
        running.insert(
            profile.id.clone(),
            RunningProcess {
                pid,
                stop_tx: Some(stop_tx),
                stopped_by_user: Arc::clone(&stopped_by_user),
            },
        );
    }

    if settings.close_on_launch {
        launch_trace("launch_game: hiding main window (close_on_launch=true)");
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
    }

    let state_clone = Arc::clone(state.inner());
    let app_exit = app.clone();
    let profile_id_exit = profile.id.clone();
    let game_dir_exit = game_dir.clone();
    let restore_window = settings.close_on_launch;
    let crash_ctx = CrashContext {
        profile_name: profile.name.clone(),
        mc_version: profile.mc_version.clone(),
        loader: format!("{:?}", profile.loader).to_lowercase(),
        ram_mb,
        java_major,
    };
    let crash_user = account.username.clone();
    let crash_tok = account.access_token.clone();

    tokio::spawn(async move {
        let exit_status = tokio::select! {
            res = child.wait() => res.ok(),
            _ = &mut stop_rx => {
                #[cfg(unix)]
                {
                    if let Some(p) = pid {
                        let _ = tokio::process::Command::new("kill")
                            .args(["-TERM", &p.to_string()])
                            .status()
                            .await;
                    }
                    match tokio::time::timeout(std::time::Duration::from_secs(6), child.wait()).await {
                        Ok(res) => res.ok(),
                        Err(_) => {
                            let _ = child.kill().await;
                            child.wait().await.ok()
                        }
                    }
                }
                #[cfg(windows)]
                {
                    let graceful_sent = if let Some(p) = pid {
                        let mut tk = tokio::process::Command::new("taskkill");
                        configure_no_window(&mut tk);
                        tk.args(["/PID", &p.to_string(), "/T"])
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status()
                            .await
                            .map(|s| s.success())
                            .unwrap_or(false)
                    } else {
                        false
                    };

                    let wait_timeout = if graceful_sent {
                        std::time::Duration::from_secs(4)
                    } else {
                        std::time::Duration::from_millis(200)
                    };

                    match tokio::time::timeout(wait_timeout, child.wait()).await {
                        Ok(res) => res.ok(),
                        Err(_) => {
                            if let Some(p) = pid {
                                let mut tk_force = tokio::process::Command::new("taskkill");
                                configure_no_window(&mut tk_force);
                                let _ = tk_force
                                    .args(["/F", "/T", "/PID", &p.to_string()])
                                    .stdin(Stdio::null())
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .status()
                                    .await;
                            }
                            let _ = child.kill().await;
                            child.wait().await.ok()
                        }
                    }
                }
            }
        };

        state_clone.running_instances.lock().await.remove(&profile_id_exit);
        *state_clone.launch_token.lock().await = None;

        if restore_window {
            if let Some(win) = app_exit.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }

        let exit_code = exit_status.and_then(|s| s.code());
        let was_stopped = stopped_by_user.load(Ordering::Relaxed);
        let crashed = !was_stopped && exit_code != Some(0);
        launch_trace(&format!(
            "launch_game: child exited (exit_code={exit_code:?}, was_stopped={was_stopped}, crashed={crashed})"
        ));

        let _ = app_exit.emit(
            "game-log",
            format!(
                "[Void Launcher] Процесс игры завершился (код: {})",
                exit_code.map(|c| c.to_string()).unwrap_or_else(|| "signal".to_string())
            ),
        );

        let diagnosis = if crashed {
            let tail: Vec<String> = state_clone.last_log_tail.lock().await.iter().cloned().collect();
            Some(
                crash::analyze_crash(
                    &game_dir_exit,
                    &tail,
                    exit_code,
                    crash_ctx,
                    &crash_user,
                    &crash_tok,
                )
                .await,
            )
        } else {
            None
        };

        let _ = app_exit.emit(
            "game-exited",
            GameExitPayload {
                profile_id: profile_id_exit,
                exit_code,
                crashed,
                was_stopped,
                diagnosis,
            },
        );
    });

    let _ = app.emit("game-started", true);
    launch_trace("launch_game: returning Ok(())");
    Ok(())
}

#[tauri::command]
async fn stop_game(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if let Some(tok) = state.launch_token.lock().await.take() {
        tok.cancel();
    }
    let active_id = state.state.lock().await.active_profile_id.clone();
    let mut running = state.running_instances.lock().await;
    let target_key = if running.contains_key(&active_id) {
        Some(active_id)
    } else {
        running.keys().next().cloned()
    };
    if let Some(proc_info) = target_key.and_then(|k| running.get_mut(&k)) {
        proc_info.stopped_by_user.store(true, Ordering::Relaxed);
        if let Some(tx) = proc_info.stop_tx.take() {
            let _ = tx.send(());
        } else if let Some(pid) = proc_info.pid {
            #[cfg(windows)]
            {
                let mut tk = tokio::process::Command::new("taskkill");
                configure_no_window(&mut tk);
                let _ = tk
                    .args(["/F", "/T", "/PID", &pid.to_string()])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await;
            }
            #[cfg(unix)]
            let _ = tokio::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status()
                .await;
        }
    }
    Ok(())
}

#[tauri::command]
async fn get_modrinth_project(
    state: State<'_, Arc<AppState>>,
    project_id: String,
) -> Result<crate::models::ModrinthProjectDetails, String> {
    crate::modrinth::get_project_details(&state.client, &project_id).await
}

#[tauri::command]
async fn get_modrinth_versions(
    state: State<'_, Arc<AppState>>,
    project_id: String,
    project_type: String,
    mc_version: String,
    loader: LoaderType,
) -> Result<Vec<crate::models::ModrinthVersionInfo>, String> {
    crate::modrinth::get_project_versions(&state.client, &project_id, &project_type, &mc_version, &loader).await
}

#[tauri::command]
async fn install_modrinth_version(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    version_id: String,
    project_type: String,
) -> Result<String, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Профиль не найден")?
    };
    crate::modrinth::install_specific_version(&state.client, &profile, &version_id, &project_type).await
}

#[tauri::command]
async fn cancel_mrpack_install(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    utils::mrpack_cancel_emit();
    if let Some(tok) = state.mrpack_token.lock().await.take() {
        tok.cancel();
    }
    Ok(())
}

fn spawn_downloads_watcher(app: AppHandle, state: Arc<AppState>) {
    if state.watcher_active.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let Some(dl_dir) = dirs::download_dir() else {
            state.watcher_active.store(false, Ordering::SeqCst);
            return;
        };
        let mut seen_files: HashSet<String> = HashSet::new();
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let watches_empty = {
                let mut watches = state.pending_watches.lock().await;
                watches.retain(|w| w.created_at.elapsed() < Duration::from_secs(600));
                watches.is_empty()
            };
            if watches_empty {
                state.watcher_active.store(false, Ordering::SeqCst);
                break;
            }

            let watches_snapshot: Vec<(String, String)> = {
                let watches = state.pending_watches.lock().await;
                watches
                    .iter()
                    .map(|w| (w.profile_id.clone(), w.expected_filename.clone()))
                    .collect()
            };

            if let Ok(mut entries) = fs::read_dir(&dl_dir).await {
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let p = entry.path();
                    if !fs::metadata(&p).await.map(|m| m.is_file()).unwrap_or(false) {
                        continue;
                    }
                    let fname = entry.file_name().to_string_lossy().to_string();
                    let lower = fname.to_lowercase();
                    if !lower.ends_with(".jar")
                        || lower.ends_with(".part")
                        || lower.ends_with(".crdownload")
                        || lower.ends_with(".tmp")
                    {
                        continue;
                    }
                    if !seen_files.insert(fname.clone()) {
                        continue;
                    }
                    for (pid, expected) in &watches_snapshot {
                        let exp_stem = expected
                            .trim_end_matches(".jar")
                            .split(['-', '_'])
                            .next()
                            .unwrap_or("")
                            .to_lowercase();
                        if fname.eq_ignore_ascii_case(expected)
                            || (!exp_stem.is_empty() && lower.contains(&exp_stem))
                        {
                            let _ = app.emit(
                                "downloads-jar-detected",
                                DownloadsDetectedPayload {
                                    filename: fname.clone(),
                                    full_path: p.to_string_lossy().to_string(),
                                    expected_filename: Some(expected.clone()),
                                    profile_id: pid.clone(),
                                },
                            );
                            break;
                        }
                    }
                }
            }
        }
    });
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn search_unified_cmd(
    state: State<'_, Arc<AppState>>,
    query: String,
    project_type: String,
    mc_version: String,
    loader: LoaderType,
    provider_filter: String,
    offset: Option<u32>,
    index: Option<String>,
    category: Option<String>,
    environment: Option<String>,
) -> Result<Vec<UnifiedProjectHit>, String> {
    let cf_key = state.curseforge_api_key.lock().await.clone();
    let params = SearchParams {
        query: &query,
        project_type: &project_type,
        mc_version: &mc_version,
        loader: &loader,
        offset,
        index: index.as_deref(),
        category: category.as_deref(),
        environment: environment.as_deref(),
    };
    search_unified(&state.client, cf_key, &provider_filter, &params).await
}

#[tauri::command]
async fn get_provider_project_cmd(
    state: State<'_, Arc<AppState>>,
    provider: ProviderSource,
    project_id: String,
) -> Result<UnifiedProjectDetails, String> {
    let cf_key = state.curseforge_api_key.lock().await.clone();
    get_provider_project(&state.client, cf_key, &provider, &project_id).await
}

#[tauri::command]
async fn get_provider_versions_cmd(
    state: State<'_, Arc<AppState>>,
    provider: ProviderSource,
    project_id: String,
    project_type: String,
    mc_version: String,
    loader: LoaderType,
) -> Result<Vec<UnifiedVersionInfo>, String> {
    let cf_key = state.curseforge_api_key.lock().await.clone();
    get_provider_versions(
        &state.client,
        cf_key,
        &provider,
        &project_id,
        &project_type,
        &mc_version,
        &loader,
    )
    .await
}

#[tauri::command]
async fn install_provider_content_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    provider: ProviderSource,
    profile_id: String,
    project_id: String,
    version_id: Option<String>,
    project_type: String,
) -> Result<InstallOutcome, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Профиль не найден")?
    };
    let cf_key = state.curseforge_api_key.lock().await.clone();
    let outcome = install_provider_content(
        &state.client,
        cf_key,
        &provider,
        &profile,
        &project_id,
        version_id.as_deref(),
        &project_type,
    )
    .await?;

    if let InstallOutcome::ManualBrowserDownload { ref filename, .. } = outcome {
        {
            let mut watches = state.pending_watches.lock().await;
            watches.push(PendingDownloadWatch {
                profile_id: profile.id.clone(),
                expected_filename: filename.clone(),
                created_at: Instant::now(),
            });
        }
        spawn_downloads_watcher(app, Arc::clone(state.inner()));
    }

    Ok(outcome)
}

#[tauri::command]
async fn move_downloaded_mod_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    source_path: String,
) -> Result<String, String> {
    let safe_id = sanitize_single_segment(&profile_id)?;
    let src = PathBuf::from(&source_path);
    let installed = install_local_file(safe_id, &src, Some("mod")).await?;
    let _ = fs::remove_file(&src).await;
    let fname = installed.trim_start_matches("mod:").to_string();
    let mut watches = state.pending_watches.lock().await;
    watches.retain(|w| !w.expected_filename.eq_ignore_ascii_case(&fname));
    Ok(fname)
}

#[tauri::command]
async fn get_curseforge_key_status_cmd(state: State<'_, Arc<AppState>>) -> Result<bool, String> {
    let stored = state.curseforge_api_key.lock().await.clone();
    let cf = CurseForgeProvider { api_key: stored };
    Ok(cf.resolve_key().is_some())
}

#[tauri::command]
async fn set_curseforge_api_key_cmd(
    state: State<'_, Arc<AppState>>,
    api_key: String,
) -> Result<bool, String> {
    let trimmed = api_key.trim().to_string();
    {
        let mut guard = state.curseforge_api_key.lock().await;
        *guard = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
    }
    let snapshot = state.state.lock().await.clone();
    state.save_snapshot(snapshot).await;
    let stored = state.curseforge_api_key.lock().await.clone();
    Ok(CurseForgeProvider { api_key: stored }.resolve_key().is_some())
}

#[tauri::command]
async fn resolve_mod_conflict_cmd(
    profile_id: String,
    action: String,
    filename: String,
) -> Result<String, String> {
    resolve_mod_conflict(&profile_id, &action, &filename).await
}

#[tauri::command]
async fn get_profile_telemetry_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<models::ProfileTelemetry, String> {
    let safe_id = sanitize_single_segment(&profile_id)?;
    let (profile, settings) = {
        let guard = state.state.lock().await;
        let prof = guard
            .profiles
            .iter()
            .find(|p| p.id == safe_id)
            .cloned()
            .ok_or_else(|| "Профиль не найден".to_string())?;
        (prof, guard.settings.clone())
    };
    Ok(modrinth::get_profile_telemetry(&profile, &settings).await)
}

#[tauri::command]
async fn verify_and_repair_profile_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<IntegrityReport, String> {
    let profile = {
        let st = state.state.lock().await;
        st.profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or("Сборка не найдена")?
    };
    let token = CancelToken::new();
    verify_and_repair_profile(&app, &state.client, &profile, &token).await
}

fn dir_size_sync(dir: &Path) -> u64 {
    if !dir.is_dir() {
        return 0;
    }
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(curr) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&curr) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn collect_part_files_size_and_optionally_remove(root: &Path, remove: bool) -> u64 {
    if !root.is_dir() {
        return 0;
    }
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(curr) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&curr) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.contains(".part.") {
                    if let Ok(meta) = entry.metadata() {
                        total = total.saturating_add(meta.len());
                    }
                    if remove {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }
    }
    total
}

fn clear_cache_in_dir(root: &Path) -> u64 {
    let mut freed = 0u64;
    let cache_dir = root.join("cache");
    if cache_dir.is_dir() {
        freed = freed.saturating_add(dir_size_sync(&cache_dir));
        let _ = std::fs::remove_dir_all(&cache_dir);
    }
    let meta_cache = root.join("meta_cache.json");
    if meta_cache.is_file() {
        if let Ok(m) = std::fs::metadata(&meta_cache) {
            freed = freed.saturating_add(m.len());
        }
        let _ = std::fs::remove_file(&meta_cache);
    }
    freed = freed.saturating_add(collect_part_files_size_and_optionally_remove(
        &root.join("runtime"),
        true,
    ));
    freed = freed.saturating_add(collect_part_files_size_and_optionally_remove(
        &root.join("assets"),
        true,
    ));
    freed
}

#[tauri::command]
async fn get_storage_info_cmd(state: State<'_, Arc<AppState>>) -> Result<models::StorageInfo, String> {
    let instances_count = {
        let guard = state.state.lock().await;
        guard.profiles.len()
    };
    let root = base_dir();
    let instances_path = root.join("instances").to_string_lossy().to_string();
    let info = tokio::task::spawn_blocking(move || {
        let cache_bytes = dir_size_sync(&root.join("cache"))
            + std::fs::metadata(root.join("meta_cache.json"))
                .map(|m| m.len())
                .unwrap_or(0)
            + collect_part_files_size_and_optionally_remove(&root.join("runtime"), false)
            + collect_part_files_size_and_optionally_remove(&root.join("assets"), false);
        let total_bytes = dir_size_sync(&root);
        models::StorageInfo {
            instances_path,
            cache_size_mb: (cache_bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0,
            total_size_mb: (total_bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0,
            instances_count,
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(info)
}

#[tauri::command]
async fn clear_launcher_cache_cmd() -> Result<f64, String> {
    let root = base_dir();
    let freed_bytes = tokio::task::spawn_blocking(move || clear_cache_in_dir(&root))
        .await
        .map_err(|e| e.to_string())?;
    Ok((freed_bytes as f64 / (1024.0 * 1024.0) * 100.0).round() / 100.0)
}

#[tauri::command]
async fn open_instances_root_cmd() -> Result<(), String> {
    let dir = base_dir().join("instances");
    fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    let opener = "explorer";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let opener = "xdg-open";

    std::process::Command::new(opener)
        .arg(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Не удалось открыть папку: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn read_profile_log_cmd(
    profile_id: String,
    source: String,
) -> Result<models::ProfileLogResult, String> {
    let safe_id = sanitize_single_segment(&profile_id)?;
    let inst_dir = base_dir().join("instances").join(safe_id);
    let src = source.trim().to_ascii_lowercase();
    tokio::task::spawn_blocking(move || match src.as_str() {
        "latest" => {
            let log_path = inst_dir.join("logs").join("latest.log");
            if !log_path.is_file() {
                return Ok(models::ProfileLogResult {
                    source: "latest".to_string(),
                    filename: None,
                    content: "[Void Launcher] Файл logs/latest.log ещё не создан.".to_string(),
                });
            }
            let raw = std::fs::read_to_string(&log_path)
                .map_err(|e| format!("Ошибка чтения latest.log: {e}"))?;
            let lines: Vec<&str> = raw.lines().collect();
            let start = lines.len().saturating_sub(1500);
            Ok(models::ProfileLogResult {
                source: "latest".to_string(),
                filename: Some("logs/latest.log".to_string()),
                content: lines[start..].join("\n"),
            })
        }
        "crash" => {
            if let Some((path, raw)) = crash::find_latest_crash_report_any_age(&inst_dir) {
                let fname = Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string());
                let lines: Vec<&str> = raw.lines().collect();
                let start = lines.len().saturating_sub(1500);
                Ok(models::ProfileLogResult {
                    source: "crash".to_string(),
                    filename: fname,
                    content: lines[start..].join("\n"),
                })
            } else {
                Ok(models::ProfileLogResult {
                    source: "crash".to_string(),
                    filename: None,
                    content: "[Void Launcher] Отчёты о сбоях в crash-reports/ не найдены.".to_string(),
                })
            }
        }
        _ => Err("Неизвестный источник лога".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn run_crash_doctor_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<CrashDiagnosis, String> {
    let safe_id = sanitize_single_segment(&profile_id)?;
    let (profile, settings, account) = {
        let guard = state.state.lock().await;
        let prof = guard
            .profiles
            .iter()
            .find(|p| p.id == safe_id)
            .cloned()
            .ok_or_else(|| "Профиль не найден".to_string())?;
        let acc = guard
            .accounts
            .iter()
            .find(|a| a.id == guard.active_account_id)
            .cloned()
            .or_else(|| guard.accounts.first().cloned());
        (prof, guard.settings.clone(), acc)
    };
    let tail_lines: Vec<String> = {
        let tail = state.last_log_tail.lock().await;
        tail.iter().cloned().collect()
    };
    let game_dir = base_dir().join("instances").join(&profile.id);
    let ram_mb = profile
        .instance_settings
        .as_ref()
        .and_then(|s| s.ram_mb)
        .unwrap_or(settings.ram_mb);
    let ctx = crash::CrashContext {
        profile_name: profile.name.clone(),
        mc_version: profile.mc_version.clone(),
        loader: format!("{:?}", profile.loader),
        ram_mb,
        java_major: java::required_java_major(&profile.mc_version),
    };
    let username = account.as_ref().map(|a| a.username.as_str()).unwrap_or("");
    let token = account
        .as_ref()
        .map(|a| a.access_token.as_str())
        .unwrap_or("");
    Ok(crash::analyze_profile_on_demand(&game_dir, &tail_lines, ctx, username, token).await)
}

fn validate_and_encode_skin_png(bytes: &[u8]) -> Result<String, String> {
    use base64::Engine;
    const MAX_SKIN_BYTES: usize = 2 * 1024 * 1024;
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.is_empty() || bytes.len() > MAX_SKIN_BYTES {
        return Err("Файл скина должен быть PNG размером до 2 МБ".to_string());
    }
    if bytes.len() < 8 || &bytes[..8] != PNG_SIG {
        return Err("Файл не является корректным PNG изображением".to_string());
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:image/png;base64,{b64}"))
}

#[tauri::command]
async fn set_account_skin_cmd(
    state: State<'_, Arc<AppState>>,
    account_id: String,
    skin_path: Option<String>,
    skin_data_url: Option<String>,
) -> Result<LauncherState, String> {
    let resolved_url: Option<String> = if let Some(path) = skin_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let p = PathBuf::from(path);
        let url = tokio::task::spawn_blocking(move || -> Result<String, String> {
            let bytes = std::fs::read(&p).map_err(|e| format!("Не удалось прочитать файл: {e}"))?;
            validate_and_encode_skin_png(&bytes)
        })
        .await
        .map_err(|e| e.to_string())??;
        Some(url)
    } else if let Some(data_url) = skin_data_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !data_url.starts_with("data:image/png;base64,") || data_url.len() > 3 * 1024 * 1024 {
            return Err("Некорректный формат PNG data URL".to_string());
        }
        Some(data_url.to_string())
    } else {
        None
    };

    let snapshot = {
        let mut st = state.state.lock().await;
        let acc = st
            .accounts
            .iter_mut()
            .find(|a| a.id == account_id)
            .ok_or_else(|| "Аккаунт не найден".to_string())?;
        acc.skin_url = resolved_url;
        st.clone()
    };
    state.save_snapshot(snapshot.clone()).await;
    Ok(snapshot)
}

#[tauri::command]
async fn fetch_account_skin_data_url_cmd(
    state: State<'_, Arc<AppState>>,
    account_id: String,
) -> Result<Option<String>, String> {
    let acc = {
        let st = state.state.lock().await;
        st.accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or("Аккаунт не найден")?
    };

    if let Some(ref existing) = acc.skin_url {
        if existing.starts_with("data:image/") {
            return Ok(Some(existing.clone()));
        }
    }

    if acc.account_type == AccountType::ElyBy {
        let (_, data_url) = auth::fetch_elyby_skin_info(&state.client, &acc.username).await;
        if data_url.is_some() {
            return Ok(data_url);
        }
        if let Some(ref existing) = acc.skin_url {
            return Ok(auth::fetch_remote_skin_data_url(&state.client, existing).await);
        }
        return Ok(None);
    }

    if let Some(ref existing) = acc.skin_url {
        if existing.starts_with("https://") || existing.starts_with("http://") {
            return Ok(auth::fetch_remote_skin_data_url(&state.client, existing).await);
        }
    }
    Ok(None)
}

#[tauri::command]
async fn check_profile_mod_updates_cmd(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<models::ModUpdateEntry>, String> {
    let safe_id = sanitize_single_segment(&profile_id)?;
    let profile = {
        let guard = state.state.lock().await;
        guard
            .profiles
            .iter()
            .find(|p| p.id == safe_id)
            .cloned()
            .ok_or_else(|| "Профиль не найден".to_string())?
    };
    modrinth::check_profile_mod_updates(&state.client, &profile).await
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let line = format!("[Void Launcher PANIC @ {loc}] {msg}\n");
        eprintln!("{line}");
        let log_path = base_dir().join("launcher_panic.log");
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
        {
            use std::io::Write;
            let _ = f.write_all(line.as_bytes());
        }
        default_hook(info);
    }));
}

fn main() {
    install_panic_hook();
    std::thread::spawn(cleanup_stale_part_files);
    let (initial_state, initial_cf_key) = load_initial_state();

    let shared = Arc::new(AppState {
        client: http_client(),
        state: Mutex::new(initial_state),
        curseforge_api_key: Mutex::new(initial_cf_key),
        running_instances: Mutex::new(HashMap::new()),
        launch_token: Mutex::new(None),
        mrpack_token: Mutex::new(None),
        ms_auth_cancel: Arc::new(AtomicBool::new(false)),
        last_log_tail: Mutex::new(VecDeque::with_capacity(256)),
        pending_watches: Mutex::new(Vec::new()),
        watcher_active: AtomicBool::new(false),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            get_state,
            select_profile,
            get_profiles_with_options,
            create_profile,
            update_profile_settings,
            delete_profile,
            inspect_profile,
            toggle_profile_item,
            delete_profile_item,
            install_local_file_cmd,
            open_profile_folder,
            open_external_url,
            start_microsoft_auth,
            finish_microsoft_auth,
            cancel_microsoft_auth,
            refresh_account,
            delete_account,
            login_elyby,
            login_offline,
            select_account,
            update_settings,
            search_modrinth,
            search_unified_cmd,
            get_provider_project_cmd,
            get_provider_versions_cmd,
            install_provider_content_cmd,
            move_downloaded_mod_cmd,
            get_curseforge_key_status_cmd,
            set_curseforge_api_key_cmd,
            cancel_mrpack_install,
            get_modrinth_project,
            get_modrinth_versions,
            install_modrinth_version,
            install_modrinth_project,
            install_modrinth_modpack_cmd,
            install_curseforge_modpack_cmd,
            link_modpack_modrinth_cmd,
            check_modpack_update_cmd,
            update_modpack_cmd,
            import_mrpack,
            import_curseforge_zip_cmd,
            export_mrpack_cmd,
            scan_profile_conflicts_cmd,
            resolve_mod_conflict_cmd,
            get_profile_telemetry_cmd,
            verify_and_repair_profile_cmd,
            get_storage_info_cmd,
            clear_launcher_cache_cmd,
            open_instances_root_cmd,
            read_profile_log_cmd,
            run_crash_doctor_cmd,
            set_account_skin_cmd,
            fetch_account_skin_data_url_cmd,
            check_profile_mod_updates_cmd,
            list_world_backups_cmd,
            backup_world_cmd,
            restore_world_backup_cmd,
            resolve_profile_modrinth_meta,
            get_mc_versions,
            get_loader_versions,
            upload_crash_log,
            launch_game,
            stop_game
        ])
        .run(tauri::generate_context!())
        .expect("error while running Void Launcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_and_encode_skin_png() {
        assert!(validate_and_encode_skin_png(b"not-a-png").is_err());
        let valid = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
        let encoded = validate_and_encode_skin_png(valid).expect("valid png");
        assert!(encoded.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn test_clear_cache_in_dir_preserves_instances() {
        let root = std::env::temp_dir().join(format!("vb_cache_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("cache")).unwrap();
        std::fs::create_dir_all(root.join("runtime")).unwrap();
        std::fs::create_dir_all(root.join("instances").join("demo")).unwrap();
        std::fs::write(root.join("cache").join("tmp.bin"), b"12345").unwrap();
        std::fs::write(root.join("meta_cache.json"), b"{}").unwrap();
        std::fs::write(root.join("runtime").join("jdk.tar.gz.part.123"), b"part").unwrap();
        std::fs::write(root.join("instances").join("demo").join("save.dat"), b"keep").unwrap();

        let freed = clear_cache_in_dir(&root);
        assert!(freed >= 11);
        assert!(!root.join("cache").exists());
        assert!(!root.join("meta_cache.json").exists());
        assert!(!root.join("runtime").join("jdk.tar.gz.part.123").exists());
        assert!(root.join("instances").join("demo").join("save.dat").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_truncate_log_line_utf8_safe() {
        let s = "Привет мир! ".repeat(20);
        let out = truncate_log_line(s, 15);
        assert!(out.ends_with("… [truncated]"));
        assert!(std::str::from_utf8(out.as_bytes()).is_ok());
        assert_eq!(truncate_log_line("short".to_string(), 50), "short");
    }
}
