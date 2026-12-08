//! Telling the player a newer launcher is out, and fetching it. The release
//! manifest lives at a URL fixed when building (`MC_LAUNCHER_UPDATE_URL`);
//! without one the check is off. Before parsing the manifest, the launcher
//! verifies its detached Ed25519 signature (`<manifest_url>.sig`) against the
//! compiled-in release public key (`MC_LAUNCHER_UPDATE_PUBKEY` or the official
//! key). A package is only downloaded when the signed manifest gives its
//! SHA-256, and only opened after the hash matches.
use std::{path::PathBuf, sync::Arc, time::Duration};

use base64::Engine;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::core::download::{self, DownloadProgress, DownloadTask};
use crate::core::error::{AppError, AppResult};
use crate::core::paths::AppPaths;
use crate::core::util::is_safe_https_url;

/// Official Ed25519 public key (32 bytes, standard base64) used to verify
/// `latest.json.sig` for releases built from `saudademjj/islet-launcher`.
/// Forks and custom deployments can override this at build time via
/// `MC_LAUNCHER_UPDATE_PUBKEY`.
pub const OFFICIAL_UPDATE_PUBKEY: &str = "e+MCX42PdGRjRDPOY0H58Es1fnIaKejPj8OMEoAW1KA=";

const SIGNATURE_DOMAIN: &[u8] = b"islet-update-v1\n";
const MAX_MANIFEST_BYTES: usize = 256 * 1024;
const MAX_SIGNATURE_BYTES: usize = 4 * 1024;

/// The manifest: `{"version": "0.5.0", "notes": "…", "url": "https://…",
/// "downloads": {"macos-aarch64": {"url": "https://…", "sha256": "…"}}}`.
/// A download may also be a bare URL; then only the page is offered.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    /// The release page.
    pub url: String,
    /// Downloads by platform ("macos-aarch64", "windows-x86_64" …).
    #[serde(default, skip_serializing)]
    pub downloads: std::collections::HashMap<String, Download>,
    /// This computer's package, when it can be checked before opening.
    #[serde(default)]
    pub package: Option<Package>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Download {
    Url(String),
    Checked { url: String, sha256: Option<String> },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Package {
    pub url: String,
    pub sha256: String,
}

pub fn source() -> Option<&'static str> {
    option_env!("MC_LAUNCHER_UPDATE_URL").filter(|url| is_safe_https_url(url))
}

/// The base64-encoded 32-byte Ed25519 public key used to verify manifests.
pub fn public_key_b64() -> &'static str {
    option_env!("MC_LAUNCHER_UPDATE_PUBKEY")
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .unwrap_or(OFFICIAL_UPDATE_PUBKEY)
}

/// Derives the detached signature URL (`<path>.sig`) from the manifest URL,
/// preserving any query string cleanly.
pub fn signature_url(manifest_url: &str) -> AppResult<String> {
    if !is_safe_https_url(manifest_url) {
        return Err(AppError::new(
            "update_source",
            crate::core::i18n::pick("更新地址必须是有效的 HTTPS 链接。", "The update source must be a valid HTTPS URL."),
        ));
    }
    let mut parsed = url::Url::parse(manifest_url).map_err(|_| {
        AppError::new(
            "update_source",
            crate::core::i18n::pick("更新地址无效。", "The update source URL is invalid."),
        )
    })?;
    let sig_path = format!("{}.sig", parsed.path());
    parsed.set_path(&sig_path);
    Ok(parsed.into())
}

/// Verifies a detached Ed25519 signature over `b"islet-update-v1\n" || manifest_bytes`.
/// Fails closed on any missing, malformed, wrong-length, or invalid signature.
pub fn verify_manifest_signature(manifest_bytes: &[u8], sig_text: &str, pubkey_b64: &str) -> AppResult<()> {
    let invalid = || {
        AppError::new(
            "update_signature",
            crate::core::i18n::pick(
                "更新清单的数字签名无效或缺失，已拒绝本次更新。",
                "The update manifest signature is missing or invalid; update rejected.",
            ),
        )
    };
    let pubkey = base64::engine::general_purpose::STANDARD
        .decode(pubkey_b64.trim())
        .ok()
        .filter(|bytes| bytes.len() == 32)
        .ok_or_else(invalid)?;
    let sig = base64::engine::general_purpose::STANDARD
        .decode(sig_text.trim())
        .ok()
        .filter(|bytes| bytes.len() == 64)
        .ok_or_else(invalid)?;

    let mut message = Vec::with_capacity(SIGNATURE_DOMAIN.len() + manifest_bytes.len());
    message.extend_from_slice(SIGNATURE_DOMAIN);
    message.extend_from_slice(manifest_bytes);

    UnparsedPublicKey::new(&ED25519, &pubkey)
        .verify(&message, &sig)
        .map_err(|_| invalid())
}

