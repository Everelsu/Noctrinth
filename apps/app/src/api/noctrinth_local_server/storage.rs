use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Cursor, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::ImageFormat;
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use tauri::AppHandle;

use super::loaders::{MAX_JAR, client, download, is_allowed_download_host};
use super::models::{ExtractDryRunResult, ModpackManifest, ServerConfig};
use super::runtime;
use crate::api::Result;

const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MODPACK_MANIFEST_FILE: &str = ".noctrinth-modpack-files.json";

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Workspace {
    List { path: String },
    Stat { path: String },
    Read { path: String },
    Upload { path: String, data: String },
    Write { path: String, data: String },
    CopyFromHost { host_path: String, destination: String },
    MakeDirectory { path: String },
    MakeFile { path: String },
    Rename { path: String, destination: String },
    Remove { path: String, recursive: bool },
    Extract { path: String, target: Option<String>, r#override: bool },
    ExtractDryRun { path: String, target: Option<String> },
    CreateZip { paths: Vec<String>, target: String },
    ContentPath { datapacks: bool },
    Install { files: Vec<Download>, datapacks: bool },
    ScanAddons,
    ToggleAddon { path: String, enabled: bool },
    GetEmbeddedIcon { path: String },
    SetIcon { data: String, config: Option<Value> },
    DeleteIcon,
    ReadProperties,
    WriteProperties { properties: BTreeMap<String, String> },
    Backups,
    Backup { name: Option<String> },
    Restore { id: String },
    DeleteBackup { id: String },
    RenameBackup { id: String, name: String },
    PatchBackupOptions {
        split_automatic: u32,
        split_manual: u32,
        interval_hours: Option<u32>,
        acknowledge_rotation: bool,
    },
    Access,
    PlayerAction {
        action: String,
        player_name: String,
        reason: Option<String>,
    },
    ImportWorld {
        source_dir: String,
    },
    ExportClientMrpack {
        output_path: String,
    },
    Configure { memory_mib: u32, port: u16, allow_network: bool },
}

#[derive(Deserialize)]
pub struct Download {
    pub name: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub r#type: &'static str,
    pub size: Option<u64>,
    pub modified: u64,
    pub created: u64,
    pub read_only: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedAddon {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub size: u64,
    pub sha1: String,
    pub sha512: String,
    pub disabled: bool,
    pub from_modpack: bool,
    pub modified: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMeta {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub size_bytes: u64,
    #[serde(default)]
    pub automated: bool,
    #[serde(default)]
    pub is_zip: bool,
}

fn seconds(time: std::io::Result<SystemTime>) -> u64 {
    time.ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn default_server_properties(config: &ServerConfig) -> String {
    let address = if config.allow_network { "" } else { "127.0.0.1" };
    format!(
        "server-ip={address}\n\
         server-port={}\n\
         motd={}\n\
         gamemode=survival\n\
         difficulty=normal\n\
         hardcore=false\n\
         max-players=20\n\
         online-mode=true\n\
         white-list=false\n\
         enforce-whitelist=false\n\
         pvp=true\n\
         allow-flight=false\n\
         enable-command-block=false\n\
         spawn-protection=16\n\
         view-distance=10\n\
         simulation-distance=10\n\
         level-name=world\n\
         level-seed=\n\
         generate-structures=true\n\
         enable-rcon=false\n",
        config.port, config.name
    )
}

pub fn validate_component(name: &str) -> anyhow::Result<()> {
    ensure!(
        !name.is_empty()
            && name != "."
            && name != ".."
            && !name.contains(['\\', '/', ':', '\0'])
            && !name.ends_with(['.', ' ']),
        "invalid server file name"
    );
    Ok(())
}

fn protected(path: &str) -> bool {
    path == "/"
        || [
            "/noctrinth-server.json",
            "/.noctrinth-modpack-files.json",
            "/.noctrinth-backups",
            "/server-icon-config.json",
            "/server.jar",
            "/fabric-server.jar",
            "/quilt-server-launch.jar",
            "/paper-server.jar",
            "/purpur-server.jar",
        ]
        .iter()
        .any(|name| path.eq_ignore_ascii_case(name))
}

fn is_hidden_internal(name: &str) -> bool {
    name.starts_with(".noctrinth-") || name.eq_ignore_ascii_case("server-icon-config.json")
}

pub fn resolve(root: &Path, virtual_path: &str, write: bool) -> anyhow::Result<PathBuf> {
    let normalized = if virtual_path.is_empty() {
        "/"
    } else {
        virtual_path
    };
    let relative = normalized
        .strip_prefix('/')
        .context("invalid server path")?;
    ensure!(
        !write || !protected(normalized),
        "this server file is managed by Noctrinth"
    );
    let canonical_root = root.canonicalize()?;
    let mut path = canonical_root.clone();
    if relative.is_empty() {
        return Ok(path);
    }
    for name in relative.split('/').filter(|segment| !segment.is_empty()) {
        validate_component(name)?;
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) => {
                ensure!(
                    !metadata.file_type().is_symlink()
                        && path.canonicalize()?.starts_with(&canonical_root),
                    "linked paths cannot be accessed through the server panel"
                );
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(path)
}

pub fn replace_file(path: &Path, data: &[u8]) -> anyhow::Result<()> {
    let parent = path.parent().context("missing parent directory")?;
    fs::create_dir_all(parent)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    staged.write_all(data)?;
    staged.as_file().sync_all()?;
    staged.persist(path)?;
    Ok(())
}

pub fn read_icon_meta(root: &Path) -> (Option<String>, Option<Value>) {
    let icon_path = root.join("server-icon.png");
    let hash = fs::metadata(&icon_path)
        .ok()
        .filter(|m| m.is_file())
        .map(|meta| format!("{}-{}", seconds(meta.modified()), meta.len()));
    let config = fs::read(root.join("server-icon-config.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    (hash, config)
}

fn set_icon(root: &Path, data_b64: &str, config: Option<Value>) -> anyhow::Result<Value> {
    let raw = STANDARD.decode(data_b64)?;
    ensure!((raw.len() as u64) <= 16 * 1024 * 1024, "icon file too large");
    let img = image::load_from_memory(&raw).context("could not decode server icon image")?;
    let resized = img.resize_to_fill(64, 64, FilterType::Lanczos3);
    let mut png_bytes = Vec::new();
    resized.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)?;
    replace_file(&root.join("server-icon.png"), &png_bytes)?;
    let cfg_path = root.join("server-icon-config.json");
    if let Some(ref cfg) = config {
        replace_file(&cfg_path, &serde_json::to_vec_pretty(cfg)?)?;
    } else if cfg_path.exists() {
        let _ = fs::remove_file(&cfg_path);
    }
    let (hash, saved_cfg) = read_icon_meta(root);
    Ok(json!({
        "hash": hash.unwrap_or_else(|| now_secs().to_string()),
        "config": saved_cfg,
    }))
}

fn delete_icon(root: &Path) -> anyhow::Result<()> {
    let icon = root.join("server-icon.png");
    if icon.exists() {
        let _ = fs::remove_file(icon);
    }
    let cfg = root.join("server-icon-config.json");
    if cfg.exists() {
        let _ = fs::remove_file(cfg);
    }
    Ok(())
}

pub fn save_modpack_manifest(root: &Path, files: &[String]) -> anyhow::Result<()> {
    let manifest = ModpackManifest {
        files: files.to_vec(),
    };
    replace_file(
        &root.join(MODPACK_MANIFEST_FILE),
        &serde_json::to_vec_pretty(&manifest)?,
    )
}

pub fn read_modpack_manifest(root: &Path) -> ModpackManifest {
    fs::read(root.join(MODPACK_MANIFEST_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn clear_modpack_manifest(root: &Path) {
    let path = root.join(MODPACK_MANIFEST_FILE);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

fn list(root: &Path, virtual_path: &str) -> anyhow::Result<Vec<Entry>> {
    let path = resolve(root, virtual_path, false)?;
    let directory = match fs::read_dir(path) {
        Ok(directory) => directory,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut entries = Vec::new();
    for item in directory {
        let item = item?;
        let file_name = item.file_name().to_string_lossy().into_owned();
        if is_hidden_internal(&file_name) {
            continue;
        }
        let metadata = item.metadata()?;
        let vpath = format!("{}/{}", virtual_path.trim_end_matches('/'), file_name);
        let dir = metadata.is_dir();
        let link = item.file_type()?.is_symlink();
        if link || resolve(root, &vpath, false).is_err() {
            continue;
        }
        entries.push(Entry {
            name: file_name,
            path: vpath.clone(),
            r#type: if dir { "directory" } else { "file" },
            size: (!dir).then(|| metadata.len()),
            modified: seconds(metadata.modified()),
            created: seconds(metadata.created()),
            read_only: protected(&vpath),
        });
    }
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(entries)
}

fn stat_entry(root: &Path, virtual_path: &str) -> anyhow::Result<Option<Entry>> {
    let path = resolve(root, virtual_path, false)?;
    let metadata = match fs::metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let name = path
        .file_name()
        .map_or_else(|| "/".to_string(), |n| n.to_string_lossy().into_owned());
    let dir = metadata.is_dir();
    Ok(Some(Entry {
        name,
        path: virtual_path.to_string(),
        r#type: if dir { "directory" } else { "file" },
        size: (!dir).then(|| metadata.len()),
        modified: seconds(metadata.modified()),
        created: seconds(metadata.created()),
        read_only: protected(virtual_path),
    }))
}

fn world_name(root: &Path) -> String {
    let Ok(path) = resolve(root, "/server.properties", false) else {
        return "world".to_string();
    };
    let Ok(properties) = fs::read_to_string(path) else {
        return "world".to_string();
    };
    properties
        .lines()
        .find_map(|line| line.strip_prefix("level-name="))
        .map(str::trim)
        .filter(|name| !name.is_empty() && validate_component(name).is_ok())
        .unwrap_or("world")
        .to_string()
}

fn content_path(root: &Path, datapacks: bool) -> anyhow::Result<String> {
    if datapacks {
        let world = world_name(root);
        return Ok(format!("/{world}/datapacks"));
    }
    let config_path = root.join("noctrinth-server.json");
    if let Ok(bytes) = fs::read(config_path)
        && let Ok(config) = serde_json::from_slice::<ServerConfig>(&bytes)
        && config.loader.supports_plugins()
    {
        return Ok("/plugins".into());
    }
    Ok("/mods".into())
}

fn read_properties(root: &Path) -> anyhow::Result<BTreeMap<String, String>> {
    let path = resolve(root, "/server.properties", false)?;
    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.into()),
    };
    let mut map = BTreeMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            map.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    Ok(map)
}

fn sync_config_from_properties(root: &Path) {
    let Ok(props) = read_properties(root) else {
        return;
    };
    let config_path = root.join("noctrinth-server.json");
    let Ok(bytes) = fs::read(&config_path) else {
        return;
    };
    let Ok(mut config) = serde_json::from_slice::<ServerConfig>(&bytes) else {
        return;
    };
    let mut changed = false;
    if let Some(port_str) = props.get("server-port")
        && let Ok(port) = port_str.parse::<u16>()
        && port > 0
        && port != config.port
    {
        config.port = port;
        changed = true;
    }
    if let Some(ip) = props.get("server-ip") {
        let allow = ip.trim() != "127.0.0.1" && ip.trim() != "localhost";
        if allow != config.allow_network {
            config.allow_network = allow;
            changed = true;
        }
    }
    if changed && let Ok(serialized) = serde_json::to_vec_pretty(&config) {
        let _ = replace_file(&config_path, &serialized);
    }
}

pub fn write_properties_pub(
    root: &Path,
    updates: &BTreeMap<String, String>,
) -> anyhow::Result<()> {
    write_properties(root, updates)
}

fn write_properties(
    root: &Path,
    updates: &BTreeMap<String, String>,
) -> anyhow::Result<()> {
    let path = resolve(root, "/server.properties", true)?;
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let mut remaining = updates.clone();
    let mut out_lines = Vec::new();
    for line in existing.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && let Some((key, _)) = trimmed.split_once('=')
        {
            let key = key.trim();
            if let Some(new_val) = remaining.remove(key) {
                out_lines.push(format!("{key}={new_val}"));
                continue;
            }
        }
        out_lines.push(line.to_string());
    }
    for (key, value) in remaining {
        out_lines.push(format!("{key}={value}"));
    }
    let mut result = out_lines.join("\n");
    result.push('\n');
    replace_file(&path, result.as_bytes())?;
    sync_config_from_properties(root);
    Ok(())
}

fn scan_addons(root: &Path) -> anyhow::Result<Vec<ScannedAddon>> {
    let world = world_name(root);
    let manifest = read_modpack_manifest(root);
    let modpack_set: HashSet<String> = manifest
        .files
        .into_iter()
        .map(|f| format!("/{}", f.trim_start_matches('/')).to_lowercase())
        .collect();

    let folders = [
        ("mod", "/mods".to_string()),
        ("plugin", "/plugins".to_string()),
        ("datapack", format!("/{world}/datapacks")),
    ];
    let mut addons = Vec::new();
    for (kind, folder_vpath) in folders {
        let Ok(folder) = resolve(root, &folder_vpath, false) else {
            continue;
        };
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for item in entries.flatten() {
            let Ok(ty) = item.file_type() else { continue };
            if !ty.is_file() {
                continue;
            }
            let file_name = item.file_name().to_string_lossy().into_owned();
            let lower = file_name.to_lowercase();
            let disabled = lower.ends_with(".disabled");
            let base = lower.strip_suffix(".disabled").unwrap_or(&lower);
            let expected_ext = if kind == "datapack" { ".zip" } else { ".jar" };
            if !base.ends_with(expected_ext) {
                continue;
            }
            let Ok(bytes) = fs::read(item.path()) else {
                continue;
            };
            let sha1 = sha1_smol::Sha1::from(&bytes).digest().to_string();
            let mut hasher = Sha512::new();
            hasher.update(&bytes);
            let sha512: String = hasher
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            let meta = item.metadata().ok();
            let full_vpath = format!("{folder_vpath}/{file_name}");
            let enabled_vpath_lower = full_vpath
                .strip_suffix(".disabled")
                .unwrap_or(&full_vpath)
                .to_lowercase();
            let from_modpack = modpack_set.contains(&enabled_vpath_lower);
            addons.push(ScannedAddon {
                name: file_name,
                path: full_vpath,
                kind,
                size: bytes.len() as u64,
                sha1,
                sha512,
                disabled,
                from_modpack,
                modified: meta.map_or(0, |m| seconds(m.modified())),
            });
        }
    }
    addons.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(addons)
}

fn toggle_addon(root: &Path, virtual_path: &str, enabled: bool) -> anyhow::Result<String> {
    let source = resolve(root, virtual_path, true)?;
    ensure!(source.is_file(), "addon file does not exist");
    let new_vpath = if enabled {
        virtual_path
            .strip_suffix(".disabled")
            .unwrap_or(virtual_path)
            .to_string()
    } else if virtual_path.ends_with(".disabled") {
        virtual_path.to_string()
    } else {
        format!("{virtual_path}.disabled")
    };
    if new_vpath != virtual_path {
        let dest = resolve(root, &new_vpath, true)?;
        fs::rename(source, dest)?;
    }
    Ok(new_vpath)
}

fn extract_embedded_icon(root: &Path, virtual_path: &str) -> anyhow::Result<Option<String>> {
    let file_path = resolve(root, virtual_path, false)?;
    let file = fs::File::open(file_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    let mut icon_candidates: Vec<String> = Vec::new();

    if let Ok(mut fmj) = archive.by_name("fabric.mod.json") {
        let mut raw = String::new();
        if fmj.read_to_string(&mut raw).is_ok()
            && let Ok(val) = serde_json::from_str::<Value>(&raw)
            && let Some(icon) = val.get("icon").and_then(Value::as_str)
        {
            icon_candidates.push(icon.trim_start_matches('/').to_string());
        }
    }
    if let Ok(mut qmj) = archive.by_name("quilt.mod.json") {
        let mut raw = String::new();
        if qmj.read_to_string(&mut raw).is_ok()
            && let Ok(val) = serde_json::from_str::<Value>(&raw)
            && let Some(icon) = val
                .pointer("/quilt_loader/metadata/icon")
                .and_then(Value::as_str)
        {
            icon_candidates.push(icon.trim_start_matches('/').to_string());
        }
    }
    for toml_name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Ok(mut entry) = archive.by_name(toml_name) {
            let mut raw = String::new();
            if entry.read_to_string(&mut raw).is_ok() {
                for line in raw.lines() {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("logoFile")
                        && let Some((_, val)) = rest.split_once('=')
                    {
                        let cleaned = val.trim().trim_matches('"').trim_matches('\'');
                        if !cleaned.is_empty() {
                            icon_candidates.push(cleaned.trim_start_matches('/').to_string());
                        }
                    }
                }
            }
        }
    }
    icon_candidates.push("pack.png".to_string());
    icon_candidates.push("icon.png".to_string());

    for candidate in icon_candidates {
        if let Ok(mut entry) = archive.by_name(&candidate) {
            let mut buf = Vec::new();
            if entry.size() <= 4 * 1024 * 1024 && entry.read_to_end(&mut buf).is_ok() && !buf.is_empty()
            {
                return Ok(Some(STANDARD.encode(buf)));
            }
        }
    }
    Ok(None)
}

fn extract_zip_dry_run(
    root: &Path,
    virtual_path: &str,
    target_vpath: Option<&str>,
) -> anyhow::Result<ExtractDryRunResult> {
    let archive_path = resolve(root, virtual_path, false)?;
    let target_dir_vpath = target_vpath.unwrap_or_else(|| {
        virtual_path
            .rsplit_once('/')
            .map_or("/", |(parent, _)| if parent.is_empty() { "/" } else { parent })
    });
    let file = fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut conflicts = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let rel_str = enclosed.to_string_lossy().replace('\\', "/");
        let rel_str = rel_str.trim_start_matches('/');
        if rel_str.is_empty() {
            continue;
        }
        let dest_vpath = format!("{}/{}", target_dir_vpath.trim_end_matches('/'), rel_str);
        if let Ok(dest_path) = resolve(root, &dest_vpath, false)
            && dest_path.exists()
        {
            conflicts.push(dest_vpath);
        }
    }
    Ok(ExtractDryRunResult {
        conflicting_files: conflicts,
    })
}

fn extract_zip(
    root: &Path,
    virtual_path: &str,
    target_vpath: Option<&str>,
    allow_override: bool,
) -> anyhow::Result<()> {
    let archive_path = resolve(root, virtual_path, false)?;
    let target_dir_vpath = target_vpath.unwrap_or_else(|| {
        virtual_path
            .rsplit_once('/')
            .map_or("/", |(parent, _)| if parent.is_empty() { "/" } else { parent })
    });
    let file = fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let rel_str = enclosed.to_string_lossy().replace('\\', "/");
        let rel_str = rel_str.trim_start_matches('/');
        if rel_str.is_empty() {
            continue;
        }
        let dest_vpath = format!("{}/{}", target_dir_vpath.trim_end_matches('/'), rel_str);
        let dest_path = resolve(root, &dest_vpath, true)?;
        if entry.is_dir() {
            fs::create_dir_all(&dest_path)?;
        } else {
            if dest_path.exists() && !allow_override {
                continue;
            }
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = Vec::new();
            entry.read_to_end(&mut out)?;
            replace_file(&dest_path, &out)?;
        }
    }
    Ok(())
}

fn create_zip(
    root: &Path,
    paths: &[String],
    target_vpath: &str,
) -> anyhow::Result<()> {
    let dest = resolve(root, target_vpath, true)?;
    let parent = dest.parent().context("missing parent directory")?;
    fs::create_dir_all(parent)?;
    let staged = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut writer = zip::ZipWriter::new(staged.as_file());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for vpath in paths {
            let source = resolve(root, vpath, false)?;
            if source.is_file() {
                let name = source
                    .file_name()
                    .context("invalid file name")?
                    .to_string_lossy()
                    .into_owned();
                writer.start_file(name, options)?;
                let mut f = fs::File::open(&source)?;
                std::io::copy(&mut f, &mut writer)?;
            } else if source.is_dir() {
                let base_name = source
                    .file_name()
                    .context("invalid directory name")?
                    .to_string_lossy()
                    .into_owned();
                let mut stack = vec![(source.clone(), base_name)];
                while let Some((dir, prefix)) = stack.pop() {
                    for entry in fs::read_dir(&dir)? {
                        let entry = entry?;
                        let ty = entry.file_type()?;
                        if ty.is_symlink() {
                            continue;
                        }
                        let name = format!(
                            "{prefix}/{}",
                            entry.file_name().to_string_lossy()
                        );
                        if ty.is_dir() {
                            writer.add_directory(format!("{name}/"), options)?;
                            stack.push((entry.path(), name));
                        } else if ty.is_file() {
                            writer.start_file(name, options)?;
                            let mut f = fs::File::open(entry.path())?;
                            std::io::copy(&mut f, &mut writer)?;
                        }
                    }
                }
            }
        }
        writer.finish()?;
    }
    staged.as_file().sync_all()?;
    staged.persist(dest)?;
    Ok(())
}

fn backups_dir(root: &Path) -> anyhow::Result<PathBuf> {
    let path = root.join(".noctrinth-backups");
    if !path.exists() {
        fs::create_dir(&path)?;
    }
    Ok(path)
}

fn list_backups(root: &Path) -> anyhow::Result<Vec<BackupMeta>> {
    let dir = backups_dir(root)?;
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let ty = entry.file_type()?;

        if ty.is_file() && let Some(id) = name.strip_suffix(".zip") {
            if uuid::Uuid::parse_str(id).is_err() || !seen.insert(id.to_string()) {
                continue;
            }
            let meta_path = dir.join(format!("{id}.meta.json"));
            let meta = if let Ok(bytes) = fs::read(&meta_path)
                && let Ok(mut parsed) = serde_json::from_slice::<BackupMeta>(&bytes)
            {
                parsed.is_zip = true;
                parsed
            } else {
                let fmeta = entry.metadata().ok();
                BackupMeta {
                    id: id.to_string(),
                    name: format!("Backup {}", &id[..8]),
                    created_at: fmeta.as_ref().map_or(0, |m| seconds(m.created())),
                    size_bytes: fmeta.map_or(0, |m| m.len()),
                    automated: false,
                    is_zip: true,
                }
            };
            items.push(meta);
        } else if ty.is_dir() && uuid::Uuid::parse_str(&name).is_ok() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let meta_path = entry.path().join(".backup-meta.json");
            let meta = if let Ok(bytes) = fs::read(&meta_path)
                && let Ok(parsed) = serde_json::from_slice::<BackupMeta>(&bytes)
            {
                parsed
            } else {
                BackupMeta {
                    id: name.clone(),
                    name: format!("Backup {}", &name[..8]),
                    created_at: seconds(entry.metadata().and_then(|m| m.created())),
                    size_bytes: runtime::compute_dir_size(&entry.path()),
                    automated: false,
                    is_zip: false,
                }
            };
            items.push(meta);
        }
    }
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(items)
}

fn should_skip_in_backup(name: &str) -> bool {
    name == ".noctrinth-backups"
        || name == ".backup-meta.json"
        || name == "session.lock"
        || name == "console.log"
}

fn count_files(root: &Path) -> u64 {
    let mut count = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for item in entries.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if should_skip_in_backup(&name) {
                continue;
            }
            let Ok(ty) = item.file_type() else {
                continue;
            };
            if ty.is_dir() && !ty.is_symlink() {
                stack.push(item.path());
            } else if ty.is_file() {
                count += 1;
            }
        }
    }
    count.max(1)
}

fn create_backup_zip_with_progress<F>(
    root: &Path,
    name: Option<String>,
    automated: bool,
    mut on_progress: F,
) -> anyhow::Result<BackupMeta>
where
    F: FnMut(f64),
{
    let parent = backups_dir(root)?;
    let id = uuid::Uuid::new_v4().to_string();
    let zip_dest = parent.join(format!("{id}.zip"));
    let meta_dest = parent.join(format!("{id}.meta.json"));
    let total = count_files(root);
    let mut processed = 0u64;

    let staged = tempfile::NamedTempFile::new_in(&parent)?;
    {
        let mut writer = zip::ZipWriter::new(staged.as_file());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let canonical_root = root.canonicalize()?;
        let mut stack = vec![(canonical_root.clone(), String::new())];
        while let Some((dir, prefix)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for item in entries.flatten() {
                let file_name = item.file_name().to_string_lossy().into_owned();
                if should_skip_in_backup(&file_name) {
                    continue;
                }
                let path = item.path();
                let Ok(ty) = item.file_type() else {
                    continue;
                };
                if ty.is_symlink() {
                    continue;
                }
                let rel = if prefix.is_empty() {
                    file_name
                } else {
                    format!("{prefix}/{file_name}")
                };
                if ty.is_dir() {
                    let _ = writer.add_directory(format!("{rel}/"), options);
                    stack.push((path, rel));
                } else if ty.is_file() {
                    if let Ok(mut f) = fs::File::open(&path) {
                        writer.start_file(&rel, options)?;
                        let _ = std::io::copy(&mut f, &mut writer);
                    }
                    processed += 1;
                    on_progress((processed as f64 / total as f64).clamp(0.0, 0.98));
                }
            }
        }
        writer.finish()?;
    }
    staged.as_file().sync_all()?;
    let size_bytes = staged.as_file().metadata().map_or(0, |m| m.len());
    staged.persist(&zip_dest)?;

    let meta = BackupMeta {
        id: id.clone(),
        name: name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| {
                if automated {
                    format!("Auto backup {}", &id[..8])
                } else {
                    format!("Backup {}", &id[..8])
                }
            }),
        created_at: now_secs(),
        size_bytes,
        automated,
        is_zip: true,
    };
    replace_file(&meta_dest, &serde_json::to_vec_pretty(&meta)?)?;
    on_progress(1.0);
    Ok(meta)
}

