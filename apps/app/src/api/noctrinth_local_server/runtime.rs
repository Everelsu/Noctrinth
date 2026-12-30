use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, ensure};
use serde_json::json;
use sysinfo::{
    CpuRefreshKind, Disks, Pid, ProcessRefreshKind, ProcessesToUpdate,
    RefreshKind, System,
};
use tauri::{AppHandle, Emitter};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, BufWriter};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Mutex, Notify};

use super::models::{Loader, OnlinePlayer, ServerConfig, WsEventEnvelope};
use super::{read_config, storage, upnp};

pub const WS_EVENT_NAME: &str = "noctrinth:local-server-ws";
const MAX_CONSOLE_LINES: usize = 1000;
const MAX_CONSOLE_LOG_BYTES: u64 = 16 * 1024 * 1024;
const DISK_TOTAL_REFRESH: Duration = Duration::from_secs(600);

pub struct ServerProcess {
    pub pid: Option<u32>,
    pub stdin: Option<ChildStdin>,
    pub running: bool,
    pub starting: bool,
    pub stopping: bool,
    pub exit_code: Option<i32>,
    pub started_at: Option<Instant>,
    pub console_lines: VecDeque<String>,
    pub players_online: Option<i32>,
    pub players_max: Option<i32>,
    pub online_players: Vec<OnlinePlayer>,
    pub world_saved_notify: Arc<Notify>,
}

impl Default for ServerProcess {
    fn default() -> Self {
        Self {
            pid: None,
            stdin: None,
            running: false,
            starting: false,
            stopping: false,
            exit_code: None,
            started_at: None,
            console_lines: VecDeque::with_capacity(MAX_CONSOLE_LINES),
            players_online: None,
            players_max: None,
            online_players: Vec::new(),
            world_saved_notify: Arc::new(Notify::new()),
        }
    }
}

impl ServerProcess {
    pub fn uptime_secs(&self) -> u64 {
        if self.running {
            self.started_at
                .map_or(0, |started| started.elapsed().as_secs())
        } else {
            0
        }
    }

    pub fn push_line(&mut self, line: String) {
        if self.console_lines.len() >= MAX_CONSOLE_LINES {
            self.console_lines.pop_front();
        }
        self.console_lines.push_back(line);
    }

    pub fn console_text(&self) -> String {
        let mut out = String::new();
        for (index, line) in self.console_lines.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(line);
        }
        out
    }
}

pub static RUNTIMES: LazyLock<Mutex<HashMap<String, ServerProcess>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn emit_ws<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
    payload: serde_json::Value,
) {
    let _ = app.emit(
        WS_EVENT_NAME,
        WsEventEnvelope {
            server_id: server_id.to_string(),
            payload,
        },
    );
}

pub fn emit_power_state<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
    state: &str,
    exit_code: Option<i32>,
    uptime: u64,
) {
    let mut power_payload = json!({
        "event": "power-state",
        "state": state,
    });
    if let Some(code) = exit_code {
        power_payload["exit_code"] = json!(code);
    }
    emit_ws(app, server_id, power_payload);

    let power_variant = match state {
        "running" => "running",
        "starting" => "starting",
        "stopping" => "stopping",
        _ => "idle",
    };
    emit_ws(
        app,
        server_id,
        json!({
            "event": "state",
            "debug": state,
            "power_variant": power_variant,
            "exit_code": exit_code,
            "was_oom": false,
            "target": null,
            "uptime": uptime,
            "progress": null,
            "content_error": null,
        }),
    );
}

pub fn emit_backup_progress<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
    backup_id: &str,
    task: &str,
    progress: f64,
    state: &str,
) {
    emit_ws(
        app,
        server_id,
        json!({
            "event": "backup-progress",
            "id": backup_id,
            "task": task,
            "progress": progress,
            "state": state,
        }),
    );
}

pub fn compute_dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ty) = entry.file_type() else {
                continue;
            };
            if ty.is_symlink() {
                continue;
            }
            if ty.is_dir() {
                stack.push(entry.path());
            } else if ty.is_file() {
                if let Ok(meta) = entry.metadata() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
    }
    total
}

const STORAGE_REFRESH: Duration = Duration::from_secs(30);

