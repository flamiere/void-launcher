use crate::models::{
    GameProfile, InstallOutcome, LoaderType, ModrinthGalleryItem, ProviderRef, ProviderSource,
    UnifiedDependency, UnifiedProjectDetails, UnifiedProjectHit, UnifiedVersionInfo,
};
use crate::modrinth::{
    get_project_details as mr_get_project_details,
    get_project_versions as mr_get_project_versions, install_project as mr_install_project,
    install_specific_version as mr_install_specific_version, search_projects as mr_search_projects,
};
use crate::utils::{base_dir, download_file};
use reqwest::Client;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

pub struct SearchParams<'a> {
    pub query: &'a str,
    pub project_type: &'a str,
    pub mc_version: &'a str,
    pub loader: &'a LoaderType,
    pub offset: Option<u32>,
    pub index: Option<&'a str>,
    pub category: Option<&'a str>,
    pub environment: Option<&'a str>,
}

pub trait ModProvider {
    async fn search(
        &self,
        client: &Client,
        params: &SearchParams<'_>,
    ) -> Result<Vec<UnifiedProjectHit>, String>;

    async fn get_project(
        &self,
        client: &Client,
        project_id: &str,
    ) -> Result<UnifiedProjectDetails, String>;

    async fn get_versions(
        &self,
        client: &Client,
        project_id: &str,
        project_type: &str,
        mc_version: &str,
        loader: &LoaderType,
    ) -> Result<Vec<UnifiedVersionInfo>, String>;

    async fn install(
        &self,
        client: &Client,
        profile: &GameProfile,
        project_id: &str,
        version_id: Option<&str>,
        project_type: &str,
    ) -> Result<InstallOutcome, String>;
}