fn copy_tree_with_progress<F>(
    source: &Path,
    destination: &Path,
    mut on_file: F,
) -> anyhow::Result<()>
where
    F: FnMut(),
{
    let root = source.canonicalize()?;
    fs::create_dir_all(destination)?;
    let mut pending = vec![(root.clone(), destination.to_path_buf())];
    while let Some((source, destination)) = pending.pop() {
        for item in fs::read_dir(source)? {
            let item = item?;
            let fname = item.file_name().to_string_lossy().into_owned();
            if should_skip_in_backup(&fname) {
                continue;
            }
            let path = item.path();
            let ty = item.file_type()?;
            if ty.is_symlink() {
                continue;
            }
            ensure!(
                path.canonicalize()?.starts_with(&root),
                "linked files cannot be included in a backup"
            );
            let target = destination.join(item.file_name());
            if ty.is_dir() {
                fs::create_dir_all(&target)?;
                pending.push((path, target));
            } else if ty.is_file() {
                fs::copy(path, target)?;
                on_file();
            }
        }
    }
    Ok(())
}

fn restore_backup_with_progress<F>(
    root: &Path,
    id: &str,
    mut on_progress: F,
) -> anyhow::Result<()>
where
    F: FnMut(f64),
{
    let id = uuid::Uuid::parse_str(id)?.to_string();
    let parent = backups_dir(root)?;
    let zip_source = parent.join(format!("{id}.zip"));
    let dir_source = parent.join(&id);

    ensure!(
        zip_source.is_file() || (dir_source.is_dir() && dir_source.join("noctrinth-server.json").is_file()),
        "not a valid local server backup"
    );

    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_name() == ".noctrinth-backups" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    on_progress(0.1);

    if zip_source.is_file() {
        let file = fs::File::open(&zip_source)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let total = archive.len().max(1);
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let rel = enclosed.to_string_lossy().replace('\\', "/");
            let rel = rel.trim_start_matches('/');
            if rel.is_empty() || rel.starts_with(".noctrinth-backups") {
                continue;
            }
            let target = root.join(enclosed);
            if entry.is_dir() {
                fs::create_dir_all(&target)?;
            } else {
                if let Some(p) = target.parent() {
                    fs::create_dir_all(p)?;
                }
                let mut out = fs::File::create(&target)?;
                std::io::copy(&mut entry, &mut out)?;
            }
            on_progress(0.1 + ((i + 1) as f64 / total as f64) * 0.9);
        }
    } else {
        let total = count_files(&dir_source);
        let mut copied = 0u64;
        copy_tree_with_progress(&dir_source, root, || {
            copied += 1;
            on_progress(0.1 + (copied as f64 / total as f64).clamp(0.0, 1.0) * 0.9);
        })?;
    }

    on_progress(1.0);
    Ok(())
}

