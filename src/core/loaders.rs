use crate::core::{
    download::{self, DownloadProgress, DownloadTask},
    error::{AppError, AppResult},
    fabric::valid_version,
    java::detect::JavaInstallation,
    mojang::version::{Arguments, VersionJson},
    paths::AppPaths,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

pub async fn list(
    client: &reqwest::Client,
    loader: &str,
    minecraft: &str,
) -> AppResult<Vec<LoaderVersion>> {
    list_with_source(client, loader, minecraft, crate::core::settings::DownloadSource::Bmclapi).await
}

pub async fn list_with_source(
    client: &reqwest::Client,
    loader: &str,
    minecraft: &str,
    source: crate::core::settings::DownloadSource,
) -> AppResult<Vec<LoaderVersion>> {
    if !valid_version(minecraft) {
        return Err(AppError::new("loader", crate::core::i18n::pick("Minecraft 版本号无效。", "Invalid Minecraft version.")));
    }
    if ["liteloader", "cleanroom"].contains(&loader) { return crate::core::extra_loaders::list(client, loader, minecraft).await; }
    if loader == "vanilla" {
        return Ok(vec![]);
    }
    let mut versions = if ["neoforge", "forge"].contains(&loader) && source == crate::core::settings::DownloadSource::Bmclapi {
        // BMCLAPI publishes exact Minecraft-to-Forge/NeoForge mappings with low
        // domestic latency; fall back to upstream Maven metadata on any error.
        #[derive(Deserialize)]
        struct Entry {
            version: String,
            mcversion: String,
            #[serde(default)]
            branch: Option<String>,
        }
        let endpoint = if loader == "neoforge" {
            format!("https://bmclapi2.bangbang93.com/neoforge/list/{minecraft}")
        } else {
            format!("https://bmclapi2.bangbang93.com/forge/minecraft/{minecraft}")
        };
        let mirror = async {
            client
                .get(endpoint)
                .timeout(Duration::from_secs(12))
                .send()
                .await?
                .error_for_status()?
                .json::<Vec<Entry>>()
                .await
        }
        .await;
        match mirror {
            Ok(entries) => entries
                .into_iter()
                .filter(|e| e.mcversion == minecraft)
                .map(|e| {
                    let version = if loader == "forge" {
                        format_bmclapi_forge_version(&e.version, e.branch.as_deref())
                    } else {
                        e.version
                    };
                    LoaderVersion {
                        stable: !version.contains("beta")
                            && !version.contains("alpha")
                            && !version.contains("rc"),
                        version,
                    }
                })
                .collect(),
            Err(_) => upstream_maven_versions(client, loader, minecraft).await?,
        }
    } else if let Some(flavor) = crate::core::fabric::Flavor::of(loader) {
        #[derive(Deserialize)]
        struct Entry {
            loader: Listed,
        }
        #[derive(Deserialize)]
        struct Listed {
            version: String,
            stable: Option<bool>,
        }
        let entries: Vec<Entry> = crate::core::fabric::loader_entries(flavor, client, minecraft, source).await?;
        entries
            .into_iter()
            .map(|e| LoaderVersion {
                stable: e.loader.stable.unwrap_or_else(|| !e.loader.version.contains('-')),
                version: e.loader.version,
            })
            .collect::<Vec<_>>()
    } else {
        upstream_maven_versions(client, loader, minecraft).await?
    };
    versions.retain(|v| valid_version(&v.version));
    versions.sort_by_cached_key(|v| (std::cmp::Reverse(v.stable), std::cmp::Reverse(numeric_key(&v.version)), std::cmp::Reverse(v.version.clone())));
    versions.dedup_by(|a, b| a.version == b.version);
    Ok(versions)
}
async fn upstream_maven_versions(
    client: &reqwest::Client,
    loader: &str,
    minecraft: &str,
) -> AppResult<Vec<LoaderVersion>> {
    let (url, prefix) = match loader {
        "forge" => (
            "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml",
            format!("{minecraft}-"),
        ),
        "neoforge" => (
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml",
            neo_prefix(minecraft).ok_or_else(|| {
                AppError::new(
                    "loader",
                    crate::core::i18n::pick(
                        "NeoForge 支持 Minecraft 1.20.2 及更新版本。",
                        "NeoForge supports Minecraft 1.20.2 and later.",
                    ),
                )
            })?,
        ),
        _ => {
            return Err(AppError::new(
                "loader",
                crate::core::i18n::pick("未知的加载器。", "Unknown loader."),
            ));
        }
    };
    let xml = client
        .get(url)
        .timeout(Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    Ok(parse_versions(&xml)
        .into_iter()
        .filter(|v| v.starts_with(&prefix))
        .map(|v| {
            let version = if loader == "forge" {
                v.strip_prefix(&prefix).unwrap().to_string()
            } else {
                v
            };
            LoaderVersion {
                stable: !version.contains("beta")
                    && !version.contains("alpha")
                    && !version.contains("rc"),
                version,
            }
        })
        .collect())
}

fn numeric_key(v: &str) -> Vec<u32> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse().ok())
        .collect()
}
fn neo_prefix(mc: &str) -> Option<String> {
    let parts: Vec<u32> = mc
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if parts.first() == Some(&1)
        && parts.len() >= 2
        && (parts[1] > 20 || (parts[1] == 20 && parts.get(2).copied().unwrap_or(0) >= 2))
    {
        Some(format!(
            "{}.{}.",
            parts[1],
            parts.get(2).copied().unwrap_or(0)
        ))
    } else if parts.first().is_some_and(|year| *year >= 26) && parts.len() >= 2 {
        Some(format!("{mc}."))
    } else {
        None
    }
}
fn parse_versions(xml: &str) -> Vec<String> {
    xml.split("<version>")
        .skip(1)
        .filter_map(|s| {
            s.split_once("</version>")
                .map(|(v, _)| v.trim().to_string())
        })
        .collect()
}