pub fn normalize_canonical_key(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub struct ModrinthProvider;

impl ModProvider for ModrinthProvider {
    async fn search(
        &self,
        client: &Client,
        params: &SearchParams<'_>,
    ) -> Result<Vec<UnifiedProjectHit>, String> {
        let hits = mr_search_projects(
            client,
            params.query,
            params.project_type,
            params.mc_version,
            params.loader,
            params.offset,
            params.index,
            params.category,
            params.environment,
        )
        .await?;

        Ok(hits
            .into_iter()
            .map(|h| {
                let web_url = format!(
                    "https://modrinth.com/{}/{}",
                    params.project_type, h.slug
                );
                let pid = h.project_id.clone();
                let slug = h.slug.clone();
                UnifiedProjectHit {
                    canonical_key: normalize_canonical_key(&h.title),
                    title: h.title,
                    slug: slug.clone(),
                    description: h.description,
                    author: h.author,
                    downloads: h.downloads,
                    icon_url: h.icon_url,
                    project_type: params.project_type.to_string(),
                    sources: vec![ProviderRef {
                        provider: ProviderSource::Modrinth,
                        project_id: pid.clone(),
                        slug,
                        url: web_url,
                    }],
                    primary_provider: ProviderSource::Modrinth,
                    primary_id: pid,
                }
            })
            .collect())
    }

    async fn get_project(
        &self,
        client: &Client,
        project_id: &str,
    ) -> Result<UnifiedProjectDetails, String> {
        let d = mr_get_project_details(client, project_id).await?;
        let web_url = format!("https://modrinth.com/{}/{}", d.project_type, d.slug);
        Ok(UnifiedProjectDetails {
            provider: ProviderSource::Modrinth,
            id: d.id,
            slug: d.slug,
            title: d.title,
            description: d.description,
            body: d.body,
            downloads: d.downloads,
            followers: d.followers,
            icon_url: d.icon_url,
            project_type: d.project_type,
            categories: d.categories,
            client_side: d.client_side,
            server_side: d.server_side,
            gallery: d.gallery,
            web_url,
        })
    }

    async fn get_versions(
        &self,
        client: &Client,
        project_id: &str,
        project_type: &str,
        mc_version: &str,
        loader: &LoaderType,
    ) -> Result<Vec<UnifiedVersionInfo>, String> {
        let vers =
            mr_get_project_versions(client, project_id, project_type, mc_version, loader).await?;
        Ok(vers
            .into_iter()
            .map(|v| UnifiedVersionInfo {
                provider: ProviderSource::Modrinth,
                id: v.id,
                project_id: project_id.to_string(),
                name: v.name,
                version_number: v.version_number,
                version_type: v.version_type,
                date_published: v.date_published,
                downloads: v.downloads,
                game_versions: v.game_versions,
                loaders: v.loaders,
                filename: v.filename,
                size_bytes: v.size_bytes,
                download_url: None,
                manual_download: false,
                file_page_url: None,
                dependencies: Vec::new(),
            })
            .collect())
    }

    async fn install(
        &self,
        client: &Client,
        profile: &GameProfile,
        project_id: &str,
        version_id: Option<&str>,
        project_type: &str,
    ) -> Result<InstallOutcome, String> {
        let filename = if let Some(vid) = version_id.filter(|s| !s.trim().is_empty()) {
            mr_install_specific_version(client, profile, vid, project_type).await?
        } else {
            mr_install_project(client, profile, project_id, project_type).await?
        };
        Ok(InstallOutcome::Installed { filename })
    }
}

// --- CurseForge Core API v1 ---

const DEFAULT_CURSEFORGE_API_KEY: &str = "$2a$10$vLPJnSAWtdu0HKMHathIsOLCKwLQsE4Z0e57q2O5grwZjU4zUogcW";

pub struct CurseForgeProvider {
    pub api_key: Option<String>,
}

impl CurseForgeProvider {
    pub fn resolve_key(&self) -> Option<String> {
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .or_else(|| {
                std::env::var("CURSEFORGE_API_KEY")
                    .or_else(|_| std::env::var("CF_API_KEY"))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| {
                option_env!("CURSEFORGE_API_KEY")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
            })
            .or_else(|| {
                let k = DEFAULT_CURSEFORGE_API_KEY.trim();
                (!k.is_empty()).then(|| k.to_string())
            })
    }

    fn project_type_from_class_id(class_id: Option<u32>) -> &'static str {
        match class_id {
            Some(4471) => "modpack",
            Some(12) => "resourcepack",
            Some(6552) => "shader",
            _ => "mod",
        }
    }

    fn cf_web_section(project_type: &str) -> &'static str {
        match project_type {
            "modpack" => "modpacks",
            "resourcepack" => "texture-packs",
            "shader" => "shaders",
            _ => "mc-mods",
        }
    }

    fn class_id(project_type: &str) -> u32 {
        match project_type {
            "modpack" => 4471,
            "resourcepack" => 12,
            "shader" => 6552,
            _ => 6,
        }
    }

    fn loader_type_id(loader: &LoaderType) -> Option<u32> {
        match loader {
            LoaderType::Forge => Some(1),
            LoaderType::Fabric => Some(4),
            LoaderType::NeoForge => Some(6),
            LoaderType::Vanilla => None,
        }
    }

    fn sort_field_id(index: Option<&str>) -> u32 {
        match index.unwrap_or("relevance") {
            "downloads" => 6,
            "updated" => 3,
            "follows" => 2,
            "newest" => 11,
            _ => 1,
        }
    }
}

#[derive(Deserialize)]
struct CfSearchResp {
    data: Vec<CfMod>,
}

#[derive(Deserialize)]
struct CfSingleModResp {
    data: CfMod,
}

#[derive(Deserialize)]
struct CfStringResp {
    data: String,
}

#[derive(Deserialize)]
struct CfFilesResp {
    data: Vec<CfFile>,
}

#[derive(Deserialize)]
struct CfSingleFileResp {
    data: CfFile,
}

#[derive(Deserialize)]
struct CfMod {
    id: u64,
    #[serde(rename = "classId", default)]
    class_id: Option<u32>,
    name: String,
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(rename = "downloadCount", default)]
    download_count: u64,
    #[serde(rename = "thumbsUpCount", default)]
    thumbs_up_count: u64,
    #[serde(default)]
    logo: Option<CfAsset>,
    #[serde(default)]
    authors: Vec<CfAuthor>,
    #[serde(default)]
    categories: Vec<CfCategory>,
    #[serde(default)]
    screenshots: Vec<CfScreenshot>,
    #[serde(default)]
    links: Option<CfLinks>,
}

