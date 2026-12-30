//! Noctrinth plugin manager backend.
//!
//! Stores installed plugins under `<settings_dir>/plugins/<id>/` with an
//! accompanying `state.json`. Remote installs from the Millennium-style
//! `Noctrinth-Plugins` catalog strictly verify SHA-256 before extraction.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::api::Result;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::Emitter;
use tokio::io::AsyncReadExt;

#[path = "noctrinth_plugins_analyzer.rs"]
mod analyzer;
#[path = "noctrinth_plugins_dev.rs"]
mod dev;
#[path = "noctrinth_plugins_fs.rs"]
mod fs;
#[path = "noctrinth_plugins_host.rs"]
mod host;

pub use analyzer::PluginSecurityReport;
pub use dev::stop_all_watchers as stop_all_plugin_dev_watchers;
pub use fs::{PluginFileChunk, PluginFsScope};
pub use host::{
    FullAccessGrant, PluginHostConfig, PluginHostStatus,
    stop_all_hosts as stop_all_plugin_hosts,
};

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("noctrinth-plugins")
        .invoke_handler(tauri::generate_handler![
            plugins_list,
            plugins_inspect_zip,
            plugins_install_zip,
            plugins_inspect_package,
            plugins_install_package,
            plugins_install_remote,
            plugins_set_enabled,
            plugins_remove,
            plugins_read_asset,
            plugins_read_asset_base64,
            plugins_http_fetch,
            plugins_http_fetch_stream,
            plugins_fetch_catalog,
            plugins_get_dir,
            plugins_get_plugin_dir,
            plugins_is_safe_mode,
            plugins_dev_link_folder,
            plugins_dev_unlink_folder,
            plugins_dev_watch_set,
            plugins_dev_create_template,
            plugins_instance_list_files,
            plugins_instance_read_file,
            plugins_instance_write_file,
            plugins_grant_folder,
            plugins_revoke_folder,
            plugins_fs_list,
            plugins_fs_read,
            plugins_fs_write,
            plugins_fs_copy,
            plugins_fs_rename,
            plugins_fs_delete,
            plugins_fs_read_chunk,
            plugins_fs_write_stream_open,
            plugins_fs_write_stream_chunk,
            plugins_fs_write_stream_close,
            plugins_set_full_access,
            plugins_host_start,
            plugins_host_stop,
            plugins_host_stop_all,
            plugins_host_status,
            plugins_host_call,
        ])
        .build()
}