pub fn installer_url(loader: &str, mc: &str, version: &str) -> AppResult<String> {
    if !valid_version(mc) || !valid_version(version) {
        return Err(AppError::new("loader", crate::core::i18n::pick("加载器版本号无效。", "Invalid loader version.")));
    }
    match loader {
        "forge" => Ok(format!(
            "https://maven.minecraftforge.net/net/minecraftforge/forge/{mc}-{version}/forge-{mc}-{version}-installer.jar"
        )),
        "neoforge" => Ok(format!(
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar"
        )),
        _ => Err(AppError::new("loader", crate::core::i18n::pick("加载器不使用此安装器。", "This loader doesn't use an installer."))),
    }
}

/// BMCLAPI separates legacy Forge branch suffixes (e.g. `branch: "1.7.10"` or
/// `"1.8.9"`) from `version`; Maven's installer path requires `<version>-<branch>`.
fn format_bmclapi_forge_version(version: &str, branch: Option<&str>) -> String {
    let version = version.trim();
    match branch.map(str::trim).filter(|b| !b.is_empty()) {
        Some(b) if !version.ends_with(&format!("-{b}")) => format!("{version}-{b}"),
        _ => version.to_string(),
    }
}

/// The official Forge or NeoForge installer in the shared cache, checked
/// against the SHA-1 its maven (or the mirror) publishes.
pub async fn fetch_installer_with_source(
    client: &reqwest::Client,
    paths: &AppPaths,
    loader: &str,
    mc: &str,
    version: &str,
    cancel: &CancellationToken,
    source: crate::core::settings::DownloadSource,
) -> AppResult<std::path::PathBuf> {
    let url = installer_url(loader, mc, version)?;
    let mut official_hash: Option<String> = None;
    let mut last_err: Option<String> = None;
    for attempt in 0..2 {
        match client
            .get(format!("{url}.sha1"))
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(resp) => match resp.error_for_status() {
                Ok(ok) => match ok.text().await {
                    Ok(text) => {
                        official_hash = Some(text.split_whitespace().next().unwrap_or("").to_string());
                        break;
                    }
                    Err(e) => last_err = Some(e.to_string()),
                },
                Err(e) => last_err = Some(e.to_string()),
            },
            Err(e) => last_err = Some(e.to_string()),
        }
        if attempt == 0 && !cancel.is_cancelled() {
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    }
    let mirror = mirror_url(&url);
    // Always verify loader installers against the authoritative official SHA-1;
    // never trust a self-attested checksum returned by the same download mirror.
    let hash = match official_hash {
        Some(h) if h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()) => h,
        Some(_) => {
            return Err(AppError::new(
                "loader",
                crate::core::i18n::pick("官方加载器 SHA-1 校验值格式无效。", "The official loader SHA-1 hash is malformed."),
            ));
        }
        None => {
            return Err(AppError::detail(
                "loader",
                crate::core::i18n::pick(
                    "无法从官方源获取加载器 SHA-1 校验值，请检查网络连接或代理设置后重试。",
                    "Couldn't fetch the official loader SHA-1 hash. Check your network or proxy settings and try again.",
                ),
                last_err.unwrap_or_default(),
            ));
        }
    };
    let installer = paths
        .cache
        .join("installers")
        .join(format!("{loader}-{mc}-{version}.jar"));
    let (primary, fallbacks) = if source == crate::core::settings::DownloadSource::Bmclapi {
        (
            mirror_attempt(&mirror),
            vec![mirror_attempt(&mirror), mirror_attempt(&mirror), url],
        )
    } else {
        (url, vec![mirror_attempt(&mirror)])
    };
    let task = DownloadTask::new(
        crate::core::i18n::pick("加载器安装器", "Loader installer"),
        primary,
        fallbacks,
        installer.clone(),
        Some(hash),
        None,
    );
    download::download_all(
        vec![task.clone()],
        client.clone(),
        1,
        cancel.clone(),
        Arc::new(DownloadProgress::new(&[task])),
    )
    .await?;
    Ok(installer)
}