async fn fetch_bounded(client: &reqwest::Client, url: &str, max_bytes: usize) -> Result<Vec<u8>, reqwest::Error> {
    let mut response = client
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?;
    if let Some(len) = response.content_length()
        && len > max_bytes as u64
    {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if out.len().saturating_add(chunk.len()) > max_bytes {
            return Ok(Vec::new());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// True when a Windows executable sits outside an NSIS install folder (no
/// sibling `uninstall.exe`), meaning it is the standalone portable build.
pub fn is_windows_portable_exe(exe: &std::path::Path) -> bool {
    exe.parent()
        .is_some_and(|dir| !dir.join("uninstall.exe").is_file())
}

fn platform_keys_for(os: &str, arch: &str, windows_portable: bool) -> Vec<String> {
    let mut keys = Vec::new();
    if os == "windows" && windows_portable {
        keys.push(format!("{os}-{arch}-portable"));
    }
    keys.push(format!("{os}-{arch}"));
    if os == "macos" {
        keys.push("macos-universal".into());
    }
    keys
}

/// The manifest keys for this computer, most specific first.
fn platform_keys() -> Vec<String> {
    let windows_portable = cfg!(windows)
        && std::env::current_exe()
            .ok()
            .is_some_and(|exe| is_windows_portable_exe(&exe));
    platform_keys_for(std::env::consts::OS, std::env::consts::ARCH, windows_portable)
}

fn valid_sha256_hex(sha256: &str) -> bool {
    sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit())
}

fn package_for(downloads: &std::collections::HashMap<String, Download>) -> Option<Package> {
    platform_keys().iter().find_map(|key| match downloads.get(key)? {
        Download::Checked { url, sha256: Some(sha256) }
            if is_safe_https_url(url) && valid_sha256_hex(sha256) =>
        {
            Some(Package { url: url.clone(), sha256: sha256.to_ascii_lowercase() })
        }
        _ => None,
    })
}

/// The newer release, if there is one and its Ed25519 signature is valid.
pub async fn check(client: &reqwest::Client, current: &str) -> AppResult<Option<Release>> {
    let Some(url) = source() else {
        return Err(AppError::new("update_source", crate::core::i18n::pick("这个版本的启动器没有配置更新地址。", "This launcher build has no update source.")));
    };
    let sig_url = signature_url(url)?;
    let (manifest_res, sig_res) = tokio::join!(
        fetch_bounded(client, url, MAX_MANIFEST_BYTES),
        fetch_bounded(client, &sig_url, MAX_SIGNATURE_BYTES),
    );
    let manifest_bytes = manifest_res?;
    if manifest_bytes.is_empty() {
        return Err(AppError::new(
            "update_source",
            crate::core::i18n::pick("更新清单为空或体积异常。", "The update manifest is empty or unexpectedly large."),
        ));
    }
    let sig_bytes = sig_res.map_err(|err| {
        AppError::detail(
            "update_signature",
            crate::core::i18n::pick(
                "无法获取更新清单的数字签名，已拒绝本次更新。",
                "Could not fetch the update manifest signature; update rejected.",
            ),
            err.to_string(),
        )
    })?;
    let sig_text = std::str::from_utf8(&sig_bytes).map_err(|_| {
        AppError::new(
            "update_signature",
            crate::core::i18n::pick(
                "更新清单的数字签名格式无效，已拒绝本次更新。",
                "The update manifest signature format is invalid; update rejected.",
            ),
        )
    })?;

    // Verify cryptographic authenticity BEFORE parsing untrusted JSON.
    verify_manifest_signature(&manifest_bytes, sig_text, public_key_b64())?;

    let mut release: Release = serde_json::from_slice(&manifest_bytes).map_err(|err| {
        AppError::detail(
            "update_source",
            crate::core::i18n::pick("更新清单格式无效。", "The update manifest could not be parsed."),
            err.to_string(),
        )
    })?;
    if !is_safe_https_url(&release.url) {
        return Err(AppError::new("update_source", crate::core::i18n::pick("更新信息里的下载地址无效。", "The download address in the update info is invalid.")));
    }
    release.package = package_for(&release.downloads);
    Ok(newer(&release.version, current).then_some(release))
}

/// The package's own file name, if it is a plain installer or image name.
fn file_name(url: &str) -> Option<String> {
    let name = url.split(['?', '#']).next()?.rsplit('/').next()?;
    let known = [".dmg", ".exe", ".msi", ".appimage", ".deb", ".rpm", ".zip"].iter().any(|ext| name.to_ascii_lowercase().ends_with(ext));
    let safe = !name.is_empty() && name.len() <= 120 && !name.starts_with('.') && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b));
    (known && safe).then(|| name.to_string())
}

