use crate::models::{Account, AccountType, MsDeviceCodeInfo};
use crate::utils::{base_dir, download_file};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::fs;
use uuid::Uuid;

pub const DEFAULT_MS_CLIENT_ID: &str = "c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb";

fn format_dashed_uuid(raw: &str) -> String {
    let clean = raw.replace("-", "");
    if clean.len() != 32 {
        return raw.to_string();
    }
    format!(
        "{}-{}-{}-{}-{}",
        &clean[0..8],
        &clean[8..12],
        &clean[12..16],
        &clean[16..20],
        &clean[20..32]
    )
}

pub fn create_offline_account(username: &str) -> Account {
    let clean_name = if username.trim().is_empty() {
        "Player"
    } else {
        username.trim()
    };
    let mut hasher = Sha256::new();
    hasher.update(format!("OfflinePlayer:{clean_name}").as_bytes());
    let d = hasher.finalize();
    let uuid = format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-3{:01x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        d[0], d[1], d[2], d[3],
        d[4], d[5],
        d[6] & 0x0f, d[7],
        (d[8] & 0x3f) | 0x80, d[9],
        d[10], d[11], d[12], d[13], d[14], d[15]
    );

    Account {
        id: Uuid::new_v4().to_string(),
        username: clean_name.to_string(),
        uuid,
        access_token: "0".to_string(),
        client_token: None,
        account_type: AccountType::Offline,
        skin_url: None,
        refresh_token: None,
        ms_client_id: None,
    }
}

#[derive(Serialize)]
struct ElyAuthRequest {
    username: String,
    password: String,
    #[serde(rename = "clientToken")]
    client_token: String,
    #[serde(rename = "requestUser")]
    request_user: bool,
}

#[derive(Deserialize)]
struct ElyAuthResponse {
    #[serde(rename = "accessToken")]
    access_token: String,
    #[serde(rename = "clientToken")]
    client_token: String,
    #[serde(rename = "selectedProfile")]
    selected_profile: ElyProfile,
}

#[derive(Deserialize)]
struct ElyProfile {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct ElyErrorResponse {
    #[serde(rename = "errorMessage")]
    error_message: Option<String>,
}

pub async fn authenticate_elyby(
    client: &Client,
    login: &str,
    password: &str,
) -> Result<Account, String> {
    let req = ElyAuthRequest {
        username: login.to_string(),
        password: password.to_string(),
        client_token: Uuid::new_v4().to_string(),
        request_user: false,
    };

    let resp = client
        .post("https://authserver.ely.by/auth/authenticate")
        .json(&req)
        .send()
        .await
        .map_err(|e| format!("Ошибка сети при входе в Ely.by: {e}"))?;

    if !resp.status().is_success() {
        let err_text = resp.text().await.unwrap_or_default();
        if let Ok(parsed) = serde_json::from_str::<ElyErrorResponse>(&err_text) {
            if let Some(msg) = parsed.error_message {
                return Err(format!("Ely.by: {msg}"));
            }
        }
        return Err(format!("Ely.by отклонил вход: {err_text}"));
    }

    let data: ElyAuthResponse = resp
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ Ely.by: {e}"))?;

    let (resolved_url, _) = fetch_elyby_skin_info(client, &data.selected_profile.name).await;
    let encoded_name = urlencoding::encode(&data.selected_profile.name);
    let skin_url = resolved_url.or_else(|| {
        Some(format!(
            "https://skinsystem.ely.by/skins/{encoded_name}.png"
        ))
    });

    Ok(Account {
        id: Uuid::new_v4().to_string(),
        username: data.selected_profile.name,
        uuid: format_dashed_uuid(&data.selected_profile.id),
        access_token: data.access_token,
        client_token: Some(data.client_token),
        account_type: AccountType::ElyBy,
        skin_url,
        refresh_token: None,
        ms_client_id: None,
    })
}

#[derive(Deserialize)]
struct InjectorArtifact {
    download_url: String,
}

pub async fn ensure_authlib_injector(client: &Client) -> Result<PathBuf, String> {
    let target = base_dir().join("tools").join("authlib-injector.jar");
    if let Ok(meta) = fs::metadata(&target).await {
        if meta.len() > 10_000 {
            return Ok(target);
        }
    }

    let info: InjectorArtifact = client
        .get("https://authlib-injector.yushi.moe/artifact/latest.json")
        .send()
        .await
        .map_err(|e| format!("Не удалось получить метаданные authlib-injector: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    download_file(client, &info.download_url, &target, None, None, None).await?;
    Ok(target)
}

#[derive(Deserialize)]
struct DeviceCodeApiResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    #[serde(default = "default_interval")]
    interval: u64,
}

fn default_interval() -> u64 {
    5
}

pub async fn start_ms_device_code(
    client: &Client,
    custom_client_id: Option<String>,
) -> Result<MsDeviceCodeInfo, String> {
    let client_id = custom_client_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_MS_CLIENT_ID.to_string());

    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[
            ("client_id", client_id.as_str()),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| format!("Ошибка запроса кода Microsoft: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Microsoft OAuth вернул ошибку: {txt}"));
    }