fn delete_backup(root: &Path, id: &str) -> anyhow::Result<()> {
    let id = uuid::Uuid::parse_str(id)?.to_string();
    let parent = backups_dir(root)?;
    let zip_path = parent.join(format!("{id}.zip"));
    let meta_path = parent.join(format!("{id}.meta.json"));
    let dir_path = parent.join(&id);
    if zip_path.is_file() {
        fs::remove_file(zip_path)?;
    }
    if meta_path.is_file() {
        let _ = fs::remove_file(meta_path);
    }
    if dir_path.is_dir() {
        fs::remove_dir_all(dir_path)?;
    }
    Ok(())
}

fn rename_backup(root: &Path, id: &str, new_name: &str) -> anyhow::Result<BackupMeta> {
    let id = uuid::Uuid::parse_str(id)?.to_string();
    let parent = backups_dir(root)?;
    let zip_path = parent.join(format!("{id}.zip"));
    let dir_path = parent.join(&id);
    let trimmed = new_name.trim();
    ensure!(!trimmed.is_empty(), "backup name cannot be empty");

    if zip_path.is_file() {
        let meta_path = parent.join(format!("{id}.meta.json"));
        let mut meta = if let Ok(bytes) = fs::read(&meta_path)
            && let Ok(parsed) = serde_json::from_slice::<BackupMeta>(&bytes)
        {
            parsed
        } else {
            let fmeta = fs::metadata(&zip_path).ok();
            BackupMeta {
                id: id.clone(),
                name: trimmed.to_string(),
                created_at: fmeta.as_ref().map_or(0, |m| seconds(m.created())),
                size_bytes: fmeta.map_or(0, |m| m.len()),
                automated: false,
                is_zip: true,
            }
        };
        meta.name = trimmed.to_string();
        meta.is_zip = true;
        replace_file(&meta_path, &serde_json::to_vec_pretty(&meta)?)?;
        return Ok(meta);
    }

    ensure!(dir_path.is_dir(), "backup not found");
    let meta_path = dir_path.join(".backup-meta.json");
    let mut meta = if let Ok(bytes) = fs::read(&meta_path)
        && let Ok(parsed) = serde_json::from_slice::<BackupMeta>(&bytes)
    {
        parsed
    } else {
        BackupMeta {
            id: id.clone(),
            name: trimmed.to_string(),
            created_at: seconds(dir_path.metadata().and_then(|m| m.created())),
            size_bytes: runtime::compute_dir_size(&dir_path),
            automated: false,
            is_zip: false,
        }
    };
    meta.name = trimmed.to_string();
    replace_file(&meta_path, &serde_json::to_vec_pretty(&meta)?)?;
    Ok(meta)
}