#[derive(Default)]
struct StorageSample {
    measured: tokio::sync::OnceCell<(Instant, u64, u64)>,
}

impl StorageSample {
    fn fresh(&self) -> bool {
        self.measured
            .get()
            .is_none_or(|(time, _, _)| time.elapsed() < STORAGE_REFRESH)
    }
}

pub async fn storage_stats(directory: &Path) -> (u64, u64) {
    static SAMPLES: LazyLock<Mutex<HashMap<PathBuf, Arc<StorageSample>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let sample = {
        let mut samples = SAMPLES.lock().await;
        if let Some(sample) = samples.get(directory).filter(|sample| sample.fresh()) {
            Arc::clone(sample)
        } else {
            samples.retain(|_, sample| sample.fresh());
            samples.entry(directory.to_owned()).or_default().clone()
        }
    };
    let result = sample
        .measured
        .get_or_try_init(|| async {
            let path = directory.to_owned();
            tokio::task::spawn_blocking(move || {
                let size = compute_dir_size(&path);
                let total = disk_total_bytes(&path);
                (Instant::now(), size, total)
            })
            .await
        })
        .await;
    result.map_or((0, 0), |&(_, size, total)| (size, total))
}

fn disk_total_bytes(path: &Path) -> u64 {
    static DISK_CACHE: LazyLock<std::sync::Mutex<HashMap<PathBuf, (Instant, u64)>>> =
        LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if let Ok(cache) = DISK_CACHE.lock()
        && let Some((ts, total)) = cache.get(&canonical)
        && ts.elapsed() < DISK_TOTAL_REFRESH
    {
        return *total;
    }
    let disks = Disks::new_with_refreshed_list();
    let total = disks
        .list()
        .iter()
        .filter(|disk| canonical.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map_or(0, |disk| disk.total_space());
    if let Ok(mut cache) = DISK_CACHE.lock() {
        cache.retain(|_, (ts, _)| ts.elapsed() < DISK_TOTAL_REFRESH);
        cache.insert(canonical, (Instant::now(), total));
    }
    total
}

fn is_virtual_adapter_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "vethernet",
        "wsl",
        "hyper-v",
        "docker",
        "br-",
        "veth",
        "virtualbox",
        "vbox",
        "vmware",
        "vmnet",
        "loopback",
        "teredo",
        "isatap",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn ipv4_lan_priority(ip: std::net::Ipv4Addr) -> Option<u8> {
    if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_multicast() {
        return None;
    }
    let [a, b, _, _] = ip.octets();
    if a == 192 && b == 168 {
        Some(0)
    } else if a == 10 {
        Some(1)
    } else if a == 172 && (16..=31).contains(&b) {
        Some(2)
    } else {
        Some(3)
    }
}

pub fn detect_lan_ip() -> Option<String> {
    let udp_ip = std::net::UdpSocket::bind("0.0.0.0:0")
        .ok()
        .and_then(|socket| {
            socket.connect("8.8.8.8:80").ok()?;
            match socket.local_addr().ok()?.ip() {
                std::net::IpAddr::V4(v4) => Some(v4),
                _ => None,
            }
        });

    let networks = sysinfo::Networks::new_with_refreshed_list();
    let mut best: Option<(u8, bool, std::net::Ipv4Addr)> = None;
    for (name, data) in &networks {
        let virtual_iface = is_virtual_adapter_name(name);
        for net in data.ip_networks() {
            let std::net::IpAddr::V4(v4) = net.addr else {
                continue;
            };
            let Some(prio) = ipv4_lan_priority(v4) else {
                continue;
            };
            // Prefer non-virtual adapters first, then 192.168.x.x > 10.x.x.x > 172.16-31.x.x,
            // and break ties in favor of the OS default route IP from UDP connect.
            let matches_udp = udp_ip == Some(v4);
            let candidate = (
                if virtual_iface { prio + 10 } else { prio },
                !matches_udp,
                v4,
            );
            if best.is_none_or(|cur| candidate < cur) {
                best = Some(candidate);
            }
        }
    }

    if let Some((_, _, ip)) = best {
        return Some(ip.to_string());
    }
    udp_ip.map(|ip| ip.to_string())
}

pub(super) async fn resolve_java(
    major_version: u32,
    custom_path: Option<&str>,
) -> anyhow::Result<PathBuf> {
    if let Some(custom) = custom_path.map(str::trim).filter(|p| !p.is_empty()) {
        let candidate = PathBuf::from(custom);
        ensure!(
            candidate.is_file(),
            "Configured Java executable was not found: {custom}"
        );
        return Ok(candidate);
    }
    let configured = theseus::jre::get_java_versions().await?;
    let existing = configured
        .get(&major_version)
        .map(|java| PathBuf::from(&java.path));
    match existing.filter(|path| path.is_file()) {
        Some(path) => Ok(path),
        None => match theseus::jre::find_filtered_jres(Some(major_version))
            .await?
            .first()
        {
            Some(runtime) => Ok(PathBuf::from(&runtime.path)),
            None => Ok(theseus::jre::auto_install_java_with_loading(
                major_version,
                false,
            )
            .await?),
        },
    }
}

fn find_forge_args_file(directory: &Path, loader: Loader) -> Option<String> {
    let args_name = if cfg!(windows) {
        "win_args.txt"
    } else {
        "unix_args.txt"
    };
    let rel_base = match loader {
        Loader::Forge => "libraries/net/minecraftforge/forge",
        Loader::NeoForge => "libraries/net/neoforged/neoforge",
        _ => return None,
    };
    let base = directory.join(rel_base);
    let entries = std::fs::read_dir(&base).ok()?;
    let mut candidates: Vec<(std::time::SystemTime, String)> = Vec::new();
    for entry in entries.flatten() {
        let dir_name = entry.file_name().to_string_lossy().into_owned();
        let candidate = entry.path().join(args_name);
        if candidate.is_file() {
            let mtime = candidate
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            candidates.push((mtime, format!("{rel_base}/{dir_name}/{args_name}")));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.into_iter().next().map(|(_, p)| p)
}

fn find_legacy_forge_jar(directory: &Path) -> Option<String> {
    let entries = std::fs::read_dir(directory).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_lowercase();
        if lower.starts_with("forge-")
            && lower.ends_with(".jar")
            && !lower.contains("installer")
            && entry.path().is_file()
        {
            return Some(name);
        }
    }
    None
}

fn resolve_launch_args(directory: &Path, config: &ServerConfig) -> anyhow::Result<Vec<String>> {
    match config.loader {
        Loader::Forge | Loader::NeoForge => {
            if let Some(args_file) = find_forge_args_file(directory, config.loader) {
                return Ok(vec![format!("@{args_file}"), "nogui".to_string()]);
            }
            if config.loader == Loader::Forge
                && let Some(jar) = find_legacy_forge_jar(directory)
            {
                return Ok(vec!["-jar".to_string(), jar, "nogui".to_string()]);
            }
            anyhow::bail!(
                "Forge/NeoForge server files were not found; reinstall the loader in Installation settings"
            );
        }
        other => {
            let jar_path = directory.join(other.jar_name());
            ensure!(
                jar_path.is_file(),
                "Server JAR ({}) was not found; complete setup or reinstall in Installation settings",
                other.jar_name()
            );
            Ok(vec![
                "-jar".to_string(),
                other.jar_name().to_string(),
                "nogui".to_string(),
            ])
        }
    }
}

pub async fn prepare_hot_backup(server_id: &str) -> bool {
    let notify = {
        let mut runtimes = RUNTIMES.lock().await;
        let Some(entry) = runtimes.get_mut(server_id) else {
            return false;
        };
        if !entry.running || entry.starting || entry.stopping {
            return false;
        }
        let Some(stdin) = entry.stdin.as_mut() else {
            return false;
        };
        let _ = stdin.write_all(b"save-off\nsave-all flush\n").await;
        let _ = stdin.flush().await;
        Arc::clone(&entry.world_saved_notify)
    };
    let _ = tokio::time::timeout(Duration::from_secs(4), notify.notified()).await;
    true
}

pub async fn finish_hot_backup(server_id: &str) {
    let mut runtimes = RUNTIMES.lock().await;
    if let Some(entry) = runtimes.get_mut(server_id)
        && entry.running
        && !entry.stopping
        && let Some(stdin) = entry.stdin.as_mut()
    {
        let _ = stdin.write_all(b"save-on\n").await;
        let _ = stdin.flush().await;
    }
}

pub fn start_server<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    directory: PathBuf,
    config: ServerConfig,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send>> {
    Box::pin(async move {
        ensure!(
            !config.version.trim().is_empty(),
            "Complete server setup before starting this server"
        );

        let port = config.port;
        let port_free = tokio::task::spawn_blocking(move || upnp::check_port_available(port))
            .await
            .unwrap_or(true);
        ensure!(
            port_free,
            "Port {port} is already in use by another application. Change the port in Network settings."
        );

        {
            let mut runtimes = RUNTIMES.lock().await;
            let entry = runtimes.entry(server_id.clone()).or_default();
            if entry.running || entry.starting {
                return Ok(());
            }
            entry.starting = true;
            entry.stopping = false;
            entry.exit_code = None;
            entry.players_online = Some(0);
            entry.players_max = None;
            entry.online_players.clear();
            entry.console_lines.clear();
        }

        emit_power_state(&app, &server_id, "starting", None, 0);

        let java = match resolve_java(config.java_major, config.java_path.as_deref()).await {
            Ok(path) => path,
            Err(error) => {
                let mut runtimes = RUNTIMES.lock().await;
                if let Some(entry) = runtimes.get_mut(&server_id) {
                    entry.starting = false;
                    entry.running = false;
                }
                emit_power_state(&app, &server_id, "stopped", None, 0);
                return Err(error);
            }
        };

        let launch_args = match resolve_launch_args(&directory, &config) {
            Ok(args) => args,
            Err(error) => {
                let mut runtimes = RUNTIMES.lock().await;
                if let Some(entry) = runtimes.get_mut(&server_id) {
                    entry.starting = false;
                    entry.running = false;
                }
                emit_power_state(&app, &server_id, "stopped", None, 0);
                return Err(error);
            }
        };
        let _ = tokio::fs::write(directory.join("console.log"), b"").await;

        let has_custom_xmx = config
            .startup_args
            .iter()
            .any(|arg| arg.starts_with("-Xmx"));

        let mut command = Command::new(java);
        command.current_dir(&directory);
        if !has_custom_xmx {
            command.arg(format!("-Xmx{}M", config.memory_mib));
        }
        for arg in &config.startup_args {
            if !arg.trim().is_empty() {
                command.arg(arg);
            }
        }
        command
            .args(&launch_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);

        let mut child: Child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let mut runtimes = RUNTIMES.lock().await;
                if let Some(entry) = runtimes.get_mut(&server_id) {
                    entry.starting = false;
                    entry.running = false;
                }
                emit_power_state(&app, &server_id, "stopped", None, 0);
                return Err(error).context("could not start the Minecraft server");
            }
        };

        let pid = child.id();
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut runtimes = RUNTIMES.lock().await;
            let entry = runtimes.entry(server_id.clone()).or_default();
            entry.pid = pid;
            entry.stdin = stdin;
            entry.running = true;
            entry.starting = true;
            entry.stopping = false;
            entry.exit_code = None;
            entry.started_at = Some(Instant::now());
        }

        if let Some(stdout) = stdout {
            spawn_log_reader(
                app.clone(),
                server_id.clone(),
                directory.join("console.log"),
                "stdout",
                stdout,
            );
        }
        if let Some(stderr) = stderr {
            spawn_log_reader(
                app.clone(),
                server_id.clone(),
                directory.join("console.log"),
                "stderr",
                stderr,
            );
        }

        let stats = spawn_stats_poller(
            app.clone(),
            server_id.clone(),
            directory.clone(),
            config.memory_mib,
            config.port,
        );

        let upnp_mapped_port = if config.upnp_enabled && config.allow_network {
            let port = config.port;
            let upnp_app = app.clone();
            let upnp_server_id = server_id.clone();
            tokio::spawn(async move {
                match upnp::add_port_mapping(port).await {
                    Ok(()) => {
                        emit_ws(
                            &upnp_app,
                            &upnp_server_id,
                            json!({
                                "event": "log",
                                "stream": "stdout",
                                "message": format!("[Noctrinth] UPnP port forwarding enabled on TCP/{port}."),
                            }),
                        );
                    }
                    Err(err) => {
                        emit_ws(
                            &upnp_app,
                            &upnp_server_id,
                            json!({
                                "event": "log",
                                "stream": "stderr",
                                "message": format!("[Noctrinth] UPnP port forwarding failed: {err}"),
                            }),
                        );
                    }
                }
            });
            Some(port)
        } else {
            None
        };

        let wait_app = app.clone();
        let wait_id = server_id.clone();
        let wait_dir = directory.clone();
        let wait_config = config.clone();
        tokio::spawn(async move {
            let status = child.wait().await;
            stats.abort();
            if let Some(port) = upnp_mapped_port {
                tokio::spawn(async move {
                    let _ = upnp::delete_port_mapping(port).await;
                });
            }
            let exit_code = status.ok().and_then(|s| s.code());
            let (was_stopping, uptime_before_exit) = {
                let mut runtimes = RUNTIMES.lock().await;
                if let Some(entry) = runtimes.get_mut(&wait_id) {
                    let stopping = entry.stopping;
                    let uptime = entry.uptime_secs();
                    entry.pid = None;
                    entry.stdin = None;
                    entry.running = false;
                    entry.starting = false;
                    entry.stopping = false;
                    entry.started_at = None;
                    entry.exit_code = exit_code;
                    entry.players_online = None;
                    entry.players_max = None;
                    entry.online_players.clear();
                    (stopping, uptime)
                } else {
                    (true, 0)
                }
            };
            let crashed = !was_stopping && exit_code.unwrap_or(0) != 0;
            let state = if crashed { "crashed" } else { "stopped" };
            emit_power_state(&wait_app, &wait_id, state, exit_code, 0);

            if crashed && wait_config.auto_restart_on_crash && uptime_before_exit >= 15 {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let _ = start_server(wait_app, wait_id, wait_dir, wait_config).await;
            }
        });

        Ok(())
    })
}