#[derive(Deserialize)]
struct CfAsset {
    #[serde(rename = "thumbnailUrl", default)]
    thumbnail_url: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Deserialize)]
struct CfAuthor {
    name: String,
}

#[derive(Deserialize)]
struct CfCategory {
    name: String,
}

#[derive(Deserialize)]
struct CfScreenshot {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Deserialize)]
struct CfLinks {
    #[serde(rename = "websiteUrl", default)]
    website_url: Option<String>,
}

#[derive(Deserialize)]
struct CfFile {
    id: u64,
    #[serde(rename = "displayName", default)]
    display_name: String,
    #[serde(rename = "fileName")]
    file_name: String,
    #[serde(rename = "releaseType", default)]
    release_type: u8,
    #[serde(rename = "fileDate", default)]
    file_date: String,
    #[serde(rename = "fileLength", default)]
    file_length: u64,
    #[serde(rename = "downloadCount", default)]
    download_count: u64,
    #[serde(rename = "downloadUrl", default)]
    download_url: Option<String>,
    #[serde(rename = "gameVersions", default)]
    game_versions: Vec<String>,
    #[serde(default)]
    hashes: Vec<CfHash>,
    #[serde(default)]
    dependencies: Vec<CfDependency>,
}

#[derive(Deserialize)]
struct CfHash {
    value: String,
    algo: u8,
}

#[derive(Deserialize)]
struct CfDependency {
    #[serde(rename = "modId")]
    mod_id: u64,
    #[serde(rename = "relationType")]
    relation_type: u8,
}

fn cf_release_label(rt: u8) -> String {
    match rt {
        1 => "release".to_string(),
        2 => "beta".to_string(),
        3 => "alpha".to_string(),
        _ => "release".to_string(),
    }
}

fn cf_file_to_outcome(
    mod_info: &CfMod,
    file: &CfFile,
) -> Result<(String, Option<String>), InstallOutcome> {
    let project_url = mod_info
        .links
        .as_ref()
        .and_then(|l| l.website_url.clone())
        .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{}", mod_info.slug));

    match file.download_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(url) => {
            let sha1 = file
                .hashes
                .iter()
                .find(|h| h.algo == 1)
                .map(|h| h.value.clone());
            Ok((url.to_string(), sha1))
        }
        None => Err(InstallOutcome::ManualBrowserDownload {
            project_url: project_url.clone(),
            file_page_url: format!("{}/files/{}", project_url.trim_end_matches('/'), file.id),
            filename: file.file_name.clone(),
            project_title: mod_info.name.clone(),
        }),
    }
}

impl ModProvider for CurseForgeProvider {
    async fn search(
        &self,
        client: &Client,
        params: &SearchParams<'_>,
    ) -> Result<Vec<UnifiedProjectHit>, String> {
        let Some(key) = self.resolve_key() else {
            return Ok(Vec::new());
        };

        let mut query_pairs: Vec<(&str, String)> = vec![
            ("gameId", "432".to_string()),
            ("classId", Self::class_id(params.project_type).to_string()),
            ("pageSize", "24".to_string()),
            ("index", params.offset.unwrap_or(0).to_string()),
            ("sortField", Self::sort_field_id(params.index).to_string()),
            ("sortOrder", "desc".to_string()),
        ];
        if !params.query.trim().is_empty() {
            query_pairs.push(("searchFilter", params.query.trim().to_string()));
        }
        if !params.mc_version.trim().is_empty() {
            query_pairs.push(("gameVersion", params.mc_version.trim().to_string()));
        }
        if params.project_type == "mod" {
            if let Some(lid) = Self::loader_type_id(params.loader) {
                query_pairs.push(("modLoaderType", lid.to_string()));
            }
        }

        let resp = client
            .get("https://api.curseforge.com/v1/mods/search")
            .header("x-api-key", &key)
            .query(&query_pairs)
            .send()
            .await
            .map_err(|e| format!("Ошибка поиска CurseForge: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("CurseForge API вернул HTTP {}", resp.status()));
        }

        let data: CfSearchResp = resp.json().await.map_err(|e| e.to_string())?;
        Ok(data
            .data
            .into_iter()
            .map(|m| {
                let author = m
                    .authors
                    .first()
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| "CurseForge".to_string());
                let icon_url = m
                    .logo
                    .as_ref()
                    .and_then(|l| l.thumbnail_url.clone().or_else(|| l.url.clone()));
                let section = Self::cf_web_section(params.project_type);
                let web_url = m
                    .links
                    .as_ref()
                    .and_then(|l| l.website_url.clone())
                    .unwrap_or_else(|| {
                        format!("https://www.curseforge.com/minecraft/{section}/{}", m.slug)
                    });
                let pid = m.id.to_string();
                let slug = m.slug.clone();
                UnifiedProjectHit {
                    canonical_key: normalize_canonical_key(&m.name),
                    title: m.name,
                    slug: slug.clone(),
                    description: m.summary,
                    author,
                    downloads: m.download_count,
                    icon_url,
                    project_type: params.project_type.to_string(),
                    sources: vec![ProviderRef {
                        provider: ProviderSource::CurseForge,
                        project_id: pid.clone(),
                        slug,
                        url: web_url,
                    }],
                    primary_provider: ProviderSource::CurseForge,
                    primary_id: pid,
                }
            })
            .collect())
    }