fn rotate_backups(root: &Path, max_auto: usize, max_manual: usize) -> Vec<String> {
    let Ok(all) = list_backups(root) else {
        return Vec::new();
    };
    let mut to_delete = Vec::new();
    let auto_list: Vec<&BackupMeta> = all.iter().filter(|b| b.automated).collect();
    if auto_list.len() > max_auto {
        for b in &auto_list[max_auto..] {
            to_delete.push(b.id.clone());
        }
    }
    let manual_list: Vec<&BackupMeta> = all.iter().filter(|b| !b.automated).collect();
    if manual_list.len() > max_manual {
        for b in &manual_list[max_manual..] {
            to_delete.push(b.id.clone());
        }
    }
    to_delete
}

fn patch_backup_options(
    root: &Path,
    split_automatic: u32,
    split_manual: u32,
    interval_hours: Option<u32>,
    acknowledge_rotation: bool,
) -> anyhow::Result<Value> {
    let excess = rotate_backups(root, split_automatic as usize, split_manual as usize);
    if !excess.is_empty() && !acknowledge_rotation {
        return Ok(json!({
            "applied": false,
            "backup_ids": excess,
        }));
    }
    for id in &excess {
        let _ = delete_backup(root, id);
    }
    let config_path = root.join("noctrinth-server.json");
    let mut config: ServerConfig = serde_json::from_slice(&fs::read(&config_path)?)?;
    config.backup_options.split_automatic = split_automatic;
    config.backup_options.split_manual = split_manual;
    if let Some(hours) = interval_hours {
        config.backup_options.interval_hours = hours;
    }
    replace_file(&config_path, &serde_json::to_vec_pretty(&config)?)?;
    Ok(json!({
        "applied": true,
        "backup_ids": excess,
    }))
}