fn is_server_done_line(line: &str) -> bool {
    line.contains("Done (")
        || (line.contains("For help, type \"help\"") && line.contains("Done"))
}

fn spawn_log_reader<R, S>(
    app: AppHandle<R>,
    server_id: String,
    log_path: PathBuf,
    stream: &'static str,
    reader: S,
) where
    R: tauri::Runtime,
    S: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut log_writer = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .await
            .ok()
            .map(|file| BufWriter::with_capacity(16 * 1024, file));
        let mut written_bytes = tokio::fs::metadata(&log_path)
            .await
            .map_or(0, |meta| meta.len());
        let mut lines_since_flush = 0usize;
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(writer) = log_writer.as_mut() {
                let entry_bytes = (line.len() + 1) as u64;
                if written_bytes.saturating_add(entry_bytes) <= MAX_CONSOLE_LOG_BYTES {
                    let _ = writer.write_all(line.as_bytes()).await;
                    let _ = writer.write_all(b"\n").await;
                    written_bytes = written_bytes.saturating_add(entry_bytes);
                    lines_since_flush += 1;
                    if lines_since_flush >= 32 {
                        let _ = writer.flush().await;
                        lines_since_flush = 0;
                    }
                }
            }

            let saved_signal =
                line.contains("Saved the game") || line.contains("Saved the world");

            let (became_running, notify) = {
                let mut runtimes = RUNTIMES.lock().await;
                if let Some(entry) = runtimes.get_mut(&server_id) {
                    entry.push_line(line.clone());
                    let notify = if saved_signal {
                        Some(Arc::clone(&entry.world_saved_notify))
                    } else {
                        None
                    };
                    if entry.starting && is_server_done_line(&line) {
                        entry.starting = false;
                        (true, notify)
                    } else {
                        (false, notify)
                    }
                } else {
                    (false, None)
                }
            };

            if let Some(notify) = notify {
                notify.notify_waiters();
            }

            emit_ws(
                &app,
                &server_id,
                json!({
                    "event": "log",
                    "stream": stream,
                    "message": line,
                }),
            );

            if became_running {
                let uptime = {
                    let runtimes = RUNTIMES.lock().await;
                    runtimes
                        .get(&server_id)
                        .map_or(0, ServerProcess::uptime_secs)
                };
                emit_power_state(&app, &server_id, "running", None, uptime);
            }
        }
        if let Some(mut writer) = log_writer {
            let _ = writer.flush().await;
        }
    });
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn spawn_stats_poller<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    directory: PathBuf,
    memory_mib: u32,
    port: u16,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing()),
        );
        let cpu_count = system.cpus().len().max(1) as f64;
        let ram_total_bytes = u64::from(memory_mib) * 1024 * 1024;
        let mut tick = 0u64;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            tick = tick.wrapping_add(1);

            let (pid, running, starting, uptime) = {
                let runtimes = RUNTIMES.lock().await;
                match runtimes.get(&server_id) {
                    Some(entry) if entry.running => {
                        (entry.pid, true, entry.starting, entry.uptime_secs())
                    }
                    _ => (None, false, false, 0),
                }
            };
            if !running {
                break;
            }

            let (cached_storage_bytes, storage_total_bytes) =
                storage_stats(&directory).await;

            let (cpu_percent, ram_usage_bytes) = if let Some(raw_pid) = pid {
                let sys_pid = Pid::from_u32(raw_pid);
                system.refresh_processes_specifics(
                    ProcessesToUpdate::Some(&[sys_pid]),
                    true,
                    ProcessRefreshKind::nothing().with_cpu().with_memory(),
                );
                system.process(sys_pid).map_or((0.0, 0), |proc_info| {
                    let normalized_cpu =
                        (f64::from(proc_info.cpu_usage()) / cpu_count).clamp(0.0, 100.0);
                    (normalized_cpu, proc_info.memory())
                })
            } else {
                (0.0, 0)
            };

            emit_ws(
                &app,
                &server_id,
                json!({
                    "event": "stats",
                    "cpu_percent": cpu_percent,
                    "ram_usage_bytes": ram_usage_bytes,
                    "ram_total_bytes": ram_total_bytes,
                    "storage_usage_bytes": cached_storage_bytes,
                    "storage_total_bytes": storage_total_bytes,
                    "net_tx_bytes": 0,
                    "net_rx_bytes": 0,
                }),
            );
            emit_ws(
                &app,
                &server_id,
                json!({
                    "event": "uptime",
                    "uptime": uptime,
                }),
            );

            if tick % 3 == 0 {
                let addr = format!("127.0.0.1:{port}");
                if let Ok(status) = theseus::worlds::get_server_status(&addr, None).await {
                    let (online, max, sample) = match status.players {
                        Some(p) => (
                            p.online,
                            p.max,
                            p.sample
                                .into_iter()
                                .map(|gp| OnlinePlayer {
                                    name: gp.name,
                                    uuid: if gp.id.is_empty() {
                                        None
                                    } else {
                                        Some(gp.id)
                                    },
                                })
                                .collect::<Vec<_>>(),
                        ),
                        None => (0, 20, Vec::new()),
                    };
                    let mut flipped_running = false;
                    {
                        let mut runtimes = RUNTIMES.lock().await;
                        if let Some(entry) = runtimes.get_mut(&server_id) {
                            entry.players_online = Some(online);
                            entry.players_max = Some(max);
                            entry.online_players = sample.clone();
                            if entry.starting {
                                entry.starting = false;
                                flipped_running = true;
                            }
                        }
                    }
                    if flipped_running {
                        emit_power_state(&app, &server_id, "running", None, uptime);
                    }
                    emit_ws(
                        &app,
                        &server_id,
                        json!({
                            "event": "local-players",
                            "online": online,
                            "max": max,
                            "players": sample,
                        }),
                    );
                }
            }

            if tick % 15 == 0
                && !starting
                && let Ok(Some(mut cfg)) = read_config(&directory).await
            {
                let opts = &cfg.backup_options;
                if opts.split_automatic > 0 && opts.interval_hours > 0 {
                    let interval_secs = u64::from(opts.interval_hours) * 3600;
                    let now = now_secs();
                    let last = opts.last_auto_backup_at.unwrap_or(cfg.created_at);
                    if now.saturating_sub(last) >= interval_secs {
                        let backup_app = app.clone();
                        let backup_sid = server_id.clone();
                        let backup_dir = directory.clone();
                        let max_auto = opts.split_automatic as usize;
                        cfg.backup_options.last_auto_backup_at = Some(now);
                        let _ = storage::replace_file(
                            &directory.join("noctrinth-server.json"),
                            &serde_json::to_vec_pretty(&cfg).unwrap_or_default(),
                        );
                        let _ = storage::run_automated_backup(
                            &backup_app,
                            &backup_sid,
                            backup_dir,
                            max_auto,
                        )
                        .await;
                    }
                }
            }
        }
    })
}

