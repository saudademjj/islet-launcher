use std::collections::HashSet;
use std::path::PathBuf;

use tokio_util::sync::CancellationToken;

use crate::core::download::DownloadTask;
use crate::core::error::{AppError, AppResult};
use crate::core::mojang::manifest::{self, VersionSummary};
use crate::core::mojang::rules::{RuleEnv, rules_allow_in};
use crate::core::mojang::version::{
    self, AssetIndexJson, VersionJson, java_major, version_asset_index_id,
};
use crate::core::paths::AppPaths;
use crate::core::settings::DownloadSource;
use crate::core::util::{atomic_write, sha1_hex};

const OFFICIAL_LIBRARIES: &str = "https://libraries.minecraft.net/";
const OFFICIAL_ASSETS: &str = "https://resources.download.minecraft.net/";
const BMCLAPI_BASE: &str = "https://bmclapi2.bangbang93.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Client,
    Library,
    Native,
    Asset,
    Logging,
}

#[derive(Debug, Clone)]
pub struct InstallFile {
    pub kind: FileKind,
    pub task: DownloadTask,
}

#[derive(Debug, Clone)]
pub struct InstallPlan {
    pub version_id: String,
    pub version: VersionJson,
    pub files: Vec<InstallFile>,
    pub total_bytes: u64,
    pub java_major: u32,
    /// What the game runs as; see `version::game_arch`.
    pub arch: &'static str,
}

