use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LoaderType {
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstanceSettings {
    #[serde(default)]
    pub ram_mb: Option<u32>,
    #[serde(default)]
    pub jvm_args: Option<String>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fullscreen: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderType,
    pub loader_version: Option<String>,
    pub icon: String,
    #[serde(default)]
    pub modrinth_project_id: Option<String>,
    #[serde(default)]
    pub modrinth_version_id: Option<String>,
    #[serde(default)]
    pub modrinth_version_number: Option<String>,
    #[serde(default)]
    pub instance_settings: Option<InstanceSettings>,
    #[serde(default)]
    pub managed_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AccountType {
    Offline,
    ElyBy,
    Microsoft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub client_token: Option<String>,
    pub account_type: AccountType,
    pub skin_url: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub ms_client_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MsDeviceCodeInfo {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub client_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherSettings {
    pub ram_mb: u32,
    pub width: u32,
    pub height: u32,
    pub close_on_launch: bool,
    #[serde(default)]
    pub fullscreen: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            ram_mb: 4096,
            width: 1280,
            height: 720,
            close_on_launch: false,
            fullscreen: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherState {
    pub profiles: Vec<GameProfile>,
    pub active_profile_id: String,
    pub accounts: Vec<Account>,
    pub active_account_id: String,
    pub settings: LauncherSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentItem {
    pub filename: String,
    pub name: String,
    pub category: String,
    pub enabled: bool,
    pub size_kb: u64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub last_modified_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDetails {
    pub profile: GameProfile,
    pub instance_path: String,
    pub total_size_mb: f64,
    pub mods: Vec<ContentItem>,
    pub shaders: Vec<ContentItem>,
    pub resourcepacks: Vec<ContentItem>,
    pub worlds: Vec<ContentItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub author: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchProgress {
    pub stage: String,
    pub percent: u8,
    pub detail: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModrinthGalleryItem {
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModrinthProjectDetails {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub body: String,
    pub downloads: u64,
    pub followers: u64,
    pub icon_url: Option<String>,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub client_side: String,
    #[serde(default)]
    pub server_side: String,
    #[serde(default)]
    pub gallery: Vec<ModrinthGalleryItem>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModrinthVersionInfo {
    pub id: String,
    pub name: String,
    pub version_number: String,
    pub version_type: String,
    pub date_published: String,
    pub downloads: u64,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub filename: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModpackUpdateInfo {
    pub has_update: bool,
    pub current_version_id: Option<String>,
    pub current_version_number: Option<String>,
    pub latest_version_id: String,
    pub latest_name: String,
    pub latest_version_number: String,
    pub changelog: String,
    pub mc_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldBackupInfo {
    pub filename: String,
    pub world_name: String,
    pub created_ms: u64,
    pub size_kb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModConflictWarning {
    pub severity: String,
    pub code: String,
    pub title: String,
    pub detail: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashDiagnosis {
    pub summary: String,
    pub cause_code: String,
    pub advice: String,
    pub suspects: Vec<String>,
    pub crash_report_path: Option<String>,
    pub log_excerpt: String,
    #[serde(default)]
    pub is_silent_crash: bool,
    #[serde(default)]
    pub free_disk_mb: Option<u64>,
    #[serde(default)]
    pub compact_report: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameExitPayload {
    pub profile_id: String,
    pub exit_code: Option<i32>,
    pub crashed: bool,
    pub was_stopped: bool,
    pub diagnosis: Option<CrashDiagnosis>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McVersionEntry {
    pub id: String,
    pub version_type: String,
    pub release_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoaderVersionEntry {
    pub version: String,
    pub stable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ProviderSource {
    Modrinth,
    CurseForge,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRef {
    pub provider: ProviderSource,
    pub project_id: String,
    pub slug: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedProjectHit {
    pub canonical_key: String,
    pub title: String,
    pub slug: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub project_type: String,
    pub sources: Vec<ProviderRef>,
    pub primary_provider: ProviderSource,
    pub primary_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedProjectDetails {
    pub provider: ProviderSource,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub body: String,
    pub downloads: u64,
    pub followers: u64,
    pub icon_url: Option<String>,
    pub project_type: String,
    pub categories: Vec<String>,
    pub client_side: String,
    pub server_side: String,
    pub gallery: Vec<ModrinthGalleryItem>,
    pub web_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedDependency {
    pub provider: ProviderSource,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedVersionInfo {
    pub provider: ProviderSource,
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    pub version_type: String,
    pub date_published: String,
    pub downloads: u64,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub filename: String,
    pub size_bytes: u64,
    pub download_url: Option<String>,
    pub manual_download: bool,
    pub file_page_url: Option<String>,
    pub dependencies: Vec<UnifiedDependency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum InstallOutcome {
    Installed {
        filename: String,
    },
    ManualBrowserDownload {
        project_url: String,
        file_page_url: String,
        filename: String,
        project_title: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadsDetectedPayload {
    pub filename: String,
    pub full_path: String,
    pub expected_filename: Option<String>,
    pub profile_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityReport {
    pub ok: bool,
    pub checked_files: usize,
    pub repaired_files: usize,
    pub corrupted_mods: Vec<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileTelemetry {
    pub profile_id: String,
    pub mods_count: usize,
    pub enabled_mods_count: usize,
    pub shaders_count: usize,
    pub resourcepacks_count: usize,
    pub worlds_count: usize,
    pub disk_size_bytes: u64,
    pub java_major: u8,
    pub java_ready: bool,
    pub java_source: String,
    pub ram_mb: u32,
    pub ram_is_custom: bool,
    pub conflicts_count: usize,
    pub has_conflict_errors: bool,
    pub latest_screenshot_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageInfo {
    pub instances_path: String,
    pub cache_size_mb: f64,
    pub total_size_mb: f64,
    pub instances_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileLogResult {
    pub source: String,
    pub filename: Option<String>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModUpdateEntry {
    pub filename: String,
    pub project_id: String,
    pub current_version_id: Option<String>,
    pub latest_version_id: String,
    pub latest_version_number: String,
}
