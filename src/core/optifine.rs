//! Local OptiFine installer support.
//!
//! OptiFine's copyright notice prohibits third-party mirrors and automated
//! redistribution outside <https://optifine.net/downloads>. Islet therefore
//! never fetches OptiFine from any mirror: users download the official `.jar`
//! themselves and import it locally. On Forge it loads straight from `mods`;
//! on Fabric and Quilt it is paired with open-source OptiFabric from Modrinth;
//! on Vanilla it runs OptiFine's own installer locally.
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use tokio_util::sync::CancellationToken;

use crate::core::{
    error::{AppError, AppResult},
    i18n::pick,
    instances::Instance,
    paths::AppPaths,
};

fn jar_filename(path: &Path) -> AppResult<String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::trim)
        .filter(|n| {
            !n.is_empty()
                && n.len() <= 160
                && n.to_ascii_lowercase().ends_with(".jar")
                && !n.contains(['/', '\\'])
                && *n != "."
                && *n != ".."
        })
        .ok_or_else(|| {
            AppError::new(
                "optifine",
                pick("请选择有效的 OptiFine .jar 文件。", "Please choose a valid OptiFine .jar file."),
            )
        })?;
    Ok(name.to_string())
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

/// Checks that a user-selected file is a readable zip archive containing
/// OptiFine's own classes.
pub fn looks_like_jar(path: &Path) -> bool {
    std::fs::File::open(path)
        .ok()
        .and_then(|file| zip::ZipArchive::new(file).ok())
        .is_some_and(|mut zip| {
            zip.by_name("optifine/Config.class").is_ok()
                || zip.by_name("net/optifine/Config.class").is_ok()
                || (zip.by_name("Config.class").is_ok() && zip.by_name("optifine/Installer.class").is_ok())
        })
}

fn validate_local_jar(jar_path: &Path) -> AppResult<String> {
    if !jar_path.is_file() {
        return Err(AppError::new(
            "optifine",
            pick("找不到所选的 OptiFine 文件。", "The selected OptiFine file could not be found."),
        ));
    }
    let filename = jar_filename(jar_path)?;
    if !looks_like_jar(jar_path) {
        return Err(AppError::new(
            "optifine",
            pick(
                "所选文件不是有效的 OptiFine 安装包（.jar）。请前往 optifine.net 下载官方文件后再导入。",
                "The selected file is not a valid OptiFine .jar. Download the official file from optifine.net and import it again.",
            ),
        ));
    }
    Ok(filename)
}

/// Imports a user-downloaded OptiFine `.jar` into the world's `mods` folder,
/// replacing any previously installed OptiFine jar. Fabric and Quilt also need
/// OptiFabric, installed by the caller.
pub fn install_local_mod(paths: &AppPaths, instance: &Instance, jar_path: &Path) -> AppResult<String> {
    if !["forge", "fabric", "quilt"].contains(&instance.loader.as_str()) {
        return Err(AppError::new(
            "optifine",
            pick(
                "原版和 NeoForge 不能把 OptiFine 当模组加载。请换成 Forge，或用 Fabric + Iris / Sodium 代替。",
                "Vanilla and NeoForge can't load OptiFine as a mod. Switch to Forge, or use Fabric + Iris / Sodium instead.",
            ),
        ));
    }
    let filename = validate_local_jar(jar_path)?;
    let mods = paths.instance_game_dir(&instance.id).join("mods");
    std::fs::create_dir_all(&mods)?;
    let target = mods.join(&filename);
    if !same_file(jar_path, &target) {
        std::fs::copy(jar_path, &target)?;
    }
    // An OptiFine already there is replaced, never doubled.
    for entry in std::fs::read_dir(&mods)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with("optifine")
            && (name.ends_with(".jar") || name.ends_with(".jar.disabled"))
            && name != filename.to_lowercase()
        {
            crate::core::manage::recycle_item(
                paths,
                &instance.id,
                crate::core::manage::ItemKind::Mod,
                &entry.file_name().to_string_lossy(),
                None,
            )?;
        }
    }
    Ok(filename)
}

