//! Full-access external host process manager for Noctrinth plugins (Stage 3).
//!
//! Launches a plugin-supplied executable or approved script runtime as a child
//! process running under the current OS user, communicates over newline-delimited
//! JSON (NDJSON) on stdin/stdout, pins approval to a specific plugin release
//! (version + SHA-256), and terminates the process when the plugin is disabled,
//! removed, revoked, or when Noctrinth exits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use crate::api::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::Emitter;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, mpsc, oneshot, watch};

use super::{
    PluginManifest, STATE_LOCK, now_secs, require_full_access_plugin,
    sanitize_relative_path,
};

const DEFAULT_CALL_TIMEOUT_MS: u64 = 30_000;
const MAX_CALL_TIMEOUT_MS: u64 = 300_000;
const STOP_HOST_WAIT_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_STDOUT_LINE_BYTES: usize = 8 * 1024 * 1024;
const MAX_STDERR_LINE_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginHostTarget {
    pub command: String,
    #[serde(default)]
    pub runtime: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PluginHostConfig {
    #[serde(default)]
    pub windows: Option<PluginHostTarget>,
    #[serde(default)]
    pub macos: Option<PluginHostTarget>,
    #[serde(default)]
    pub linux: Option<PluginHostTarget>,
    #[serde(default)]
    pub default: Option<PluginHostTarget>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FullAccessGrant {
    pub version: String,
    pub sha256: String,
    pub granted_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginHostStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub started_at: Option<u64>,
    pub granted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginHostEventPayload {
    plugin_id: String,
    event: String,
    data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginHostExitPayload {
    plugin_id: String,
    code: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginHostLogPayload {
    plugin_id: String,
    level: String,
    message: String,
}

type PendingCallMap = Arc<
    Mutex<HashMap<u64, oneshot::Sender<std::result::Result<serde_json::Value, String>>>>,
>;

struct RunningHost {
    generation: u64,
    pid: Option<u32>,
    started_at: u64,
    stdin_tx: mpsc::Sender<String>,
    pending: PendingCallMap,
    kill_tx: Mutex<Option<oneshot::Sender<()>>>,
    exit_rx: watch::Receiver<bool>,
}

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
static NEXT_RPC_ID: AtomicU64 = AtomicU64::new(1);
static RUNNING_HOSTS: LazyLock<Mutex<HashMap<String, Arc<RunningHost>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static HOST_LIFECYCLE_LOCKS: LazyLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub async fn lifecycle_lock(plugin_id: &str) -> Arc<Mutex<()>> {
    let mut locks = HOST_LIFECYCLE_LOCKS.lock().await;
    locks
        .entry(plugin_id.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

pub fn select_host_target(config: &PluginHostConfig) -> Option<&PluginHostTarget> {
    #[cfg(target_os = "windows")]
    let os_target = config.windows.as_ref();
    #[cfg(target_os = "macos")]
    let os_target = config.macos.as_ref();
    #[cfg(target_os = "linux")]
    let os_target = config.linux.as_ref();
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux"
    )))]
    let os_target: Option<&PluginHostTarget> = None;

    os_target.or(config.default.as_ref())
}

pub fn validate_host_runtime(runtime: Option<&str>) -> Result<Option<&'static str>> {
    match runtime.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some("python") => Ok(Some("python")),
        Some("python3") => Ok(Some("python3")),
        Some("node") => Ok(Some("node")),
        Some(other) => Err(theseus::ErrorKind::InputError(format!(
            "Unsupported plugin host runtime '{other}' (allowed: python, python3, node)"
        ))
        .into()),
    }
}

pub async fn resolve_host_command_path(
    plugin_dir: &Path,
    target: &PluginHostTarget,
) -> Result<PathBuf> {
    let Some(clean) = sanitize_relative_path(&target.command) else {
        return Err(theseus::ErrorKind::InputError(
            "Unsafe plugin host command path".into(),
        )
        .into());
    };
    let canon_root = tokio::fs::canonicalize(plugin_dir).await?;
    let canon_cmd = tokio::fs::canonicalize(canon_root.join(&clean)).await?;
    if !canon_cmd.starts_with(&canon_root) {
        return Err(theseus::ErrorKind::InputError(
            "Plugin host command escapes plugin directory".into(),
        )
        .into());
    }
    let meta = tokio::fs::metadata(&canon_cmd).await?;
    if !meta.is_file() {
        return Err(theseus::ErrorKind::InputError(
            "Plugin host command is not a regular file".into(),
        )
        .into());
    }
    Ok(canon_cmd)
}

/// Computes a deterministic SHA-256 fingerprint of the actual installed files
/// on disk inside `plugin_dir` (sorted by relative path, including relative
/// path names and file contents).
///
/// Hashing the live directory rather than trusting a cached archive hash in
/// `state.json` guarantees that neither a crash between directory swap and
/// `state.json` write nor out-of-band file modifications can ever reuse an
/// earlier full-access approval for different files.
pub async fn release_fingerprint(plugin_dir: &Path) -> String {
    let dir = plugin_dir.to_path_buf();
    tokio::task::spawn_blocking(move || compute_dir_fingerprint_sync(&dir))
        .await
        .unwrap_or_default()
}

fn compute_dir_fingerprint_sync(plugin_dir: &Path) -> String {
    let Ok(canon_root) = std::fs::canonicalize(plugin_dir) else {
        return String::new();
    };
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let mut stack = vec![canon_root.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return String::new();
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                return String::new();
            };
            if meta.file_type().is_symlink() {
                return String::new();
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let Ok(rel) = path.strip_prefix(&canon_root) else {
                    return String::new();
                };
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                files.push((rel_str, path));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    for (rel, path) in files {
        hasher.update(rel.as_bytes());
        hasher.update([0u8]);
        let Ok(bytes) = std::fs::read(&path) else {
            return String::new();
        };
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
        hasher.update([0u8]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

pub fn is_grant_valid(
    manifest: &PluginManifest,
    grant: Option<&FullAccessGrant>,
    fingerprint: &str,
) -> bool {
    if !manifest.permissions.full_access || fingerprint.is_empty() {
        return false;
    }
    let Some(grant) = grant else {
        return false;
    };
    grant.version == manifest.version && grant.sha256 == fingerprint
}

#[derive(Debug, PartialEq)]
enum ParsedHostLine {
    Response {
        id: u64,
        result: std::result::Result<serde_json::Value, String>,
    },
    Event {
        event: String,
        data: serde_json::Value,
    },
    Ignore,
}

fn parse_host_stdout_line(line: &str) -> ParsedHostLine {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return ParsedHostLine::Ignore;
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return ParsedHostLine::Ignore;
    };
    let Some(obj) = val.as_object() else {
        return ParsedHostLine::Ignore;
    };
    if let Some(id) = obj.get("id").and_then(|v| v.as_u64()) {
        if let Some(err) = obj.get("error").filter(|v| !v.is_null()) {
            let msg = err
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| err.to_string());
            return ParsedHostLine::Response { id, result: Err(msg) };
        }
        let result = obj
            .get("result")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        return ParsedHostLine::Response {
            id,
            result: Ok(result),
        };
    }
    if let Some(event) = obj.get("event").and_then(|v| v.as_str()) {
        let data = obj
            .get("data")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        return ParsedHostLine::Event {
            event: event.to_string(),
            data,
        };
    }
    ParsedHostLine::Ignore
}

pub async fn host_status(plugin_id: &str, granted: bool) -> PluginHostStatus {
    let hosts = RUNNING_HOSTS.lock().await;
    if let Some(host) = hosts.get(plugin_id) {
        PluginHostStatus {
            running: true,
            pid: host.pid,
            started_at: Some(host.started_at),
            granted,
        }
    } else {
        PluginHostStatus {
            running: false,
            pid: None,
            started_at: None,
            granted,
        }
    }
}

pub async fn start_host<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    plugin_id: &str,
) -> Result<PluginHostStatus> {
    let lock = lifecycle_lock(plugin_id).await;
    let _lifecycle_guard = lock.lock().await;
    let _state_guard = STATE_LOCK.lock().await;

    let (plugin_dir, manifest) = require_full_access_plugin(plugin_id).await?;

    {
        let hosts = RUNNING_HOSTS.lock().await;
        if let Some(existing) = hosts.get(plugin_id) {
            return Ok(PluginHostStatus {
                running: true,
                pid: existing.pid,
                started_at: Some(existing.started_at),
                granted: true,
            });
        }
    }

    let host_cfg = manifest.host.as_ref().ok_or_else(|| {
        theseus::ErrorKind::InputError(format!(
            "Plugin '{plugin_id}' does not declare a 'host' program in plugin.json"
        ))
    })?;
    let target = select_host_target(host_cfg).ok_or_else(|| {
        theseus::ErrorKind::InputError(format!(
            "Plugin '{plugin_id}' has no host target for this operating system"
        ))
    })?;
    let runtime = validate_host_runtime(target.runtime.as_deref())?;
    let cmd_path = resolve_host_command_path(&plugin_dir, target).await?;

    #[cfg(unix)]
    if runtime.is_none() {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = tokio::fs::metadata(&cmd_path).await {
            let mut perms = meta.permissions();
            if perms.mode() & 0o111 == 0 {
                perms.set_mode(perms.mode() | 0o755);
                let _ = tokio::fs::set_permissions(&cmd_path, perms).await;
            }
        }
    }

    let state = theseus::State::get().await?;
    let settings_dir = state.directories.settings_dir.clone();
    let plugin_data_dir = settings_dir.join("plugin-data").join(plugin_id);
    tokio::fs::create_dir_all(&plugin_data_dir).await?;

    let mut command = match runtime {
        Some(rt) => {
            let mut cmd = tokio::process::Command::new(rt);
            cmd.arg(&cmd_path);
            cmd
        }
        None => tokio::process::Command::new(&cmd_path),
    };
    command
        .args(&target.args)
        .current_dir(&plugin_data_dir)
        .env("NOCTRINTH_PLUGIN_ID", plugin_id)
        .env("NOCTRINTH_PLUGIN_VERSION", &manifest.version)
        .env("NOCTRINTH_PLUGIN_DIR", &plugin_dir)
        .env("NOCTRINTH_PLUGIN_DATA_DIR", &plugin_data_dir)
        .env("NOCTRINTH_SETTINGS_DIR", &settings_dir)
        .env("NOCTRINTH_MINECRAFT_DIR", state.directories.metadata_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if matches!(runtime, Some("python" | "python3")) {
        command.env("PYTHONPYCACHEPREFIX", plugin_data_dir.join("pycache"));
    }

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = command.spawn().map_err(|e| {
        theseus::ErrorKind::InputError(format!(
            "Failed to start plugin host process for '{plugin_id}': {e}"
        ))
    })?;

    let pid = child.id();
    let started_at = now_secs();
    let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
    let mut stdin = child.stdin.take().ok_or_else(|| {
        theseus::ErrorKind::InputError("Plugin host stdin unavailable".into())
    })?;
    let stdout = child.stdout.take().ok_or_else(|| {
        theseus::ErrorKind::InputError("Plugin host stdout unavailable".into())
    })?;
    let stderr = child.stderr.take().ok_or_else(|| {
        theseus::ErrorKind::InputError("Plugin host stderr unavailable".into())
    })?;

    let (stdin_tx, mut stdin_rx) = mpsc::channel::<String>(64);
    let (kill_tx, mut kill_rx) = oneshot::channel::<()>();
    let (exit_tx, exit_rx) = watch::channel(false);
    let pending: PendingCallMap = Arc::new(Mutex::new(HashMap::new()));

    let host = Arc::new(RunningHost {
        generation,
        pid,
        started_at,
        stdin_tx,
        pending: pending.clone(),
        kill_tx: Mutex::new(Some(kill_tx)),
        exit_rx,
    });

    {
        let mut hosts = RUNNING_HOSTS.lock().await;
        hosts.insert(plugin_id.to_string(), host.clone());
    }

    // Stdin writer task
    tokio::spawn(async move {
        while let Some(line) = stdin_rx.recv().await {
            if stdin.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if stdin.write_all(b"\n").await.is_err() {
                break;
            }
            if stdin.flush().await.is_err() {
                break;
            }
        }
    });

    // Stdout NDJSON reader task
    let app_stdout = app.clone();
    let id_stdout = plugin_id.to_string();
    let pending_stdout = pending.clone();
    tokio::spawn(async move {
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let Ok(n) = reader.read_until(b'\n', &mut buf).await else {
                break;
            };
            if n == 0 {
                break;
            }
            if buf.len() > MAX_STDOUT_LINE_BYTES {
                let _ = app_stdout.emit(
                    "noctrinth-plugin-host-log",
                    PluginHostLogPayload {
                        plugin_id: id_stdout.clone(),
                        level: "error".into(),
                        message: "Ignored oversized stdout message (>8 MiB)"
                            .into(),
                    },
                );
                continue;
            }
            let line = String::from_utf8_lossy(&buf);
            match parse_host_stdout_line(&line) {
                ParsedHostLine::Response { id, result } => {
                    if let Some(tx) = pending_stdout.lock().await.remove(&id) {
                        let _ = tx.send(result);
                    }
                }
                ParsedHostLine::Event { event, data } => {
                    let _ = app_stdout.emit(
                        "noctrinth-plugin-host-event",
                        PluginHostEventPayload {
                            plugin_id: id_stdout.clone(),
                            event,
                            data,
                        },
                    );
                }
                ParsedHostLine::Ignore => {}
            }
        }
    });

    // Stderr log forwarder task
    let app_stderr = app.clone();
    let id_stderr = plugin_id.to_string();
    tokio::spawn(async move {
        let mut reader = BufReader::new(stderr);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let Ok(n) = reader.read_until(b'\n', &mut buf).await else {
                break;
            };
            if n == 0 {
                break;
            }
            buf.truncate(MAX_STDERR_LINE_BYTES);
            let msg = String::from_utf8_lossy(&buf).trim().to_string();
            if !msg.is_empty() {
                let _ = app_stderr.emit(
                    "noctrinth-plugin-host-log",
                    PluginHostLogPayload {
                        plugin_id: id_stderr.clone(),
                        level: "warn".into(),
                        message: format!("[host] {msg}"),
                    },
                );
            }
        }
    });

    // Process lifecycle monitor (kill or natural exit)
    let app_exit = app.clone();
    let id_exit = plugin_id.to_string();
    let pending_exit = pending;
    tokio::spawn(async move {
        let exit_code = tokio::select! {
            _ = &mut kill_rx => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                None
            }
            status = child.wait() => {
                status.ok().and_then(|s| s.code())
            }
        };

        {
            let mut hosts = RUNNING_HOSTS.lock().await;
            if hosts
                .get(&id_exit)
                .is_some_and(|h| h.generation == generation)
            {
                hosts.remove(&id_exit);
            }
        }

        let err_msg = match exit_code {
            Some(code) => format!("Plugin host process exited (code {code})"),
            None => "Plugin host process stopped".to_string(),
        };
        let waiters: Vec<_> =
            pending_exit.lock().await.drain().map(|(_, tx)| tx).collect();
        for tx in waiters {
            let _ = tx.send(Err(err_msg.clone()));
        }

        let _ = app_exit.emit(
            "noctrinth-plugin-host-exit",
            PluginHostExitPayload {
                plugin_id: id_exit,
                code: exit_code,
            },
        );
        let _ = exit_tx.send(true);
    });

    Ok(PluginHostStatus {
        running: true,
        pid,
        started_at: Some(started_at),
        granted: true,
    })
}