const MIN_API_VERSION: u32 = 1;
const MAX_API_VERSION: u32 = 2;
#[cfg(test)]
const SUPPORTED_API_VERSION: u32 = 1;
const MAX_ARCHIVE_BYTES: usize = 25 * 1024 * 1024;
const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
const MAX_BINARY_ASSET_BYTES: usize = 8 * 1024 * 1024;
const MAX_INSTANCE_FILE_BYTES: usize = 4 * 1024 * 1024;
const MAX_INSTANCE_BINARY_BYTES: usize = 16 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
const MAX_STREAM_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PluginPermissions {
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub instances: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub ui: Vec<String>,
    #[serde(default)]
    pub full_access: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    #[serde(rename = "type")]
    pub plugin_type: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub execution: Option<String>,
    #[serde(default)]
    pub styles: Vec<String>,
    #[serde(default)]
    pub patches: Vec<serde_json::Value>,
    #[serde(default)]
    pub entry: Option<String>,
    #[serde(default)]
    pub permissions: PluginPermissions,
    #[serde(default)]
    pub settings: Vec<serde_json::Value>,
    #[serde(default)]
    pub presets: Vec<serde_json::Value>,
    #[serde(default)]
    pub pages: Vec<serde_json::Value>,
    #[serde(default)]
    pub host: Option<PluginHostConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginGrantedFolder {
    pub id: String,
    pub name: String,
    pub path: String,
    pub read_only: bool,
    pub granted_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PluginStateEntry {
    enabled: bool,
    source: String,
    sha256: String,
    installed_at: u64,
    #[serde(default)]
    granted_folders: Vec<PluginGrantedFolder>,
    #[serde(default)]
    full_access_grant: Option<FullAccessGrant>,
    #[serde(default)]
    dev_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PluginsStateFile {
    #[serde(default)]
    plugins: HashMap<String, PluginStateEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    pub enabled: bool,
    pub source: String,
    pub sha256: String,
    pub installed_at: u64,
    pub granted_folders: Vec<PluginGrantedFolder>,
    pub full_access_granted: bool,
    pub full_access_grant: Option<FullAccessGrant>,
    pub dev_path: Option<String>,
    pub dev_watching: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginHttpResponse {
    pub status: u16,
    pub ok: bool,
    pub headers: HashMap<String, String>,
    pub body: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginStreamHead {
    pub status: u16,
    pub ok: bool,
    pub headers: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginStreamChunkEvent {
    plugin_id: String,
    stream_id: String,
    chunk: Option<String>,
    done: bool,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginBinaryAsset {
    pub mime: String,
    pub base64: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginInstanceFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

async fn plugins_dir() -> Result<PathBuf> {
    let state = theseus::State::get().await?;
    let dir = state.directories.settings_dir.join("plugins");
    tokio::fs::create_dir_all(&dir).await?;
    recover_installs_once(&dir, &INSTALL_RECOVERY).await?;
    Ok(dir)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.len() < 3 || bytes.len() > 64 {
        return false;
    }
    if bytes[0] == b'-' || bytes[bytes.len() - 1] == b'-' {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

fn validate_manifest(manifest: &PluginManifest) -> Result<()> {
    if !is_valid_plugin_id(&manifest.id) {
        return Err(theseus::ErrorKind::InputError(
            "Invalid plugin id in plugin.json".to_string(),
        )
        .into());
    }
    if manifest.api_version < MIN_API_VERSION
        || manifest.api_version > MAX_API_VERSION
    {
        return Err(theseus::ErrorKind::InputError(format!(
            "Unsupported plugin apiVersion {} (expected {MIN_API_VERSION}..={MAX_API_VERSION})",
            manifest.api_version
        ))
        .into());
    }
    if let Some(exec) = manifest.execution.as_deref()
        && !matches!(exec, "webview" | "worker")
    {
        return Err(theseus::ErrorKind::InputError(format!(
            "Unsupported execution mode '{exec}' (expected 'webview' or 'worker')"
        ))
        .into());
    }
    if !matches!(
        manifest.plugin_type.as_str(),
        "theme" | "content-source" | "extension"
    ) {
        return Err(theseus::ErrorKind::InputError(format!(
            "Unsupported plugin type '{}'",
            manifest.plugin_type
        ))
        .into());
    }
    if manifest.name.trim().is_empty() || manifest.version.trim().is_empty() {
        return Err(theseus::ErrorKind::InputError(
            "Plugin manifest must include name and version".to_string(),
        )
        .into());
    }
    Ok(())
}

async fn read_manifest_from_dir(dir: &Path) -> Result<PluginManifest> {
    for file_name in ["plugin.json", "theme.json"] {
        let candidate = dir.join(file_name);
        if let Ok(raw) = tokio::fs::read_to_string(&candidate).await {
            let manifest: PluginManifest =
                serde_json::from_str(&raw).map_err(|e| {
                    theseus::ErrorKind::InputError(format!(
                        "Invalid {file_name}: {e}"
                    ))
                })?;
            return Ok(manifest);
        }
    }
    Err(theseus::ErrorKind::InputError(format!(
        "Directory '{}' does not contain plugin.json or theme.json",
        dir.display()
    ))
    .into())
}

fn sanitize_relative_path(raw: &str) -> Option<PathBuf> {
    let path = Path::new(raw);
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

static STATE_LOCK: std::sync::LazyLock<tokio::sync::Mutex<()>> =
    std::sync::LazyLock::new(|| tokio::sync::Mutex::new(()));
static INSTALL_RECOVERY: tokio::sync::OnceCell<()> =
    tokio::sync::OnceCell::const_new();

async fn load_state(dir: &Path) -> PluginsStateFile {
    let path = dir.join("state.json");
    let Ok(raw) = tokio::fs::read_to_string(&path).await else {
        return PluginsStateFile::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

async fn save_state(dir: &Path, state: &PluginsStateFile) -> Result<()> {
    let path = dir.join("state.json");
    let tmp_path = dir.join("state.json.tmp");
    let json = serde_json::to_string_pretty(state)?;
    tokio::fs::write(&tmp_path, json).await?;
    tokio::fs::rename(&tmp_path, &path).await?;
    Ok(())
}

async fn resolve_plugin_dir(root: &Path, id: &str) -> Result<PathBuf> {
    let state = load_state(root).await;
    if let Some(dev_path) = state
        .plugins
        .get(id)
        .and_then(|entry| entry.dev_path.as_deref())
    {
        let dev_dir = PathBuf::from(dev_path);
        if let Ok(manifest) = read_manifest_from_dir(&dev_dir).await
            && manifest.id == id
        {
            return Ok(dev_dir);
        }
    }

    let direct = root.join(id);
    if let Ok(manifest) = read_manifest_from_dir(&direct).await
        && manifest.id == id
    {
        return Ok(direct);
    }

    let mut entries = tokio::fs::read_dir(root).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Ok(manifest) = read_manifest_from_dir(&path).await else {
            continue;
        };
        if manifest.id == id {
            return Ok(path);
        }
    }

    Err(theseus::ErrorKind::InputError(format!(
        "Plugin '{id}' is not installed"
    ))
    .into())
}

async fn find_all_plugin_dirs(root: &Path, id: &str) -> Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    let mut entries = tokio::fs::read_dir(root).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'))
        {
            continue;
        }
        let is_named = path.file_name().and_then(|n| n.to_str()) == Some(id);
        let matches_manifest = match read_manifest_from_dir(&path).await {
            Ok(manifest) => manifest.id == id,
            Err(_) => false,
        };
        if is_named || matches_manifest {
            dirs.push(path);
        }
    }
    Ok(dirs)
}

fn read_archive_manifest<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<(PluginManifest, String, String)> {
    // Locate plugin.json or theme.json at archive root or inside a single top-level directory.
    let mut candidate = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| {
            theseus::ErrorKind::InputError(format!("Zip read error: {e}"))
        })?;
        let name = entry
            .name()
            .map_err(|e| {
                theseus::ErrorKind::InputError(format!("Zip name error: {e}"))
            })?
            .replace('\\', "/");
        if name == "plugin.json" || name == "theme.json" {
            candidate = Some((i, String::new()));
            break;
        }
        for manifest_file in ["/plugin.json", "/theme.json"] {
            if let Some(prefix) = name.strip_suffix(manifest_file)
                && !prefix.contains('/')
                && candidate.is_none()
            {
                candidate = Some((i, format!("{prefix}/")));
            }
        }
    }

    let (index, manifest_prefix) = candidate.ok_or_else(|| {
        theseus::ErrorKind::InputError(
            "Archive does not contain plugin.json or theme.json".to_string(),
        )
    })?;
    let entry = archive.by_index(index).map_err(|e| {
        theseus::ErrorKind::InputError(format!("Zip read error: {e}"))
    })?;
    let mut manifest_text = String::new();
    entry
        .take(MAX_ARCHIVE_BYTES as u64 + 1)
        .read_to_string(&mut manifest_text)?;
    if manifest_text.len() > MAX_ARCHIVE_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Plugin manifest exceeds size limit".to_string(),
        )
        .into());
    }
    let manifest: PluginManifest = serde_json::from_str(&manifest_text)
        .map_err(|e| {
            theseus::ErrorKind::InputError(format!("Invalid plugin.json: {e}"))
        })?;
    validate_manifest(&manifest)?;

    Ok((manifest, manifest_prefix, manifest_text))
}

fn extract_plugin_archive_to_staging(
    archive_bytes: Vec<u8>,
    plugins_root: PathBuf,
) -> Result<(PluginManifest, PathBuf)> {
    if archive_bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Plugin archive exceeds 25 MB limit".to_string(),
        )
        .into());
    }

    let cursor = Cursor::new(archive_bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
        theseus::ErrorKind::InputError(format!("Invalid plugin zip: {e}"))
    })?;

    let (manifest, manifest_prefix, manifest_text) =
        read_archive_manifest(&mut archive)?;

    let staging_dir = plugins_root.join(format!(
        ".staging-{}-{}",
        manifest.id,
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&staging_dir)?;

    let extract_result: Result<()> = (|| {
        let mut total_written: usize = 0;
        for i in 0..archive.len() {
            let entry = archive.by_index(i).map_err(|e| {
                theseus::ErrorKind::InputError(format!("Zip read error: {e}"))
            })?;
            let raw_name = entry
                .name()
                .map_err(|e| {
                    theseus::ErrorKind::InputError(format!(
                        "Zip name error: {e}"
                    ))
                })?
                .replace('\\', "/");
            let stripped = if !manifest_prefix.is_empty() {
                match raw_name.strip_prefix(&manifest_prefix) {
                    Some(rest) => rest,
                    None => continue,
                }
            } else {
                raw_name.as_str()
            };
            if stripped.is_empty() || stripped.ends_with('/') {
                continue;
            }
            let Some(rel) = sanitize_relative_path(stripped) else {
                return Err(theseus::ErrorKind::InputError(
                    "Plugin archive contains unsafe path".to_string(),
                )
                .into());
            };
            let out_path = staging_dir.join(&rel);
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut data = Vec::new();
            let remaining = MAX_ARCHIVE_BYTES * 2 - total_written;
            entry.take(remaining as u64 + 1).read_to_end(&mut data)?;
            total_written = total_written.saturating_add(data.len());
            if total_written > MAX_ARCHIVE_BYTES * 2 {
                return Err(theseus::ErrorKind::InputError(
                    "Extracted plugin exceeds size limit".to_string(),
                )
                .into());
            }
            std::fs::write(&out_path, &data)?;
        }
        std::fs::write(staging_dir.join("plugin.json"), manifest_text)?;
        Ok(())
    })();

    if let Err(err) = extract_result {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    Ok((manifest, staging_dir))
}

async fn install_archive_bytes(
    bytes: Vec<u8>,
    source: &str,
    expected_sha256: Option<&str>,
) -> Result<InstalledPlugin> {
    let actual_sha = sha256_hex(&bytes);
    if let Some(expected) = expected_sha256 {
        let expected_clean = expected.trim().to_ascii_lowercase();
        if expected_clean.is_empty() || actual_sha != expected_clean {
            return Err(theseus::ErrorKind::InputError(format!(
                "SHA-256 checksum mismatch (expected {expected_clean}, got {actual_sha})"
            ))
            .into());
        }
    }

    let root = plugins_dir().await?;
    let root_for_task = root.clone();
    let (manifest, staging_dir) = tokio::task::spawn_blocking(move || {
        extract_plugin_archive_to_staging(bytes, root_for_task)
    })
    .await
    .map_err(|e| {
        theseus::ErrorKind::InputError(format!("Extract task failed: {e}"))
    })??;

    // Serialize plugin directory swap + permission state update with host
    // lifecycle and state operations so readers never see a half-updated
    // plugin directory with stale SHA-256/grants.
    let lifecycle_lock = host::lifecycle_lock(&manifest.id).await;
    let _host_guard = lifecycle_lock.lock().await;
    let _state_guard = STATE_LOCK.lock().await;

    host::stop_host_locked(&manifest.id).await;
    fs::cleanup_plugin_streams(&manifest.id).await;

    let canonical_dir = root.join(&manifest.id);
    let backup_dir = if tokio::fs::try_exists(&canonical_dir).await.unwrap_or(false) {
        let backup = root.join(format!(
            ".backup-{}-{}",
            manifest.id,
            uuid::Uuid::new_v4()
        ));
        if let Err(err) = tokio::fs::rename(&canonical_dir, &backup).await {
            let _ = tokio::fs::remove_dir_all(&staging_dir).await;
            return Err(err.into());
        }
        Some(backup)
    } else {
        None
    };

    if let Err(err) = tokio::fs::rename(&staging_dir, &canonical_dir).await {
        let _ = tokio::fs::remove_dir_all(&staging_dir).await;
        if let Some(backup) = backup_dir {
            let _ = tokio::fs::rename(&backup, &canonical_dir).await;
        }
        return Err(err.into());
    }

    let mut state = load_state(&root).await;
    let prev = state.plugins.get(&manifest.id);
    let enabled = prev.is_none_or(|p| p.enabled);
    let granted_folders = prev
        .map(|p| p.granted_folders.clone())
        .unwrap_or_default();
    let prev_full_access_grant = prev.and_then(|p| p.full_access_grant.clone());
    let installed_at = now_secs();

    let dir_fingerprint = host::release_fingerprint(&canonical_dir).await;
    let full_access_granted = host::is_grant_valid(
        &manifest,
        prev_full_access_grant.as_ref(),
        &dir_fingerprint,
    );
    let retained_grant = if full_access_granted {
        prev_full_access_grant
    } else {
        None
    };

    let entry = PluginStateEntry {
        enabled,
        source: source.to_string(),
        sha256: actual_sha,
        installed_at,
        granted_folders: granted_folders.clone(),
        full_access_grant: retained_grant.clone(),
        dev_path: None,
    };
    state.plugins.insert(manifest.id.clone(), entry);
    if let Err(err) = save_state(&root, &state).await {
        let _ = tokio::fs::remove_dir_all(&canonical_dir).await;
        if let Some(backup) = backup_dir {
            let _ = tokio::fs::rename(&backup, &canonical_dir).await;
        }
        return Err(err);
    }

    if let Some(backup) = backup_dir {
        let _ = tokio::fs::remove_dir_all(&backup).await;
    }
    for dir in find_all_plugin_dirs(&root, &manifest.id).await? {
        if dir != canonical_dir {
            let _ = tokio::fs::remove_dir_all(&dir).await;
        }
    }

    Ok(InstalledPlugin {
        manifest,
        enabled,
        source: source.to_string(),
        sha256: dir_fingerprint,
        installed_at,
        granted_folders,
        full_access_granted,
        full_access_grant: retained_grant,
        dev_path: None,
        dev_watching: false,
    })
}

async fn recover_installs_once(
    root: &Path,
    recovery: &tokio::sync::OnceCell<()>,
) -> Result<()> {
    recovery
        .get_or_try_init(|| recover_interrupted_installs(root))
        .await?;
    Ok(())
}

async fn recover_interrupted_installs(root: &Path) -> Result<()> {
    let mut entries = tokio::fs::read_dir(root).await?;
    let mut backups: Vec<(String, PathBuf)> = Vec::new();
    let mut stagings: Vec<PathBuf> = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(".staging-") {
            stagings.push(path);
        } else if let Some(rest) = name.strip_prefix(".backup-") {
            // Format: .backup-<plugin_id>-<uuid(36 chars)>
            if rest.len() > 37
                && rest.as_bytes()[rest.len() - 37] == b'-'
            {
                let plugin_id = &rest[..rest.len() - 37];
                if is_valid_plugin_id(plugin_id) {
                    backups.push((plugin_id.to_string(), path));
                }
            }
        }
    }

    for staging in stagings {
        let _ = tokio::fs::remove_dir_all(&staging).await;
    }

    for (plugin_id, backup_path) in backups {
        let canonical = root.join(&plugin_id);
        let canonical_valid = tokio::fs::try_exists(canonical.join("plugin.json"))
            .await
            .unwrap_or(false);
        if !canonical_valid {
            if tokio::fs::try_exists(&canonical).await.unwrap_or(false) {
                let _ = tokio::fs::remove_dir_all(&canonical).await;
            }
            let _ = tokio::fs::rename(&backup_path, &canonical).await;
        } else {
            let _ = tokio::fs::remove_dir_all(&backup_path).await;
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn plugins_list() -> Result<Vec<InstalledPlugin>> {
    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    let state = load_state(&root).await;
    drop(_guard);
    list_installed_plugins(&root, &state).await
}

async fn list_installed_plugins(
    root: &Path,
    state: &PluginsStateFile,
) -> Result<Vec<InstalledPlugin>> {
    let mut entries = tokio::fs::read_dir(root).await?;
    let mut by_id: HashMap<String, (bool, InstalledPlugin)> = HashMap::new();
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'))
        {
            continue;
        }
        let Ok(manifest) = read_manifest_from_dir(&path).await else {
            continue;
        };
        if validate_manifest(&manifest).is_err() {
            continue;
        }
        let is_canonical = path.file_name().and_then(|n| n.to_str())
            == Some(manifest.id.as_str());
        if let Some((existing_canonical, _)) = by_id.get(&manifest.id)
            && (*existing_canonical || !is_canonical)
        {
            continue;
        }
        let meta = state.plugins.get(&manifest.id);
        if meta.and_then(|m| m.dev_path.as_ref()).is_some() {
            continue;
        }
        let id = manifest.id.clone();
        let full_access_grant = meta.and_then(|m| m.full_access_grant.clone());
        let (sha256, full_access_granted) = if manifest.permissions.full_access {
            let fingerprint = host::release_fingerprint(&path).await;
            let granted = host::is_grant_valid(
                &manifest,
                full_access_grant.as_ref(),
                &fingerprint,
            );
            (fingerprint, granted)
        } else {
            (meta.map(|m| m.sha256.clone()).unwrap_or_default(), false)
        };
        let dev_watching = dev::is_watching(&id).await;
        by_id.insert(
            id,
            (
                is_canonical,
                InstalledPlugin {
                    enabled: meta.is_some_and(|m| m.enabled),
                    source: meta.map_or_else(
                        || "local".to_string(),
                        |m| m.source.clone(),
                    ),
                    sha256,
                    installed_at: meta.map_or(0, |m| m.installed_at),
                    granted_folders: meta
                        .map(|m| m.granted_folders.clone())
                        .unwrap_or_default(),
                    full_access_granted,
                    full_access_grant,
                    dev_path: None,
                    dev_watching,
                    manifest,
                },
            ),
        );
    }

    for (id, meta) in &state.plugins {
        let Some(dev_path) = meta.dev_path.as_deref() else {
            continue;
        };
        let dev_dir = PathBuf::from(dev_path);
        let Ok(manifest) = read_manifest_from_dir(&dev_dir).await else {
            continue;
        };
        if manifest.id != *id || validate_manifest(&manifest).is_err() {
            continue;
        }
        let sha256 = host::release_fingerprint(&dev_dir).await;
        let dev_watching = dev::is_watching(id).await;
        by_id.insert(
            id.clone(),
            (
                true,
                InstalledPlugin {
                    enabled: meta.enabled,
                    source: "dev".to_string(),
                    sha256,
                    installed_at: meta.installed_at,
                    granted_folders: meta.granted_folders.clone(),
                    full_access_granted: true,
                    full_access_grant: meta.full_access_grant.clone(),
                    dev_path: Some(dev_path.to_string()),
                    dev_watching,
                    manifest,
                },
            ),
        );
    }
    let mut installed: Vec<InstalledPlugin> =
        by_id.into_values().map(|(_, plugin)| plugin).collect();
    installed.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    Ok(installed)
}

#[derive(Serialize)]
pub struct PluginZipInspection {
    manifest: PluginManifest,
    sha256: String,
}

async fn read_local_archive(zip_path: &str) -> Result<Vec<u8>> {
    let file = tokio::fs::File::open(zip_path).await?;
    let mut bytes = Vec::new();
    file.take(MAX_ARCHIVE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .await?;
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Plugin archive exceeds 25 MB limit".to_string(),
        )
        .into());
    }
    Ok(bytes)
}

#[tauri::command]
pub async fn plugins_inspect_zip(
    zip_path: String,
) -> Result<PluginZipInspection> {
    let bytes = read_local_archive(&zip_path).await?;
    tokio::task::spawn_blocking(move || {
        let sha256 = sha256_hex(&bytes);
        let mut archive =
            zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| {
                theseus::ErrorKind::InputError(format!(
                    "Invalid plugin zip: {e}"
                ))
            })?;
        let (manifest, _, _) = read_archive_manifest(&mut archive)?;
        Ok(PluginZipInspection { manifest, sha256 })
    })
    .await
    .map_err(|e| {
        theseus::ErrorKind::InputError(format!("Inspection task failed: {e}"))
    })?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPackageInspection {
    manifest: PluginManifest,
    sha256: String,
    report: PluginSecurityReport,
    is_single_file: bool,
}

fn is_single_file_script(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".js") || lower.ends_with(".mjs")
}

fn slugify_plugin_id(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.len() < 3 {
        format!("plugin-{trimmed}")
    } else if trimmed.len() > 64 {
        trimmed[..64].trim_end_matches('-').to_string()
    } else {
        trimmed
    }
}

fn parse_single_file_manifest(
    file_path: &str,
    script: &str,
) -> Result<PluginManifest> {
    // Support either `export const manifest = { ... }` JSON object or JSDoc `@key value` tags.
    if let Some(idx) = script.find("export const manifest")
        && let Some(eq_rel) = script[idx..].find('=')
        && let Some(brace_rel) = script[idx + eq_rel..].find('{')
    {
        let start = idx + eq_rel + brace_rel;
        let bytes = script.as_bytes();
        let mut depth = 0usize;
        let mut in_str: Option<u8> = None;
        let mut escaped = false;
        let mut end = None;
        for (offset, &b) in bytes[start..].iter().enumerate() {
            if let Some(quote) = in_str {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == quote {
                    in_str = None;
                }
                continue;
            }
            match b {
                b'"' | b'\'' | b'`' => in_str = Some(b),
                b'{' => depth += 1,
                b'}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = Some(start + offset + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(end_idx) = end
            && let Ok(mut parsed) =
                serde_json::from_str::<PluginManifest>(&script[start..end_idx])
        {
            if parsed.entry.is_none() {
                parsed.entry = Some("index.js".to_string());
            }
            if parsed.execution.is_none() {
                parsed.execution = Some("webview".to_string());
            }
            validate_manifest(&parsed)?;
            return Ok(parsed);
        }
    }

    let mut id: Option<String> = None;
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut author: Option<String> = None;
    let mut description: Option<String> = None;
    let mut plugin_type: Option<String> = None;
    let mut homepage: Option<String> = None;

    for raw_line in script.lines().take(60) {
        let line = raw_line
            .trim()
            .trim_start_matches("/**")
            .trim_start_matches("/*")
            .trim_start_matches('*')
            .trim_start_matches("//")
            .trim();
        for (tag, target) in [
            ("@id ", &mut id),
            ("@name ", &mut name),
            ("@version ", &mut version),
            ("@author ", &mut author),
            ("@description ", &mut description),
            ("@type ", &mut plugin_type),
            ("@homepage ", &mut homepage),
        ] {
            if let Some(rest) = line.strip_prefix(tag) {
                let val = rest.trim().trim_end_matches("*/").trim();
                if !val.is_empty() && target.is_none() {
                    *target = Some(val.to_string());
                }
            }
        }
    }

    let stem = Path::new(file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-plugin")
        .trim_end_matches(".noctrinth");
    let resolved_name = name.unwrap_or_else(|| stem.to_string());
    let resolved_id = id.unwrap_or_else(|| slugify_plugin_id(&resolved_name));
    let manifest = PluginManifest {
        id: resolved_id,
        name: resolved_name,
        version: version.unwrap_or_else(|| "1.0.0".to_string()),
        api_version: MAX_API_VERSION,
        plugin_type: plugin_type.unwrap_or_else(|| "extension".to_string()),
        author,
        description,
        homepage,
        icon: None,
        banner: None,
        screenshots: Vec::new(),
        tags: Vec::new(),
        execution: Some("webview".to_string()),
        styles: Vec::new(),
        patches: Vec::new(),
        entry: Some("index.js".to_string()),
        permissions: PluginPermissions::default(),
        settings: Vec::new(),
        presets: Vec::new(),
        pages: Vec::new(),
        host: None,
    };
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn package_single_file_as_zip(
    manifest: &PluginManifest,
    script_bytes: &[u8],
) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer
            .start_file("plugin.json", opts)
            .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
        let manifest_json = serde_json::to_string_pretty(manifest)?;
        writer.write_all(manifest_json.as_bytes())?;
        writer
            .start_file("index.js", opts)
            .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
        writer.write_all(script_bytes)?;
        writer
            .finish()
            .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    }
    Ok(cursor.into_inner())
}

#[tauri::command]
pub async fn plugins_inspect_package(
    file_path: String,
) -> Result<PluginPackageInspection> {
    let bytes = read_local_archive(&file_path).await?;
    let single = is_single_file_script(&file_path);
    tokio::task::spawn_blocking(move || {
        let sha256 = sha256_hex(&bytes);
        if single {
            let text = String::from_utf8(bytes.clone()).map_err(|_| {
                theseus::ErrorKind::InputError(
                    "Single-file plugin must be valid UTF-8 JavaScript".into(),
                )
            })?;
            let manifest = parse_single_file_manifest(&file_path, &text)?;
            let file_name = Path::new(&file_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("index.js");
            let report =
                analyzer::analyze_single_script(&manifest, file_name, &bytes);
            return Ok(PluginPackageInspection {
                manifest,
                sha256,
                report,
                is_single_file: true,
            });
        }
        let mut archive =
            zip::ZipArchive::new(Cursor::new(&bytes)).map_err(|e| {
                theseus::ErrorKind::InputError(format!(
                    "Invalid plugin zip: {e}"
                ))
            })?;
        let (manifest, prefix, _) = read_archive_manifest(&mut archive)?;
        let report = analyzer::analyze_zip_bytes(&manifest, &prefix, &bytes);
        Ok(PluginPackageInspection {
            manifest,
            sha256,
            report,
            is_single_file: false,
        })
    })
    .await
    .map_err(|e| {
        theseus::ErrorKind::InputError(format!("Inspection task failed: {e}"))
    })?
}

#[tauri::command]
pub async fn plugins_install_package(
    file_path: String,
    expected_sha256: Option<String>,
) -> Result<InstalledPlugin> {
    let bytes = read_local_archive(&file_path).await?;
    if let Some(expected) = expected_sha256.as_deref() {
        let actual = sha256_hex(&bytes);
        let expected_clean = expected.trim().to_ascii_lowercase();
        if expected_clean.is_empty() || actual != expected_clean {
            return Err(theseus::ErrorKind::InputError(format!(
                "SHA-256 checksum mismatch (expected {expected_clean}, got {actual})"
            ))
            .into());
        }
    }
    if is_single_file_script(&file_path) {
        let text = String::from_utf8(bytes.clone()).map_err(|_| {
            theseus::ErrorKind::InputError(
                "Single-file plugin must be valid UTF-8 JavaScript".into(),
            )
        })?;
        let manifest = parse_single_file_manifest(&file_path, &text)?;
        let zip_bytes = package_single_file_as_zip(&manifest, &bytes)?;
        return install_archive_bytes(zip_bytes, "local", None).await;
    }
    install_archive_bytes(bytes, "local", None).await
}

#[tauri::command]
pub async fn plugins_install_zip(
    zip_path: String,
    expected_sha256: String,
) -> Result<InstalledPlugin> {
    let bytes = read_local_archive(&zip_path).await?;
    install_archive_bytes(bytes, "local", Some(&expected_sha256)).await
}

#[tauri::command]
pub async fn plugins_install_remote(
    url: String,
    expected_sha256: String,
) -> Result<InstalledPlugin> {
    let parsed = url::Url::parse(&url).map_err(|e| {
        theseus::ErrorKind::InputError(format!("Invalid plugin URL: {e}"))
    })?;
    if parsed.scheme() != "https" {
        return Err(theseus::ErrorKind::InputError(
            "Catalog plugins must be downloaded over HTTPS".to_string(),
        )
        .into());
    }

    let client = tauri_plugin_http::reqwest::Client::builder()
        .user_agent("Noctrinth-Plugins/1")
        .build()
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    let resp = client
        .get(parsed)
        .send()
        .await
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(theseus::ErrorKind::InputError(format!(
            "Failed to download plugin: HTTP {}",
            resp.status()
        ))
        .into());
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?
        .to_vec();

    install_archive_bytes(bytes, "catalog", Some(&expected_sha256)).await
}

#[tauri::command]
pub async fn plugins_set_enabled(id: String, enabled: bool) -> Result<()> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let lifecycle_lock = host::lifecycle_lock(&id).await;
    let _host_guard = lifecycle_lock.lock().await;
    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    let mut state = load_state(&root).await;
    if let Some(entry) = state.plugins.get_mut(&id) {
        entry.enabled = enabled;
    } else {
        state.plugins.insert(
            id.clone(),
            PluginStateEntry {
                enabled,
                source: "local".to_string(),
                sha256: String::new(),
                installed_at: now_secs(),
                granted_folders: Vec::new(),
                full_access_grant: None,
                dev_path: None,
            },
        );
    }
    save_state(&root, &state).await?;
    if !enabled {
        dev::stop_watcher(&id).await;
        host::stop_host_locked(&id).await;
        fs::cleanup_plugin_streams(&id).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn plugins_remove(id: String) -> Result<()> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let lifecycle_lock = host::lifecycle_lock(&id).await;
    let _host_guard = lifecycle_lock.lock().await;
    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    dev::stop_watcher(&id).await;
    host::stop_host_locked(&id).await;
    fs::cleanup_plugin_streams(&id).await;
    let mut state = load_state(&root).await;
    let is_dev_link = state
        .plugins
        .get(&id)
        .and_then(|e| e.dev_path.as_ref())
        .is_some();
    if !is_dev_link {
        for dir in find_all_plugin_dirs(&root, &id).await? {
            tokio::fs::remove_dir_all(&dir).await?;
        }
    }
    state.plugins.remove(&id);
    save_state(&root, &state).await
}

#[tauri::command]
pub async fn plugins_read_asset(
    id: String,
    rel_path: String,
) -> Result<String> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let Some(clean_rel) = sanitize_relative_path(&rel_path) else {
        return Err(
            theseus::ErrorKind::InputError("Unsafe asset path".into()).into()
        );
    };
    let root = plugins_dir().await?;
    let plugin_root = resolve_plugin_dir(&root, &id).await?;
    let target = plugin_root.join(&clean_rel);

    let canon_root = tokio::fs::canonicalize(&plugin_root).await?;
    let canon_target = tokio::fs::canonicalize(&target).await?;
    if !canon_target.starts_with(&canon_root) {
        return Err(theseus::ErrorKind::InputError(
            "Asset outside plugin dir".into(),
        )
        .into());
    }
    let meta = tokio::fs::metadata(&canon_target).await?;
    if meta.len() as usize > MAX_ASSET_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Asset exceeds size limit".into(),
        )
        .into());
    }
    Ok(tokio::fs::read_to_string(&canon_target).await?)
}