    async fn get_project(
        &self,
        client: &Client,
        project_id: &str,
    ) -> Result<UnifiedProjectDetails, String> {
        let key = self.resolve_key().ok_or(
            "API-ключ CurseForge не задан. Укажите x-api-key в разделе «Настройки».",
        )?;

        let mod_url = format!("https://api.curseforge.com/v1/mods/{project_id}");
        let desc_url = format!("https://api.curseforge.com/v1/mods/{project_id}/description");

        let (mod_resp, desc_resp) = tokio::join!(
            client.get(&mod_url).header("x-api-key", &key).send(),
            client.get(&desc_url).header("x-api-key", &key).send()
        );

        let mod_r = mod_resp.map_err(|e| format!("Ошибка CurseForge: {e}"))?;
        if !mod_r.status().is_success() {
            return Err(format!("CurseForge API вернул HTTP {}", mod_r.status()));
        }
        let m: CfMod = mod_r
            .json::<CfSingleModResp>()
            .await
            .map_err(|e| e.to_string())?
            .data;

        let body = match desc_resp {
            Ok(dr) if dr.status().is_success() => dr
                .json::<CfStringResp>()
                .await
                .map(|r| r.data)
                .unwrap_or_default(),
            _ => m.summary.clone(),
        };

        let icon_url = m
            .logo
            .as_ref()
            .and_then(|l| l.thumbnail_url.clone().or_else(|| l.url.clone()));
        let resolved_type = Self::project_type_from_class_id(m.class_id);
        let section = Self::cf_web_section(resolved_type);
        let web_url = m
            .links
            .as_ref()
            .and_then(|l| l.website_url.clone())
            .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/{section}/{}", m.slug));

        Ok(UnifiedProjectDetails {
            provider: ProviderSource::CurseForge,
            id: m.id.to_string(),
            slug: m.slug,
            title: m.name,
            description: m.summary,
            body,
            downloads: m.download_count,
            followers: m.thumbs_up_count,
            icon_url,
            project_type: resolved_type.to_string(),
            categories: m.categories.into_iter().map(|c| c.name).collect(),
            client_side: "unknown".to_string(),
            server_side: "unknown".to_string(),
            gallery: m
                .screenshots
                .into_iter()
                .filter_map(|s| {
                    s.url.map(|u| ModrinthGalleryItem {
                        url: u,
                        title: s.title,
                    })
                })
                .collect(),
            web_url,
        })
    }

