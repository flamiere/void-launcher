use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=VOID_INSTALLER_PAYLOAD_ZIP");
    println!("cargo:rerun-if-env-changed=VOID_UNINSTALLER_EXE");
    println!("cargo:rerun-if-env-changed=VOID_GITHUB_REPO");
    println!("cargo:rerun-if-changed=payload/void-launcher-win64.zip");
    println!("cargo:rerun-if-changed=payload/uninstall.exe");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let payload_path = env::var_os("VOID_INSTALLER_PAYLOAD_ZIP")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("payload").join("void-launcher-win64.zip"));

    let uninstaller_path = env::var_os("VOID_UNINSTALLER_EXE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let local_payload = manifest_dir.join("payload").join("uninstall.exe");
            if local_payload.is_file() {
                local_payload
            } else {
                manifest_dir
                    .join("..")
                    .join("target")
                    .join("release")
                    .join("uninstall.exe")
            }
        });

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let embed_rs = out_dir.join("payload_embed.rs");

    let github_repo = env::var("VOID_GITHUB_REPO")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "void-launcher/void-launcher".to_string());

    let has_payload = fs::metadata(&payload_path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false);

    let payload_code = if has_payload {
        let canonical = fs::canonicalize(&payload_path).unwrap_or(payload_path);
        let escaped = canonical.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
        format!(
            "pub const EMBEDDED_PAYLOAD: Option<&'static [u8]> = Some(include_bytes!(\"{escaped}\"));\n"
        )
    } else {
        "pub const EMBEDDED_PAYLOAD: Option<&'static [u8]> = None;\n".to_string()
    };

    let has_uninstaller = fs::metadata(&uninstaller_path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false);

    let uninstaller_code = if has_uninstaller {
        let canonical = fs::canonicalize(&uninstaller_path).unwrap_or(uninstaller_path);
        let escaped = canonical.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
        format!(
            "pub const EMBEDDED_UNINSTALLER: Option<&'static [u8]> = Some(include_bytes!(\"{escaped}\"));\n"
        )
    } else {
        "pub const EMBEDDED_UNINSTALLER: Option<&'static [u8]> = None;\n".to_string()
    };

    let repo_escaped = github_repo.replace('\\', "\\\\").replace('"', "\\\"");
    let generated = format!(
        "{payload_code}{uninstaller_code}pub const DEFAULT_GITHUB_REPO: &str = \"{repo_escaped}\";\n"
    );
    fs::write(&embed_rs, generated).expect("failed to write payload_embed.rs");

    tauri_build::build();
}