pub async fn stop_server<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
) -> anyhow::Result<()> {
    let uptime = {
        let mut runtimes = RUNTIMES.lock().await;
        let Some(entry) = runtimes.get_mut(server_id) else {
            return Ok(());
        };
        if !entry.running || entry.stopping {
            return Ok(());
        }
        entry.stopping = true;
        if let Some(stdin) = entry.stdin.as_mut() {
            let _ = stdin.write_all(b"stop\n").await;
        }
        entry.uptime_secs()
    };
    emit_power_state(app, server_id, "stopping", None, uptime);
    Ok(())
}

pub async fn kill_server<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
) -> anyhow::Result<()> {
    let pid = {
        let mut runtimes = RUNTIMES.lock().await;
        let Some(entry) = runtimes.get_mut(server_id) else {
            return Ok(());
        };
        entry.stopping = true;
        entry.pid
    };
    if let Some(raw_pid) = pid {
        let mut system = System::new();
        let sys_pid = Pid::from_u32(raw_pid);
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[sys_pid]),
            true,
            ProcessRefreshKind::nothing(),
        );
        if let Some(proc_info) = system.process(sys_pid) {
            proc_info.kill();
        }
    }
    emit_power_state(app, server_id, "stopping", None, 0);
    Ok(())
}

pub async fn send_command(server_id: &str, command: &str) -> anyhow::Result<()> {
    let command = command.trim().trim_start_matches('/');
    ensure!(
        !command.is_empty()
            && command.len() <= 4096
            && !command.contains(['\n', '\r', '\0']),
        "invalid console command"
    );
    let mut runtimes = RUNTIMES.lock().await;
    let entry = runtimes
        .get_mut(server_id)
        .context("the server is stopped")?;
    ensure!(entry.running, "the server is stopped");
    ensure!(!entry.stopping, "the server is stopping");
    let stdin = entry.stdin.as_mut().context("the server is stopped")?;
    stdin.write_all(format!("{command}\n").as_bytes()).await?;
    Ok(())
}