    let data: DeviceCodeApiResponse = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора ответа Microsoft: {e}"))?;

    Ok(MsDeviceCodeInfo {
        device_code: data.device_code,
        user_code: data.user_code,
        verification_uri: data.verification_uri,
        expires_in: data.expires_in,
        interval: data.interval,
        client_id,
    })
}

#[derive(Deserialize)]
struct MsTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct MsTokenError {
    error: Option<String>,
    error_description: Option<String>,
}

pub async fn complete_ms_device_code(
    client: &Client,
    device_code: &str,
    client_id: &str,
    interval: u64,
    cancel_flag: Arc<AtomicBool>,
) -> Result<Account, String> {
    let mut wait_secs = interval.max(3);
    let max_attempts = 120u32;

    for _ in 0..max_attempts {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("Вход через Microsoft отменён".into());
        }

        tokio::time::sleep(Duration::from_secs(wait_secs)).await;

        if cancel_flag.load(Ordering::Relaxed) {
            return Err("Вход через Microsoft отменён".into());
        }

        let resp = client
            .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id),
                ("device_code", device_code),
            ])
            .send()
            .await
            .map_err(|e| format!("Ошибка сети при проверке токена Microsoft: {e}"))?;

        if resp.status().is_success() {
            let tok: MsTokenResponse = resp
                .json()
                .await
                .map_err(|e| format!("Ошибка разбора токена Microsoft: {e}"))?;
            return exchange_ms_token_for_mc(
                client,
                &tok.access_token,
                tok.refresh_token,
                client_id,
            )
            .await;
        }

        let err_txt = resp.text().await.unwrap_or_default();
        if let Ok(err_obj) = serde_json::from_str::<MsTokenError>(&err_txt) {
            match err_obj.error.as_deref() {
                Some("authorization_pending") => continue,
                Some("slow_down") => {
                    wait_secs += 2;
                    continue;
                }
                Some("expired_token") => {
                    return Err("Время действия кода Microsoft истекло. Попробуйте снова.".into());
                }
                Some("authorization_declined") => {
                    return Err("Авторизация отклонена пользователем в браузере.".into());
                }
                _ => {
                    return Err(err_obj
                        .error_description
                        .unwrap_or_else(|| format!("Ошибка Microsoft: {err_txt}")));
                }
            }
        }
    }

    Err("Превышено время ожидания подтверждения входа в Microsoft".into())
}

pub async fn refresh_microsoft_account(
    client: &Client,
    account: &Account,
) -> Result<Account, String> {
    let refresh_tok = account
        .refresh_token
        .as_deref()
        .ok_or("У аккаунта отсутствует refresh_token — выполните повторный вход через Microsoft")?;
    let client_id = account
        .ms_client_id
        .as_deref()
        .unwrap_or(DEFAULT_MS_CLIENT_ID);

    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_tok),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| format!("Ошибка обновления токена Microsoft: {e}"))?;

    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!("Не удалось обновить токен Microsoft (перезайдите): {txt}"));
    }

    let tok: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора обновлённого токена: {e}"))?;

    let next_refresh = tok.refresh_token.or_else(|| account.refresh_token.clone());
    let mut refreshed =
        exchange_ms_token_for_mc(client, &tok.access_token, next_refresh, client_id).await?;
    refreshed.id = account.id.clone();
    Ok(refreshed)
}

#[derive(Deserialize)]
struct XboxAuthResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XboxDisplayClaims,
}

#[derive(Deserialize)]
struct XboxDisplayClaims {
    xui: Vec<XboxXui>,
}

#[derive(Deserialize)]
struct XboxXui {
    uhs: String,
}

#[derive(Deserialize)]
struct XstsErrorResponse {
    #[serde(rename = "XErr")]
    xerr: Option<u64>,
}

#[derive(Deserialize)]
struct McXboxLoginResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct McProfileResponse {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<McSkinInfo>,
}

#[derive(Deserialize)]
struct McSkinInfo {
    state: String,
    url: String,
}