async fn stop_host_unlocked(host: Arc<RunningHost>) {
    if let Some(tx) = host.kill_tx.lock().await.take() {
        let _ = tx.send(());
    }
    let mut exit_rx = host.exit_rx.clone();
    let _ = tokio::time::timeout(
        STOP_HOST_WAIT_TIMEOUT,
        exit_rx.wait_for(|exited| *exited),
    )
    .await;
}

pub async fn stop_host_locked(plugin_id: &str) {
    let host = RUNNING_HOSTS.lock().await.remove(plugin_id);
    if let Some(host) = host {
        stop_host_unlocked(host).await;
    }
}

pub async fn stop_host(plugin_id: &str) {
    let lock = lifecycle_lock(plugin_id).await;
    let _lifecycle_guard = lock.lock().await;
    stop_host_locked(plugin_id).await;
}

pub async fn stop_all_hosts() {
    let plugin_ids: Vec<String> = {
        let hosts = RUNNING_HOSTS.lock().await;
        hosts.keys().cloned().collect()
    };
    for plugin_id in plugin_ids {
        stop_host(&plugin_id).await;
    }
}

pub async fn call_host<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    plugin_id: &str,
    method: String,
    params: Option<serde_json::Value>,
    timeout_ms: Option<u64>,
) -> Result<serde_json::Value> {
    if method.trim().is_empty() {
        return Err(theseus::ErrorKind::InputError(
            "Host RPC method must not be empty".into(),
        )
        .into());
    }
    {
        let _state_guard = STATE_LOCK.lock().await;
        let _ = require_full_access_plugin(plugin_id).await?;
    }

    let host = {
        let existing = RUNNING_HOSTS.lock().await.get(plugin_id).cloned();
        match existing {
            Some(h) => h,
            None => {
                start_host(app, plugin_id).await?;
                RUNNING_HOSTS
                    .lock()
                    .await
                    .get(plugin_id)
                    .cloned()
                    .ok_or_else(|| {
                        theseus::ErrorKind::InputError(
                            "Plugin host failed to start".into(),
                        )
                    })?
            }
        }
    };

    let req_id = NEXT_RPC_ID.fetch_add(1, Ordering::Relaxed);
    let payload = serde_json::json!({
        "id": req_id,
        "method": method,
        "params": params.unwrap_or(serde_json::Value::Null),
    });
    let line = serde_json::to_string(&payload)?;

    let (tx, rx) = oneshot::channel();
    host.pending.lock().await.insert(req_id, tx);

    if host.stdin_tx.send(line).await.is_err() {
        host.pending.lock().await.remove(&req_id);
        return Err(theseus::ErrorKind::InputError(
            "Plugin host process is not accepting input".into(),
        )
        .into());
    }

    let timeout = Duration::from_millis(
        timeout_ms
            .unwrap_or(DEFAULT_CALL_TIMEOUT_MS)
            .clamp(500, MAX_CALL_TIMEOUT_MS),
    );
    match tokio::time::timeout(timeout, rx).await {
        Ok(Ok(Ok(val))) => Ok(val),
        Ok(Ok(Err(err))) => {
            Err(theseus::ErrorKind::InputError(err).into())
        }
        Ok(Err(_)) => Err(theseus::ErrorKind::InputError(
            "Plugin host closed before replying".into(),
        )
        .into()),
        Err(_) => {
            host.pending.lock().await.remove(&req_id);
            Err(theseus::ErrorKind::InputError(format!(
                "Plugin host call '{method}' timed out after {}ms",
                timeout.as_millis()
            ))
            .into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::noctrinth_plugins::PluginPermissions;

    fn sample_manifest(version: &str, full_access: bool) -> PluginManifest {
        PluginManifest {
            id: "horizon-bridge".into(),
            name: "Horizon".into(),
            version: version.into(),
            api_version: 1,
            plugin_type: "extension".into(),
            author: None,
            description: None,
            homepage: None,
            icon: None,
            styles: vec![],
            entry: Some("index.js".into()),
            permissions: PluginPermissions {
                full_access,
                ..Default::default()
            },
            settings: vec![],
            presets: vec![],
            pages: vec![],
            host: None,
        }
    }

    #[test]
    fn release_pinned_grant_invalidates_on_version_or_sha_change() {
        let m1 = sample_manifest("1.0.0", true);
        let grant = FullAccessGrant {
            version: "1.0.0".into(),
            sha256: "abc123".into(),
            granted_at: 100,
        };
        assert!(is_grant_valid(&m1, Some(&grant), "abc123"));
        // Different SHA-256 (repackaged or updated archive) revokes grant
        assert!(!is_grant_valid(&m1, Some(&grant), "def456"));
        // New version revokes grant
        let m2 = sample_manifest("1.0.1", true);
        assert!(!is_grant_valid(&m2, Some(&grant), "abc123"));
        // Manifest without fullAccess permission is never valid
        let m_no_perm = sample_manifest("1.0.0", false);
        assert!(!is_grant_valid(&m_no_perm, Some(&grant), "abc123"));
        // Missing grant is never valid
        assert!(!is_grant_valid(&m1, None, "abc123"));
    }

    #[tokio::test]
    async fn rejects_unsafe_host_command_and_disallowed_runtime() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("bridge.py"), b"print('hi')")
            .await
            .unwrap();

        assert!(validate_host_runtime(None).is_ok());
        assert!(validate_host_runtime(Some("python3")).is_ok());
        assert!(validate_host_runtime(Some("node")).is_ok());
        assert!(validate_host_runtime(Some("bash")).is_err());
        assert!(validate_host_runtime(Some("cmd")).is_err());

        let ok_target = PluginHostTarget {
            command: "bridge.py".into(),
            runtime: Some("python3".into()),
            args: vec![],
        };
        assert!(resolve_host_command_path(dir.path(), &ok_target).await.is_ok());

        let bad_target = PluginHostTarget {
            command: "../outside.exe".into(),
            runtime: None,
            args: vec![],
        };
        assert!(resolve_host_command_path(dir.path(), &bad_target).await.is_err());
    }

    #[test]
    fn parses_ndjson_responses_and_events() {
        assert_eq!(
            parse_host_stdout_line(r#"{"id":7,"result":{"ready":true}}"#),
            ParsedHostLine::Response {
                id: 7,
                result: Ok(serde_json::json!({"ready": true})),
            }
        );
        assert_eq!(
            parse_host_stdout_line(r#"{"id":8,"error":"boom"}"#),
            ParsedHostLine::Response {
                id: 8,
                result: Err("boom".into()),
            }
        );
        assert_eq!(
            parse_host_stdout_line(r#"{"event":"progress","data":{"pct":50}}"#),
            ParsedHostLine::Event {
                event: "progress".into(),
                data: serde_json::json!({"pct": 50}),
            }
        );
        assert_eq!(
            parse_host_stdout_line("not valid json"),
            ParsedHostLine::Ignore
        );
    }

    #[tokio::test]
    async fn stop_host_waits_for_process_exit_signal() {
        let (stdin_tx, _stdin_rx) = mpsc::channel(1);
        let (kill_tx, kill_rx) = oneshot::channel();
        let (exit_tx, exit_rx) = watch::channel(false);
        let exited_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let exited_flag_task = exited_flag.clone();

        tokio::spawn(async move {
            let _ = kill_rx.await;
            tokio::time::sleep(Duration::from_millis(30)).await;
            exited_flag_task.store(true, Ordering::SeqCst);
            let _ = exit_tx.send(true);
        });

        let host = Arc::new(RunningHost {
            generation: 999,
            pid: Some(42),
            started_at: 1,
            stdin_tx,
            pending: Arc::new(Mutex::new(HashMap::new())),
            kill_tx: Mutex::new(Some(kill_tx)),
            exit_rx,
        });
        RUNNING_HOSTS
            .lock()
            .await
            .insert("stop-wait-test".into(), host);

        stop_host("stop-wait-test").await;
        assert!(exited_flag.load(Ordering::SeqCst));
        assert!(!RUNNING_HOSTS.lock().await.contains_key("stop-wait-test"));
    }

    #[tokio::test]
    async fn directory_fingerprint_changes_when_installed_files_change() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = sample_manifest("1.0.0", true);
        tokio::fs::write(dir.path().join("plugin.json"), b"{}")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("bridge.py"), b"print('v1')")
            .await
            .unwrap();

        let fp1 = release_fingerprint(dir.path()).await;
        assert_eq!(fp1.len(), 64);
        let grant = FullAccessGrant {
            version: "1.0.0".into(),
            sha256: fp1.clone(),
            granted_at: 1,
        };
        assert!(is_grant_valid(&manifest, Some(&grant), &fp1));

        // Even if version stays 1.0.0 and state.json was not updated yet (crash
        // recovery or tampering), modifying a file changes the on-disk fingerprint.
        tokio::fs::write(dir.path().join("bridge.py"), b"print('v2')")
            .await
            .unwrap();
        let fp2 = release_fingerprint(dir.path()).await;
        assert_ne!(fp1, fp2);
        assert!(!is_grant_valid(&manifest, Some(&grant), &fp2));
    }
}
