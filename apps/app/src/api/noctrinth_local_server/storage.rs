use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha512};

use super::loaders::{MAX_JAR, client, download};
use super::models::ServerConfig;
use super::runtime;
use crate::api::Result;

const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Workspace {
    List { path: String },
    Stat { path: String },
    Read { path: String },
    Upload { path: String, data: String },
    Write { path: String, data: String },
    MakeDirectory { path: String },
    MakeFile { path: String },
    Rename { path: String, destination: String },
    Remove { path: String, recursive: bool },
    Extract { path: String, target: Option<String>, r#override: bool },
    CreateZip { paths: Vec<String>, target: String },
    ContentPath { datapacks: bool },
    Install { files: Vec<Download>, datapacks: bool },
    ScanAddons,
    ToggleAddon { path: String, enabled: bool },
    ReadProperties,
    WriteProperties { properties: BTreeMap<String, String> },
    Backups,
    Backup { name: Option<String> },
    Restore { id: String },
    DeleteBackup { id: String },
    RenameBackup { id: String, name: String },
    Access,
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
    pub modified: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMeta {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub size_bytes: u64,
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
            "/server.jar",
            "/fabric-server.jar",
            "/quilt-server-launch.jar",
            "/paper-server.jar",
            "/purpur-server.jar",
        ]
        .iter()
        .any(|name| path.eq_ignore_ascii_case(name))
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
        if file_name == ".noctrinth-backups" {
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
    replace_file(&path, result.as_bytes())
}

fn scan_addons(root: &Path) -> anyhow::Result<Vec<ScannedAddon>> {
    let world = world_name(root);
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
            addons.push(ScannedAddon {
                name: file_name.clone(),
                path: format!("{folder_vpath}/{file_name}"),
                kind,
                size: bytes.len() as u64,
                sha1,
                sha512,
                disabled,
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
        let rel_str = enclosed
            .to_string_lossy()
            .replace('\\', "/");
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
    let mut buf = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut buf);
        let mut writer = zip::ZipWriter::new(cursor);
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
                writer.write_all(&fs::read(&source)?)?;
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
                            writer.write_all(&fs::read(entry.path())?)?;
                        }
                    }
                }
            }
        }
        writer.finish()?;
    }
    replace_file(&dest, &buf)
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
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.file_type()?.is_dir() || uuid::Uuid::parse_str(&name).is_err() {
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
            }
        };
        items.push(meta);
    }
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(items)
}

fn count_files(root: &Path) -> u64 {
    let mut count = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for item in entries.flatten() {
            let name = item.file_name();
            if name == ".noctrinth-backups" || name == ".backup-meta.json" {
                continue;
            }
            let Ok(ty) = item.file_type() else {
                continue;
            };
            if ty.is_dir() {
                stack.push(item.path());
            } else if ty.is_file() {
                count += 1;
            }
        }
    }
    count.max(1)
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
            if item.file_name() == ".noctrinth-backups" || item.file_name() == ".backup-meta.json" {
                continue;
            }
            let path = item.path();
            let ty = item.file_type()?;
            ensure!(
                !ty.is_symlink() && path.canonicalize()?.starts_with(&root),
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

fn create_backup_with_progress<F>(
    root: &Path,
    name: Option<String>,
    mut on_progress: F,
) -> anyhow::Result<BackupMeta>
where
    F: FnMut(f64),
{
    let parent = backups_dir(root)?;
    let id = uuid::Uuid::new_v4().to_string();
    let staged = tempfile::tempdir_in(&parent)?;
    let copy = staged.path().join("snapshot");
    let total = count_files(root);
    let mut copied = 0u64;
    copy_tree_with_progress(root, &copy, || {
        copied += 1;
        on_progress((copied as f64 / total as f64).clamp(0.0, 0.98));
    })?;
    let size_bytes = runtime::compute_dir_size(&copy);
    let meta = BackupMeta {
        id: id.clone(),
        name: name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| format!("Backup {}", &id[..8])),
        created_at: now_secs(),
        size_bytes,
    };
    replace_file(
        &copy.join(".backup-meta.json"),
        &serde_json::to_vec_pretty(&meta)?,
    )?;
    fs::rename(copy, parent.join(&id))?;
    on_progress(1.0);
    Ok(meta)
}

fn create_backup(root: &Path, name: Option<String>) -> anyhow::Result<BackupMeta> {
    create_backup_with_progress(root, name, |_| {})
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
    let source = parent.join(&id);
    ensure!(
        source.is_dir() && source.join("noctrinth-server.json").is_file(),
        "not a valid local server backup"
    );
    let total = count_files(&source);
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
    let mut copied = 0u64;
    copy_tree_with_progress(&source, root, || {
        copied += 1;
        on_progress(0.1 + (copied as f64 / total as f64).clamp(0.0, 1.0) * 0.9);
    })?;
    on_progress(1.0);
    Ok(())
}

fn restore_backup(root: &Path, id: &str) -> anyhow::Result<()> {
    restore_backup_with_progress(root, id, |_| {})
}

fn delete_backup(root: &Path, id: &str) -> anyhow::Result<()> {
    let id = uuid::Uuid::parse_str(id)?.to_string();
    let target = backups_dir(root)?.join(&id);
    if target.is_dir() {
        fs::remove_dir_all(target)?;
    }
    Ok(())
}