/// Downloads the package into the cache and checks its SHA-256. Returns
/// the file, ready to open.
pub async fn download(client: &reqwest::Client, paths: &AppPaths, package: &Package) -> AppResult<PathBuf> {
    if !is_safe_https_url(&package.url) || !valid_sha256_hex(&package.sha256) {
        return Err(AppError::new("update", crate::core::i18n::pick("更新包的地址或校验值无效。", "The update package URL or checksum is invalid.")));
    }
    let cancel = CancellationToken::new();
    let name = file_name(&package.url).ok_or_else(|| AppError::new("update", crate::core::i18n::pick("更新包的文件名无效。", "The update package has an invalid file name.")))?;
    let folder = paths.cache.join("updates");
    std::fs::create_dir_all(&folder)?;
    let target = folder.join(&name);
    let task = DownloadTask::new(crate::core::i18n::pick("启动器更新", "Launcher update"), package.url.clone(), vec![], target.clone(), None, None)
        .with_sha256(package.sha256.clone());
    let tasks = vec![task];
    let progress = Arc::new(DownloadProgress::new(&tasks));
    download::download_all(tasks, client.clone(), 1, cancel, progress).await?;
    if !target.is_file() {
        return Err(AppError::new("update", crate::core::i18n::pick("更新包没有下载完整，请重试。", "The update package didn't download completely; try again.")));
    }
    // Refresh mtime on cache hits so startup cleanup doesn't delete a package
    // that was just verified or opened during this run.
    if let Ok(handle) = std::fs::File::options().write(true).open(&target) {
        let _ = handle.set_modified(std::time::SystemTime::now());
    }
    Ok(target)
}

