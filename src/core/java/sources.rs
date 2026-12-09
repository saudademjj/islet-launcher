//! Temurin metadata and byte-identical domestic mirrors. No download is
//! accepted without a SHA-256 from the official Adoptium API.
use super::{cancelled, safe_archive_path};
use crate::core::{error::{AppError, AppResult}, platform, settings::DownloadSource};
use serde::Deserialize;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const USTC: &str = "https://mirrors.ustc.edu.cn/github-release/adoptium";
const TUNA: &str = "https://mirrors.tuna.tsinghua.edu.cn/Adoptium";

#[derive(Debug, Deserialize)]
pub(super) struct Package {
    pub link: String,
    pub checksum: String,
    pub name: String,
    pub size: Option<u64>,
}
#[derive(Deserialize)]
struct Asset { binary: Binary }
#[derive(Deserialize)]
struct Binary { package: Package }

fn invalid() -> AppError {
    AppError::new("java_download", crate::core::i18n::pick(
        "没有找到带有效校验值的 Java 运行时，请重试或切换下载源。",
        "No Java runtime with a valid checksum was found; retry or switch sources.",
    ))
}

fn package_prefix(major: u32, arch: &str, os: &str) -> String {
    let arch = match platform::normalize_arch(arch) {
        "aarch64" => "aarch64", "x86" => "x86-32", _ => "x64",
    };
    format!("OpenJDK{major}U-jre_{arch}_{os}_hotspot_")
}

fn valid_name(name: &str, major: u32, arch: &str, os: &str) -> bool {
    let prefix = package_prefix(major, arch, os);
    let suffix = if os == "windows" { ".zip" } else { ".tar.gz" };
    name.starts_with(&prefix) && name.ends_with(suffix)
        && name.len() > prefix.len() + suffix.len()
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-+".contains(&c))
        && safe_archive_path(name).is_ok_and(|p| p.components().count() == 1)
}

fn check_for(package: Package, major: u32, arch: &str, os: &str) -> AppResult<Package> {
    if !valid_name(&package.name, major, arch, os)
        || package.checksum.len() != 64
        || !package.checksum.bytes().all(|b| b.is_ascii_hexdigit())
        || !url::Url::parse(&package.link).is_ok_and(|u| u.scheme() == "https"
            && u.host_str() == Some("github.com")
            && u.path().starts_with(&format!("/adoptium/temurin{major}-binaries/releases/download/"))) {
        return Err(invalid());
    }
    Ok(package)
}

async fn text(client: &reqwest::Client, url: &str, cancel: &CancellationToken) -> AppResult<String> {
    tokio::select! {
        _ = cancel.cancelled() => Err(cancelled()),
        result = async { let response = client.get(url).timeout(Duration::from_secs(10)).send().await?
            .error_for_status()?;
            if response.url().scheme() != "https" || response.url().host_str() != Some("api.adoptium.net") {
                return Err(invalid());
            }
            Ok(response.text().await?)
        } => result,
    }
}

pub(super) async fn resolve(client: &reqwest::Client, major: u32, arch: &str,
    cancel: &CancellationToken) -> AppResult<Package> {
    resolve_for(client, major, arch, platform::adoptium_os(), cancel).await
}

/// Mirrors may serve bytes, but can never establish the expected digest.
pub(super) async fn resolve_for(client: &reqwest::Client, major: u32, arch: &str, os: &str,
    cancel: &CancellationToken) -> AppResult<Package> {
    let url = format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture={}&image_type=jre&os={os}&vendor=eclipse&project=jdk",
        platform::adoptium_arch_for(arch));
    let assets: Vec<Asset> = serde_json::from_str(&text(client, &url, cancel).await?)?;
    check_for(assets.into_iter().next().ok_or_else(invalid)?.binary.package, major, arch, os)
}

pub(super) fn download_urls(package: &Package, major: u32, arch: &str, source: DownloadSource) -> Vec<String> {
    download_urls_for(package, major, arch, platform::adoptium_os(), source)
}

pub(super) fn download_urls_for(package: &Package, major: u32, arch: &str, os: &str, source: DownloadSource) -> Vec<String> {
    if source == DownloadSource::Official { return vec![package.link.clone()]; }
    let tuna_arch = if platform::normalize_arch(arch) == "x86" { "x32" } else { platform::adoptium_arch_for(arch) };
    let mut urls = vec![
        format!("{TUNA}/{major}/jre/{tuna_arch}/{os}/{}", package.name),
        format!("{USTC}/temurin{major}-binaries/LatestRelease/{}", package.name),
        package.link.clone(),
    ];
    let mut seen = std::collections::HashSet::new();
    urls.retain(|u| seen.insert(u.clone()));
    urls
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_metadata_must_have_a_checksum_and_correct_major() {
        let name = format!("{}25.0.5_8{}", package_prefix(25, std::env::consts::ARCH, platform::adoptium_os()), if cfg!(windows) { ".zip" } else { ".tar.gz" });
        let p = || Package { name: name.clone(), link: "https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25/test".into(), checksum: "a".repeat(64), size: None };
        assert!(check_for(p(), 25, std::env::consts::ARCH, platform::adoptium_os()).is_ok());
        assert!(check_for(p(), 21, std::env::consts::ARCH, platform::adoptium_os()).is_err());
        let mut bad = p(); bad.checksum = "<html>".into(); assert!(check_for(bad, 25, std::env::consts::ARCH, platform::adoptium_os()).is_err());
        let mut mirror = p();
        mirror.link = format!("{USTC}/{}", mirror.name);
        assert!(check_for(mirror, 25, std::env::consts::ARCH, platform::adoptium_os()).is_err());
        let urls = download_urls(&p(), 25, std::env::consts::ARCH, DownloadSource::Bmclapi);
        assert!(urls[0].starts_with(TUNA)); assert!(urls[1].starts_with(USTC));
        assert_eq!(download_urls(&p(), 25, std::env::consts::ARCH, DownloadSource::Official), [p().link]);
    }
}