pub async fn run_automated_backup<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
    root: PathBuf,
    max_auto: usize,
) -> anyhow::Result<BackupMeta> {
    let was_hot = runtime::prepare_hot_backup(server_id).await;
    let app_clone = app.clone();
    let sid = server_id.to_string();
    let root_clone = root.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut last = 0.0f64;
        create_backup_zip_with_progress(&root_clone, None, true, |frac| {
            if frac - last >= 0.05 || frac >= 1.0 {
                runtime::emit_backup_progress(&app_clone, &sid, "auto", "create", frac, "ongoing");
                last = frac;
            }
        })
    })
    .await;
    if was_hot {
        runtime::finish_hot_backup(server_id).await;
    }
    let meta = result??;
    runtime::emit_backup_progress(app, server_id, &meta.id, "create", 1.0, "done");
    let excess = rotate_backups(&root, max_auto, usize::MAX);
    for id in excess {
        let _ = delete_backup(&root, &id);
    }
    Ok(meta)
}

fn md5_digest(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

fn offline_player_uuid(player_name: &str) -> String {
    let mut bytes = md5_digest(format!("OfflinePlayer:{player_name}").as_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(bytes).hyphenated().to_string()
}

async fn resolve_player_uuid(root: &Path, player_name: &str) -> String {
    let online_mode = read_properties(root)
        .ok()
        .and_then(|p| p.get("online-mode").cloned())
        .map_or(true, |v| v.eq_ignore_ascii_case("true"));
    if online_mode && let Ok(http) = client() {
        let url = format!(
            "https://api.mojang.com/users/profiles/minecraft/{}",
            urlencoding::encode(player_name)
        );
        if let Ok(resp) = http.get(url).send().await
            && resp.status().is_success()
            && let Ok(text) = resp.text().await
            && let Ok(val) = serde_json::from_str::<Value>(&text)
            && let Some(raw_id) = val.get("id").and_then(Value::as_str)
            && let Ok(parsed) = uuid::Uuid::parse_str(raw_id)
        {
            return parsed.hyphenated().to_string();
        }
    }
    offline_player_uuid(player_name)
}

async fn run_player_action(
    server_id: &str,
    root: &Path,
    action: &str,
    player_name: &str,
    reason: Option<&str>,
) -> anyhow::Result<()> {
    let name = player_name.trim();
    ensure!(
        !name.is_empty()
            && name.len() <= 32
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "invalid Minecraft player name"
    );

    if runtime::is_running(server_id).await {
        let cmd = match action {
            "op" => format!("op {name}"),
            "deop" => format!("deop {name}"),
            "whitelist_add" => format!("whitelist add {name}"),
            "whitelist_remove" => format!("whitelist remove {name}"),
            "ban" => match reason.filter(|r| !r.trim().is_empty()) {
                Some(r) => format!("ban {name} {}", r.trim()),
                None => format!("ban {name}"),
            },
            "pardon" => format!("pardon {name}"),
            "kick" => match reason.filter(|r| !r.trim().is_empty()) {
                Some(r) => format!("kick {name} {}", r.trim()),
                None => format!("kick {name}"),
            },
            _ => anyhow::bail!("unknown player action: {action}"),
        };
        runtime::send_command(server_id, &cmd).await?;
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        return Ok(());
    }

    ensure!(action != "kick", "cannot kick a player while the server is stopped");

    let uuid = resolve_player_uuid(root, name).await;
    let root_owned = root.to_path_buf();
    let action_owned = action.to_string();
    let name_owned = name.to_string();
    let reason_owned = reason.map(str::to_string);

    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let (file_name, add) = match action_owned.as_str() {
            "op" => ("/ops.json", true),
            "deop" => ("/ops.json", false),
            "whitelist_add" => ("/whitelist.json", true),
            "whitelist_remove" => ("/whitelist.json", false),
            "ban" => ("/banned-players.json", true),
            "pardon" => ("/banned-players.json", false),
            _ => anyhow::bail!("unknown player action: {action_owned}"),
        };
        let path = resolve(&root_owned, file_name, true)?;
        let mut entries: Vec<Value> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(err) if err.kind() == ErrorKind::NotFound => Vec::new(),
            Err(err) => return Err(err.into()),
        };
        entries.retain(|entry| {
            !entry
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| n.eq_ignore_ascii_case(&name_owned))
        });
        if add {
            let new_entry = match file_name {
                "/ops.json" => json!({
                    "uuid": uuid,
                    "name": name_owned,
                    "level": 4,
                    "bypassesPlayerLimit": false,
                }),
                "/whitelist.json" => json!({
                    "uuid": uuid,
                    "name": name_owned,
                }),
                _ => json!({
                    "uuid": uuid,
                    "name": name_owned,
                    "created": chrono::Utc::now().format("%Y-%m-%d %H:%M:%S +0000").to_string(),
                    "source": "Noctrinth",
                    "expires": "forever",
                    "reason": reason_owned.unwrap_or_else(|| "Banned by an operator.".to_string()),
                }),
            };
            entries.push(new_entry);
        }
        replace_file(&path, &serde_json::to_vec_pretty(&entries)?)
    })
    .await??;

    Ok(())
}