/// Run the official installer in the shared cache, where no user saves live.
#[allow(clippy::too_many_arguments)]
pub async fn install(
    client: &reqwest::Client,
    paths: &AppPaths,
    base: &VersionJson,
    loader: &str,
    pinned: Option<&str>,
    java: &JavaInstallation,
    cancel: &CancellationToken,
    report: crate::core::java::runtime::JavaProgress,
) -> AppResult<(VersionJson, String)> {
    install_with_source(
        client,
        paths,
        base,
        loader,
        pinned,
        java,
        cancel,
        report,
        crate::core::settings::DownloadSource::Bmclapi,
    )
    .await
}

/// Run the official installer in the shared cache, respecting the chosen download source.
#[allow(clippy::too_many_arguments)]
pub async fn install_with_source(
    client: &reqwest::Client,
    paths: &AppPaths,
    base: &VersionJson,
    loader: &str,
    pinned: Option<&str>,
    java: &JavaInstallation,
    cancel: &CancellationToken,
    report: crate::core::java::runtime::JavaProgress,
    source: crate::core::settings::DownloadSource,
) -> AppResult<(VersionJson, String)> {
    let versions = list_with_source(client, loader, &base.id, source).await?;
    let selected = match pinned {
        Some(v) if versions.iter().any(|e| e.version == v) => v.to_string(),
        Some(_) => {
            return Err(AppError::new(
                "loader",
                crate::core::i18n::pick("所选加载器与 Minecraft 版本不匹配，请刷新版本列表。", "The chosen loader doesn't match the Minecraft version; refresh the version list."),
            ));
        }
        None => versions
            .first()
            .ok_or_else(|| AppError::new("loader", crate::core::i18n::pick("这个 Minecraft 版本没有可用的加载器。", "No loader is available for this Minecraft version.")))?
            .version
            .clone(),
    };
    report(crate::core::i18n::pick("正在下载并校验加载器安装器", "Downloading and verifying the loader installer"), 0, 0);
    let installer = fetch_installer_with_source(client, paths, loader, &base.id, &selected, cancel, source).await?;
    let (profile_id, dependency_tasks) = {
        use std::io::Read;
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&installer)?)
            .map_err(|e| AppError::detail("loader", crate::core::i18n::pick("安装器损坏。", "The installer is damaged."), e.to_string()))?;
        let value: serde_json::Value = serde_json::from_reader(
            archive
                .by_name("install_profile.json")
                .map_err(|e| AppError::detail("loader", crate::core::i18n::pick("缺少安装器配置。", "The installer profile is missing."), e.to_string()))?
                .take(16 * 1024 * 1024),
        )?;
        let profile_id = value
            .get("version")
            .and_then(|v| v.as_str())
            .or_else(|| value.pointer("/versionInfo/id").and_then(|v| v.as_str()))
            .ok_or_else(|| AppError::new("loader", crate::core::i18n::pick("安装器缺少版本标识。", "The installer has no version id.")))?
            .to_string();
        if value.get("versionInfo").is_some() {
            let overlay = legacy_forge(paths, base, &value, &mut archive)?;
            drop(archive);
            let merged = merge(base, overlay)?;
            complete_libraries(client, paths, &merged, cancel).await?;
            return Ok((merged, selected));
        }
        let mut dependencies = Vec::new();
        if ["forge", "neoforge"].contains(&loader) {
            let json = value
                .get("json")
                .and_then(|v| v.as_str())
                .unwrap_or("/version.json")
                .trim_start_matches('/');
            let overlay: Option<serde_json::Value> = archive
                .by_name(json)
                .ok()
                .and_then(|entry| serde_json::from_reader(entry.take(16 * 1024 * 1024)).ok());
            dependencies = collect_installer_dependencies(paths, &value, overlay.as_ref(), source)?;
        }
        (profile_id, dependencies)
    };
    if !dependency_tasks.is_empty() {
        let progress_msg = crate::core::i18n::pick(
            "正在下载并校验加载器依赖库",
            "Downloading and verifying loader libraries",
        );
        report(progress_msg, 0, 0);
        let progress = Arc::new(DownloadProgress::new(&dependency_tasks));
        let download = download::download_all(
            dependency_tasks,
            client.clone(),
            16,
            cancel.clone(),
            progress.clone(),
        );
        tokio::pin!(download);
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        loop {
            tokio::select! {
                result = &mut download => { result?; break; },
                _ = tick.tick() => { let p = progress.snapshot(); report(progress_msg, p.bytes_done, p.bytes_total); }
            }
        }
    }
    if !valid_version(&profile_id) {
        return Err(AppError::new("loader", crate::core::i18n::pick("安装器版本路径无效。", "Invalid installer version path.")));
    }
    let _turn = installer_turn(cancel).await?;
    let base_dir = paths.version_cache_dir(&base.id);
    crate::core::util::atomic_write(
        &base_dir.join(format!("{}.json", base.id)),
        &serde_json::to_vec_pretty(base)?,
    )?;
    let vanilla_jar = base_dir.join(format!("{}.jar", base.id));
    if !vanilla_jar.exists()
        && std::fs::hard_link(paths.client_jar(&base.id), &vanilla_jar).is_err()
    {
        std::fs::copy(paths.client_jar(&base.id), &vanilla_jar)?;
    }
    let profiles = paths.cache.join("launcher_profiles.json");
    if !profiles.exists() {
        crate::core::util::atomic_write(&profiles, br#"{"profiles":{}}"#)?;
    }
    let log_path = paths
        .cache
        .join("installers")
        .join(format!("{loader}-{}-{selected}.log", base.id));
    let log = std::fs::File::create(&log_path)?;
    let mut command = crate::core::platform::quiet_command(&java.path);
    command
        .args(["-Djava.awt.headless=true", "-Dfile.encoding=UTF-8", "-jar"])
        .arg(&installer)
        .arg("--installClient")
        .arg(&paths.cache)
        .current_dir(installer.parent().unwrap())
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    if loader == "neoforge" {
        command.arg("--offline");
    }
    let mut command = tokio::process::Command::from(command);
    command.kill_on_drop(true);
    let mut child = command.spawn()?;
    report(
        crate::core::i18n::pick("正在运行官方加载器安装器（日志保存在 cache/installers）", "Running the official loader installer (logs in cache/installers)"),
        0,
        0,
    );
    let status = tokio::select! {
        _ = cancel.cancelled() => { let _ = child.kill().await; return Err(AppError::new("cancelled", crate::core::i18n::pick("加载器安装已取消。", "Loader install cancelled."))); },
        result = tokio::time::timeout(Duration::from_secs(1800), child.wait()) => result.map_err(|_| AppError::new("loader", crate::core::i18n::pick("加载器安装超时，请检查网络和安装日志。", "The loader install timed out; check the network and the install log.")))??,
    };
    if !status.success() {
        return Err(AppError::new(
            "loader",
            crate::tr!("{loader} 安装失败，请查看 {}", "{loader} failed to install; see {}", log_path.display()),
        ));
    }
    let installed = paths
        .versions
        .join(&profile_id)
        .join(format!("{profile_id}.json"));
    if !installed.is_file() {
        return Err(AppError::new(
            "loader",
            crate::tr!("安装器没有生成客户端配置；请查看 {}", "The installer made no client profile; see {}", log_path.display()),
        ));
    }
    let overlay: VersionJson = serde_json::from_slice(&std::fs::read(installed)?)?;
    Ok((merge(base, overlay)?, selected))
}