#[tauri::command]
pub async fn plugins_http_fetch(
    id: String,
    url: String,
    method: Option<String>,
    headers: Option<HashMap<String, String>>,
    body: Option<String>,
) -> Result<PluginHttpResponse> {
    require_enabled_plugin(&id).await?;
    let root = plugins_dir().await?;
    let plugin_root = resolve_plugin_dir(&root, &id).await?;
    let manifest = read_manifest_from_dir(&plugin_root).await?;

    let parsed = url::Url::parse(&url).map_err(|e| {
        theseus::ErrorKind::InputError(format!("Invalid URL: {e}"))
    })?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err(theseus::ErrorKind::InputError(
            "Plugin fetch only supports HTTP/HTTPS URLs".into(),
        )
        .into());
    }

    let method = match method
        .as_deref()
        .unwrap_or("GET")
        .to_ascii_uppercase()
        .as_str()
    {
        "GET" => tauri_plugin_http::reqwest::Method::GET,
        "POST" => tauri_plugin_http::reqwest::Method::POST,
        "PUT" => tauri_plugin_http::reqwest::Method::PUT,
        "PATCH" => tauri_plugin_http::reqwest::Method::PATCH,
        "DELETE" => tauri_plugin_http::reqwest::Method::DELETE,
        "HEAD" => tauri_plugin_http::reqwest::Method::HEAD,
        other => {
            return Err(theseus::ErrorKind::InputError(format!(
                "Unsupported HTTP method '{other}'"
            ))
            .into());
        }
    };

    let client = tauri_plugin_http::reqwest::Client::builder()
        .user_agent(format!("Noctrinth-Plugin/{}", manifest.id))
        .build()
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    let mut req = client.request(method, parsed);
    if let Some(hdrs) = headers {
        for (k, v) in hdrs {
            req = req.header(k, v);
        }
    }
    if let Some(b) = body {
        req = req.body(b);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    let status = resp.status().as_u16();
    let ok = resp.status().is_success();
    let mut resp_headers = HashMap::new();
    for (k, v) in resp.headers() {
        if let Ok(val) = v.to_str() {
            resp_headers.insert(k.as_str().to_string(), val.to_string());
        }
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Plugin HTTP response exceeds 16 MB limit".into(),
        )
        .into());
    }
    Ok(PluginHttpResponse {
        status,
        ok,
        headers: resp_headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

#[tauri::command]
pub async fn plugins_http_fetch_stream<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    id: String,
    stream_id: String,
    url: String,
    method: Option<String>,
    headers: Option<HashMap<String, String>>,
    body: Option<String>,
) -> Result<PluginStreamHead> {
    require_enabled_plugin(&id).await?;
    let root = plugins_dir().await?;
    let plugin_root = resolve_plugin_dir(&root, &id).await?;
    let manifest = read_manifest_from_dir(&plugin_root).await?;

    let parsed = url::Url::parse(&url).map_err(|e| {
        theseus::ErrorKind::InputError(format!("Invalid URL: {e}"))
    })?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err(theseus::ErrorKind::InputError(
            "Plugin fetch only supports HTTP/HTTPS URLs".into(),
        )
        .into());
    }

    let method = match method
        .as_deref()
        .unwrap_or("GET")
        .to_ascii_uppercase()
        .as_str()
    {
        "GET" => tauri_plugin_http::reqwest::Method::GET,
        "POST" => tauri_plugin_http::reqwest::Method::POST,
        "PUT" => tauri_plugin_http::reqwest::Method::PUT,
        "PATCH" => tauri_plugin_http::reqwest::Method::PATCH,
        "DELETE" => tauri_plugin_http::reqwest::Method::DELETE,
        "HEAD" => tauri_plugin_http::reqwest::Method::HEAD,
        other => {
            return Err(theseus::ErrorKind::InputError(format!(
                "Unsupported HTTP method '{other}'"
            ))
            .into());
        }
    };

    let client = tauri_plugin_http::reqwest::Client::builder()
        .user_agent(format!("Noctrinth-Plugin/{}", manifest.id))
        .build()
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    let mut req = client.request(method, parsed);
    if let Some(hdrs) = headers {
        for (k, v) in hdrs {
            req = req.header(k, v);
        }
    }
    if let Some(b) = body {
        req = req.body(b);
    }
    let mut resp = req
        .send()
        .await
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;

    let status = resp.status().as_u16();
    let ok = resp.status().is_success();
    let mut resp_headers = HashMap::new();
    for (k, v) in resp.headers() {
        if let Ok(val) = v.to_str() {
            resp_headers.insert(k.as_str().to_string(), val.to_string());
        }
    }

    let plugin_id = id.clone();
    tokio::spawn(async move {
        let mut total_bytes: usize = 0;
        loop {
            match resp.chunk().await {
                Ok(Some(bytes)) => {
                    total_bytes = total_bytes.saturating_add(bytes.len());
                    if total_bytes > MAX_STREAM_BYTES {
                        let _ = app.emit(
                            "noctrinth-plugin-stream",
                            PluginStreamChunkEvent {
                                plugin_id: plugin_id.clone(),
                                stream_id: stream_id.clone(),
                                chunk: None,
                                done: true,
                                error: Some(
                                    "Plugin HTTP stream exceeds 8 MB limit"
                                        .into(),
                                ),
                            },
                        );
                        break;
                    }
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    let _ = app.emit(
                        "noctrinth-plugin-stream",
                        PluginStreamChunkEvent {
                            plugin_id: plugin_id.clone(),
                            stream_id: stream_id.clone(),
                            chunk: Some(text),
                            done: false,
                            error: None,
                        },
                    );
                }
                Ok(None) => {
                    let _ = app.emit(
                        "noctrinth-plugin-stream",
                        PluginStreamChunkEvent {
                            plugin_id: plugin_id.clone(),
                            stream_id: stream_id.clone(),
                            chunk: None,
                            done: true,
                            error: None,
                        },
                    );
                    break;
                }
                Err(err) => {
                    let _ = app.emit(
                        "noctrinth-plugin-stream",
                        PluginStreamChunkEvent {
                            plugin_id: plugin_id.clone(),
                            stream_id: stream_id.clone(),
                            chunk: None,
                            done: true,
                            error: Some(err.to_string()),
                        },
                    );
                    break;
                }
            }
        }
    });

    Ok(PluginStreamHead {
        status,
        ok,
        headers: resp_headers,
    })
}