async fn exchange_ms_token_for_mc(
    client: &Client,
    ms_access_token: &str,
    ms_refresh_token: Option<String>,
    client_id: &str,
) -> Result<Account, String> {
    let xbl_body = serde_json::json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });

    let xbl_resp = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .header("Accept", "application/json")
        .json(&xbl_body)
        .send()
        .await
        .map_err(|e| format!("Ошибка Xbox Live: {e}"))?;

    if !xbl_resp.status().is_success() {
        let txt = xbl_resp.text().await.unwrap_or_default();
        return Err(format!("Xbox Live отклонил токен: {txt}"));
    }

    let xbl: XboxAuthResponse = xbl_resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора ответа Xbox Live: {e}"))?;

    let uhs = xbl
        .display_claims
        .xui
        .first()
        .map(|x| x.uhs.clone())
        .ok_or("Не получен userhash (uhs) от Xbox Live")?;

    let xsts_body = serde_json::json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl.token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });

    let xsts_resp = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .header("Accept", "application/json")
        .json(&xsts_body)
        .send()
        .await
        .map_err(|e| format!("Ошибка XSTS: {e}"))?;

    if !xsts_resp.status().is_success() {
        let txt = xsts_resp.text().await.unwrap_or_default();
        if let Ok(xerr) = serde_json::from_str::<XstsErrorResponse>(&txt) {
            match xerr.xerr {
                Some(2148916233) => {
                    return Err("У этого аккаунта Microsoft ещё не создан профиль Xbox. Откройте xbox.com и создайте тег игрока.".into());
                }
                Some(2148916238) => {
                    return Err("Детский аккаунт Microsoft: требуется подтверждение взрослого в семейной группе Xbox.".into());
                }
                _ => {}
            }
        }
        return Err(format!("XSTS авторизация не удалась: {txt}"));
    }

    let xsts: XboxAuthResponse = xsts_resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора ответа XSTS: {e}"))?;

    let mc_login_body = serde_json::json!({
        "identityToken": format!("XBL3.0 x={};{}", uhs, xsts.token)
    });

    let mc_resp = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .header("Accept", "application/json")
        .json(&mc_login_body)
        .send()
        .await
        .map_err(|e| format!("Ошибка входа в Minecraft Services: {e}"))?;

    if !mc_resp.status().is_success() {
        let txt = mc_resp.text().await.unwrap_or_default();
        return Err(format!("Minecraft Services отклонил XSTS токен: {txt}"));
    }

    let mc_tok: McXboxLoginResponse = mc_resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора токена Minecraft: {e}"))?;

    let prof_resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_tok.access_token)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки профиля Minecraft: {e}"))?;

    if prof_resp.status().as_u16() == 404 {
        return Err("На этом аккаунте Microsoft не куплена лицензия Minecraft Java Edition.".into());
    }

    if !prof_resp.status().is_success() {
        let txt = prof_resp.text().await.unwrap_or_default();
        return Err(format!("Не удалось получить профиль Minecraft: {txt}"));
    }

    let prof: McProfileResponse = prof_resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора профиля Minecraft: {e}"))?;

    let skin_url = prof
        .skins
        .iter()
        .find(|s| s.state.eq_ignore_ascii_case("ACTIVE"))
        .or_else(|| prof.skins.first())
        .map(|s| s.url.clone());

    Ok(Account {
        id: Uuid::new_v4().to_string(),
        username: prof.name,
        uuid: format_dashed_uuid(&prof.id),
        access_token: mc_tok.access_token,
        client_token: None,
        account_type: AccountType::Microsoft,
        skin_url,
        refresh_token: ms_refresh_token,
        ms_client_id: Some(client_id.to_string()),
    })
}

pub fn parse_elyby_textures_skin_url(raw_json: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(raw_json).ok()?;
    let url = val.get("SKIN")?.get("url")?.as_str()?.trim();
    if url.is_empty() {
        return None;
    }
    if let Some(rest) = url.strip_prefix("http://") {
        Some(format!("https://{rest}"))
    } else if url.starts_with("https://") {
        Some(url.to_string())
    } else {
        None
    }
}

pub async fn fetch_remote_skin_data_url(client: &Client, url: &str) -> Option<String> {
    use base64::Engine;
    const MAX_SKIN_BYTES: usize = 2 * 1024 * 1024;
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return None;
    }
    let resp = client
        .get(trimmed)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.len() < 8 || bytes.len() > MAX_SKIN_BYTES || &bytes[..8] != PNG_SIG {
        return None;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:image/png;base64,{b64}"))
}

pub async fn fetch_elyby_skin_info(
    client: &Client,
    username: &str,
) -> (Option<String>, Option<String>) {
    let clean = username.trim();
    if clean.is_empty() {
        return (None, None);
    }
    let encoded = urlencoding::encode(clean);
    let mut candidates: Vec<String> = Vec::new();

    let tex_url = format!("https://skinsystem.ely.by/textures/{encoded}");
    if let Ok(resp) = client
        .get(&tex_url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(raw) = resp.text().await {
                if let Some(skin_http) = parse_elyby_textures_skin_url(&raw) {
                    candidates.push(skin_http);
                }
            }
        }
    }

    let fallback_url = format!("https://skinsystem.ely.by/skins/{encoded}.png");
    if !candidates.contains(&fallback_url) {
        candidates.push(fallback_url);
    }

    for cand in &candidates {
        if let Some(data_url) = fetch_remote_skin_data_url(client, cand).await {
            return (Some(cand.clone()), Some(data_url));
        }
    }
    (candidates.into_iter().next(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_elyby_textures_skin_url() {
        let json = r#"{"SKIN":{"url":"http://skinsystem.ely.by/skins/WhiteMeowv.png","metadata":{"model":"slim"}}}"#;
        assert_eq!(
            parse_elyby_textures_skin_url(json).as_deref(),
            Some("https://skinsystem.ely.by/skins/WhiteMeowv.png")
        );
        assert_eq!(parse_elyby_textures_skin_url(r#"{"SKIN":null}"#), None);
    }
}