/// Waits until no other installer runs. They all work in the shared cache
/// folder, through the same `launcher_profiles.json`, so one at a time: hold
/// this from preparing that folder until the result has been read.
pub(crate) async fn installer_turn(cancel: &CancellationToken) -> AppResult<tokio::sync::MutexGuard<'static, ()>> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    download::unless_cancelled(cancel, async { Ok(TURN.lock().await) }).await
}

/// Collects remote library downloads from a modern Forge or NeoForge
/// `install_profile.json` and embedded `version.json`, so Islet can fetch and
/// verify them concurrently before running the Java installer.
fn collect_installer_dependencies(
    paths: &AppPaths,
    profile: &serde_json::Value,
    overlay: Option<&serde_json::Value>,
    source: crate::core::settings::DownloadSource,
) -> AppResult<Vec<DownloadTask>> {
    let mut dependencies = Vec::new();
    let mut seen = HashSet::new();
    let profile_libs = profile
        .get("libraries")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten();
    let overlay_libs = overlay
        .and_then(|o| o.get("libraries"))
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten();
    for library in profile_libs.chain(overlay_libs) {
        let Some(artifact) = library.pointer("/downloads/artifact") else {
            continue;
        };
        // Processor outputs and jars embedded under maven/ inside the installer
        // carry an empty URL and are materialized locally by the installer.
        let Some(url) = artifact
            .get("url")
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("https://"))
        else {
            continue;
        };
        let Some(path) = artifact.get("path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        crate::core::java::runtime::safe_archive_path(path)?;
        if !seen.insert(path.to_string()) {
            continue;
        }
        // Only pre-download entries with a valid SHA-1; leave anything else to the official installer.
        let Some(hash) = artifact
            .get("sha1")
            .and_then(|v| v.as_str())
            .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            continue;
        };
        let mirror = mirror_url(url);
        let maven_central = format!("https://repo.maven.apache.org/maven2/{path}");
        let (primary, fallbacks) = if source == crate::core::settings::DownloadSource::Bmclapi && mirror != url {
            (
                mirror_attempt(&mirror),
                vec![
                    mirror_attempt(&mirror),
                    mirror_attempt(&mirror),
                    maven_central,
                    url.to_string(),
                ],
            )
        } else if mirror != url {
            (
                url.to_string(),
                vec![maven_central, mirror_attempt(&mirror)],
            )
        } else {
            (url.to_string(), vec![maven_central])
        };
        dependencies.push(DownloadTask::new(
            path,
            primary,
            fallbacks,
            paths.library_path(path),
            Some(hash.to_string()),
            artifact.get("size").and_then(|v| v.as_u64()),
        ));
    }
    Ok(dependencies)
}