#[tauri::command]
pub async fn plugins_fetch_catalog(catalog_url: String) -> Result<String> {
    let parsed = url::Url::parse(&catalog_url).map_err(|e| {
        theseus::ErrorKind::InputError(format!("Invalid catalog URL: {e}"))
    })?;
    if parsed.scheme() != "https" {
        return Err(theseus::ErrorKind::InputError(
            "Catalog URL must use HTTPS".into(),
        )
        .into());
    }
    let client = tauri_plugin_http::reqwest::Client::builder()
        .user_agent("Noctrinth-Plugins/1")
        .build()
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    let resp = client
        .get(parsed)
        .send()
        .await
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(theseus::ErrorKind::InputError(format!(
            "Failed to load catalog: HTTP {}",
            resp.status()
        ))
        .into());
    }
    let text = resp
        .text()
        .await
        .map_err(|e| theseus::ErrorKind::InputError(e.to_string()))?;
    Ok(text)
}

#[tauri::command]
pub async fn plugins_get_dir() -> Result<String> {
    let dir = plugins_dir().await?;
    Ok(dir.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn plugins_get_plugin_dir(id: String) -> Result<String> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let root = plugins_dir().await?;
    let dir = resolve_plugin_dir(&root, &id).await?;
    Ok(dir.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn plugins_dev_link_folder<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    folder_path: String,
) -> Result<InstalledPlugin> {
    dev::link_dev_folder(&app, folder_path).await
}

#[tauri::command]
pub async fn plugins_dev_unlink_folder(id: String) -> Result<()> {
    dev::unlink_dev_folder(&id).await
}

#[tauri::command]
pub async fn plugins_dev_watch_set<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    id: String,
    watching: bool,
) -> Result<bool> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    if watching {
        let root = plugins_dir().await?;
        let dir = resolve_plugin_dir(&root, &id).await?;
        dev::start_watcher(&app, &id, dir).await?;
        Ok(true)
    } else {
        dev::stop_watcher(&id).await;
        Ok(false)
    }
}