/// Fetch official metadata and turn it into a list of file downloads.
/// Game metadata is always fetched from Mojang; BMCLAPI is only used as a
/// faster file host and is verified against Mojang's SHA-1 hashes.
pub async fn build_plan(
    client: &reqwest::Client,
    paths: &AppPaths,
    version_id: &str,
    source: DownloadSource,
    cancel: &CancellationToken,
) -> AppResult<InstallPlan> {
    check_cancel(cancel)?;
    let manifest = manifest::load_manifest(client, paths, false).await?;
    let summary = manifest
        .versions
        .iter()
        .find(|version| version.id == version_id)
        .cloned()
        .ok_or_else(|| AppError::new("version_not_found", crate::core::i18n::pick("找不到该 Minecraft 版本。", "Minecraft version not found.")))?;

    let version = load_version_json(client, paths, &summary, cancel).await?;
    let arch = version::game_arch(&version);
    let env = RuleEnv { arch, custom_resolution: false };
    if version.inherits_from.is_some() {
        return Err(AppError::new(
            "inherited_version",
            crate::core::i18n::pick("原版下载入口不能直接读取继承配置，请通过加载器安装流程安装。", "Inherited versions (Forge, NeoForge and other loaders) aren't supported here; use vanilla first."),
        ));
    }

    let asset_index_id = version_asset_index_id(&version)
        .ok_or_else(|| AppError::new("asset_index", crate::core::i18n::pick("版本缺少资源索引信息。", "The version has no asset index.")))?
        .to_string();
    let asset_index = load_asset_index(client, paths, &version, &asset_index_id, cancel).await?;

    check_cancel(cancel)?;
    let mut files = Vec::new();
    let mut seen_dest: HashSet<PathBuf> = HashSet::new();
    let mut total_bytes = 0u64;

    if let Some(client_jar) = &version.downloads.client {
        let official = client_jar.url.clone().unwrap_or_default();
        if official.is_empty() {
            return Err(AppError::new("client_jar", crate::core::i18n::pick("版本缺少客户端下载地址。", "The version has no client download address.")));
        }
        let mirror = format!("{BMCLAPI_BASE}/version/{version_id}/client");
        let (primary, fallback) = url_for_source(source, &mirror, &official);
        let task = DownloadTask::new(
            crate::core::i18n::pick("Minecraft 客户端", "Minecraft client"),
            primary,
            fallback,
            paths.client_jar(version_id),
            client_jar.sha1.clone(),
            client_jar.size,
        );
        total_bytes += task.size.unwrap_or(0);
        files.push(InstallFile {
            kind: FileKind::Client,
            task,
        });
    } else {
        return Err(AppError::new("client_jar", crate::core::i18n::pick("版本缺少客户端下载信息。", "The version has no client download info.")));
    }

    for library in &version.libraries {
        if !rules_allow_in(&library.rules, env) {
            continue;
        }
        if let Some(artifact) = library
            .downloads
            .as_ref()
            .and_then(|downloads| downloads.artifact.as_ref())
            && let Some(relative) = version::artifact_path(library)
            && crate::core::java::runtime::safe_archive_path(&relative).is_ok()
        {
                let dest = paths.library_path(&relative);
                if seen_dest.insert(dest.clone()) {
                    let official_url = artifact
                        .url
                        .clone()
                        .unwrap_or_else(|| format!("{OFFICIAL_LIBRARIES}{relative}"));
                    let mirror_url = format!("{BMCLAPI_BASE}/maven/{relative}");
                    let (primary, fallback) = url_for_source(source, &mirror_url, &official_url);
                    let task = DownloadTask::new(
                        crate::tr!("依赖库 {}", "Library {}", library.name),
                        primary,
                        fallback,
                        dest,
                        artifact.sha1.clone(),
                        artifact.size,
                    );
                    total_bytes += task.size.unwrap_or(0);
                    files.push(InstallFile {
                        kind: FileKind::Library,
                        task,
                    });
                }
            }

        if let Some(native) = version::native_download_for(library, arch) {
            let relative = native
                .path
                .clone()
                .or_else(|| version::artifact_path(library))
                .or_else(|| version::maven_path(&library.name));
            if let Some(relative) = relative
                && crate::core::java::runtime::safe_archive_path(&relative).is_ok()
            {
                let dest = paths.library_path(&relative);
                if seen_dest.insert(dest.clone()) {
                    let official_url = native
                        .url
                        .clone()
                        .unwrap_or_else(|| format!("{OFFICIAL_LIBRARIES}{relative}"));
                    let mirror_url = format!("{BMCLAPI_BASE}/maven/{relative}");
                    let (primary, fallback) = url_for_source(source, &mirror_url, &official_url);
                    let task = DownloadTask::new(
                        crate::tr!("本地库 {}", "Native library {}", library.name),
                        primary,
                        fallback,
                        dest,
                        native.sha1.clone(),
                        native.size,
                    );
                    total_bytes += task.size.unwrap_or(0);
                    files.push(InstallFile {
                        kind: FileKind::Native,
                        task,
                    });
                }
            }
        }
    }

    let mut seen_assets = HashSet::new();
    for object in asset_index.objects.values() {
        if object.hash.len() != 40
            || !object.hash.bytes().all(|b| b.is_ascii_hexdigit())
            || !seen_assets.insert(object.hash.clone())
        {
            continue;
        }
        let prefix = &object.hash[0..2];
        let official_url = format!("{OFFICIAL_ASSETS}{prefix}/{}", object.hash);
        let mirror_url = format!("{BMCLAPI_BASE}/assets/{prefix}/{}", object.hash);
        let (primary, fallback) = url_for_source(source, &mirror_url, &official_url);
        let task = DownloadTask::new(
            crate::tr!("资源文件 {}", "Asset {}", object.hash),
            primary,
            fallback,
            paths.asset_object(&object.hash),
            Some(object.hash.clone()),
            Some(object.size),
        );
        total_bytes += object.size;
        files.push(InstallFile {
            kind: FileKind::Asset,
            task,
        });
    }

    if let Some(logging) = version
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
        && let Some(url) = logging.file.url.clone()
    {
            let file_name = version::log_config_name(logging);
            let safe_name = crate::core::util::safe_child_name(
                &file_name,
                "logging_config",
                "日志配置文件名无效。",
                "Invalid logging config filename.",
            )?;
            let dest = paths.assets.join("log_configs").join(safe_name);
            let task = DownloadTask::new(
                crate::core::i18n::pick("日志配置", "Logging config"),
                url.clone(),
                Vec::new(),
                dest,
                logging.file.sha1.clone(),
                logging.file.size,
            );
            total_bytes += task.size.unwrap_or(0);
            files.push(InstallFile {
                kind: FileKind::Logging,
                task,
            });
        }

    check_cancel(cancel)?;
    Ok(InstallPlan {
        version_id: version_id.to_string(),
        java_major: java_major(&version),
        arch,
        total_bytes,
        files,
        version,
    })
}

/// Just a version's profile, for a server that needs no client: kept in
/// the versions folder as an install would.
pub async fn fetch_version_json(client: &reqwest::Client, paths: &AppPaths, version_id: &str, cancel: &CancellationToken) -> AppResult<VersionJson> {
    let manifest = manifest::load_manifest(client, paths, false).await?;
    let summary = manifest
        .versions
        .iter()
        .find(|version| version.id == version_id)
        .cloned()
        .ok_or_else(|| AppError::new("version_not_found", crate::core::i18n::pick("找不到该 Minecraft 版本。", "Minecraft version not found.")))?;
    load_version_json(client, paths, &summary, cancel).await
}