    async fn get_versions(
        &self,
        client: &Client,
        project_id: &str,
        project_type: &str,
        mc_version: &str,
        loader: &LoaderType,
    ) -> Result<Vec<UnifiedVersionInfo>, String> {
        let key = self.resolve_key().ok_or(
            "API-ключ CurseForge не задан. Укажите x-api-key в разделе «Настройки».",
        )?;

        let mut query_pairs: Vec<(&str, String)> = vec![("pageSize", "35".to_string())];
        if project_type != "modpack" {
            if !mc_version.trim().is_empty() {
                query_pairs.push(("gameVersion", mc_version.trim().to_string()));
            }
            if project_type == "mod" {
                if let Some(lid) = Self::loader_type_id(loader) {
                    query_pairs.push(("modLoaderType", lid.to_string()));
                }
            }
        }

        let url = format!("https://api.curseforge.com/v1/mods/{project_id}/files");
        let resp = client
            .get(&url)
            .header("x-api-key", &key)
            .query(&query_pairs)
            .send()
            .await
            .map_err(|e| format!("Ошибка списка файлов CurseForge: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("CurseForge API вернул HTTP {}", resp.status()));
        }

        let files = resp
            .json::<CfFilesResp>()
            .await
            .map_err(|e| e.to_string())?
            .data;

        Ok(files
            .into_iter()
            .map(|f| {
                let manual_download = f
                    .download_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_none();
                let deps = f
                    .dependencies
                    .into_iter()
                    .map(|d| UnifiedDependency {
                        provider: ProviderSource::CurseForge,
                        project_id: Some(d.mod_id.to_string()),
                        version_id: None,
                        dependency_type: match d.relation_type {
                            3 => "required".to_string(),
                            5 => "incompatible".to_string(),
                            _ => "optional".to_string(),
                        },
                    })
                    .collect();
                UnifiedVersionInfo {
                    provider: ProviderSource::CurseForge,
                    id: f.id.to_string(),
                    project_id: project_id.to_string(),
                    name: if f.display_name.is_empty() {
                        f.file_name.clone()
                    } else {
                        f.display_name
                    },
                    version_number: f.id.to_string(),
                    version_type: cf_release_label(f.release_type),
                    date_published: f.file_date,
                    downloads: f.download_count,
                    game_versions: f.game_versions,
                    loaders: Vec::new(),
                    filename: f.file_name,
                    size_bytes: f.file_length,
                    download_url: f.download_url,
                    manual_download,
                    file_page_url: None,
                    dependencies: deps,
                }
            })
            .collect())
    }

    async fn install(
        &self,
        client: &Client,
        profile: &GameProfile,
        project_id: &str,
        version_id: Option<&str>,
        project_type: &str,
    ) -> Result<InstallOutcome, String> {
        let key = self.resolve_key().ok_or(
            "API-ключ CurseForge не задан. Укажите x-api-key в разделе «Настройки».",
        )?;

        let mut visited = HashSet::new();
        install_cf_recursive(
            client,
            &key,
            profile,
            project_id,
            version_id,
            project_type,
            0,
            &mut visited,
        )
        .await
    }
}

#[async_recursion::async_recursion]
#[allow(clippy::too_many_arguments)]
async fn install_cf_recursive(
    client: &Client,
    api_key: &str,
    profile: &GameProfile,
    project_id: &str,
    version_id: Option<&str>,
    project_type: &str,
    depth: u8,
    visited: &mut HashSet<String>,
) -> Result<InstallOutcome, String> {
    if depth > 4 || !visited.insert(project_id.to_string()) {
        return Ok(InstallOutcome::Installed {
            filename: String::new(),
        });
    }

    let mod_url = format!("https://api.curseforge.com/v1/mods/{project_id}");
    let mod_info: CfMod = client
        .get(&mod_url)
        .header("x-api-key", api_key)
        .send()
        .await
        .map_err(|e| format!("Ошибка CurseForge: {e}"))?
        .json::<CfSingleModResp>()
        .await
        .map_err(|e| e.to_string())?
        .data;

    let target_file: CfFile = if let Some(fid) = version_id.filter(|s| !s.trim().is_empty()) {
        let f_url = format!("https://api.curseforge.com/v1/mods/{project_id}/files/{fid}");
        client
            .get(&f_url)
            .header("x-api-key", api_key)
            .send()
            .await
            .map_err(|e| format!("Ошибка файла CurseForge: {e}"))?
            .json::<CfSingleFileResp>()
            .await
            .map_err(|e| e.to_string())?
            .data
    } else {
        let mut query_pairs: Vec<(&str, String)> = vec![
            ("pageSize", "20".to_string()),
            ("gameVersion", profile.mc_version.clone()),
        ];
        if project_type == "mod" {
            if let Some(lid) = CurseForgeProvider::loader_type_id(&profile.loader) {
                query_pairs.push(("modLoaderType", lid.to_string()));
            }
        }
        let files_url = format!("https://api.curseforge.com/v1/mods/{project_id}/files");
        let mut files = client
            .get(&files_url)
            .header("x-api-key", api_key)
            .query(&query_pairs)
            .send()
            .await
            .map_err(|e| format!("Ошибка списка файлов CurseForge: {e}"))?
            .json::<CfFilesResp>()
            .await
            .map_err(|e| e.to_string())?
            .data;
        files.sort_by_key(|f| f.release_type);
        files
            .into_iter()
            .next()
            .ok_or_else(|| format!("Нет совместимого файла CurseForge для {}", profile.mc_version))?
    };

    let (dl_url, sha1) = match cf_file_to_outcome(&mod_info, &target_file) {
        Ok(pair) => pair,
        Err(manual_outcome) => return Ok(manual_outcome),
    };

    let folder = match project_type {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    };
    let dest = base_dir()
        .join("instances")
        .join(&profile.id)
        .join(folder)
        .join(&target_file.file_name);

    download_file(client, &dl_url, &dest, sha1.as_deref(), None, None).await?;

    for dep in target_file.dependencies {
        if dep.relation_type == 3 {
            let dep_pid = dep.mod_id.to_string();
            let _ = install_cf_recursive(
                client,
                api_key,
                profile,
                &dep_pid,
                None,
                "mod",
                depth + 1,
                visited,
            )
            .await;
        }
    }

    Ok(InstallOutcome::Installed {
        filename: target_file.file_name,
    })
}

pub async fn resolve_cf_file_info(
    client: &Client,
    cf_api_key: Option<String>,
    mod_id: u64,
    file_id: u64,
) -> Option<(String, Option<String>, Option<String>)> {
    let key = CurseForgeProvider {
        api_key: cf_api_key,
    }
    .resolve_key()?;
    let url = format!("https://api.curseforge.com/v1/mods/{mod_id}/files/{file_id}");
    let resp = client
        .get(&url)
        .header("x-api-key", &key)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let file = resp.json::<CfSingleFileResp>().await.ok()?.data;
    let sha1 = file
        .hashes
        .iter()
        .find(|h| h.algo == 1)
        .map(|h| h.value.clone());
    Some((file.file_name, file.download_url, sha1))
}

pub async fn download_curseforge_modpack_zip(
    client: &Client,
    cf_api_key: Option<String>,
    project_id: &str,
    version_id: Option<&str>,
    token: &crate::utils::CancelToken,
) -> Result<std::path::PathBuf, String> {
    let key = CurseForgeProvider {
        api_key: cf_api_key,
    }
    .resolve_key()
    .ok_or("API-ключ CurseForge не задан. Укажите x-api-key в разделе «Настройки».")?;

    let target_file: CfFile = if let Some(fid) = version_id.filter(|s| !s.trim().is_empty()) {
        let f_url = format!("https://api.curseforge.com/v1/mods/{project_id}/files/{fid}");
        let resp = client
            .get(&f_url)
            .header("x-api-key", &key)
            .send()
            .await
            .map_err(|e| format!("Ошибка файла CurseForge: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("CurseForge API вернул HTTP {}", resp.status()));
        }
        resp.json::<CfSingleFileResp>()
            .await
            .map_err(|e| e.to_string())?
            .data
    } else {
        let files_url = format!("https://api.curseforge.com/v1/mods/{project_id}/files");
        let resp = client
            .get(&files_url)
            .header("x-api-key", &key)
            .query(&[("pageSize", "20")])
            .send()
            .await
            .map_err(|e| format!("Ошибка списка файлов CurseForge: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("CurseForge API вернул HTTP {}", resp.status()));
        }
        let mut files = resp
            .json::<CfFilesResp>()
            .await
            .map_err(|e| e.to_string())?
            .data;
        files.sort_by_key(|f| f.release_type);
        files
            .into_iter()
            .next()
            .ok_or_else(|| "У этой сборки CurseForge не найдено доступных файлов".to_string())?
    };

    let hi = target_file.id / 1000;
    let lo = target_file.id % 1000;
    let cdn_url = format!(
        "https://mediafilez.forgecdn.net/files/{}/{}/{}",
        hi,
        lo,
        urlencoding::encode(&target_file.file_name)
    );
    let mut urls = Vec::new();
    if let Some(u) = target_file
        .download_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        urls.push(u.to_string());
    }
    urls.push(cdn_url);

    let sha1 = target_file
        .hashes
        .iter()
        .find(|h| h.algo == 1)
        .map(|h| h.value.clone());
    let dest = base_dir()
        .join("cache")
        .join(format!("cf_modpack_{}_{}.zip", project_id, target_file.id));

    crate::utils::download_file_mirrors(
        client,
        &urls,
        &dest,
        sha1.as_deref(),
        None,
        Some(token),
        false,
    )
    .await
    .map_err(|e| {
        if target_file
            .download_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
        {
            format!(
                "Автор сборки запретил прямую загрузку через API CurseForge ({e}). Откройте страницу CurseForge, скачайте .zip вручную и импортируйте его кнопкой «Импорт .mrpack / .zip»."
            )
        } else {
            e
        }
    })?;

    Ok(dest)
}

pub fn deduplicate_hits(
    mr_hits: Vec<UnifiedProjectHit>,
    cf_hits: Vec<UnifiedProjectHit>,
) -> Vec<UnifiedProjectHit> {
    let mut merged: Vec<UnifiedProjectHit> = Vec::with_capacity(mr_hits.len() + cf_hits.len());
    let mut by_title: HashMap<String, usize> = HashMap::new();
    let mut by_slug: HashMap<String, usize> = HashMap::new();

    for hit in mr_hits {
        let idx = merged.len();
        if !hit.canonical_key.is_empty() {
            by_title.insert(hit.canonical_key.clone(), idx);
        }
        let slug_key = normalize_canonical_key(&hit.slug);
        if !slug_key.is_empty() {
            by_slug.insert(slug_key, idx);
        }
        merged.push(hit);
    }

    for cf in cf_hits {
        let cf_slug_key = normalize_canonical_key(&cf.slug);
        let match_idx = by_title
            .get(&cf.canonical_key)
            .copied()
            .or_else(|| by_slug.get(&cf_slug_key).copied());

        if let Some(idx) = match_idx {
            let existing = &mut merged[idx];
            for src in cf.sources {
                if !existing.sources.iter().any(|s| s.provider == src.provider) {
                    existing.sources.push(src);
                }
            }
            existing.downloads = existing.downloads.max(cf.downloads);
            if existing.icon_url.is_none() {
                existing.icon_url = cf.icon_url;
            }
        } else {
            let idx = merged.len();
            if !cf.canonical_key.is_empty() {
                by_title.insert(cf.canonical_key.clone(), idx);
            }
            if !cf_slug_key.is_empty() {
                by_slug.insert(cf_slug_key, idx);
            }
            merged.push(cf);
        }
    }

    merged
}

pub async fn search_unified(
    client: &Client,
    cf_api_key: Option<String>,
    provider_filter: &str,
    params: &SearchParams<'_>,
) -> Result<Vec<UnifiedProjectHit>, String> {
    let mr = ModrinthProvider;
    let cf = CurseForgeProvider {
        api_key: cf_api_key,
    };

    match provider_filter {
        "modrinth" => mr.search(client, params).await,
        "curseforge" => cf.search(client, params).await,
        _ => {
            let (mr_res, cf_res) = tokio::join!(mr.search(client, params), cf.search(client, params));
            match (mr_res, cf_res) {
                (Ok(m), Ok(c)) => Ok(deduplicate_hits(m, c)),
                (Ok(m), Err(_)) => Ok(m),
                (Err(_), Ok(c)) => Ok(c),
                (Err(e1), Err(_)) => Err(e1),
            }
        }
    }
}

pub async fn get_provider_project(
    client: &Client,
    cf_api_key: Option<String>,
    provider: &ProviderSource,
    project_id: &str,
) -> Result<UnifiedProjectDetails, String> {
    match provider {
        ProviderSource::Modrinth => ModrinthProvider.get_project(client, project_id).await,
        ProviderSource::CurseForge => {
            CurseForgeProvider {
                api_key: cf_api_key,
            }
            .get_project(client, project_id)
            .await
        }
    }
}

pub async fn get_provider_versions(
    client: &Client,
    cf_api_key: Option<String>,
    provider: &ProviderSource,
    project_id: &str,
    project_type: &str,
    mc_version: &str,
    loader: &LoaderType,
) -> Result<Vec<UnifiedVersionInfo>, String> {
    match provider {
        ProviderSource::Modrinth => {
            ModrinthProvider
                .get_versions(client, project_id, project_type, mc_version, loader)
                .await
        }
        ProviderSource::CurseForge => {
            CurseForgeProvider {
                api_key: cf_api_key,
            }
            .get_versions(client, project_id, project_type, mc_version, loader)
            .await
        }
    }
}

pub async fn install_provider_content(
    client: &Client,
    cf_api_key: Option<String>,
    provider: &ProviderSource,
    profile: &GameProfile,
    project_id: &str,
    version_id: Option<&str>,
    project_type: &str,
) -> Result<InstallOutcome, String> {
    match provider {
        ProviderSource::Modrinth => {
            ModrinthProvider
                .install(client, profile, project_id, version_id, project_type)
                .await
        }
        ProviderSource::CurseForge => {
            CurseForgeProvider {
                api_key: cf_api_key,
            }
            .install(client, profile, project_id, version_id, project_type)
            .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_hit(provider: ProviderSource, id: &str, title: &str, slug: &str, dl: u64) -> UnifiedProjectHit {
        UnifiedProjectHit {
            canonical_key: normalize_canonical_key(title),
            title: title.to_string(),
            slug: slug.to_string(),
            description: "desc".to_string(),
            author: "auth".to_string(),
            downloads: dl,
            icon_url: None,
            project_type: "mod".to_string(),
            sources: vec![ProviderRef {
                provider: provider.clone(),
                project_id: id.to_string(),
                slug: slug.to_string(),
                url: "https://example.com".to_string(),
            }],
            primary_provider: provider,
            primary_id: id.to_string(),
        }
    }

    #[test]
    fn test_deduplicate_hits_merges_mr_and_cf() {
        let mr = vec![mk_hit(ProviderSource::Modrinth, "AANobbMI", "Sodium", "sodium", 1000)];
        let cf = vec![
            mk_hit(ProviderSource::CurseForge, "394468", "Sodium", "sodium", 500),
            mk_hit(ProviderSource::CurseForge, "238222", "Just Enough Items (JEI)", "jei", 9000),
        ];
        let merged = deduplicate_hits(mr, cf);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].sources.len(), 2);
        assert_eq!(merged[0].downloads, 1000);
        assert_eq!(merged[1].sources.len(), 1);
    }

    #[test]
    fn test_cf_manual_browser_download_when_url_is_null() {
        let mod_info = CfMod {
            id: 12345,
            class_id: Some(6),
            name: "Restricted Mod".to_string(),
            slug: "restricted-mod".to_string(),
            summary: String::new(),
            download_count: 0,
            thumbs_up_count: 0,
            logo: None,
            authors: Vec::new(),
            categories: Vec::new(),
            screenshots: Vec::new(),
            links: None,
        };
        let file = CfFile {
            id: 999,
            display_name: "1.0.0".to_string(),
            file_name: "restricted-1.0.0.jar".to_string(),
            release_type: 1,
            file_date: String::new(),
            file_length: 1024,
            download_count: 0,
            download_url: None,
            game_versions: Vec::new(),
            hashes: Vec::new(),
            dependencies: Vec::new(),
        };
        let err = cf_file_to_outcome(&mod_info, &file).unwrap_err();
        match err {
            InstallOutcome::ManualBrowserDownload {
                file_page_url,
                filename,
                ..
            } => {
                assert!(file_page_url.ends_with("/files/999"));
                assert_eq!(filename, "restricted-1.0.0.jar");
            }
            _ => panic!("Expected ManualBrowserDownload"),
        }
    }
}