#[tauri::command]
pub async fn plugins_dev_create_template<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    parent_dir: String,
    id: String,
    name: String,
    plugin_type: String,
) -> Result<InstalledPlugin> {
    dev::create_template(&app, parent_dir, id, name, plugin_type).await
}

#[tauri::command]
pub fn plugins_is_safe_mode() -> bool {
    std::env::args().any(|arg| arg == "--safe-mode" || arg == "--no-plugins")
}

fn asset_mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "avif" => Some("image/avif"),
        "svg" => Some("image/svg+xml"),
        "woff2" => Some("font/woff2"),
        "woff" => Some("font/woff"),
        "ttf" => Some("font/ttf"),
        "otf" => Some("font/otf"),
        _ => None,
    }
}

#[tauri::command]
pub async fn plugins_read_asset_base64(
    id: String,
    rel_path: String,
) -> Result<PluginBinaryAsset> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let Some(clean_rel) = sanitize_relative_path(&rel_path) else {
        return Err(
            theseus::ErrorKind::InputError("Unsafe asset path".into()).into()
        );
    };
    let Some(mime) = asset_mime_for_path(&clean_rel) else {
        return Err(theseus::ErrorKind::InputError(
            "Unsupported binary asset type".into(),
        )
        .into());
    };
    let root = plugins_dir().await?;
    let plugin_root = resolve_plugin_dir(&root, &id).await?;
    let target = plugin_root.join(&clean_rel);

    let canon_root = tokio::fs::canonicalize(&plugin_root).await?;
    let canon_target = tokio::fs::canonicalize(&target).await?;
    if !canon_target.starts_with(&canon_root) {
        return Err(theseus::ErrorKind::InputError(
            "Asset outside plugin dir".into(),
        )
        .into());
    }
    let meta = tokio::fs::metadata(&canon_target).await?;
    if meta.len() as usize > MAX_BINARY_ASSET_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Binary asset exceeds 4 MB limit".into(),
        )
        .into());
    }
    let bytes = tokio::fs::read(&canon_target).await?;
    Ok(PluginBinaryAsset {
        mime: mime.to_string(),
        base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

async fn require_enabled_plugin(id: &str) -> Result<()> {
    if !is_valid_plugin_id(id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let root = plugins_dir().await?;
    let state = load_state(&root).await;
    if !state.plugins.get(id).is_some_and(|e| e.enabled) {
        return Err(theseus::ErrorKind::InputError(
            "Plugin is not enabled".into(),
        )
        .into());
    }
    Ok(())
}

async fn require_enabled_plugin_instance_perm(
    id: &str,
    _required_perm: &str,
) -> Result<()> {
    require_enabled_plugin(id).await
}

async fn require_enabled_plugin_folder_perm(
    id: &str,
    folder_id: &str,
    require_write: bool,
) -> Result<PathBuf> {
    if !is_valid_plugin_id(id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let root = plugins_dir().await?;
    let state = load_state(&root).await;
    let Some(entry) = state.plugins.get(id).filter(|e| e.enabled) else {
        return Err(theseus::ErrorKind::InputError(
            "Plugin is not enabled".into(),
        )
        .into());
    };
    let Some(folder) =
        entry.granted_folders.iter().find(|f| f.id == folder_id)
    else {
        return Err(theseus::ErrorKind::InputError(format!(
            "Folder '{folder_id}' is not granted to plugin '{id}'"
        ))
        .into());
    };
    if require_write && folder.read_only {
        return Err(theseus::ErrorKind::InputError(format!(
            "Folder '{}' is granted read-only to plugin '{id}'",
            folder.name
        ))
        .into());
    }
    Ok(PathBuf::from(&folder.path))
}

async fn require_full_access_plugin(
    id: &str,
) -> Result<(PathBuf, PluginManifest)> {
    require_enabled_plugin(id).await?;
    let root = plugins_dir().await?;
    let plugin_root = resolve_plugin_dir(&root, id).await?;
    let manifest = read_manifest_from_dir(&plugin_root).await?;
    Ok((plugin_root, manifest))
}

#[tauri::command]
pub async fn plugins_grant_folder(
    id: String,
    path: String,
    read_only: bool,
) -> Result<PluginGrantedFolder> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let canon = tokio::fs::canonicalize(&path).await?;
    let meta = tokio::fs::metadata(&canon).await?;
    if !meta.is_dir() {
        return Err(theseus::ErrorKind::InputError(
            "Selected path must be an existing folder".into(),
        )
        .into());
    }
    let canon_str = canon.to_string_lossy().into_owned();
    let name = canon
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| canon_str.clone());

    let updated_plugin_id = id.clone();
    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    let mut state = load_state(&root).await;
    let entry = state.plugins.entry(id).or_insert_with(|| PluginStateEntry {
        enabled: false,
        source: "local".to_string(),
        sha256: String::new(),
        installed_at: now_secs(),
        granted_folders: Vec::new(),
        full_access_grant: None,
        dev_path: None,
    });
    if let Some(existing) = entry
        .granted_folders
        .iter_mut()
        .find(|f| f.path == canon_str)
    {
        let existing_id = existing.id.clone();
        existing.read_only = read_only;
        existing.name = name;
        let updated = existing.clone();
        save_state(&root, &state).await?;
        if read_only {
            fs::cleanup_plugin_folder_streams(&updated_plugin_id, &existing_id)
                .await;
        }
        return Ok(updated);
    }
    let grant = PluginGrantedFolder {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        path: canon_str,
        read_only,
        granted_at: now_secs(),
    };
    entry.granted_folders.push(grant.clone());
    save_state(&root, &state).await?;
    Ok(grant)
}

#[tauri::command]
pub async fn plugins_revoke_folder(
    id: String,
    folder_id: String,
) -> Result<()> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    let mut state = load_state(&root).await;
    if let Some(entry) = state.plugins.get_mut(&id) {
        entry.granted_folders.retain(|f| f.id != folder_id);
        save_state(&root, &state).await?;
    }
    fs::cleanup_plugin_folder_streams(&id, &folder_id).await;
    Ok(())
}

#[tauri::command]
pub async fn plugins_fs_list(
    id: String,
    scope: PluginFsScope,
    rel_dir: Option<String>,
) -> Result<Vec<PluginInstanceFileEntry>> {
    fs::list_files(&id, scope, rel_dir).await
}

#[tauri::command]
pub async fn plugins_fs_read(
    id: String,
    scope: PluginFsScope,
    rel_path: String,
    binary: Option<bool>,
) -> Result<String> {
    fs::read_file(&id, scope, rel_path, binary.unwrap_or_default()).await
}

#[tauri::command]
pub async fn plugins_fs_write(
    id: String,
    scope: PluginFsScope,
    rel_path: String,
    content: String,
    binary: Option<bool>,
) -> Result<()> {
    fs::write_file(&id, scope, rel_path, content, binary.unwrap_or_default())
        .await
}

#[tauri::command]
pub async fn plugins_fs_copy(
    id: String,
    from_scope: PluginFsScope,
    from_rel_path: String,
    to_scope: PluginFsScope,
    to_rel_path: String,
    overwrite: Option<bool>,
) -> Result<u64> {
    fs::copy_path(
        &id,
        from_scope,
        from_rel_path,
        to_scope,
        to_rel_path,
        overwrite.unwrap_or(false),
    )
    .await
}

#[tauri::command]
pub async fn plugins_fs_rename(
    id: String,
    scope: PluginFsScope,
    from_rel_path: String,
    to_rel_path: String,
    overwrite: Option<bool>,
) -> Result<()> {
    fs::rename_path(
        &id,
        scope,
        from_rel_path,
        to_rel_path,
        overwrite.unwrap_or(false),
    )
    .await
}

#[tauri::command]
pub async fn plugins_fs_delete(
    id: String,
    scope: PluginFsScope,
    rel_path: String,
    recursive: Option<bool>,
) -> Result<()> {
    fs::delete_path(&id, scope, rel_path, recursive.unwrap_or(false)).await
}

#[tauri::command]
pub async fn plugins_fs_read_chunk(
    id: String,
    scope: PluginFsScope,
    rel_path: String,
    offset: u64,
    length: Option<u32>,
) -> Result<PluginFileChunk> {
    fs::read_chunk(&id, scope, rel_path, offset, length).await
}

#[tauri::command]
pub async fn plugins_fs_write_stream_open(
    id: String,
    scope: PluginFsScope,
    rel_path: String,
) -> Result<String> {
    fs::write_stream_open(&id, scope, rel_path).await
}

#[tauri::command]
pub async fn plugins_fs_write_stream_chunk(
    id: String,
    handle_id: String,
    data: String,
) -> Result<u64> {
    fs::write_stream_chunk(&id, &handle_id, &data).await
}

#[tauri::command]
pub async fn plugins_fs_write_stream_close(
    id: String,
    handle_id: String,
    abort: Option<bool>,
) -> Result<()> {
    fs::write_stream_close(&id, &handle_id, abort.unwrap_or(false)).await
}

#[tauri::command]
pub async fn plugins_set_full_access(
    id: String,
    granted: bool,
    expected_version: Option<String>,
    expected_sha256: Option<String>,
) -> Result<InstalledPlugin> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let lifecycle_lock = host::lifecycle_lock(&id).await;
    let _host_guard = lifecycle_lock.lock().await;
    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    let plugin_root = resolve_plugin_dir(&root, &id).await?;
    let manifest = read_manifest_from_dir(&plugin_root).await?;
    validate_manifest(&manifest)?;
    if granted && !manifest.permissions.full_access {
        return Err(theseus::ErrorKind::InputError(format!(
            "Plugin '{id}' does not declare permissions.fullAccess"
        ))
        .into());
    }

    let mut state = load_state(&root).await;
    let entry = state.plugins.entry(id.clone()).or_insert_with(|| {
        PluginStateEntry {
            enabled: false,
            source: "local".to_string(),
            sha256: String::new(),
            installed_at: now_secs(),
            granted_folders: Vec::new(),
            full_access_grant: None,
            dev_path: None,
        }
    });
    let fingerprint = host::release_fingerprint(&plugin_root).await;
    if granted {
        let Some(exp_ver) =
            expected_version.as_deref().map(str::trim).filter(|s| !s.is_empty())
        else {
            return Err(theseus::ErrorKind::InputError(
                "Full access approval requires expectedVersion".into(),
            )
            .into());
        };
        let Some(exp_sha) =
            expected_sha256.as_deref().map(str::trim).filter(|s| !s.is_empty())
        else {
            return Err(theseus::ErrorKind::InputError(
                "Full access approval requires expectedSha256".into(),
            )
            .into());
        };
        if exp_ver != manifest.version
            || !exp_sha.eq_ignore_ascii_case(&fingerprint)
        {
            return Err(theseus::ErrorKind::InputError(
                "Plugin release changed while confirming full access. Refresh the plugin list and confirm again.".into(),
            )
            .into());
        }
    }
    entry.full_access_grant = if granted {
        Some(FullAccessGrant {
            version: manifest.version.clone(),
            sha256: fingerprint.clone(),
            granted_at: now_secs(),
        })
    } else {
        None
    };
    let dev_watching = dev::is_watching(&id).await;
    let installed = InstalledPlugin {
        enabled: entry.enabled,
        source: entry.source.clone(),
        sha256: fingerprint,
        installed_at: entry.installed_at,
        granted_folders: entry.granted_folders.clone(),
        full_access_granted: granted,
        full_access_grant: entry.full_access_grant.clone(),
        dev_path: entry.dev_path.clone(),
        dev_watching,
        manifest,
    };
    save_state(&root, &state).await?;
    if !granted {
        host::stop_host_locked(&id).await;
    }
    Ok(installed)
}