/// Profiles extracted from the old GUI-only installer still need their
/// LaunchWrapper, Scala and ASM libraries before they can be launched.
async fn complete_libraries(client: &reqwest::Client, paths: &AppPaths, version: &VersionJson, cancel: &CancellationToken) -> AppResult<()> {
    let mut tasks = Vec::new();
    for library in &version.libraries {
        let Some(artifact) = library.downloads.as_ref().and_then(|d| d.artifact.as_ref()) else { continue };
        let Some(relative) = crate::core::mojang::version::artifact_path(library) else { continue };
        crate::core::java::runtime::safe_archive_path(&relative)?;
        let target = paths.library_path(&relative);
        if target.is_file() { continue; }
        let Some(url) = artifact.url.as_ref().filter(|u| u.starts_with("https://")) else { continue };
        tasks.push(DownloadTask::new(&library.name, url, vec![format!("https://libraries.minecraft.net/{relative}")], target, artifact.sha1.clone(), artifact.size));
    }
    let progress = Arc::new(DownloadProgress::new(&tasks));
    download::download_all(tasks, client.clone(), 4, cancel.clone(), progress).await
}

/// Forge installers older than 1.12.2-14.23.5.2847 (1.7.10, 1.8.9, 1.10.2 …)
/// cannot install a client without their window. Their profile already holds
/// the finished version JSON (`versionInfo`) and the Forge jar
/// (`install.filePath`), so those are laid out directly instead.
fn legacy_forge(
    paths: &AppPaths,
    base: &VersionJson,
    profile: &serde_json::Value,
    archive: &mut zip::ZipArchive<std::fs::File>,
) -> AppResult<VersionJson> {
    let incomplete = || AppError::new("loader", crate::core::i18n::pick("旧版 Forge 安装器的内容不完整。", "The old Forge installer is incomplete."));
    let text = |pointer: &str| profile.pointer(pointer).and_then(|v| v.as_str()).ok_or_else(incomplete);
    let coordinate = text("/install/path")?;
    let relative = crate::core::mojang::version::maven_path(coordinate).ok_or_else(incomplete)?;
    crate::core::java::runtime::safe_archive_path(&relative)?;
    let target = paths.library_path(&relative);
    let mut entry = archive.by_name(text("/install/filePath")?).map_err(|_| incomplete())?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut bytes)?;
    crate::core::util::atomic_write(&target, &bytes)?;

    let mut info = profile.get("versionInfo").cloned().ok_or_else(incomplete)?;
    // The vanilla libraries come from the base version, which has their
    // downloads and checksums; only Forge's own are added.
    let known: HashSet<String> = base.libraries.iter().map(|library| library_key(&library.name)).collect();
    let mut libraries = Vec::new();
    for library in info.get("libraries").and_then(|v| v.as_array()).into_iter().flatten() {
        let Some(name) = library.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        if library.get("clientreq").and_then(|v| v.as_bool()) == Some(false) || known.contains(&library_key(name)) {
            continue;
        }
        let Some(path) = crate::core::mojang::version::maven_path(name) else {
            continue;
        };
        crate::core::java::runtime::safe_archive_path(&path)?;
        let url = if name == coordinate {
            // Forge's maven only has this jar under its "-universal" name.
            format!("https://maven.minecraftforge.net/{}-universal.jar", path.trim_end_matches(".jar"))
        } else {
            match library.get("url").and_then(|v| v.as_str()) {
                Some(root) => format!("{}{path}", legacy_maven(root)),
                None => format!("https://libraries.minecraft.net/{path}"),
            }
        };
        libraries.push(serde_json::json!({ "name": name, "downloads": { "artifact": { "path": path, "url": url } } }));
    }
    info["libraries"] = serde_json::Value::Array(libraries);
    if info.get("inheritsFrom").is_none() {
        info["inheritsFrom"] = serde_json::json!(base.id);
    }
    Ok(serde_json::from_value(info)?)
}