async fn load_version_json(
    client: &reqwest::Client,
    paths: &AppPaths,
    summary: &VersionSummary,
    cancel: &CancellationToken,
) -> AppResult<VersionJson> {
    let dest = paths.version_json(&summary.id);
    if let Ok(bytes) = std::fs::read(&dest)
        && (summary.sha1.is_empty() || sha1_hex(&bytes).eq_ignore_ascii_case(&summary.sha1))
            && let Ok(version) = serde_json::from_slice::<VersionJson>(&bytes) {
                return Ok(version);
            }

    check_cancel(cancel)?;
    let bytes = fetch_bytes(client, &summary.url, Some(&summary.sha1), cancel).await?;
    atomic_write(&dest, &bytes)?;
    serde_json::from_slice(&bytes)
        .map_err(|err| AppError::detail("version_json", crate::core::i18n::pick("解析版本配置失败。", "Couldn't parse the version profile."), err.to_string()))
}

async fn load_asset_index(
    client: &reqwest::Client,
    paths: &AppPaths,
    version: &VersionJson,
    asset_index_id: &str,
    cancel: &CancellationToken,
) -> AppResult<AssetIndexJson> {
    let index = version
        .asset_index
        .as_ref()
        .ok_or_else(|| AppError::new("asset_index", crate::core::i18n::pick("版本缺少资源索引信息。", "The version has no asset index.")))?;
    let dest = paths.asset_index(asset_index_id);

    if let Ok(bytes) = std::fs::read(&dest)
        && index
            .sha1
            .as_ref()
            .is_none_or(|expected| sha1_hex(&bytes).eq_ignore_ascii_case(expected))
            && let Ok(parsed) = serde_json::from_slice::<AssetIndexJson>(&bytes) {
                return Ok(parsed);
            }

    let url = index
        .url
        .clone()
        .ok_or_else(|| AppError::new("asset_index", crate::core::i18n::pick("资源索引缺少下载地址。", "The asset index has no download address.")))?;
    check_cancel(cancel)?;
    let bytes = fetch_bytes(client, &url, index.sha1.as_deref(), cancel).await?;
    atomic_write(&dest, &bytes)?;
    serde_json::from_slice(&bytes)
        .map_err(|err| AppError::detail("asset_index", crate::core::i18n::pick("解析资源索引失败。", "Couldn't parse the asset index."), err.to_string()))
}

async fn fetch_bytes(
    client: &reqwest::Client,
    url: &str,
    expected_sha1: Option<&str>,
    cancel: &CancellationToken,
) -> AppResult<Vec<u8>> {
    let response = tokio::select! {
        _ = cancel.cancelled() => return Err(AppError::new("cancelled", crate::core::i18n::pick("操作已取消。", "Cancelled."))),
        response = client.get(url).send() => response?,
    };
    let status = response.status();
    if !status.is_success() {
        return Err(AppError::new(
            "metadata",
            crate::tr!("获取 Minecraft 元数据失败（HTTP {status}）。", "Couldn't get Minecraft metadata (HTTP {status})."),
        ));
    }
    let bytes = tokio::select! {
        _ = cancel.cancelled() => return Err(AppError::new("cancelled", crate::core::i18n::pick("操作已取消。", "Cancelled."))),
        bytes = response.bytes() => bytes?,
    };
    if let Some(expected) = expected_sha1
        && !expected.is_empty() && !sha1_hex(&bytes).eq_ignore_ascii_case(expected) {
            return Err(AppError::new(
                "metadata_hash",
                crate::core::i18n::pick("Minecraft 元数据校验失败，请重试。", "Minecraft metadata failed verification; try again."),
            ));
        }
    Ok(bytes.to_vec())
}

/// The dedicated server's jar for a version, from the chosen source.
pub fn server_jar_task(version: &VersionJson, source: DownloadSource, dest: PathBuf) -> AppResult<DownloadTask> {
    let server = version.downloads.server.as_ref().filter(|server| server.url.is_some()).ok_or_else(|| {
        AppError::new("server_jar", crate::core::i18n::pick("这个 Minecraft 版本没有官方服务端。", "This Minecraft version has no official server."))
    })?;
    let mirror = format!("{BMCLAPI_BASE}/version/{}/server", version.id);
    let (primary, fallback) = url_for_source(source, &mirror, server.url.as_deref().unwrap_or_default());
    Ok(DownloadTask::new(crate::core::i18n::pick("Minecraft 服务端", "Minecraft server"), primary, fallback, dest, server.sha1.clone(), server.size))
}