#[tauri::command]
pub async fn plugins_host_start<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    id: String,
) -> Result<PluginHostStatus> {
    host::start_host(&app, &id).await
}

#[tauri::command]
pub async fn plugins_host_stop(id: String) -> Result<()> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    host::stop_host(&id).await;
    Ok(())
}

#[tauri::command]
pub async fn plugins_host_stop_all() -> Result<()> {
    host::stop_all_hosts().await;
    Ok(())
}

#[tauri::command]
pub async fn plugins_host_status(id: String) -> Result<PluginHostStatus> {
    if !is_valid_plugin_id(&id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into()
        );
    }
    let granted = require_full_access_plugin(&id).await.is_ok();
    Ok(host::host_status(&id, granted).await)
}

#[tauri::command]
pub async fn plugins_host_call<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    id: String,
    method: String,
    params: Option<serde_json::Value>,
    timeout_ms: Option<u64>,
) -> Result<serde_json::Value> {
    if method == "launch-with-account" {
        if id != "noctrinth-horizon" {
            return Err(theseus::ErrorKind::InputError(
                "This plugin does not support native account handoff".into(),
            )
            .into());
        }
        require_full_access_plugin(&id).await?;
        let instance = params
            .as_ref()
            .and_then(|params| params["instance"].as_str())
            .ok_or_else(|| {
                theseus::ErrorKind::InputError(
                    "Missing native instance id".into(),
                )
            })?;
        let provider = params
            .as_ref()
            .and_then(|params| params["provider"].as_str())
            .ok_or(theseus::ErrorKind::NotLoggedIn)?;
        let session =
            theseus::minecraft_auth::native_launch_session(provider).await?;
        return host::call_host(
            &app,
            &id,
            method,
            Some(
                serde_json::json!({ "instance": instance, "session": session }),
            ),
            timeout_ms,
        )
        .await;
    }
    host::call_host(&app, &id, method, params, timeout_ms).await
}