/// Old profiles name Forge's retired plain-HTTP maven.
fn legacy_maven(root: &str) -> String {
    let root = root.trim_end_matches('/');
    if root.contains("files.minecraftforge.net") || root.contains("maven.minecraftforge.net") {
        "https://maven.minecraftforge.net/".into()
    } else {
        format!("{}/", root.replacen("http://", "https://", 1))
    }
}

pub fn merge(base: &VersionJson, overlay: VersionJson) -> AppResult<VersionJson> {
    if overlay.inherits_from.as_deref() != Some(&base.id) {
        return Err(AppError::new("loader", crate::core::i18n::pick("加载器配置与游戏版本不匹配。", "The loader profile doesn't match the game version.")));
    }
    let mut merged = base.clone();
    merged.main_class = overlay.main_class;
    if let Some(legacy) = overlay.minecraft_arguments {
        merged.minecraft_arguments = Some(legacy);
        merged.arguments = None;
    }
    if let Some(args) = overlay.arguments {
        let target = merged.arguments.get_or_insert_with(Arguments::default);
        target.game.extend(args.game);
        target.jvm.extend(args.jvm);
    }
    if overlay.java_version.is_some() {
        merged.java_version = overlay.java_version;
    }
    for library in overlay.libraries {
        if let Some(path) = crate::core::mojang::version::artifact_path(&library) {
            crate::core::java::runtime::safe_archive_path(&path)?;
        }
        let key = library_key(&library.name);
        merged.libraries.retain(|old| library_key(&old.name) != key);
        merged.libraries.push(library);
    }
    Ok(merged)
}