fn import_world(root: &Path, source_dir: &str) -> anyhow::Result<()> {
    let src = PathBuf::from(source_dir);
    ensure!(
        src.is_dir() && src.join("level.dat").is_file(),
        "selected folder is not a valid Minecraft world (missing level.dat)"
    );
    let level = world_name(root);
    let dest = resolve(root, &format!("/{level}"), true)?;
    if dest.exists() {
        fs::remove_dir_all(&dest)?;
    }
    copy_tree_with_progress(&src, &dest, || {})?;
    Ok(())
}

fn export_client_mrpack(root: &Path, output_path: &str) -> anyhow::Result<()> {
    let config: ServerConfig = serde_json::from_slice(&fs::read(root.join("noctrinth-server.json"))?)?;
    ensure!(!config.version.is_empty(), "server is not configured yet");

    let mut dependencies = serde_json::Map::new();
    dependencies.insert("minecraft".into(), json!(config.version));
    match config.loader {
        super::models::Loader::Fabric => {
            if let Some(v) = config.loader_version.as_deref() {
                dependencies.insert("fabric-loader".into(), json!(v));
            }
        }
        super::models::Loader::Quilt => {
            if let Some(v) = config.loader_version.as_deref() {
                dependencies.insert("quilt-loader".into(), json!(v));
            }
        }
        super::models::Loader::Forge => {
            if let Some(v) = config.loader_version.as_deref() {
                dependencies.insert("forge".into(), json!(v));
            }
        }
        super::models::Loader::NeoForge => {
            if let Some(v) = config.loader_version.as_deref() {
                dependencies.insert("neoforge".into(), json!(v));
            }
        }
        _ => {}
    }

    let index = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "1.0.0",
        "name": config.name,
        "summary": "Exported from Noctrinth local server",
        "files": [],
        "dependencies": dependencies,
    });

    let out_file = fs::File::create(output_path)?;
    let mut writer = zip::ZipWriter::new(out_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    writer.start_file("modrinth.index.json", options)?;
    writer.write_all(&serde_json::to_vec_pretty(&index)?)?;

    for folder in ["mods", "config"] {
        let dir = root.join(folder);
        if !dir.is_dir() {
            continue;
        }
        let mut stack = vec![(dir, format!("overrides/{folder}"))];
        while let Some((src, prefix)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&src) else {
                continue;
            };
            for item in entries.flatten() {
                let Ok(ty) = item.file_type() else { continue };
                if ty.is_symlink() {
                    continue;
                }
                let fname = item.file_name().to_string_lossy().into_owned();
                if fname.to_lowercase().ends_with(".disabled") {
                    continue;
                }
                let rel = format!("{prefix}/{fname}");
                if ty.is_dir() {
                    let _ = writer.add_directory(format!("{rel}/"), options);
                    stack.push((item.path(), rel));
                } else if ty.is_file()
                    && let Ok(mut f) = fs::File::open(item.path())
                {
                    writer.start_file(&rel, options)?;
                    let _ = std::io::copy(&mut f, &mut writer);
                }
            }
        }
    }

    writer.finish()?;
    Ok(())
}

