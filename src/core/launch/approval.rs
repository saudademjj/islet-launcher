//! Native approval for advanced options that affect the process a world runs.
use std::path::PathBuf;

use crate::core::{
    error::{AppError, AppResult},
    i18n::pick,
    instances::LaunchConfig,
    paths::AppPaths,
};
use sha2::{Digest, Sha256};

/// A new launch option must be classified here. Window size is inert.
pub fn fields(config: &LaunchConfig) -> [(&'static str, &str); 6] {
    let LaunchConfig {
        jvm_args,
        game_args,
        env,
        wrapper,
        pre_launch,
        post_exit,
        window_width: _,
        window_height: _,
    } = config;
    [
        (pick("JVM 参数", "JVM arguments"), jvm_args),
        (pick("游戏参数", "Game arguments"), game_args),
        (pick("环境变量", "Environment"), env),
        (pick("包装程序", "Wrapper"), wrapper),
        (pick("启动前命令", "Before launch"), pre_launch),
        (pick("退出后命令", "After exit"), post_exit),
    ]
}

fn fingerprint(config: &LaunchConfig) -> Option<String> {
    let values = fields(config).map(|(_, value)| value);
    if values.iter().all(|value| value.trim().is_empty()) {
        return None;
    }
    let mut hash = Sha256::new();
    for value in values {
        hash.update((value.len() as u64).to_be_bytes());
        hash.update(value.as_bytes());
    }
    Some(hex::encode(hash.finalize()))
}

fn approval_file(paths: &AppPaths, instance: Option<&str>) -> AppResult<PathBuf> {
    if let Some(id) = instance {
        AppPaths::validate_instance_id(id)?;
    }
    Ok(paths
        .root
        .join("trusted-launch")
        .join(instance.unwrap_or("global")))
}

pub fn approved(paths: &AppPaths, id: Option<&str>, config: &LaunchConfig) -> AppResult<bool> {
    let Some(hash) = fingerprint(config) else {
        return Ok(true);
    };
    match std::fs::read_to_string(approval_file(paths, id)?) {
        Ok(saved) => Ok(saved == hash),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}

/// Called after a native confirmation. Empty options revoke a previous approval.
pub fn remember(paths: &AppPaths, id: Option<&str>, config: &LaunchConfig) -> AppResult<()> {
    let path = approval_file(paths, id)?;
    if let Some(hash) = fingerprint(config) {
        return crate::core::util::atomic_write(&path, hash.as_bytes());
    }
    match std::fs::remove_file(path) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
        _ => Ok(()),
    }
}

pub fn require(paths: &AppPaths, id: Option<&str>, config: &LaunchConfig) -> AppResult<()> {
    if approved(paths, id, config)? {
        return Ok(());
    }
    Err(AppError::new(
        "launch_trust",
        pick(
            "高级启动选项尚未授权，请在启动器中核对后重试。",
            "Review the advanced launch options in the launcher before starting.",
        ),
    ))
}

pub fn check_change(
    paths: &AppPaths,
    id: Option<&str>,
    old: &LaunchConfig,
    new: &LaunchConfig,
) -> AppResult<()> {
    let next = fingerprint(new);
    if fingerprint(old) != next {
        if next.is_none() {
            return remember(paths, id, new);
        }
        require(paths, id, new)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approvals_bind_every_executable_option_to_its_world_or_global_settings() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path()).unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let scope = Some(id.as_str());
        let config = LaunchConfig {
            jvm_args: "-Xss2M".into(),
            ..Default::default()
        };
        assert!(check_change(&paths, scope, &LaunchConfig::default(), &config).is_err());
        remember(&paths, scope, &config).unwrap();
        require(&paths, scope, &config).unwrap();
        assert!(require(&paths, None, &config).is_err());
        let mut changed = config.clone();
        changed.window_width = Some(1024);
        changed.window_height = Some(768);
        require(&paths, scope, &changed).unwrap();
        for modified in [
            LaunchConfig {
                jvm_args: "-Xss4M".into(),
                ..config.clone()
            },
            LaunchConfig {
                game_args: "--demo".into(),
                ..config.clone()
            },
            LaunchConfig {
                wrapper: "example".into(),
                ..config.clone()
            },
            LaunchConfig {
                pre_launch: "example".into(),
                ..config.clone()
            },
            LaunchConfig {
                post_exit: "example".into(),
                ..config.clone()
            },
            LaunchConfig {
                env: "A=2".into(),
                ..config.clone()
            },
        ] {
            assert!(require(&paths, scope, &modified).is_err());
        }
        check_change(&paths, scope, &config, &LaunchConfig::default()).unwrap();
        assert!(require(&paths, scope, &config).is_err());
    }
}