fn library_key(name: &str) -> String {
    let (coordinate, extension) = name.split_once('@').unwrap_or((name, "jar"));
    let parts: Vec<_> = coordinate.split(':').collect();
    format!(
        "{}:{}:{}@{}",
        parts.first().unwrap_or(&""),
        parts.get(1).unwrap_or(&""),
        parts.get(3).unwrap_or(&""),
        extension
    )
}
fn mirror_url(url: &str) -> String {
    for root in [
        "https://maven.neoforged.net/releases/",
        "https://maven.minecraftforge.net/",
        "https://libraries.minecraft.net/",
        "https://repo.maven.apache.org/maven2/",
        "https://repo1.maven.org/maven2/",
    ] {
        if let Some(path) = url.strip_prefix(root) {
            return format!("https://bmclapi2.bangbang93.com/maven/{path}");
        }
    }
    url.to_string()
}
fn mirror_attempt(url: &str) -> String {
    if url.starts_with("https://bmclapi2.bangbang93.com/") {
        format!("{url}?islet={}", uuid::Uuid::new_v4())
    } else {
        url.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_forge_profiles_install_without_the_installer_window() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path()).unwrap();
        let coordinate = "net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10";
        let profile = serde_json::json!({
            "install": { "path": coordinate, "filePath": "forge-1.7.10-10.13.4.1614-1.7.10-universal.jar" },
            "versionInfo": {
                "id": "1.7.10-Forge10.13.4.1614-1.7.10", "type": "release",
                "mainClass": "net.minecraft.launchwrapper.Launch",
                "minecraftArguments": "--username ${auth_player_name} --tweakClass cpw.mods.fml.common.launcher.FMLTweaker",
                "libraries": [
                    { "name": coordinate, "url": "http://files.minecraftforge.net/maven/" },
                    { "name": "net.minecraft:launchwrapper:1.12" },
                    { "name": "org.scala-lang:scala-library:2.11.1", "url": "http://files.minecraftforge.net/maven/", "clientreq": true },
                    { "name": "com.typesafe:config:1.2.1", "clientreq": false },
                    { "name": "com.google.guava:guava:17.0" }
                ]
            }
        });
        let installer = dir.path().join("installer.jar");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&installer).unwrap());
        zip.start_file("forge-1.7.10-10.13.4.1614-1.7.10-universal.jar", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"forge").unwrap();
        zip.finish().unwrap();
        let base: VersionJson = serde_json::from_value(serde_json::json!({
            "id": "1.7.10", "type": "release", "mainClass": "net.minecraft.client.main.Main",
            "minecraftArguments": "--username ${auth_player_name}",
            "libraries": [{ "name": "com.google.guava:guava:17.0" }]
        }))
        .unwrap();

        let mut archive = zip::ZipArchive::new(std::fs::File::open(&installer).unwrap()).unwrap();
        let merged = merge(&base, legacy_forge(&paths, &base, &profile, &mut archive).unwrap()).unwrap();
        let jar = paths.library_path("net/minecraftforge/forge/1.7.10-10.13.4.1614-1.7.10/forge-1.7.10-10.13.4.1614-1.7.10.jar");
        assert_eq!(std::fs::read(jar).unwrap(), b"forge");
        assert_eq!(merged.main_class, "net.minecraft.launchwrapper.Launch");
        assert!(merged.minecraft_arguments.unwrap().contains("FMLTweaker"));
        let urls: Vec<String> = merged
            .libraries
            .iter()
            .filter_map(|l| l.downloads.as_ref()?.artifact.as_ref()?.url.clone())
            .collect();
        assert!(urls.iter().any(|u| u.ends_with("forge-1.7.10-10.13.4.1614-1.7.10-universal.jar")));
        assert!(urls.contains(&"https://libraries.minecraft.net/net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar".to_string()));
        assert!(urls.contains(&"https://maven.minecraftforge.net/org/scala-lang/scala-library/2.11.1/scala-library-2.11.1.jar".to_string()));
        assert!(!merged.libraries.iter().any(|l| l.name.starts_with("com.typesafe:config")));
        assert_eq!(merged.libraries.iter().filter(|l| l.name.starts_with("com.google.guava")).count(), 1);
    }
    #[test]
    fn metadata_matches_exact_minecraft_branch() {
        assert_eq!(neo_prefix("1.21.1"), Some("21.1.".into()));
        assert_eq!(neo_prefix("1.21"), Some("21.0.".into()));
        assert!(neo_prefix("1.20.1").is_none());
        assert!(numeric_key("47.10.0") > numeric_key("47.9.9"));
        assert_eq!(
            parse_versions("<versions><version>47.1.0</version></versions>"),
            vec!["47.1.0"]
        );
        assert!(installer_url("forge", "../x", "47.1.0").is_err());
    }

    #[test]
    fn modern_forge_and_neoforge_dependencies_use_mirror_and_skip_processor_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path()).unwrap();
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let profile = serde_json::json!({
            "libraries": [
                {
                    "name": "net.minecraftforge:forge:1.20.1-47.2.0:client",
                    "downloads": { "artifact": { "path": "net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-client.jar", "url": "", "sha1": sha } }
                },
                {
                    "name": "net.minecraftforge:unsafe:0.2.0",
                    "downloads": { "artifact": { "path": "net/minecraftforge/unsafe/0.2.0/unsafe-0.2.0.jar", "url": "https://maven.minecraftforge.net/net/minecraftforge/unsafe/0.2.0/unsafe-0.2.0.jar", "sha1": sha, "size": 42 } }
                }
            ]
        });
        let overlay = serde_json::json!({
            "libraries": [
                {
                    "name": "org.ow2.asm:asm:9.6",
                    "downloads": { "artifact": { "path": "org/ow2/asm/asm/9.6/asm-9.6.jar", "url": "https://libraries.minecraft.net/org/ow2/asm/asm/9.6/asm-9.6.jar", "sha1": sha, "size": 99 } }
                }
            ]
        });
        let tasks = collect_installer_dependencies(
            &paths,
            &profile,
            Some(&overlay),
            crate::core::settings::DownloadSource::Bmclapi,
        )
        .unwrap();
        assert_eq!(tasks.len(), 2);
        assert!(tasks[0].url.starts_with("https://bmclapi2.bangbang93.com/maven/net/minecraftforge/"));
        assert!(tasks[1].url.starts_with("https://bmclapi2.bangbang93.com/maven/org/ow2/asm/"));

        let official = collect_installer_dependencies(
            &paths,
            &profile,
            Some(&overlay),
            crate::core::settings::DownloadSource::Official,
        )
        .unwrap();
        assert_eq!(official[0].url, "https://maven.minecraftforge.net/net/minecraftforge/unsafe/0.2.0/unsafe-0.2.0.jar");
        assert_eq!(format_bmclapi_forge_version("10.13.4.1614", Some("1.7.10")), "10.13.4.1614-1.7.10");
        assert_eq!(format_bmclapi_forge_version("11.15.1.2318-1.8.9", Some("1.8.9")), "11.15.1.2318-1.8.9");
        assert_eq!(format_bmclapi_forge_version("47.2.0", None), "47.2.0");
    }
}