fn workspace_disk(root: &Path, operation: Workspace) -> anyhow::Result<Value> {
    match operation {
        Workspace::List { path } => Ok(json!(list(root, &path)?)),
        Workspace::Stat { path } => Ok(json!(stat_entry(root, &path)?)),
        Workspace::ContentPath { datapacks } => Ok(json!(content_path(root, datapacks)?)),
        Workspace::Read { path } => {
            let path = resolve(root, &path, false)?;
            let metadata = fs::metadata(&path)?;
            ensure!(
                metadata.is_file() && metadata.len() <= MAX_FILE_BYTES,
                "this file cannot be opened in the server panel"
            );
            Ok(json!(STANDARD.encode(fs::read(path)?)))
        }
        Workspace::Upload { path, data } | Workspace::Write { path, data } => {
            let is_props = path.eq_ignore_ascii_case("/server.properties")
                || path.eq_ignore_ascii_case("server.properties");
            let dest = resolve(root, &path, true)?;
            ensure!(
                (data.len() as u64) <= MAX_FILE_BYTES.div_ceil(3) * 4,
                "server file exceeds the upload limit"
            );
            let data = STANDARD.decode(data)?;
            ensure!(
                (data.len() as u64) <= MAX_FILE_BYTES,
                "server file exceeds the upload limit"
            );
            replace_file(&dest, &data)?;
            if is_props {
                sync_config_from_properties(root);
            }
            Ok(Value::Null)
        }
        Workspace::CopyFromHost {
            host_path,
            destination,
        } => {
            let src = PathBuf::from(&host_path);
            ensure!(src.is_file(), "source file does not exist");
            let dest = resolve(root, &destination, true)?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&src, &dest)?;
            Ok(Value::Null)
        }
        Workspace::MakeDirectory { path } => {
            fs::create_dir_all(resolve(root, &path, true)?)?;
            Ok(Value::Null)
        }
        Workspace::MakeFile { path } => {
            let dest = resolve(root, &path, true)?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dest)?;
            Ok(Value::Null)
        }
        Workspace::Rename { path, destination } => {
            let source = resolve(root, &path, true)?;
            let destination = resolve(root, &destination, true)?;
            ensure!(!destination.try_exists()?, "the destination already exists");
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(source, destination)?;
            Ok(Value::Null)
        }
        Workspace::Remove { path, recursive } => {
            let path = resolve(root, &path, true)?;
            if path.is_dir() {
                if recursive {
                    fs::remove_dir_all(path)?;
                } else {
                    fs::remove_dir(path)?;
                }
            } else if path.exists() {
                fs::remove_file(path)?;
            }
            Ok(Value::Null)
        }
        Workspace::Extract {
            path,
            target,
            r#override,
        } => {
            extract_zip(root, &path, target.as_deref(), r#override)?;
            Ok(Value::Null)
        }
        Workspace::ExtractDryRun { path, target } => {
            Ok(json!(extract_zip_dry_run(root, &path, target.as_deref())?))
        }
        Workspace::CreateZip { paths, target } => {
            create_zip(root, &paths, &target)?;
            Ok(Value::Null)
        }
        Workspace::ScanAddons => Ok(json!(scan_addons(root)?)),
        Workspace::ToggleAddon { path, enabled } => {
            Ok(json!(toggle_addon(root, &path, enabled)?))
        }
        Workspace::GetEmbeddedIcon { path } => Ok(json!(extract_embedded_icon(root, &path)?)),
        Workspace::SetIcon { data, config } => set_icon(root, &data, config),
        Workspace::DeleteIcon => {
            delete_icon(root)?;
            Ok(Value::Null)
        }
        Workspace::ReadProperties => Ok(json!(read_properties(root)?)),
        Workspace::WriteProperties { properties } => {
            write_properties(root, &properties)?;
            Ok(Value::Null)
        }
        Workspace::Access => {
            let mut result = serde_json::Map::new();
            for (key, name) in [
                ("operators", "/ops.json"),
                ("whitelist", "/whitelist.json"),
                ("banned", "/banned-players.json"),
            ] {
                let path = resolve(root, name, false)?;
                let entries = match fs::read(path) {
                    Ok(bytes) => serde_json::from_slice::<Vec<Value>>(&bytes)?,
                    Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
                    Err(error) => return Err(error.into()),
                };
                result.insert(key.into(), json!(entries));
            }
            Ok(Value::Object(result))
        }
        Workspace::Configure {
            memory_mib,
            port,
            allow_network,
        } => {
            let config_path = root.join("noctrinth-server.json");
            let mut config: ServerConfig =
                serde_json::from_slice(&fs::read(&config_path)?)?;
            let address = if allow_network { "" } else { "127.0.0.1" };
            let mut prop_updates = BTreeMap::new();
            prop_updates.insert("server-ip".to_string(), address.to_string());
            prop_updates.insert("server-port".to_string(), port.to_string());
            write_properties(root, &prop_updates)?;
            config.memory_mib = memory_mib;
            config.port = port;
            config.allow_network = allow_network;
            replace_file(&config_path, &serde_json::to_vec_pretty(&config)?)?;
            Ok(Value::Null)
        }
        Workspace::Backups => Ok(json!(list_backups(root)?)),
        Workspace::DeleteBackup { id } => {
            delete_backup(root, &id)?;
            Ok(Value::Null)
        }
        Workspace::RenameBackup { id, name } => Ok(json!(rename_backup(root, &id, &name)?)),
        Workspace::PatchBackupOptions {
            split_automatic,
            split_manual,
            interval_hours,
            acknowledge_rotation,
        } => patch_backup_options(
            root,
            split_automatic,
            split_manual,
            interval_hours,
            acknowledge_rotation,
        ),
        Workspace::ImportWorld { source_dir } => {
            import_world(root, &source_dir)?;
            Ok(Value::Null)
        }
        Workspace::ExportClientMrpack { output_path } => {
            export_client_mrpack(root, &output_path)?;
            Ok(Value::Null)
        }
        Workspace::Backup { .. }
        | Workspace::Restore { .. }
        | Workspace::Install { .. }
        | Workspace::PlayerAction { .. } => unreachable!(),
    }
}