fn find_installed_profile(versions_dir: &Path, profiles_json: &Path, base_id: &str) -> Option<PathBuf> {
    let prefix = format!("{base_id}-OptiFine_");
    if let Some(id) = std::fs::read(profiles_json)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.pointer("/profiles/OptiFine/lastVersionId").and_then(|s| s.as_str()).map(str::to_string))
        && id.starts_with(&prefix)
        && !id.contains(['/', '\\'])
    {
        let candidate = versions_dir.join(&id).join(format!("{id}.json"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let mut matches: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(versions_dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.starts_with(&prefix) {
                return None;
            }
            let json = entry.path().join(format!("{name}.json"));
            if !json.is_file() {
                return None;
            }
            let modified = std::fs::metadata(&json).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            Some((modified, json))
        })
        .collect();
    matches.sort_by_key(|(modified, _)| *modified);
    matches.pop().map(|(_, path)| path)
}

pub enum VanillaInstaller<'a> {
    Selected(&'a Path),
    Cached,
}

/// Runs the user-downloaded OptiFine `.jar` installer against a vanilla world,
/// caching a local copy inside the instance so repairs can reapply it offline.
pub async fn install_local_vanilla(
    client: &reqwest::Client,
    paths: &AppPaths,
    instance: &Instance,
    installer: VanillaInstaller<'_>,
    cancel: &CancellationToken,
) -> AppResult<String> {
    if !instance.installed {
        return Err(AppError::new(
            "optifine",
            pick("请先安装原版游戏，再导入 OptiFine。", "Install vanilla Minecraft first before importing OptiFine."),
        ));
    }
    AppPaths::validate_instance_id(&instance.id)?;
    let instance_dir = paths.instance_dir(&instance.id);
    std::fs::create_dir_all(&instance_dir)?;
    let cached_installer = instance_dir.join("optifine-installer.jar");
    let approval = paths.root.join("trusted-optifine").join(&instance.id);
    let selected = matches!(installer, VanillaInstaller::Selected(_));
    let source = match installer {
        VanillaInstaller::Selected(path) => path,
        VanillaInstaller::Cached => &cached_installer,
    };
    let filename = jar_filename(source)?;
    // Run the private snapshot whose bytes were checked. A repair may only
    // run the same bytes previously selected for this world.
    let stage = tempfile::tempdir_in(&paths.cache)?;
    let staged_jar = stage.path().join("installer.jar");
    std::fs::copy(source, &staged_jar)?;
    let digest = crate::core::util::file_sha256(&staged_jar)?;
    if !selected && !std::fs::read_to_string(&approval).is_ok_and(|expected| expected == digest) {
        return Err(AppError::new("optifine_trust", pick("请重新选择可信的 OptiFine 安装包以恢复光影。", "Select the trusted OptiFine installer again to restore shaders.")));
    }
    validate_local_jar(&staged_jar)?;
    let base: crate::core::mojang::version::VersionJson =
        serde_json::from_slice(&std::fs::read(paths.version_json(&instance.version_id))?)?;
    let java = crate::core::java::runtime::ensure_java(
        client,
        paths,
        17,
        None,
        crate::core::platform::normalize_arch(std::env::consts::ARCH),
        cancel,
        None,
    )
    .await?;
    let turn = crate::core::loaders::installer_turn(cancel).await?;
    let dir = paths.version_cache_dir(&base.id);
    std::fs::create_dir_all(&dir)?;
    crate::core::util::atomic_write(&dir.join(format!("{}.json", base.id)), &serde_json::to_vec(&base)?)?;
    let jar = dir.join(format!("{}.jar", base.id));
    if !jar.exists() {
        std::fs::copy(paths.client_jar(&base.id), &jar)?;
    }
    let profiles = paths.cache.join("launcher_profiles.json");
    crate::core::util::atomic_write(&profiles, br#"{"profiles":{}}"#)?;
    let helper = stage.path().join("InstallOptiFine.java");
    crate::core::util::atomic_write(
        &helper,
        br#"class InstallOptiFine { public static void main(String[] a) throws Exception { Class.forName("optifine.Installer").getMethod("doInstall", java.io.File.class).invoke(null, new java.io.File(a[0])); } }"#,
    )?;
    let mut command = tokio::process::Command::from(crate::core::platform::quiet_command(&java.path));
    command
        .args(["-Djava.awt.headless=true", "-cp"])
        .arg(&staged_jar)
        .arg(&helper)
        .arg(&paths.cache)
        .current_dir(stage.path())
        .kill_on_drop(true);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let output = tokio::select! {
        _ = cancel.cancelled() => return Err(AppError::new("cancelled", pick("已取消。", "Cancelled."))),
        result = tokio::time::timeout(Duration::from_secs(180), command.output()) => {
            result.map_err(|_| AppError::new("optifine", pick("OptiFine 安装超时。", "OptiFine installation timed out.")))??
        }
    };
    if !output.status.success() {
        return Err(AppError::detail(
            "optifine",
            pick("OptiFine 原版安装失败，请确认 .jar 与当前游戏版本一致。", "OptiFine vanilla installation failed. Check that the .jar matches this game version."),
            String::from_utf8_lossy(&output.stderr).to_string(),
        ));
    }
    let profile = find_installed_profile(&paths.versions, &profiles, &base.id).ok_or_else(|| {
        AppError::new(
            "optifine",
            crate::tr!(
                "未生成适用于 Minecraft {} 的 OptiFine 配置，请确认所选 .jar 与当前游戏版本一致。",
                "No OptiFine profile was created for Minecraft {}. Make sure the selected .jar matches this world's version.",
                base.id
            ),
        )
    })?;
    let overlay: crate::core::mojang::version::VersionJson = serde_json::from_slice(&std::fs::read(profile)?)?;
    drop(turn);
    let merged = crate::core::loaders::merge(&base, overlay)?;
    crate::core::util::atomic_write(&instance_dir.join("launch-version.json"), &serde_json::to_vec_pretty(&merged)?)?;
    if selected {
        let mut tmp = tempfile::NamedTempFile::new_in(&instance_dir)?;
        std::io::copy(&mut std::fs::File::open(&staged_jar)?, tmp.as_file_mut())?;
        tmp.persist(&cached_installer).map_err(|err| err.error)?;
        crate::core::util::atomic_write(&approval, digest.as_bytes())?;
    }
    crate::core::util::atomic_write(
        &instance_dir.join("optifine.json"),
        &serde_json::to_vec(&serde_json::json!({ "minecraft": instance.version_id, "filename": filename }))?,
    )?;
    Ok(filename)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn write_fake_optifine_jar(path: &Path, entry_name: &str) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file(entry_name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"cafebabe").unwrap();
        zip.finish().unwrap();
    }

    #[tokio::test]
    async fn unapproved_cached_installer_stops_before_any_installation() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path()).unwrap();
        let instance = Instance { id: uuid::Uuid::new_v4().to_string(), installed: true, ..Instance::default() };
        std::fs::create_dir_all(paths.instance_dir(&instance.id)).unwrap();
        write_fake_optifine_jar(&paths.instance_dir(&instance.id).join("optifine-installer.jar"), "optifine/Config.class");
        let result = install_local_vanilla(&reqwest::Client::new(), &paths, &instance, VanillaInstaller::Cached, &CancellationToken::new()).await;
        assert_eq!(result.unwrap_err().code(), "optifine_trust");
    }

    #[test]
    fn validates_local_jar_and_replaces_existing_mod() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path().to_path_buf()).unwrap();
        let instance = Instance {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Forge Test".into(),
            version_id: "1.20.1".into(),
            loader: "forge".into(),
            loader_version: Some("47.2.0".into()),
            ..Instance::default()
        };

        let bad = dir.path().join("not-optifine.jar");
        write_fake_optifine_jar(&bad, "META-INF/MANIFEST.MF");
        assert!(!looks_like_jar(&bad));
        assert!(install_local_mod(&paths, &instance, &bad).is_err());

        let old_mods = paths.instance_game_dir(&instance.id).join("mods");
        std::fs::create_dir_all(&old_mods).unwrap();
        write_fake_optifine_jar(&old_mods.join("OptiFine_1.20.1_HD_U_I5.jar"), "optifine/Config.class");

        let incoming = dir.path().join("OptiFine_1.20.1_HD_U_I6.jar");
        write_fake_optifine_jar(&incoming, "net/optifine/Config.class");
        assert!(looks_like_jar(&incoming));

        let installed = install_local_mod(&paths, &instance, &incoming).unwrap();
        assert_eq!(installed, "OptiFine_1.20.1_HD_U_I6.jar");
        assert!(old_mods.join("OptiFine_1.20.1_HD_U_I6.jar").is_file());
        assert!(!old_mods.join("OptiFine_1.20.1_HD_U_I5.jar").exists());

        // Re-importing the already-installed file in place must not truncate it.
        let again = install_local_mod(&paths, &instance, &old_mods.join("OptiFine_1.20.1_HD_U_I6.jar")).unwrap();
        assert_eq!(again, "OptiFine_1.20.1_HD_U_I6.jar");
        assert!(looks_like_jar(&old_mods.join("OptiFine_1.20.1_HD_U_I6.jar")));
    }

    #[test]
    fn discovers_vanilla_profile_from_launcher_profiles_or_versions_dir() {
        let dir = tempfile::tempdir().unwrap();
        let versions = dir.path().join("versions");
        let target_dir = versions.join("1.20.1-OptiFine_HD_U_I6");
        std::fs::create_dir_all(&target_dir).unwrap();
        let target_json = target_dir.join("1.20.1-OptiFine_HD_U_I6.json");
        std::fs::write(&target_json, b"{}").unwrap();

        let profiles = dir.path().join("launcher_profiles.json");
        std::fs::write(&profiles, br#"{"profiles":{"OptiFine":{"lastVersionId":"1.20.1-OptiFine_HD_U_I6"}}}"#).unwrap();
        assert_eq!(find_installed_profile(&versions, &profiles, "1.20.1").as_deref(), Some(target_json.as_path()));
        assert_eq!(find_installed_profile(&versions, &profiles, "1.21.4"), None);

        // Fallback when launcher_profiles.json does not record lastVersionId.
        std::fs::write(&profiles, br#"{"profiles":{}}"#).unwrap();
        assert_eq!(find_installed_profile(&versions, &profiles, "1.20.1").as_deref(), Some(target_json.as_path()));
    }
}
