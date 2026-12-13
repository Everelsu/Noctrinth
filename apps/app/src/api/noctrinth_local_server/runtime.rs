use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use serde_json::json;
use sysinfo::{Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::Mutex;

use super::models::{ServerConfig, WsEventEnvelope};

pub const WS_EVENT_NAME: &str = "noctrinth:local-server-ws";
const MAX_CONSOLE_LINES: usize = 1000;

pub struct ServerProcess {
    pub pid: Option<u32>,
    pub stdin: Option<ChildStdin>,
    pub running: bool,
    pub starting: bool,
    pub stopping: bool,
    pub exit_code: Option<i32>,
    pub started_at: Option<Instant>,
    pub console_lines: VecDeque<String>,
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
    let result = sample.measured.get_or_try_init(|| async {
        let path = directory.to_owned();
        tokio::task::spawn_blocking(move || {
            let size = compute_dir_size(&path);
            let total = disk_total_bytes(&path);
            (Instant::now(), size, total)
        }).await
    }).await;
    result.map_or((0, 0), |&(_, size, total)| (size, total))
}

fn disk_total_bytes(path: &Path) -> u64 {
    let disks = Disks::new_with_refreshed_list();
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    disks
        .list()
        .iter()
        .filter(|disk| canonical.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map_or(0, |disk| disk.total_space())
}

pub fn detect_lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let addr = socket.local_addr().ok()?;
    Some(addr.ip().to_string())
}

async fn resolve_java(major_version: u32) -> anyhow::Result<PathBuf> {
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

pub fn start_server<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    directory: PathBuf,
    config: ServerConfig,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send>> {
    Box::pin(async move {
    {
        let mut runtimes = RUNTIMES.lock().await;
        let entry = runtimes.entry(server_id.clone()).or_default();
        if entry.running || entry.starting {
            return Ok(());
        }
        entry.starting = true;
        entry.stopping = false;
        entry.exit_code = None;
        entry.console_lines.clear();
    }

    emit_power_state(&app, &server_id, "starting", None, 0);

    let java = match resolve_java(config.java_major).await {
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

    let jar_name = config.loader.jar_name();
    let _ = tokio::fs::write(directory.join("console.log"), b"").await;

    let mut command = Command::new(java);
    command
        .current_dir(&directory)
        .arg(format!("-Xmx{}M", config.memory_mib));
    for arg in &config.startup_args {
        if !arg.trim().is_empty() {
            command.arg(arg);
        }
    }
    command
        .args(["-jar", jar_name, "nogui"])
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
    );

    let wait_app = app.clone();
    let wait_id = server_id.clone();
    let wait_dir = directory.clone();
    let wait_config = config.clone();
    tokio::spawn(async move {
        let status = child.wait().await;
        stats.abort();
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
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .await
            {
                let _ = file.write_all(format!("{line}\n").as_bytes()).await;
            }

            let became_running = {
                let mut runtimes = RUNTIMES.lock().await;
                if let Some(entry) = runtimes.get_mut(&server_id) {
                    entry.push_line(line.clone());
                    if entry.starting && line.contains("Done (") {
                        entry.starting = false;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            };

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
    });
}

fn spawn_stats_poller<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    directory: PathBuf,
    memory_mib: u32,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut system = System::new();
        let ram_total_bytes = u64::from(memory_mib) * 1024 * 1024;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let (pid, running, uptime) = {
                let runtimes = RUNTIMES.lock().await;
                match runtimes.get(&server_id) {
                    Some(entry) if entry.running => {
                        (entry.pid, true, entry.uptime_secs())
                    }
                    _ => (None, false, 0),
                }
            };
            if !running {
                break;
            }

            let (cached_storage_bytes, storage_total_bytes) = storage_stats(&directory).await;

            let (cpu_percent, ram_usage_bytes) = if let Some(raw_pid) = pid {
                let sys_pid = Pid::from_u32(raw_pid);
                system.refresh_processes_specifics(
                    ProcessesToUpdate::Some(&[sys_pid]),
                    true,
                    ProcessRefreshKind::nothing().with_cpu().with_memory(),
                );
                system.process(sys_pid).map_or((0.0, 0), |proc_info| {
                    (f64::from(proc_info.cpu_usage()), proc_info.memory())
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