#[tauri::command]
pub async fn plugins_instance_list_files(
    id: String,
    instance_id: String,
    rel_dir: Option<String>,
) -> Result<Vec<PluginInstanceFileEntry>> {
    require_enabled_plugin_instance_perm(&id, "read").await?;
    let instance_root = theseus::instance::get_full_path(&instance_id).await?;
    let canon_root = tokio::fs::canonicalize(&instance_root).await?;

    let (target_dir, prefix) = match rel_dir.as_deref().map(str::trim) {
        None | Some("") | Some(".") => (canon_root.clone(), String::new()),
        Some(raw) => {
            let Some(clean) = sanitize_relative_path(raw) else {
                return Err(theseus::ErrorKind::InputError(
                    "Unsafe instance directory path".into(),
                )
                .into());
            };
            let candidate = canon_root.join(&clean);
            let canon_target = tokio::fs::canonicalize(&candidate).await?;
            if !canon_target.starts_with(&canon_root) {
                return Err(theseus::ErrorKind::InputError(
                    "Directory outside instance folder".into(),
                )
                .into());
            }
            (
                canon_target,
                format!("{}/", clean.to_string_lossy().replace('\\', "/")),
            )
        }
    };

    let mut entries = tokio::fs::read_dir(&target_dir).await?;
    let mut out = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = entry.metadata().await?;
        out.push(PluginInstanceFileEntry {
            path: format!("{prefix}{name}"),
            name,
            is_dir: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() },
        });
    }
    out.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name))
    });
    Ok(out)
}

#[tauri::command]
pub async fn plugins_instance_read_file(
    id: String,
    instance_id: String,
    rel_path: String,
    binary: Option<bool>,
) -> Result<String> {
    require_enabled_plugin_instance_perm(&id, "read").await?;
    let binary = binary.unwrap_or_default();
    let Some(clean) = sanitize_relative_path(&rel_path) else {
        return Err(theseus::ErrorKind::InputError(
            "Unsafe instance file path".into(),
        )
        .into());
    };
    let instance_root = theseus::instance::get_full_path(&instance_id).await?;
    let canon_root = tokio::fs::canonicalize(&instance_root).await?;
    let canon_target = tokio::fs::canonicalize(canon_root.join(&clean)).await?;
    if !canon_target.starts_with(&canon_root) {
        return Err(theseus::ErrorKind::InputError(
            "File outside instance folder".into(),
        )
        .into());
    }
    let limit = instance_file_limit(binary);
    let metadata = tokio::fs::metadata(&canon_target).await?;
    if !metadata.is_file() {
        return Err(theseus::ErrorKind::InputError(
            "Instance path is not a regular file".into(),
        )
        .into());
    }
    check_instance_file_size(
        metadata.len().try_into().unwrap_or(usize::MAX),
        limit,
    )?;
    let file = tokio::fs::File::open(&canon_target).await?;
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes).await?;
    check_instance_file_size(bytes.len(), limit)?;
    if binary {
        return Ok(base64::engine::general_purpose::STANDARD.encode(bytes));
    }
    String::from_utf8(bytes).map_err(|error| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, error).into()
    })
}