fn url_for_source(
    source: DownloadSource,
    mirror_url: &str,
    official_url: &str,
) -> (String, Vec<String>) {
    match source {
        DownloadSource::Bmclapi => (mirror_url.to_string(), vec![official_url.to_string()]),
        DownloadSource::Official => (official_url.to_string(), Vec::new()),
    }
}

fn check_cancel(cancel: &CancellationToken) -> AppResult<()> {
    if cancel.is_cancelled() {
        Err(AppError::new("cancelled", crate::core::i18n::pick("操作已取消。", "Cancelled.")))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::mojang::version::{DownloadInfo, VersionDownloads};

    fn sample_version(server: Option<DownloadInfo>) -> VersionJson {
        VersionJson {
            id: "1.21.4".into(),
            version_type: "release".into(),
            main_class: "net.minecraft.client.main.Main".into(),
            assets: String::new(),
            asset_index: None,
            downloads: VersionDownloads { client: None, server },
            libraries: Vec::new(),
            arguments: None,
            minecraft_arguments: None,
            java_version: None,
            logging: None,
            release_time: String::new(),
            time: String::new(),
            inherits_from: None,
        }
    }

    #[test]
    fn url_for_source_routes_mirror_and_official() {
        let mirror = "https://bmclapi2.bangbang93.com/version/1.21.4/server";
        let official = "https://piston-data.mojang.com/v1/objects/abc/server.jar";

        assert_eq!(
            url_for_source(DownloadSource::Bmclapi, mirror, official),
            (mirror.to_string(), vec![official.to_string()])
        );
        assert_eq!(
            url_for_source(DownloadSource::Official, mirror, official),
            (official.to_string(), Vec::new())
        );
    }

    #[test]
    fn check_cancel_reflects_token_state() {
        let cancel = CancellationToken::new();
        assert!(check_cancel(&cancel).is_ok());

        cancel.cancel();
        let err = check_cancel(&cancel).expect_err("cancelled token should fail");
        assert_eq!(err.code(), "cancelled");
    }

    #[test]
    fn server_jar_task_rejects_missing_server_or_url() {
        let dest = PathBuf::from("/tmp/server.jar");

        let missing = sample_version(None);
        let err = server_jar_task(&missing, DownloadSource::Official, dest.clone())
            .expect_err("missing server download should fail");
        assert_eq!(err.code(), "server_jar");

        let no_url = sample_version(Some(DownloadInfo {
            sha1: Some("deadbeef".into()),
            size: Some(1024),
            url: None,
            ..DownloadInfo::default()
        }));
        let err = server_jar_task(&no_url, DownloadSource::Bmclapi, dest)
            .expect_err("server download without url should fail");
        assert_eq!(err.code(), "server_jar");
    }

    #[test]
    fn server_jar_task_builds_tasks_for_both_sources() {
        let official = "https://piston-data.mojang.com/v1/objects/0123456789abcdef/server.jar";
        let version = sample_version(Some(DownloadInfo {
            sha1: Some("0123456789abcdef0123456789abcdef01234567".into()),
            size: Some(49_152_000),
            url: Some(official.into()),
            ..DownloadInfo::default()
        }));
        let dest = PathBuf::from("/tmp/mc-server/server.jar");

        let mirror_task = server_jar_task(&version, DownloadSource::Bmclapi, dest.clone()).unwrap();
        assert_eq!(mirror_task.url, "https://bmclapi2.bangbang93.com/version/1.21.4/server");
        assert_eq!(mirror_task.fallback_urls, vec![official.to_string()]);
        assert_eq!(mirror_task.dest, dest);
        assert_eq!(mirror_task.sha1.as_deref(), Some("0123456789abcdef0123456789abcdef01234567"));
        assert_eq!(mirror_task.size, Some(49_152_000));

        let official_task = server_jar_task(&version, DownloadSource::Official, dest.clone()).unwrap();
        assert_eq!(official_task.url, official);
        assert!(official_task.fallback_urls.is_empty());
        assert_eq!(official_task.dest, dest);
        assert_eq!(official_task.sha1.as_deref(), Some("0123456789abcdef0123456789abcdef01234567"));
        assert_eq!(official_task.size, Some(49_152_000));
    }
}