async fn install(
    root: &Path,
    files: Vec<Download>,
    datapacks: bool,
) -> anyhow::Result<()> {
    let config = super::read_config(root)
        .await?
        .context("no local server has been created")?;
    ensure!(
        datapacks || config.loader.supports_mods() || config.loader.supports_plugins(),
        "select a modded or plugin loader (Fabric, Quilt, Forge, NeoForge, Paper, Purpur) before installing content"
    );
    ensure!(files.len() <= 200, "too many files in one install");
    let folder = content_path(root, datapacks)?;
    let folder = resolve(root, &folder, false)?;
    fs::create_dir_all(&folder)?;
    let staged = tempfile::tempdir_in(root)?;
    let http = client()?;
    let mut names = std::collections::BTreeSet::new();
    for entry in &files {
        validate_component(&entry.name)?;
        ensure!(
            names.insert(entry.name.to_lowercase()),
            "duplicate installation file name"
        );
        let lower = entry.name.to_lowercase();
        let base = lower.strip_suffix(".disabled").unwrap_or(&lower);
        ensure!(
            base.ends_with(if datapacks { ".zip" } else { ".jar" }),
            "unexpected content file extension"
        );
        let target = folder.join(&entry.name);
        if target.try_exists()? {
            let data = fs::read(&target)?;
            if !entry.sha1.is_empty()
                && sha1_smol::Sha1::from(data).digest().to_string() == entry.sha1
            {
                continue;
            }
        }
        let url = url::Url::parse(&entry.url)?;
        ensure!(
            url.scheme() == "https" && is_allowed_download_host(url.host_str()),
            "unexpected content download host"
        );
        let mut file =
            tokio::fs::File::create(staged.path().join(&entry.name)).await?;
        let (_, _, sha1) =
            download(&http, &entry.url, MAX_JAR, Some(&mut file)).await?;
        if !entry.sha1.is_empty() {
            ensure!(sha1 == entry.sha1, "file checksum mismatch");
        }
        file.sync_all().await?;
    }
    for entry in fs::read_dir(staged.path())? {
        let entry = entry?;
        let target = folder.join(entry.file_name());
        fs::copy(entry.path(), &target)?;
    }
    Ok(())
}

pub async fn run_workspace<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
    root: PathBuf,
    operation: Workspace,
) -> Result<Value> {
    if let Workspace::Configure {
        memory_mib, port, ..
    } = &operation
    {
        let max_memory = theseus::jre::get_max_memory().await? / 1024;
        if *port == 0 || *memory_mib < 512 || u64::from(*memory_mib) > max_memory {
            return Err(
                anyhow::anyhow!("choose a valid port and memory limit").into()
            );
        }
    }
    if matches!(
        operation,
        Workspace::Restore { .. }
            | Workspace::Configure { .. }
            | Workspace::ImportWorld { .. }
    ) && runtime::is_running(server_id).await
    {
        return Err(
            anyhow::anyhow!("stop the server before performing this operation")
                .into(),
        );
    }
    match operation {
        Workspace::Install { files, datapacks } => {
            Box::pin(install(&root, files, datapacks)).await?;
            Ok(Value::Null)
        }
        Workspace::PlayerAction {
            action,
            player_name,
            reason,
        } => {
            run_player_action(server_id, &root, &action, &player_name, reason.as_deref())
                .await?;
            Ok(Value::Null)
        }
        Workspace::Backup { name } => {
            let server_name = super::read_config(&root)
                .await
                .ok()
                .flatten()
                .map_or_else(|| server_id.to_string(), |c| c.name);
            let loading_bar = theseus::init_loading(
                theseus::LoadingBarType::MinecraftDownload {
                    instance_id: server_id.to_string(),
                    instance_name: server_name,
                },
                100.0,
                "Creating backup...",
            )
            .await
            .ok();
            let was_hot = runtime::prepare_hot_backup(server_id).await;
            let bar_clone = loading_bar.clone();
            let app_clone = app.clone();
            let sid = server_id.to_string();
            let result = tokio::task::spawn_blocking(move || {
                let mut last = 0.0f64;
                create_backup_zip_with_progress(&root, name, false, |frac| {
                    let target = (frac * 100.0).clamp(last, 100.0);
                    let delta = target - last;
                    if delta >= 1.0 || target >= 100.0 {
                        if let Some(bar) = &bar_clone {
                            let _ = theseus::emit_loading(bar, delta, Some("Creating backup..."));
                        }
                        runtime::emit_backup_progress(
                            &app_clone,
                            &sid,
                            "manual",
                            "create",
                            frac,
                            "ongoing",
                        );
                        last = target;
                    }
                })
            })
            .await;
            if was_hot {
                runtime::finish_hot_backup(server_id).await;
            }
            let meta = result??;
            runtime::emit_backup_progress(app, server_id, &meta.id, "create", 1.0, "done");
            if let Some(bar) = &loading_bar {
                let _ = theseus::emit_loading(bar, 100.0, Some("Backup created"));
            }
            Ok(json!(meta))
        }
        Workspace::Restore { id } => {
            let server_name = super::read_config(&root)
                .await
                .ok()
                .flatten()
                .map_or_else(|| server_id.to_string(), |c| c.name);
            let loading_bar = theseus::init_loading(
                theseus::LoadingBarType::MinecraftDownload {
                    instance_id: server_id.to_string(),
                    instance_name: server_name,
                },
                100.0,
                "Restoring backup...",
            )
            .await
            .ok();
            let bar_clone = loading_bar.clone();
            let app_clone = app.clone();
            let sid = server_id.to_string();
            let id_clone = id.clone();
            tokio::task::spawn_blocking(move || {
                let mut last = 0.0f64;
                restore_backup_with_progress(&root, &id_clone, |frac| {
                    let target = (frac * 100.0).clamp(last, 100.0);
                    let delta = target - last;
                    if delta >= 1.0 || target >= 100.0 {
                        if let Some(bar) = &bar_clone {
                            let _ = theseus::emit_loading(bar, delta, Some("Restoring backup..."));
                        }
                        runtime::emit_backup_progress(
                            &app_clone,
                            &sid,
                            &id_clone,
                            "restore",
                            frac,
                            "ongoing",
                        );
                        last = target;
                    }
                })
            })
            .await??;
            runtime::emit_backup_progress(app, server_id, &id, "restore", 1.0, "done");
            if let Some(bar) = &loading_bar {
                let _ = theseus::emit_loading(bar, 100.0, Some("Backup restored"));
            }
            Ok(Value::Null)
        }
        operation => Ok(
            tokio::task::spawn_blocking(move || workspace_disk(&root, operation))
                .await??,
        ),
    }
}

#[tauri::command]
pub async fn workspace_v2<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    operation: Workspace,
) -> Result<Value> {
    let root = super::server_directory(&server_id).await?;
    run_workspace(&app, &server_id, root, operation).await
}