fn instance_file_limit(binary: bool) -> usize {
    if binary {
        MAX_INSTANCE_BINARY_BYTES
    } else {
        MAX_INSTANCE_FILE_BYTES
    }
}

fn instance_file_size_error(limit: usize) -> theseus::ErrorKind {
    theseus::ErrorKind::InputError(format!(
        "Instance file exceeds {} MiB limit",
        limit / (1024 * 1024)
    ))
}

fn instance_write_bytes(content: String, binary: bool) -> Result<Vec<u8>> {
    let limit = instance_file_limit(binary);
    if !binary {
        check_instance_file_size(content.len(), limit)?;
        return Ok(content.into_bytes());
    }
    if content.len() > limit.div_ceil(3) * 4 {
        return Err(instance_file_size_error(limit).into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(content)
        .map_err(|_| {
            theseus::ErrorKind::InputError(
                "Invalid base64 instance file contents".into(),
            )
        })?;
    check_instance_file_size(bytes.len(), limit)?;
    Ok(bytes)
}

fn check_instance_file_size(size: usize, limit: usize) -> Result<()> {
    if size > limit {
        return Err(instance_file_size_error(limit).into());
    }
    Ok(())
}

#[tauri::command]
pub async fn plugins_instance_write_file(
    id: String,
    instance_id: String,
    rel_path: String,
    content: String,
    binary: Option<bool>,
) -> Result<()> {
    require_enabled_plugin_instance_perm(&id, "write").await?;
    let bytes = instance_write_bytes(content, binary.unwrap_or_default())?;
    let Some(clean) = sanitize_relative_path(&rel_path) else {
        return Err(theseus::ErrorKind::InputError(
            "Unsafe instance file path".into(),
        )
        .into());
    };
    let path = clean.to_string_lossy().replace('\\', "/");
    theseus::instance::write_instance_file(&instance_id, &path, &bytes, false)
        .await?;
    Ok(())
}

#[cfg(test)]
mod instance_file_tests {
    use super::*;

    #[test]
    fn accepts_binary_bytes_and_rejects_invalid_or_oversized_input() {
        assert_eq!(
            instance_write_bytes("AP+A".into(), true).unwrap(),
            [0, 255, 128]
        );
        assert!(instance_write_bytes("not base64".into(), true).is_err());
        let limit = instance_file_limit(true);
        let oversized = base64::engine::general_purpose::STANDARD
            .encode(vec![0; limit + 1]);
        assert!(instance_write_bytes(oversized, true).is_err());
        assert!(check_instance_file_size(limit, limit).is_ok());
    }

    #[tokio::test]
    async fn recovers_interrupted_installs_after_crash() {
        let root = tempfile::tempdir().unwrap();
        let uuid = "00000000-0000-0000-0000-000000000001";

        // Case 1: orphan staging directory is cleaned up
        let staging = root.path().join(format!(".staging-demo-plugin-{uuid}"));
        tokio::fs::create_dir_all(&staging).await.unwrap();
        tokio::fs::write(staging.join("partial.bin"), b"123")
            .await
            .unwrap();

        // Case 2: crash after moving canonical -> .backup, before moving staging -> canonical
        let backup_missing =
            root.path().join(format!(".backup-restored-plugin-{uuid}"));
        tokio::fs::create_dir_all(&backup_missing).await.unwrap();
        tokio::fs::write(
            backup_missing.join("plugin.json"),
            b"{\"id\":\"restored-plugin\"}",
        )
        .await
        .unwrap();

        // Case 3: crash after moving staging -> canonical, before deleting .backup
        let live_canonical = root.path().join("updated-plugin");
        tokio::fs::create_dir_all(&live_canonical).await.unwrap();
        tokio::fs::write(
            live_canonical.join("plugin.json"),
            b"{\"id\":\"updated-plugin\",\"version\":\"2.0.0\"}",
        )
        .await
        .unwrap();
        let backup_stale =
            root.path().join(format!(".backup-updated-plugin-{uuid}"));
        tokio::fs::create_dir_all(&backup_stale).await.unwrap();
        tokio::fs::write(
            backup_stale.join("plugin.json"),
            b"{\"id\":\"updated-plugin\",\"version\":\"1.0.0\"}",
        )
        .await
        .unwrap();

        recover_interrupted_installs(root.path()).await.unwrap();

        assert!(!staging.exists());
        assert!(!backup_missing.exists());
        assert!(root.path().join("restored-plugin/plugin.json").exists());
        assert!(!backup_stale.exists());
        assert_eq!(
            tokio::fs::read_to_string(live_canonical.join("plugin.json"))
                .await
                .unwrap(),
            "{\"id\":\"updated-plugin\",\"version\":\"2.0.0\"}"
        );
    }

    #[tokio::test]
    async fn recovery_keeps_staging_created_after_initialization() {
        let root = tempfile::tempdir().unwrap();
        let recovery = tokio::sync::OnceCell::new();
        let orphan = root.path().join(".staging-interrupted");
        tokio::fs::create_dir(&orphan).await.unwrap();

        recover_installs_once(root.path(), &recovery).await.unwrap();
        assert!(!orphan.exists());

        let active = root.path().join(".staging-active");
        tokio::fs::create_dir(&active).await.unwrap();
        recover_installs_once(root.path(), &recovery).await.unwrap();
        assert!(active.is_dir());
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[tokio::test]
    async fn listing_rechecks_full_access_with_the_installed_files() {
        let root = tempfile::tempdir().unwrap();
        let mut state = PluginsStateFile::default();
        for (id, full_access) in [("ordinary", false), ("native", true)] {
            let dir = root.path().join(id);
            std::fs::create_dir(&dir).unwrap();
            let manifest = serde_json::json!({
                "id": id,
                "name": id,
                "version": "1.0.0",
                "apiVersion": SUPPORTED_API_VERSION,
                "type": "extension",
                "permissions": { "fullAccess": full_access },
            });
            std::fs::write(dir.join("plugin.json"), manifest.to_string()).unwrap();
            let fingerprint = host::release_fingerprint(&dir).await;
            state.plugins.insert(
                id.to_owned(),
                PluginStateEntry {
                    enabled: true,
                    source: "local".to_owned(),
                    sha256: format!("archive-{id}"),
                    installed_at: 0,
                    granted_folders: Vec::new(),
                    full_access_grant: Some(FullAccessGrant {
                        version: "1.0.0".to_owned(),
                        sha256: fingerprint,
                        granted_at: 0,
                    }),
                    dev_path: None,
                },
            );
        }

        let installed = list_installed_plugins(root.path(), &state).await.unwrap();
        let [native, ordinary] = installed.as_slice() else {
            panic!("expected both test plugins");
        };
        assert!(native.full_access_granted);
        assert!(!ordinary.full_access_granted);
        assert_eq!(ordinary.sha256, "archive-ordinary");

        std::fs::write(root.path().join("native/entry.js"), "// changed").unwrap();
        let installed = list_installed_plugins(root.path(), &state).await.unwrap();
        assert!(!installed[0].full_access_granted);
        assert_ne!(installed[0].sha256, native.sha256);
    }

    #[tokio::test]
    async fn zip_review_matches_staged_manifest_and_rejects_replaced_archive() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("plugin.zip");
        let path_string = path.to_str().unwrap().to_owned();
        let manifest = serde_json::json!({
            "id": "test-plugin",
            "name": "Reviewed plugin",
            "version": "1.0.0",
            "apiVersion": SUPPORTED_API_VERSION,
            "type": "theme",
        });
        let mut alternate = manifest.clone();
        alternate["name"] = "Unreviewed plugin".into();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("plugin.json", options).unwrap();
        zip.write_all(manifest.to_string().as_bytes()).unwrap();
        zip.start_file("./plugin.json", options).unwrap();
        zip.write_all(alternate.to_string().as_bytes()).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        std::fs::write(&path, &bytes).unwrap();

        let inspection = plugins_inspect_zip(path_string.clone()).await.unwrap();
        assert_eq!(inspection.manifest.name, "Reviewed plugin");
        let (_, staged) =
            extract_plugin_archive_to_staging(bytes, temp.path().to_path_buf())
                .unwrap();
        let staged_manifest: serde_json::Value = serde_json::from_slice(
            &std::fs::read(staged.join("plugin.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(staged_manifest, manifest);

        std::fs::write(&path, b"Different archive").unwrap();
        let result = plugins_install_zip(path_string, inspection.sha256).await;
        assert!(matches!(
            result,
            Err(error) if error.0.to_string().contains("SHA-256 checksum mismatch")
        ));
    }
}