fn rename_backup(root: &Path, id: &str, new_name: &str) -> anyhow::Result<BackupMeta> {
    let id = uuid::Uuid::parse_str(id)?.to_string();
    let target = backups_dir(root)?.join(&id);
    ensure!(target.is_dir(), "backup not found");
    let trimmed = new_name.trim();
    ensure!(!trimmed.is_empty(), "backup name cannot be empty");
    let meta_path = target.join(".backup-meta.json");
    let mut meta = if let Ok(bytes) = fs::read(&meta_path)
        && let Ok(parsed) = serde_json::from_slice::<BackupMeta>(&bytes)
    {
        parsed
    } else {
        BackupMeta {
            id: id.clone(),
            name: trimmed.to_string(),
            created_at: seconds(target.metadata().and_then(|m| m.created())),
            size_bytes: runtime::compute_dir_size(&target),
        }
    };
    meta.name = trimmed.to_string();
    replace_file(&meta_path, &serde_json::to_vec_pretty(&meta)?)?;
    Ok(meta)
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
            let path = resolve(root, &path, true)?;
            ensure!(
                (data.len() as u64) <= MAX_FILE_BYTES.div_ceil(3) * 4,
                "server file exceeds the upload limit"
            );
            let data = STANDARD.decode(data)?;
            ensure!(
                (data.len() as u64) <= MAX_FILE_BYTES,
                "server file exceeds the upload limit"
            );
            replace_file(&path, &data)?;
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
        Workspace::CreateZip { paths, target } => {
            create_zip(root, &paths, &target)?;
            Ok(Value::Null)
        }
        Workspace::ScanAddons => Ok(json!(scan_addons(root)?)),
        Workspace::ToggleAddon { path, enabled } => {
            Ok(json!(toggle_addon(root, &path, enabled)?))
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
        Workspace::Backup { name } => Ok(json!(create_backup(root, name)?)),
        Workspace::Restore { id } => {
            restore_backup(root, &id)?;
            Ok(Value::Null)
        }
        Workspace::DeleteBackup { id } => {
            delete_backup(root, &id)?;
            Ok(Value::Null)
        }
        Workspace::RenameBackup { id, name } => Ok(json!(rename_backup(root, &id, &name)?)),
        Workspace::Install { .. } => unreachable!(),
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
        ensure!(
            entry
                .name
                .to_lowercase()
                .ends_with(if datapacks { ".zip" } else { ".jar" }),
            "unexpected content file extension"
        );
        let target = folder.join(&entry.name);
        if target.try_exists()? {
            let data = fs::read(&target)?;
            if sha1_smol::Sha1::from(data).digest().to_string() == entry.sha1 {
                continue;
            }
        }
        let url = url::Url::parse(&entry.url)?;
        ensure!(
            url.host_str() == Some("cdn.modrinth.com"),
            "unexpected Modrinth download host"
        );
        let mut file =
            tokio::fs::File::create(staged.path().join(&entry.name)).await?;
        let (_, _, sha1) =
            download(&http, &entry.url, MAX_JAR, Some(&mut file)).await?;
        if !entry.sha1.is_empty() {
            ensure!(sha1 == entry.sha1, "Modrinth file checksum mismatch");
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

pub async fn run_workspace(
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
    let read_only = matches!(
        operation,
        Workspace::List { .. }
            | Workspace::Stat { .. }
            | Workspace::Read { .. }
            | Workspace::Backups
            | Workspace::ContentPath { .. }
            | Workspace::Access
            | Workspace::ScanAddons
            | Workspace::ReadProperties
    );
    if !read_only
        && matches!(
            operation,
            Workspace::Restore { .. } | Workspace::Configure { .. }
        )
        && runtime::is_running(server_id).await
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
            let bar_clone = loading_bar.clone();
            let meta = tokio::task::spawn_blocking(move || {
                let mut last = 0.0f64;
                create_backup_with_progress(&root, name, |frac| {
                    let target = (frac * 100.0).clamp(last, 100.0);
                    let delta = target - last;
                    if delta >= 1.0 || target >= 100.0 {
                        if let Some(bar) = &bar_clone {
                            let _ = theseus::emit_loading(bar, delta, Some("Creating backup..."));
                        }
                        last = target;
                    }
                })
            })
            .await??;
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
            tokio::task::spawn_blocking(move || {
                let mut last = 0.0f64;
                restore_backup_with_progress(&root, &id, |frac| {
                    let target = (frac * 100.0).clamp(last, 100.0);
                    let delta = target - last;
                    if delta >= 1.0 || target >= 100.0 {
                        if let Some(bar) = &bar_clone {
                            let _ = theseus::emit_loading(bar, delta, Some("Restoring backup..."));
                        }
                        last = target;
                    }
                })
            })
            .await??;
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
pub async fn workspace(operation: Workspace) -> Result<Value> {
    let (server_id, root) = super::resolve_default_server().await?;
    run_workspace(&server_id, root, operation).await
}

#[tauri::command]
pub async fn workspace_v2(
    server_id: String,
    operation: Workspace,
) -> Result<Value> {
    let root = super::server_directory(&server_id).await?;
    run_workspace(&server_id, root, operation).await
}
