//! Mod JAR metadata (Fabric, Quilt, Forge, NeoForge, LiteLoader) and embedded icon reading.
use std::{
    collections::BTreeMap,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
};

use crate::core::{error::AppResult, paths::AppPaths};

use super::{FileCache, WORLD_ICON_LIMIT, mods_with_stamps};

type FileStamp = (u64, i64);
type UncachedJar = (String, PathBuf, FileStamp);
type ScannedJar = (String, PathBuf, FileStamp, ModMeta, Option<String>);

static MOD_ICONS: FileCache<Option<String>> = std::sync::LazyLock::new(Default::default);
static MOD_META: FileCache<ModMeta> = std::sync::LazyLock::new(Default::default);

fn toggle_sibling(name: &str) -> String {
    if let Some(stripped) = name.strip_suffix(".disabled") {
        stripped.to_string()
    } else {
        format!("{name}.disabled")
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct DiskModIcon {
    bytes: u64,
    modified_ms: i64,
    icon: Option<String>,
}

/// What a mod's jar says about itself: who it is, and which other mods it
/// cannot load without.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModMeta {
    pub id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
    /// Loaders this jar declares metadata for ("fabric", "quilt", "forge", "neoforge", "liteloader").
    #[serde(default)]
    pub loaders: Vec<String>,
    /// Required mod ids; the game, Java and the loader itself left out.
    pub depends: Vec<String>,
    /// Other ids this jar answers to, the jars bundled inside it included.
    pub provides: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct DiskModMeta {
    bytes: u64,
    modified_ms: i64,
    meta: ModMeta,
}

/// Ids a mod may require that are never files in the mods folder.
const PLATFORM_IDS: &[&str] = &["minecraft", "java", "fabricloader", "fabric-loader", "quilt_loader", "forge", "neoforge", "mixinextras"];

/// Each mod's metadata by file name, for names, sorting and dependency warnings.
/// Scans uncached JARs in parallel and populates both the metadata and icon
/// caches from a single archive open, persisting metadata by `(size, mtime)`.
pub fn mod_meta(paths: &AppPaths, id: &str) -> AppResult<BTreeMap<String, ModMeta>> {
    AppPaths::validate_instance_id(id)?;
    let dir = paths.instance_game_dir(id).join("mods");
    let mut metas = BTreeMap::new();
    if !dir.is_dir() {
        return Ok(metas);
    }
    let files = mods_with_stamps(paths, id)?;
    let cache_path = paths.instance_dir(id).join("mod-meta.json");
    if files.is_empty() {
        let _ = fs::remove_file(&cache_path);
        return Ok(metas);
    }
    let disk: BTreeMap<String, DiskModMeta> = fs::read(&cache_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();

    let mut fresh_disk: BTreeMap<String, DiskModMeta> = BTreeMap::new();
    let mut uncached: Vec<UncachedJar> = Vec::new();
    {
        let mut mem = MOD_META.lock().unwrap_or_else(|e| e.into_inner());
        for (name, path, st) in files {
            let key = dir.join(&name);
            let sib_name = toggle_sibling(&name);
            let sib_key = dir.join(&sib_name);
            if let Some((seen, meta)) = mem
                .get(&key)
                .filter(|(seen, _)| *seen == st)
                .or_else(|| mem.get(&sib_key).filter(|(seen, _)| *seen == st))
                .cloned()
            {
                mem.insert(key, (seen, meta.clone()));
                if meta != ModMeta::default() {
                    metas.insert(name.clone(), meta.clone());
                }
                fresh_disk.insert(name, DiskModMeta { bytes: st.0, modified_ms: st.1, meta });
                continue;
            }
            if let Some(entry) = disk
                .get(&name)
                .filter(|e| e.bytes == st.0 && e.modified_ms == st.1)
                .or_else(|| disk.get(&sib_name).filter(|e| e.bytes == st.0 && e.modified_ms == st.1))
            {
                mem.insert(key, (st, entry.meta.clone()));
                if entry.meta != ModMeta::default() {
                    metas.insert(name.clone(), entry.meta.clone());
                }
                fresh_disk.insert(name, entry.clone());
                continue;
            }
            uncached.push((name, path, st));
        }
    }

    if !uncached.is_empty() {
        let parsed = scan_jars_parallel(&uncached);
        let mut mem_meta = MOD_META.lock().unwrap_or_else(|e| e.into_inner());
        let mut mem_icons = MOD_ICONS.lock().unwrap_or_else(|e| e.into_inner());
        let icon_cache_path = paths.instance_dir(id).join("mod-icons.json");
        let mut disk_icons: BTreeMap<String, DiskModIcon> = fs::read(&icon_cache_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut icons_dirty = false;
        for (name, _path, st, meta, icon) in parsed {
            let key = dir.join(&name);
            mem_meta.insert(key.clone(), (st, meta.clone()));
            mem_icons.insert(key, (st, icon.clone()));
            fresh_disk.insert(name.clone(), DiskModMeta { bytes: st.0, modified_ms: st.1, meta: meta.clone() });
            let icon_entry = DiskModIcon { bytes: st.0, modified_ms: st.1, icon };
            if disk_icons.get(&name) != Some(&icon_entry) {
                disk_icons.insert(name.clone(), icon_entry);
                icons_dirty = true;
            }
            if meta != ModMeta::default() {
                metas.insert(name, meta);
            }
        }
        let valid_names: std::collections::HashSet<&String> = fresh_disk.keys().collect();
        let prev_len = disk_icons.len();
        disk_icons.retain(|k, _| valid_names.contains(k));
        if disk_icons.len() != prev_len {
            icons_dirty = true;
        }
        if icons_dirty
            && let Ok(encoded) = serde_json::to_vec(&disk_icons)
        {
            let _ = crate::core::util::atomic_write_cache(&icon_cache_path, &encoded);
        }
    }

    if fresh_disk != disk
        && let Ok(encoded) = serde_json::to_vec(&fresh_disk)
    {
        let _ = crate::core::util::atomic_write_cache(&cache_path, &encoded);
    }
    Ok(metas)
}

fn scan_jars_parallel(items: &[UncachedJar]) -> Vec<ScannedJar> {
    crate::core::util::par_map(items, 8, |_, (name, path, st)| {
        let (meta, icon) = read_mod_meta_and_icon(path);
        (name.clone(), path.clone(), *st, meta, icon)
    })
}

/// Fast icon-only JAR reader used when metadata is already cached on disk:
/// avoids decompressing up to 256 nested JARs per mod.
fn read_mod_icon_only(path: &Path) -> Option<String> {
    let mut archive = fs::File::open(path)
        .ok()
        .and_then(|file| zip::ZipArchive::new(BufReader::with_capacity(16 * 1024, file)).ok())?;
    let text = |archive: &mut zip::ZipArchive<BufReader<fs::File>>, name: &str| {
        zip_bytes(archive, name, 256 * 1024).and_then(|bytes| String::from_utf8(bytes).ok())
    };
    let mut candidates = Vec::new();
    if let Some(v) = text(&mut archive, "fabric.mod.json").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        candidates.extend(icon_choice(v.get("icon")));
    }
    if let Some(v) = text(&mut archive, "quilt.mod.json").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        candidates.extend(icon_choice(v.pointer("/quilt_loader/metadata/icon")));
    }
    if let Some(toml) = text(&mut archive, "META-INF/neoforge.mods.toml") {
        candidates.extend(toml_logo(&toml));
    }
    if let Some(toml) = text(&mut archive, "META-INF/mods.toml") {
        candidates.extend(toml_logo(&toml));
    }
    candidates.push("pack.png".into());
    candidates
        .iter()
        .find_map(|name| zip_image(&mut archive, name.trim_start_matches("./").trim_start_matches('/')))
}

fn read_mod_meta_and_icon(path: &Path) -> (ModMeta, Option<String>) {
    let Some(mut archive) = fs::File::open(path)
        .ok()
        .and_then(|file| zip::ZipArchive::new(BufReader::with_capacity(16 * 1024, file)).ok())
    else {
        return (ModMeta::default(), None);
    };
    let (mut meta, nested, mut icon_candidates) = jar_meta_and_icon_candidates(&mut archive);
    // Loaders ship API modules and libraries as jars inside the jar: a mod
    // that needs one of those is satisfied by this file.
    for name in nested.iter().take(256) {
        let Some(bytes) = zip_bytes(&mut archive, name, 16 * 1024 * 1024) else { continue };
        let Ok(mut inner) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else { continue };
        let (inner, _, _) = jar_meta_and_icon_candidates(&mut inner);
        meta.provides.extend(inner.id.into_iter().chain(inner.provides));
    }
    meta.provides.sort();
    meta.provides.dedup();
    let own = |id: &String| meta.id.as_ref() == Some(id) || meta.provides.contains(id);
    let depends = meta.depends.iter().filter(|id| !own(id)).cloned().collect();
    meta.depends = depends;

    icon_candidates.push("pack.png".into());
    let icon = icon_candidates
        .iter()
        .find_map(|name| zip_image(&mut archive, name.trim_start_matches("./").trim_start_matches('/')));
    (meta, icon)
}

/// The metadata in one jar, the jars it bundles, and candidate icon paths.
fn jar_meta_and_icon_candidates<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> (ModMeta, Vec<String>, Vec<String>) {
    let mut meta = ModMeta::default();
    let mut nested = Vec::new();
    let mut icons = Vec::new();
    let text = |archive: &mut zip::ZipArchive<R>, name: &str| zip_bytes(archive, name, 256 * 1024).and_then(|bytes| String::from_utf8(bytes).ok());
    let json = |text: Option<String>| text.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let string = |value: Option<&serde_json::Value>| value.and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    // A dependency is an id, or an object with one; Quilt ids may carry a maven group.
    let entry_id = |value: &serde_json::Value| {
        let id = value.as_str().or_else(|| value.get("id")?.as_str())?;
        let optional = value.get("optional").and_then(|v| v.as_bool()).unwrap_or(false);
        (!optional).then(|| id.rsplit(':').next().unwrap_or(id).to_string())
    };
    let fabric_json = json(text(archive, "fabric.mod.json"));
    let quilt_json = json(text(archive, "quilt.mod.json"));
    let neoforge_toml = text(archive, "META-INF/neoforge.mods.toml");
    let forge_toml = text(archive, "META-INF/mods.toml");
    let mcmod_json = json(text(archive, "mcmod.info"));
    let litemod_json = json(text(archive, "litemod.json"));

    if let Some(v) = &fabric_json {
        meta.loaders.push("fabric".into());
        icons.extend(icon_choice(v.get("icon")));
    }
    if let Some(v) = &quilt_json {
        meta.loaders.push("quilt".into());
        icons.extend(icon_choice(v.pointer("/quilt_loader/metadata/icon")));
    }
    if let Some(toml) = &neoforge_toml {
        meta.loaders.push("neoforge".into());
        icons.extend(toml_logo(toml));
    }
    if let Some(toml) = &forge_toml {
        for loader in toml_declared_loaders(toml) {
            meta.loaders.push(loader.into());
        }
        icons.extend(toml_logo(toml));
    }
    if mcmod_json.is_some() {
        meta.loaders.push("forge".into());
    }
    if litemod_json.is_some() {
        meta.loaders.push("liteloader".into());
    }
    meta.loaders.sort();
    meta.loaders.dedup();

    if let Some(v) = &fabric_json {
        meta.id = string(v.get("id"));
        meta.name = string(v.get("name"));
        meta.description = string(v.get("description"));
        meta.version = string(v.get("version"));
        if let Some(depends) = v.get("depends").and_then(|d| d.as_object()) {
            meta.depends.extend(depends.keys().cloned());
        }
        if let Some(provides) = v.get("provides").and_then(|p| p.as_array()) {
            meta.provides.extend(provides.iter().filter_map(entry_id));
        }
        if let Some(jars) = v.get("jars").and_then(|j| j.as_array()) {
            nested.extend(jars.iter().filter_map(|jar| jar.get("file")?.as_str().map(String::from)));
        }
    } else if let Some(v) = &quilt_json {
        meta.id = string(v.pointer("/quilt_loader/id"));
        meta.name = string(v.pointer("/quilt_loader/metadata/name"));
        meta.description = string(v.pointer("/quilt_loader/metadata/description"));
        meta.version = string(v.pointer("/quilt_loader/version"));
        if let Some(depends) = v.pointer("/quilt_loader/depends").and_then(|d| d.as_array()) {
            meta.depends.extend(depends.iter().filter_map(entry_id));
        }
        if let Some(provides) = v.pointer("/quilt_loader/provides").and_then(|p| p.as_array()) {
            meta.provides.extend(provides.iter().filter_map(entry_id));
        }
        if let Some(jars) = v.pointer("/quilt_loader/jars").and_then(|j| j.as_array()) {
            nested.extend(jars.iter().filter_map(|jar| jar.as_str().map(String::from)));
        }
    } else if let Some(toml) = neoforge_toml.as_deref().or(forge_toml.as_deref()) {
        toml_meta(toml, &mut meta);
        if let Some(v) = json(text(archive, "META-INF/jarjar/metadata.json"))
            && let Some(jars) = v.get("jars").and_then(|j| j.as_array())
        {
            nested.extend(jars.iter().filter_map(|jar| jar.get("path")?.as_str().map(String::from)));
        }
    } else if let Some(v) = &mcmod_json {
        let entries = v
            .as_array()
            .or_else(|| v.get("modList").and_then(|m| m.as_array()));
        if let Some(first) = entries.and_then(|list| list.first()) {
            meta.id = string(first.get("modid"));
            meta.name = string(first.get("name"));
            meta.description = string(first.get("description"));
            meta.version = string(first.get("version")).filter(|ver| !ver.starts_with("${"));
        }
        if let Some(list) = entries {
            meta.provides
                .extend(list.iter().skip(1).filter_map(|item| string(item.get("modid"))));
        }
    } else if let Some(v) = &litemod_json {
        let name = string(v.get("name"));
        meta.id = name.as_ref().map(|n| n.to_ascii_lowercase().replace(' ', "_"));
        meta.name = name;
        meta.description = string(v.get("description"));
        meta.version = string(v.get("version")).or_else(|| string(v.get("revision")));
    }
    meta.depends.retain(|id| !PLATFORM_IDS.contains(&id.as_str()));
    meta.depends.sort();
    meta.depends.dedup();
    (meta, nested, icons)
}

/// Distinguishes NeoForge 1.20.2–1.20.4 jars (which still use `META-INF/mods.toml`
/// with a `modId = "neoforge"` dependency) from Forge jars.
fn toml_declared_loaders(text: &str) -> Vec<&'static str> {
    let mut in_dep = false;
    let mut multiline_delim: Option<&'static str> = None;
    let mut mentions_forge = false;
    let mut mentions_neoforge = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(delim) = multiline_delim {
            if line.contains(delim) {
                multiline_delim = None;
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_dep = line.starts_with("[[dependencies.");
            continue;
        }
        let Some((key, raw)) = line.split_once('=') else { continue };
        let (key, raw) = (key.trim(), raw.trim());
        if let Some(delim) = ["'''", "\"\"\""].into_iter().find(|d| raw.starts_with(d)) {
            if !raw[3..].contains(delim) {
                multiline_delim = Some(delim);
            }
            continue;
        }
        if in_dep && key == "modId"
            && let Some(value) = toml_value(raw)
        {
            if value.eq_ignore_ascii_case("neoforge") {
                mentions_neoforge = true;
            } else if value.eq_ignore_ascii_case("forge") {
                mentions_forge = true;
            }
        }
    }
    match (mentions_forge, mentions_neoforge) {
        (true, false) => vec!["forge"],
        (false, true) => vec!["neoforge"],
        _ => vec!["forge", "neoforge"],
    }
}

/// The first mod's id, name, version and description, its required
/// dependencies, and the ids of any further mods in a mods.toml, read
/// line by line without a TOML parser.
fn toml_meta(text: &str, meta: &mut ModMeta) {
    #[derive(PartialEq)]
    enum Section {
        Other,
        Mod(usize),
        Dependency,
    }
    let mut section = Section::Other;
    let mut mods = 0;
    // The dependency being read: its id, and whether it is required.
    let mut dependency: Option<(String, bool)> = None;
    let mut multiline_delim: Option<&'static str> = None;
    let flush = |dependency: &mut Option<(String, bool)>, meta: &mut ModMeta| {
        if let Some((id, true)) = dependency.take().filter(|(id, _)| !id.is_empty()) {
            meta.depends.push(id);
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if let Some(delim) = multiline_delim {
            if line.contains(delim) {
                multiline_delim = None;
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            flush(&mut dependency, meta);
            section = if line.starts_with("[[mods]]") {
                mods += 1;
                Section::Mod(mods)
            } else if line.starts_with("[[dependencies.") {
                // Forge names it with `mandatory`, NeoForge with `type`; both default to required.
                dependency = Some((String::new(), true));
                Section::Dependency
            } else {
                Section::Other
            };
            continue;
        }
        let Some((key, raw)) = line.split_once('=') else { continue };
        let (key, raw) = (key.trim(), raw.trim());
        if let Some(delim) = ["'''", "\"\"\""].into_iter().find(|d| raw.starts_with(d)) {
            if !raw[3..].contains(delim) {
                multiline_delim = Some(delim);
            }
            continue;
        }
        let value = toml_value(raw);
        match &section {
            Section::Mod(1) => match key {
                "modId" => meta.id = value,
                "displayName" => meta.name = value,
                "description" => meta.description = value,
                "version" => meta.version = value.filter(|v| !v.starts_with("${")),
                _ => {}
            },
            Section::Mod(_) if key == "modId" => meta.provides.extend(value),
            Section::Dependency => {
                if let Some((id, required)) = dependency.as_mut() {
                    match key {
                        "modId" => *id = value.unwrap_or_default(),
                        "mandatory" => *required = value.as_deref() == Some("true"),
                        "type" => *required = value.is_some_and(|v| v.eq_ignore_ascii_case("required")),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    flush(&mut dependency, meta);
}

/// A one-line TOML value: the inside of a quoted string, or a bare word,
/// without a trailing comment.
fn toml_value(raw: &str) -> Option<String> {
    let value = match raw.chars().next()? {
        quote @ ('"' | '\'') => {
            let inner = &raw[1..];
            &inner[..inner.find(quote)?]
        }
        _ => raw.split('#').next().unwrap_or("").trim(),
    };
    Some(value.trim().to_string()).filter(|v| !v.is_empty())
}

/// An entry of a zip, when it is no larger than `limit`.
fn zip_bytes<R: std::io::Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>, name: &str, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let entry = archive.by_name(name.trim_start_matches("./").trim_start_matches('/')).ok()?;
    if entry.size() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    entry.take(limit).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Each mod's own icon from inside its jar, by file name, as data URLs.
/// Mods without a usable one are left out.
pub fn mod_icons(paths: &AppPaths, id: &str) -> AppResult<BTreeMap<String, String>> {
    AppPaths::validate_instance_id(id)?;
    let dir = paths.instance_game_dir(id).join("mods");
    let mut icons = BTreeMap::new();
    if !dir.is_dir() {
        return Ok(icons);
    }
    let files = mods_with_stamps(paths, id)?;
    let cache_path = paths.instance_dir(id).join("mod-icons.json");
    if files.is_empty() {
        let _ = fs::remove_file(&cache_path);
        return Ok(icons);
    }
    let disk: BTreeMap<String, DiskModIcon> = fs::read(&cache_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut fresh_disk: BTreeMap<String, DiskModIcon> = BTreeMap::new();
    let mut uncached: Vec<UncachedJar> = Vec::new();
    {
        let mut mem = MOD_ICONS.lock().unwrap_or_else(|e| e.into_inner());
        for (name, path, st) in files {
            let key = dir.join(&name);
            let sib_name = toggle_sibling(&name);
            let sib_key = dir.join(&sib_name);
            if let Some((seen, icon)) = mem
                .get(&key)
                .filter(|(seen, _)| *seen == st)
                .or_else(|| mem.get(&sib_key).filter(|(seen, _)| *seen == st))
                .cloned()
            {
                mem.insert(key, (seen, icon.clone()));
                if let Some(icon_str) = &icon {
                    icons.insert(name.clone(), icon_str.clone());
                }
                fresh_disk.insert(name, DiskModIcon { bytes: st.0, modified_ms: st.1, icon });
                continue;
            }
            if let Some(entry) = disk
                .get(&name)
                .filter(|e| e.bytes == st.0 && e.modified_ms == st.1)
                .or_else(|| disk.get(&sib_name).filter(|e| e.bytes == st.0 && e.modified_ms == st.1))
            {
                mem.insert(key, (st, entry.icon.clone()));
                if let Some(icon) = &entry.icon {
                    icons.insert(name.clone(), icon.clone());
                }
                fresh_disk.insert(name, entry.clone());
                continue;
            }
            uncached.push((name, path, st));
        }
    }
    if !uncached.is_empty() {
        let parsed = crate::core::util::par_map(&uncached, 8, |_, (name, path, st)| {
            (name.clone(), *st, read_mod_icon_only(path))
        });
        let mut mem_icons = MOD_ICONS.lock().unwrap_or_else(|e| e.into_inner());
        for (name, st, icon) in parsed {
            let key = dir.join(&name);
            mem_icons.insert(key, (st, icon.clone()));
            fresh_disk.insert(name.clone(), DiskModIcon { bytes: st.0, modified_ms: st.1, icon: icon.clone() });
            if let Some(icon) = icon {
                icons.insert(name, icon);
            }
        }
    }
    if fresh_disk != disk
        && let Ok(encoded) = serde_json::to_vec(&fresh_disk)
    {
        let _ = crate::core::util::atomic_write_cache(&cache_path, &encoded);
    }
    Ok(icons)
}

/// Fabric's `icon` is a path, or paths by pixel size; take the one nearest
/// 64, the size the launcher shows.
fn icon_choice(value: Option<&serde_json::Value>) -> Option<String> {
    match value? {
        serde_json::Value::String(path) => Some(path.clone()),
        serde_json::Value::Object(sizes) => sizes
            .iter()
            .filter_map(|(size, path)| Some((size.parse::<i64>().ok()?, path.as_str()?)))
            .min_by_key(|(size, _)| ((size - 64).abs(), -size))
            .map(|(_, path)| path.to_string()),
        _ => None,
    }
}

/// `logoFile="logo.png"` from a mods.toml, without a TOML parser.
pub(super) fn toml_logo(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let value = line.trim().strip_prefix("logoFile")?.trim_start().strip_prefix('=')?.trim();
        let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let inner = &value[1..];
        Some(inner[..inner.find(quote)?].to_string()).filter(|path| !path.is_empty())
    })
}

/// A small PNG or JPEG inside a zip, as a data URL.
fn zip_image<R: std::io::Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>, name: &str) -> Option<String> {
    use base64::Engine;
    use std::io::Read;
    let lower = name.to_ascii_lowercase();
    let mime = if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else {
        return None;
    };
    let entry = archive.by_name(name).ok()?;
    if entry.size() > WORLD_ICON_LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    entry.take(WORLD_ICON_LIMIT).read_to_end(&mut bytes).ok()?;
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn toml_skips_commented_multiline_starters_and_matches_delimiters() {
        let toml = r#"
# Template header with commented-out multiline starter:
# description = '''
# modId = "forge"
[[mods]]
modId = "alpha"
displayName = "Alpha Mod"
version = "1.2.3"
description = '''
Contains """ triple double-quotes inside a literal block.
# Not a comment, still inside the block.
[[dependencies.alpha]]
modId = "forge"
'''
# Another commented starter:
# extra = """
[[mods]]
modId = "alpha_sub"

[[dependencies.alpha]]
modId = "neoforge"
type = "required"

[[dependencies.alpha]]
modId = "cloth_config"
type = "required"
"#;

        assert_eq!(toml_declared_loaders(toml), vec!["neoforge"]);

        let mut meta = ModMeta::default();
        toml_meta(toml, &mut meta);
        assert_eq!(meta.id.as_deref(), Some("alpha"));
        assert_eq!(meta.name.as_deref(), Some("Alpha Mod"));
        assert_eq!(meta.version.as_deref(), Some("1.2.3"));
        assert_eq!(meta.provides, vec!["alpha_sub"]);
        assert_eq!(meta.depends, vec!["neoforge", "cloth_config"]);
    }

    #[test]
    fn toml_double_quoted_multiline_ignores_inner_single_triple_quotes() {
        let toml = r#"
[[mods]]
modId = "beta"
description = """
Example: '''not the closing delimiter'''
[[dependencies.beta]]
modId = "neoforge"
"""
[[dependencies.beta]]
# modId = "neoforge"
modId = "forge"
mandatory = true

[[dependencies.beta]]
modId = "jei"
mandatory = false
"#;

        assert_eq!(toml_declared_loaders(toml), vec!["forge"]);

        let mut meta = ModMeta::default();
        toml_meta(toml, &mut meta);
        assert_eq!(meta.id.as_deref(), Some("beta"));
        assert_eq!(meta.depends, vec!["forge"]);
    }

    #[test]
    fn toml_value_parses_quoted_bare_and_edge_cases() {
        assert_eq!(toml_value(r#""hello world" # comment"#).as_deref(), Some("hello world"));
        assert_eq!(toml_value("'single quoted'").as_deref(), Some("single quoted"));
        assert_eq!(toml_value("true # trailing comment").as_deref(), Some("true"));
        assert_eq!(toml_value("  bare_id  # note").as_deref(), Some("bare_id"));
        assert_eq!(toml_value(r#""unclosed"#), None);
        assert_eq!(toml_value("'unclosed"), None);
        assert_eq!(toml_value(r#""""#), None);
        assert_eq!(toml_value("   "), None);
        assert_eq!(toml_value("# only comment"), None);
    }

    #[test]
    fn icon_choice_selects_string_or_size_nearest_64() {
        let single = json!("assets/mod/icon.png");
        assert_eq!(icon_choice(Some(&single)).as_deref(), Some("assets/mod/icon.png"));

        // 32 and 96 are equidistant from 64 (distance 32); larger size (96) wins ties.
        let tie = json!({
            "32": "assets/icon32.png",
            "96": "assets/icon96.png",
            "invalid": "assets/ignored.png"
        });
        assert_eq!(icon_choice(Some(&tie)).as_deref(), Some("assets/icon96.png"));

        let exact = json!({
            "16": "assets/icon16.png",
            "64": "assets/icon64.png",
            "128": "assets/icon128.png"
        });
        assert_eq!(icon_choice(Some(&exact)).as_deref(), Some("assets/icon64.png"));

        let only_bad = json!({ "small": "a.png", "64": 123 });
        assert_eq!(icon_choice(Some(&only_bad)), None);
        assert_eq!(icon_choice(Some(&json!(42))), None);
        assert_eq!(icon_choice(None), None);
    }
}