pub async fn kill_and_wait<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
) -> anyhow::Result<()> {
    if is_running(server_id).await {
        kill_server(app, server_id).await?;
        for _ in 0..40 {
            if !is_running(server_id).await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    RUNTIMES.lock().await.remove(server_id);
    Ok(())
}

pub async fn is_running(server_id: &str) -> bool {
    let runtimes = RUNTIMES.lock().await;
    runtimes
        .get(server_id)
        .is_some_and(|entry| entry.running || entry.starting)
}

pub async fn shutdown_all() {
    let Ok(mut runtimes) =
        tokio::time::timeout(Duration::from_secs(1), RUNTIMES.lock()).await
    else {
        return;
    };
    let mut pids = Vec::new();
    for entry in runtimes.values_mut() {
        if entry.running && !entry.stopping {
            entry.stopping = true;
            if let Some(stdin) = entry.stdin.as_mut() {
                let _ = stdin.write_all(b"stop\n").await;
            }
            if let Some(pid) = entry.pid {
                pids.push(pid);
            }
        }
    }
    drop(runtimes);

    if pids.is_empty() {
        return;
    }

    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        let any_running = {
            let runtimes = RUNTIMES.lock().await;
            runtimes.values().any(|entry| entry.running)
        };
        if !any_running {
            return;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    let mut system = System::new();
    let sys_pids: Vec<Pid> = pids.into_iter().map(Pid::from_u32).collect();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&sys_pids),
        true,
        ProcessRefreshKind::nothing(),
    );
    for pid in sys_pids {
        if let Some(proc_info) = system.process(pid) {
            proc_info.kill();
        }
    }
}