/// "0.10.0" is newer than "0.9.3"; a pre-release suffix sorts before the release.
pub fn newer(candidate: &str, current: &str) -> bool {
    fn parts(version: &str) -> (Vec<u64>, bool) {
        let version = version.trim().trim_start_matches('v');
        let (core, pre) = match version.split_once('-') {
            Some((core, _)) => (core, true),
            None => (version, false),
        };
        (core.split('.').map(|p| p.parse().unwrap_or(0)).collect(), pre)
    }
    let (a, a_pre) = parts(candidate);
    let (b, b_pre) = parts(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    !a_pre && b_pre
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    #[test]
    fn official_public_key_is_valid_32_byte_ed25519_key() {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(OFFICIAL_UPDATE_PUBKEY)
            .expect("official update pubkey must be valid base64");
        assert_eq!(raw.len(), 32);
    }

    #[test]
    fn signature_url_appends_sig_to_path_and_preserves_query() {
        assert_eq!(
            signature_url("https://github.com/saudademjj/islet-launcher/releases/latest/download/latest.json").unwrap(),
            "https://github.com/saudademjj/islet-launcher/releases/latest/download/latest.json.sig"
        );
        assert_eq!(
            signature_url("https://updates.example.com/latest.json?channel=stable").unwrap(),
            "https://updates.example.com/latest.json.sig?channel=stable"
        );
        assert!(signature_url("http://insecure.example.com/latest.json").is_err());
        assert!(signature_url("https://user:pass@example.com/latest.json").is_err());
    }

    #[test]
    fn verify_manifest_signature_matches_python_script_vector_and_rejects_tampering() {
        // Cross-language vector generated by scripts/update-manifest.py using RFC 8032 vector 1 seed.
        let pub_b64 = "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=";
        let manifest = br#"{"version":"0.6.0","url":"https://github.com/saudademjj/islet-launcher/releases/tag/v0.6.0","notes":"Signed release","downloads":{}}"#;
        let mut manifest_nl = manifest.to_vec();
        manifest_nl.push(b'\n');
        let sig_b64 = "NCN8wTFdi84q4chnD87okvXZ+gXTAJ7BasCsYX/yxsSywylUxr+Ki9uVvFPLk92ulSZ2AGkd8YMs0PuYRbnUCQ==";

        assert!(verify_manifest_signature(&manifest_nl, &format!("{sig_b64}\n"), pub_b64).is_ok());

        // 1-byte manifest tamper must fail.
        let mut tampered_manifest = manifest_nl.clone();
        tampered_manifest[12] = b'7';
        let err = verify_manifest_signature(&tampered_manifest, sig_b64, pub_b64).unwrap_err();
        assert_eq!(err.code(), "update_signature");

        // 1-bit signature tamper must fail.
        let mut sig_bytes = base64::engine::general_purpose::STANDARD.decode(sig_b64).unwrap();
        sig_bytes[0] ^= 1;
        let bad_sig = base64::engine::general_purpose::STANDARD.encode(sig_bytes);
        assert_eq!(verify_manifest_signature(&manifest_nl, &bad_sig, pub_b64).unwrap_err().code(), "update_signature");

        // Wrong public key must fail.
        assert_eq!(verify_manifest_signature(&manifest_nl, sig_b64, OFFICIAL_UPDATE_PUBKEY).unwrap_err().code(), "update_signature");

        // Empty, truncated, or malformed signature must fail.
        assert_eq!(verify_manifest_signature(&manifest_nl, "", pub_b64).unwrap_err().code(), "update_signature");
        assert_eq!(verify_manifest_signature(&manifest_nl, "not-base64!!!", pub_b64).unwrap_err().code(), "update_signature");
        assert_eq!(verify_manifest_signature(&manifest_nl, "AAAA", pub_b64).unwrap_err().code(), "update_signature");
    }

    #[test]
    fn verify_manifest_signature_roundtrips_ring_keypair_and_requires_domain() {
        let seed = [0x42u8; 32];
        let pair = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
        let pub_b64 = base64::engine::general_purpose::STANDARD.encode(pair.public_key().as_ref());
        let manifest = br#"{"version":"0.6.1","url":"https://example.com/r","downloads":{}}"#;

        let mut domain_msg = SIGNATURE_DOMAIN.to_vec();
        domain_msg.extend_from_slice(manifest);
        let good_sig = base64::engine::general_purpose::STANDARD.encode(pair.sign(&domain_msg).as_ref());
        assert!(verify_manifest_signature(manifest, &good_sig, &pub_b64).is_ok());

        // Signature over raw bytes WITHOUT the domain prefix must be rejected.
        let raw_sig = base64::engine::general_purpose::STANDARD.encode(pair.sign(manifest).as_ref());
        assert_eq!(verify_manifest_signature(manifest, &raw_sig, &pub_b64).unwrap_err().code(), "update_signature");
    }

    #[test]
    fn packages_need_a_hash_and_a_plain_name() {
        let hash = "a".repeat(64);
        let mut downloads = std::collections::HashMap::new();
        for key in platform_keys() {
            downloads.insert(key, Download::Url("https://example.com/MC.dmg".into()));
        }
        assert!(package_for(&downloads).is_none());
        let key = platform_keys().remove(0);
        // Embedded credentials in HTTPS URL must be rejected.
        downloads.insert(key.clone(), Download::Checked { url: "https://user:pass@example.com/MC-0.5.0.dmg".into(), sha256: Some(hash.clone()) });
        assert!(package_for(&downloads).is_none());

        downloads.insert(key, Download::Checked { url: "https://example.com/MC-0.5.0.dmg".into(), sha256: Some(hash.clone()) });
        assert_eq!(package_for(&downloads).unwrap().sha256, hash);
        let parsed: Download = serde_json::from_str(r#"{"url":"https://example.com/a.exe","sha256":null}"#).unwrap();
        assert!(matches!(parsed, Download::Checked { sha256: None, .. }));
        assert_eq!(file_name("https://example.com/v/MC%20Launcher.dmg"), None);
        assert_eq!(file_name("https://example.com/v/MC-Launcher_0.5.0_x64-setup.exe?x=1").as_deref(), Some("MC-Launcher_0.5.0_x64-setup.exe"));
        assert_eq!(file_name("https://example.com/v/run.sh"), None);
    }

    #[test]
    fn platform_keys_prefer_portable_on_windows_portable_and_fallback() {
        assert_eq!(
            platform_keys_for("windows", "x86_64", true),
            vec!["windows-x86_64-portable", "windows-x86_64"]
        );
        assert_eq!(
            platform_keys_for("windows", "aarch64", false),
            vec!["windows-aarch64"]
        );
        assert_eq!(
            platform_keys_for("macos", "aarch64", false),
            vec!["macos-aarch64", "macos-universal"]
        );
        assert_eq!(
            platform_keys_for("linux", "x86_64", false),
            vec!["linux-x86_64"]
        );

        let dir = std::env::temp_dir().join(format!("islet-portable-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("islet.exe");
        assert!(is_windows_portable_exe(&exe));
        std::fs::write(dir.join("uninstall.exe"), b"").unwrap();
        assert!(!is_windows_portable_exe(&exe));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.10.0", "0.9.3"));
        assert!(newer("v0.5.0", "0.4.9"));
        assert!(!newer("0.4.0", "0.4.0"));
        assert!(!newer("0.4.0-beta.1", "0.4.0"));
        assert!(newer("0.4.0", "0.4.0-beta.1"));
        assert!(!newer("0.3.9", "0.4.0"));
    }
}
