use std::collections::HashSet;
use std::io::{ErrorKind, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, ensure};
use tauri::AppHandle;
use tokio::fs::{self, File};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::Mutex;

use crate::api::Result;

mod loaders;
mod models;
mod runtime;
mod storage;
mod upnp;

pub use models::{
    BackupOptions, CreateServer, Loader, LocalServerSummary, NetworkCheckResult,
    ServerConfig, ServerMetaPatch, ServerStatus,
};

const MAX_LOG_TAIL: u64 = 64 * 1024;
static SETUP: Mutex<()> = Mutex::const_new(());

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("noctrinth-local-server")
        .invoke_handler(tauri::generate_handler![
            versions,
            list_servers,
            get_server,
            create_server_shell,
            create_server_v2,
            delete_server,
            update_server_meta,
            power,
            send_command_v2,
            clear_console,
            change_loader_v2,
            install_modpack_v2,
            install_modpack_file_v2,
            install_modpack_host_file_v2,
            install_curseforge_modpack_v2,
            check_network_v2,
            storage::workspace_v2,
        ])
        .build()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn validate_server_id(server_id: &str) -> anyhow::Result<()> {
    let suffix = server_id
        .strip_prefix("local-")
        .context("invalid local server id")?;
    ensure!(
        !suffix.is_empty()
            && suffix
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "invalid local server id"
    );
    Ok(())
}

async fn servers_root() -> anyhow::Result<PathBuf> {
    let state = theseus::State::get().await?;
    let root = state.directories.config_dir.join("local-servers");
    let legacy = state.directories.config_dir.join("local-server");
    if legacy.is_dir() && legacy.join("noctrinth-server.json").is_file() {
        fs::create_dir_all(&root).await?;
        let migrated_id = format!("local-{}", uuid::Uuid::new_v4());
        let target = root.join(&migrated_id);
        if fs::rename(&legacy, &target).await.is_ok()
            && let Ok(Some(mut cfg)) = read_config(&target).await
        {
            if cfg.id.is_empty() {
                cfg.id = migrated_id;
            }
            if cfg.created_at == 0 {
                cfg.created_at = now_secs();
            }
            let _ = storage::replace_file(
                &target.join("noctrinth-server.json"),
                &serde_json::to_vec_pretty(&cfg).unwrap_or_default(),
            );
        }
    }
    Ok(root)
}

pub async fn server_directory(server_id: &str) -> anyhow::Result<PathBuf> {
    validate_server_id(server_id)?;
    let dir = servers_root().await?.join(server_id);
    ensure!(dir.is_dir(), "local server not found");
    Ok(dir)
}

pub async fn read_config(directory: &Path) -> anyhow::Result<Option<ServerConfig>> {
    match fs::read(directory.join("noctrinth-server.json")).await {
        Ok(data) => {
            let mut config: ServerConfig = serde_json::from_slice(&data)?;
            if config.id.is_empty()
                && let Some(dir_name) = directory.file_name()
            {
                config.id = dir_name.to_string_lossy().into_owned();
            }
            Ok(Some(config))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

async fn read_console_file(directory: &Path) -> anyhow::Result<String> {
    let mut file = match File::open(directory.join("console.log")).await {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(String::new());
        }
        Err(error) => return Err(error.into()),
    };
    let size = file.metadata().await?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(MAX_LOG_TAIL)))
        .await?;
    let mut data = Vec::new();
    file.take(MAX_LOG_TAIL).read_to_end(&mut data).await?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}

async fn build_summary(
    server_id: &str,
    directory: PathBuf,
    config: ServerConfig,
    max_memory_mib: u64,
    lan_ip: Option<String>,
) -> LocalServerSummary {
    let (
        running,
        starting,
        stopping,
        exit_code,
        uptime_secs,
        players_online,
        players_max,
        online_players,
    ) = {
        let runtimes = runtime::RUNTIMES.lock().await;
        match runtimes.get(server_id) {
            Some(entry) => (
                entry.running,
                entry.starting,
                entry.stopping,
                entry.exit_code,
                entry.uptime_secs(),
                entry.players_online,
                entry.players_max,
                entry.online_players.clone(),
            ),
            None => (false, false, false, None, 0, None, None, Vec::new()),
        }
    };
    let (storage_bytes, total_disk_bytes) = runtime::storage_stats(&directory).await;
    let dir_for_icon = directory.clone();
    let (icon_hash, icon_config) = tokio::task::spawn_blocking(move || {
        storage::read_icon_meta(&dir_for_icon)
    })
    .await
    .unwrap_or((None, None));

    LocalServerSummary {
        id: server_id.to_string(),
        config,
        directory,
        running,
        starting,
        stopping,
        exit_code,
        uptime_secs,
        storage_bytes,
        total_disk_bytes,
        max_memory_mib,
        lan_ip,
        icon_hash,
        icon_config,
        players_online,
        players_max,
        online_players,
    }
}

async fn build_status(server_id: &str, directory: PathBuf) -> anyhow::Result<ServerStatus> {
    let config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    let max_memory_mib = theseus::jre::get_max_memory().await.unwrap_or(0) / 1024;
    let lan_ip = runtime::detect_lan_ip();
    let summary = build_summary(
        server_id,
        directory.clone(),
        config,
        max_memory_mib,
        lan_ip,
    )
    .await;
    let mem_console = {
        let runtimes = runtime::RUNTIMES.lock().await;
        runtimes
            .get(server_id)
            .map(runtime::ServerProcess::console_text)
            .unwrap_or_default()
    };
    let console = if !mem_console.is_empty() {
        mem_console
    } else {
        read_console_file(&directory).await.unwrap_or_default()
    };

    Ok(ServerStatus {
        id: summary.id,
        config: summary.config,
        directory: summary.directory,
        running: summary.running,
        starting: summary.starting,
        stopping: summary.stopping,
        exit_code: summary.exit_code,
        uptime_secs: summary.uptime_secs,
        storage_bytes: summary.storage_bytes,
        total_disk_bytes: summary.total_disk_bytes,
        max_memory_mib: summary.max_memory_mib,
        lan_ip: summary.lan_ip,
        icon_hash: summary.icon_hash,
        icon_config: summary.icon_config,
        players_online: summary.players_online,
        players_max: summary.players_max,
        online_players: summary.online_players,
        console,
    })
}

async fn create_server_internal(settings: CreateServer) -> anyhow::Result<ServerStatus> {
    ensure!(
        settings.accepted_eula,
        "accept the Minecraft EULA to create a server"
    );
    ensure!(settings.port != 0, "select a valid port");
    let max_memory = theseus::jre::get_max_memory().await? / 1024;
    ensure!(
        settings.memory_mib >= 512 && u64::from(settings.memory_mib) <= max_memory,
        "select an available amount of RAM"
    );

    let _setup = SETUP.lock().await;
    let root = servers_root().await?;
    fs::create_dir_all(&root).await?;

    let server_id = format!("local-{}", uuid::Uuid::new_v4());
    let directory = root.join(&server_id);
    let staging = tempfile::Builder::new()
        .prefix(".local-server-")
        .tempdir_in(&root)?;

    let java_major =
        loaders::install_vanilla(staging.path(), &settings.version).await?;
    let loader_version = loaders::install_loader(
        staging.path(),
        settings.loader,
        &settings.version,
        None,
    )
    .await?;

    let name = settings
        .name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| format!("Local Server ({})", settings.version));

    let config = ServerConfig {
        id: server_id.clone(),
        name,
        version: settings.version,
        java_major,
        java_path: None,
        memory_mib: settings.memory_mib,
        port: settings.port,
        allow_network: settings.allow_network,
        loader: settings.loader,
        loader_version,
        startup_args: Vec::new(),
        created_at: now_secs(),
        intro_completed: true,
        auto_restart_on_crash: false,
        update_channel: "release".to_string(),
        modpack_project_id: None,
        modpack_version_id: None,
        modpack_name: None,
        modpack_source: None,
        modpack_filename: None,
        modpack_cf_slug: None,
        modpack_cf_project_id: None,
        modpack_cf_file_id: None,
        upnp_enabled: false,
        backup_options: BackupOptions::default(),
    };

    fs::write(
        staging.path().join("server.properties"),
        storage::default_server_properties(&config),
    )
    .await?;
    fs::write(staging.path().join("eula.txt"), "eula=true\n").await?;
    fs::write(
        staging.path().join("noctrinth-server.json"),
        serde_json::to_vec_pretty(&config)?,
    )
    .await?;
    fs::rename(staging.path(), &directory).await?;

    build_status(&server_id, directory).await
}

#[tauri::command]
pub async fn versions() -> Result<Vec<String>> {
    Ok(loaders::manifest(&loaders::client()?)
        .await?
        .versions
        .into_iter()
        .map(|version| version.id)
        .collect())
}

#[tauri::command]
pub async fn list_servers() -> Result<Vec<LocalServerSummary>> {
    let root = servers_root().await?;
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let max_memory_mib = theseus::jre::get_max_memory().await.unwrap_or(0) / 1024;
    let lan_ip = runtime::detect_lan_ip();
    let mut list = Vec::new();
    let mut entries = fs::read_dir(&root).await?;
    while let Some(entry) = entries.next_entry().await? {
        let id = entry.file_name().to_string_lossy().into_owned();
        if !id.starts_with("local-") {
            continue;
        }
        let path = entry.path();
        if let Ok(Some(config)) = read_config(&path).await {
            list.push(
                build_summary(&id, path, config, max_memory_mib, lan_ip.clone())
                    .await,
            );
        }
    }
    list.sort_by(|a, b| b.config.created_at.cmp(&a.config.created_at));
    Ok(list)
}

#[tauri::command]
pub async fn get_server(server_id: String) -> Result<ServerStatus> {
    let directory = server_directory(&server_id).await?;
    Ok(build_status(&server_id, directory).await?)
}

async fn next_available_port(root: &Path) -> u16 {
    let mut used = HashSet::new();
    if let Ok(mut entries) = fs::read_dir(root).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            if let Ok(Some(cfg)) = read_config(&entry.path()).await {
                used.insert(cfg.port);
            }
        }
    }
    for port in 25565u16..=26565u16 {
        if !used.contains(&port) {
            return port;
        }
    }
    25565
}

#[tauri::command]
pub async fn create_server_shell(name: Option<String>) -> Result<ServerStatus> {
    let _setup = SETUP.lock().await;
    let root = servers_root().await?;
    fs::create_dir_all(&root).await?;

    let server_id = format!("local-{}", uuid::Uuid::new_v4());
    let directory = root.join(&server_id);
    fs::create_dir_all(&directory).await?;

    let port = next_available_port(&root).await;
    let server_name = name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "Local Minecraft Server".to_string());

    let config = ServerConfig {
        id: server_id.clone(),
        name: server_name,
        version: String::new(),
        java_major: 21,
        java_path: None,
        memory_mib: 2048,
        port,
        allow_network: true,
        loader: Loader::Vanilla,
        loader_version: None,
        startup_args: Vec::new(),
        created_at: now_secs(),
        intro_completed: false,
        auto_restart_on_crash: false,
        update_channel: "release".to_string(),
        modpack_project_id: None,
        modpack_version_id: None,
        modpack_name: None,
        modpack_source: None,
        modpack_filename: None,
        modpack_cf_slug: None,
        modpack_cf_project_id: None,
        modpack_cf_file_id: None,
        upnp_enabled: false,
        backup_options: BackupOptions::default(),
    };

    fs::write(
        directory.join("server.properties"),
        storage::default_server_properties(&config),
    )
    .await?;
    fs::write(directory.join("eula.txt"), "eula=true\n").await?;
    fs::write(
        directory.join("noctrinth-server.json"),
        serde_json::to_vec_pretty(&config)?,
    )
    .await?;

    Ok(build_status(&server_id, directory).await?)
}

#[tauri::command]
pub async fn create_server_v2(settings: CreateServer) -> Result<ServerStatus> {
    Ok(create_server_internal(settings).await?)
}

#[tauri::command]
pub async fn delete_server<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
) -> Result<()> {
    let directory = server_directory(&server_id).await?;
    runtime::kill_and_wait(&app, &server_id).await?;
    let mut last_err = None;
    for _ in 0..6 {
        match fs::remove_dir_all(&directory).await {
            Ok(()) => {
                last_err = None;
                break;
            }
            Err(error) => {
                last_err = Some(error);
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        }
    }
    if let Some(error) = last_err {
        return Err(anyhow::Error::from(error).into());
    }
    Ok(())
}

#[tauri::command]
pub async fn update_server_meta(
    server_id: String,
    patch: ServerMetaPatch,
) -> Result<ServerConfig> {
    let directory = server_directory(&server_id).await?;
    let mut config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    if let Some(name) = patch.name {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            config.name = trimmed.to_string();
        }
    }
    if let Some(intro_completed) = patch.intro_completed {
        config.intro_completed = intro_completed;
    }
    if let Some(startup_args) = patch.startup_args {
        config.startup_args = startup_args;
    }
    if let Some(memory_mib) = patch.memory_mib {
        let max_memory = theseus::jre::get_max_memory().await? / 1024;
        if memory_mib < 512 || u64::from(memory_mib) > max_memory {
            return Err(anyhow::anyhow!("select an available amount of RAM").into());
        }
        config.memory_mib = memory_mib;
    }
    let mut sync_network_props = false;
    if let Some(port) = patch.port {
        if port == 0 {
            return Err(anyhow::anyhow!("select a valid port").into());
        }
        config.port = port;
        sync_network_props = true;
    }
    if let Some(allow_network) = patch.allow_network {
        config.allow_network = allow_network;
        sync_network_props = true;
    }
    if let Some(java_major) = patch.java_major
        && (8..=30).contains(&java_major)
    {
        config.java_major = java_major;
    }
    if let Some(java_path) = patch.java_path {
        let trimmed = java_path.trim();
        config.java_path = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
    }
    if let Some(auto_restart) = patch.auto_restart_on_crash {
        config.auto_restart_on_crash = auto_restart;
    }
    if let Some(channel) = patch.update_channel
        && matches!(channel.as_str(), "release" | "beta" | "alpha")
    {
        config.update_channel = channel;
    }
    if patch.clear_modpack == Some(true) {
        config.modpack_project_id = None;
        config.modpack_version_id = None;
        config.modpack_name = None;
        config.modpack_source = None;
        config.modpack_filename = None;
        config.modpack_cf_slug = None;
        config.modpack_cf_project_id = None;
        config.modpack_cf_file_id = None;
        storage::clear_modpack_manifest(&directory);
    }
    if let Some(upnp_enabled) = patch.upnp_enabled {
        config.upnp_enabled = upnp_enabled;
    }
    if let Some(bp) = patch.backup_options {
        if let Some(auto_slots) = bp.split_automatic {
            config.backup_options.split_automatic = auto_slots;
        }
        if let Some(manual_slots) = bp.split_manual {
            config.backup_options.split_manual = manual_slots;
        }
        if let Some(hours) = bp.interval_hours {
            config.backup_options.interval_hours = hours;
        }
    }
    if sync_network_props {
        let mut updates = std::collections::BTreeMap::new();
        let address = if config.allow_network { "" } else { "127.0.0.1" };
        updates.insert("server-ip".to_string(), address.to_string());
        updates.insert("server-port".to_string(), config.port.to_string());
        let _ = storage::write_properties_pub(&directory, &updates);
    }
    storage::replace_file(
        &directory.join("noctrinth-server.json"),
        &serde_json::to_vec_pretty(&config)?,
    )?;
    Ok(config)
}

#[tauri::command]
pub async fn power<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    action: String,
) -> Result<()> {
    let directory = server_directory(&server_id).await?;
    let config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    match action.to_lowercase().as_str() {
        "start" => {
            runtime::start_server(app, server_id, directory, config).await?;
        }
        "stop" => {
            runtime::stop_server(&app, &server_id).await?;
        }
        "kill" => {
            runtime::kill_server(&app, &server_id).await?;
        }
        "restart" => {
            if runtime::is_running(&server_id).await {
                runtime::stop_server(&app, &server_id).await?;
                for _ in 0..75 {
                    if !runtime::is_running(&server_id).await {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
                if runtime::is_running(&server_id).await {
                    runtime::kill_and_wait(&app, &server_id).await?;
                }
            }
            runtime::start_server(app, server_id, directory, config).await?;
        }
        _ => return Err(anyhow::anyhow!("unknown power action: {action}").into()),
    }
    Ok(())
}

#[tauri::command]
pub async fn send_command_v2(server_id: String, text: String) -> Result<()> {
    Ok(runtime::send_command(&server_id, &text).await?)
}

#[tauri::command]
pub async fn clear_console(server_id: String) -> Result<()> {
    let directory = server_directory(&server_id).await?;
    {
        let mut runtimes = runtime::RUNTIMES.lock().await;
        if let Some(entry) = runtimes.get_mut(&server_id) {
            entry.console_lines.clear();
        }
    }
    let _ = fs::write(directory.join("console.log"), b"").await;
    Ok(())
}

#[tauri::command]
pub async fn change_loader_v2<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    loader: Loader,
    game_version: Option<String>,
    loader_version: Option<String>,
    soft_override: Option<bool>,
) -> Result<ServerConfig> {
    if runtime::is_running(&server_id).await {
        return Err(
            anyhow::anyhow!("stop the server before changing its loader").into(),
        );
    }
    let directory = server_directory(&server_id).await?;
    let mut config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    let target_game = game_version.unwrap_or_else(|| config.version.clone());
    let soft = soft_override.unwrap_or(true);

    let loading_bar = theseus::init_loading(
        theseus::LoadingBarType::MinecraftDownload {
            instance_id: server_id.clone(),
            instance_name: config.name.clone(),
        },
        100.0,
        &format!("Installing Minecraft {target_game}"),
    )
    .await
    .ok();

    let mut last_percent = 0.0f64;
    let mut advance_bar = |target_percent: f64, msg: &str| {
        let clamped = target_percent.clamp(last_percent, 100.0);
        let delta = clamped - last_percent;
        if delta >= 0.5 || clamped >= 100.0 {
            if let Some(bar) = &loading_bar {
                let _ = theseus::emit_loading(bar, delta, Some(msg));
            }
            last_percent = clamped;
            runtime::emit_ws(
                &app,
                &server_id,
                serde_json::json!({
                    "event": "install-progress",
                    "items": [{
                        "world_id": "local-world",
                        "id": "local-platform-install",
                        "key": {
                            "type": "platform",
                            "platform": loader,
                            "platform_version": loader_version.as_deref().unwrap_or(""),
                            "game_version": target_game,
                        },
                        "progress": clamped.min(99.0),
                        "error": null,
                    }]
                }),
            );
        }
    };

    if !soft {
        advance_bar(1.0, "Resetting server files...");
        loaders::reset_server_directory(&directory).await?;
        fs::write(
            directory.join("server.properties"),
            storage::default_server_properties(&config),
        )
        .await?;
        fs::write(directory.join("eula.txt"), "eula=true\n").await?;
    } else if loader != config.loader {
        loaders::cleanup_old_loader_artifacts(&directory, loader).await;
    }

    advance_bar(2.0, &format!("Downloading Minecraft {target_game}..."));
    if !soft || target_game != config.version || !directory.join("server.jar").is_file() {
        let game_msg = format!("Downloading Minecraft {target_game}...");
        config.java_major = loaders::install_vanilla_with_progress(
            &directory,
            &target_game,
            |frac| advance_bar(2.0 + frac * 53.0, &game_msg),
        )
        .await?;
        config.version = target_game.clone();
    } else {
        advance_bar(55.0, "Installing server loader...");
    }
    let resolved_loader_version = loaders::install_loader_with_progress(
        &directory,
        loader,
        &config.version,
        loader_version.as_deref(),
        |frac| advance_bar(55.0 + frac * 40.0, "Installing server loader..."),
    )
    .await?;
    advance_bar(98.0, "Finalizing server configuration...");
    config.loader = loader;
    config.loader_version = resolved_loader_version;
    config.modpack_project_id = None;
    config.modpack_version_id = None;
    config.modpack_name = None;
    config.modpack_source = None;
    config.modpack_filename = None;
    config.modpack_cf_slug = None;
    config.modpack_cf_project_id = None;
    config.modpack_cf_file_id = None;
    storage::clear_modpack_manifest(&directory);
    config.intro_completed = true;
    storage::replace_file(
        &directory.join("noctrinth-server.json"),
        &serde_json::to_vec_pretty(&config)?,
    )?;
    if let Some(bar) = &loading_bar {
        let _ = theseus::emit_loading(bar, (100.0 - last_percent).max(0.0), Some("Server ready"));
    }
    Ok(config)
}

#[tauri::command]
pub async fn install_modpack_v2<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    mrpack_url: String,
    project_id: Option<String>,
    version_id: Option<String>,
    soft_override: Option<bool>,
) -> Result<ServerConfig> {
    if runtime::is_running(&server_id).await {
        return Err(
            anyhow::anyhow!("stop the server before installing a modpack").into(),
        );
    }
    let directory = server_directory(&server_id).await?;
    let mut config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    let soft = soft_override.unwrap_or(true);
    let previous_manifest = storage::read_modpack_manifest(&directory);

    if !soft {
        loaders::reset_server_directory(&directory).await?;
        fs::write(
            directory.join("server.properties"),
            storage::default_server_properties(&config),
        )
        .await?;
        fs::write(directory.join("eula.txt"), "eula=true\n").await?;
    }

    let loading_bar = theseus::init_loading(
        theseus::LoadingBarType::MinecraftDownload {
            instance_id: server_id.clone(),
            instance_name: config.name.clone(),
        },
        100.0,
        "Installing modpack...",
    )
    .await
    .ok();

    let mut last_percent = 0.0f64;
    let info = loaders::install_mrpack(&directory, &mrpack_url, |frac, msg| {
        let target = (frac * 100.0).clamp(last_percent, 100.0);
        let delta = target - last_percent;
        if delta >= 0.5 || target >= 100.0 {
            if let Some(bar) = &loading_bar {
                let _ = theseus::emit_loading(bar, delta, Some(msg));
            }
            last_percent = target;
            runtime::emit_ws(
                &app,
                &server_id,
                serde_json::json!({
                    "event": "install-progress",
                    "items": [{
                        "world_id": "local-world",
                        "id": "local-modpack-install",
                        "key": {
                            "type": "modrinth_modpack",
                            "project_id": project_id.as_deref().unwrap_or(""),
                            "version_id": version_id.as_deref().unwrap_or(""),
                        },
                        "progress": target.min(99.0),
                        "error": null,
                    }]
                }),
            );
        }
    })
    .await?;

    if !info.failed_files.is_empty() {
        tracing::warn!(
            server_id = %server_id,
            count = info.failed_files.len(),
            "Some modpack files failed to download: {:?}",
            info.failed_files
        );
    }
    if soft && !previous_manifest.files.is_empty() {
        let next_set: HashSet<String> = info.installed_files.iter().cloned().collect();
        loaders::remove_stale_modpack_files(&directory, &previous_manifest.files, &next_set).await;
    }
    let _ = storage::save_modpack_manifest(&directory, &info.installed_files);

    if let Some(ref pack_name) = info.name
        && !pack_name.trim().is_empty()
        && config.name == "Local Minecraft Server"
    {
        config.name = pack_name.clone();
    }
    config.version = info.game_version;
    config.loader = info.loader;
    config.loader_version = info.loader_version;
    config.java_major = info.java_major;
    config.modpack_project_id = project_id.filter(|id| !id.trim().is_empty());
    config.modpack_version_id = version_id.filter(|id| !id.trim().is_empty());
    config.modpack_name = info.name;
    config.modpack_source = Some("modrinth".to_string());
    config.modpack_filename = None;
    config.modpack_cf_slug = None;
    config.modpack_cf_project_id = None;
    config.modpack_cf_file_id = None;
    config.intro_completed = true;
    storage::replace_file(
        &directory.join("noctrinth-server.json"),
        &serde_json::to_vec_pretty(&config)?,
    )?;
    if let Some(bar) = &loading_bar {
        let _ = theseus::emit_loading(bar, (100.0 - last_percent).max(0.0), Some("Modpack ready"));
    }
    Ok(config)
}

async fn finish_local_mrpack_install<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server_id: &str,
    directory: &Path,
    mut config: ServerConfig,
    mrpack_bytes: Vec<u8>,
    filename: Option<String>,
    soft: bool,
) -> anyhow::Result<ServerConfig> {
    let previous_manifest = storage::read_modpack_manifest(directory);

    if !soft {
        loaders::reset_server_directory(directory).await?;
        fs::write(
            directory.join("server.properties"),
            storage::default_server_properties(&config),
        )
        .await?;
        fs::write(directory.join("eula.txt"), "eula=true\n").await?;
    }

    let loading_bar = theseus::init_loading(
        theseus::LoadingBarType::MinecraftDownload {
            instance_id: server_id.to_string(),
            instance_name: config.name.clone(),
        },
        100.0,
        "Installing modpack...",
    )
    .await
    .ok();

    let display_filename = filename.clone().unwrap_or_else(|| "modpack.mrpack".to_string());
    let mut last_percent = 0.0f64;
    let info = loaders::install_mrpack_bytes(directory, mrpack_bytes, |frac, msg| {
        let target = (frac * 100.0).clamp(last_percent, 100.0);
        let delta = target - last_percent;
        if delta >= 0.5 || target >= 100.0 {
            if let Some(bar) = &loading_bar {
                let _ = theseus::emit_loading(bar, delta, Some(msg));
            }
            last_percent = target;
            runtime::emit_ws(
                app,
                server_id,
                serde_json::json!({
                    "event": "install-progress",
                    "items": [{
                        "world_id": "local-world",
                        "id": "local-modpack-install",
                        "key": {
                            "type": "local_modpack",
                            "filename": display_filename,
                        },
                        "progress": target.min(99.0),
                        "error": null,
                    }]
                }),
            );
        }
    })
    .await?;

    if !info.failed_files.is_empty() {
        tracing::warn!(
            server_id = %server_id,
            count = info.failed_files.len(),
            "Some modpack files failed to download: {:?}",
            info.failed_files
        );
    }
    if soft && !previous_manifest.files.is_empty() {
        let next_set: HashSet<String> = info.installed_files.iter().cloned().collect();
        loaders::remove_stale_modpack_files(directory, &previous_manifest.files, &next_set).await;
    }
    let _ = storage::save_modpack_manifest(directory, &info.installed_files);

    if let Some(ref pack_name) = info.name
        && !pack_name.trim().is_empty()
        && config.name == "Local Minecraft Server"
    {
        config.name = pack_name.clone();
    }
    config.version = info.game_version;
    config.loader = info.loader;
    config.loader_version = info.loader_version;
    config.java_major = info.java_major;
    config.modpack_project_id = None;
    config.modpack_version_id = None;
    config.modpack_name = info.name.or_else(|| filename.clone());
    config.modpack_source = Some("local_file".to_string());
    config.modpack_filename = filename;
    config.modpack_cf_slug = None;
    config.modpack_cf_project_id = None;
    config.modpack_cf_file_id = None;
    config.intro_completed = true;
    storage::replace_file(
        &directory.join("noctrinth-server.json"),
        &serde_json::to_vec_pretty(&config)?,
    )?;
    if let Some(bar) = &loading_bar {
        let _ = theseus::emit_loading(bar, (100.0 - last_percent).max(0.0), Some("Modpack ready"));
    }
    Ok(config)
}

#[tauri::command]
pub async fn install_modpack_file_v2<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    relative_path: String,
    filename: Option<String>,
    soft_override: Option<bool>,
) -> Result<ServerConfig> {
    if runtime::is_running(&server_id).await {
        return Err(
            anyhow::anyhow!("stop the server before installing a modpack").into(),
        );
    }
    let directory = server_directory(&server_id).await?;
    let config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;

    let vpath = format!("/{}", relative_path.trim_start_matches('/'));
    let file_path = storage::resolve(&directory, &vpath, false)?;
    let mrpack_bytes = fs::read(&file_path)
        .await
        .context("uploaded .mrpack file not found")?;
    let _ = fs::remove_file(&file_path).await;

    Ok(finish_local_mrpack_install(
        &app,
        &server_id,
        &directory,
        config,
        mrpack_bytes,
        filename,
        soft_override.unwrap_or(true),
    )
    .await?)
}

#[tauri::command]
pub async fn install_modpack_host_file_v2<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    host_path: String,
    soft_override: Option<bool>,
) -> Result<ServerConfig> {
    if runtime::is_running(&server_id).await {
        return Err(
            anyhow::anyhow!("stop the server before installing a modpack").into(),
        );
    }
    let directory = server_directory(&server_id).await?;
    let config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    let path = PathBuf::from(&host_path);
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let mrpack_bytes = fs::read(&path)
        .await
        .context("selected .mrpack file could not be read")?;

    Ok(finish_local_mrpack_install(
        &app,
        &server_id,
        &directory,
        config,
        mrpack_bytes,
        filename,
        soft_override.unwrap_or(true),
    )
    .await?)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn install_curseforge_modpack_v2<R: tauri::Runtime>(
    app: AppHandle<R>,
    server_id: String,
    player_pack_path: Option<String>,
    server_pack_path: Option<String>,
    cf_project_id: Option<u64>,
    cf_file_id: Option<u64>,
    cf_slug: Option<String>,
    filename: Option<String>,
    soft_override: Option<bool>,
) -> Result<ServerConfig> {
    if runtime::is_running(&server_id).await {
        return Err(
            anyhow::anyhow!("stop the server before installing a modpack").into(),
        );
    }
    let directory = server_directory(&server_id).await?;
    let mut config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    let soft = soft_override.unwrap_or(true);
    let previous_manifest = storage::read_modpack_manifest(&directory);

    let mut player_bytes = if let Some(ref rel) = player_pack_path {
        let vpath = format!("/{}", rel.trim_start_matches('/'));
        let file_path = storage::resolve(&directory, &vpath, false)?;
        let bytes = fs::read(&file_path).await?;
        let _ = fs::remove_file(&file_path).await;
        Some(bytes)
    } else {
        None
    };

    let server_bytes = if let Some(ref rel) = server_pack_path {
        let vpath = format!("/{}", rel.trim_start_matches('/'));
        let file_path = storage::resolve(&directory, &vpath, false)?;
        let bytes = fs::read(&file_path).await?;
        let _ = fs::remove_file(&file_path).await;
        Some(bytes)
    } else {
        None
    };

    if player_bytes.is_none()
        && let (Some(pid), Some(fid)) = (cf_project_id, cf_file_id)
    {
        let ver = theseus::curseforge_browse::get_version(
            &format!("cf-{pid}"),
            &fid.to_string(),
        )
        .await?;
        if !ver.file.launcher_download {
            return Err(anyhow::anyhow!(
                "This CurseForge modpack disables third-party downloads. Upload the modpack ZIP file manually."
            )
            .into());
        }
        let url = format!(
            "https://edge.forgecdn.net/files/{}/{}/{}",
            fid / 1000,
            fid % 1000,
            urlencoding::encode(&ver.file.file_name)
        );
        let http = loaders::client()?;
        let (bytes, _, _) = loaders::download(&http, &url, loaders::MAX_MRPACK, None).await?;
        player_bytes = Some(bytes);
    }

    if !soft {
        loaders::reset_server_directory(&directory).await?;
        fs::write(
            directory.join("server.properties"),
            storage::default_server_properties(&config),
        )
        .await?;
        fs::write(directory.join("eula.txt"), "eula=true\n").await?;
    }

    let loading_bar = theseus::init_loading(
        theseus::LoadingBarType::MinecraftDownload {
            instance_id: server_id.clone(),
            instance_name: config.name.clone(),
        },
        100.0,
        "Installing CurseForge modpack...",
    )
    .await
    .ok();

    let display_filename = filename
        .clone()
        .unwrap_or_else(|| "curseforge-modpack.zip".to_string());
    let mut last_percent = 0.0f64;
    let info = loaders::install_curseforge_pack_bytes(
        &directory,
        player_bytes,
        server_bytes,
        |frac, msg| {
            let target = (frac * 100.0).clamp(last_percent, 100.0);
            let delta = target - last_percent;
            if delta >= 0.5 || target >= 100.0 {
                if let Some(bar) = &loading_bar {
                    let _ = theseus::emit_loading(bar, delta, Some(msg));
                }
                last_percent = target;
                runtime::emit_ws(
                    &app,
                    &server_id,
                    serde_json::json!({
                        "event": "install-progress",
                        "items": [{
                            "world_id": "local-world",
                            "id": "local-cf-modpack-install",
                            "key": {
                                "type": "curse_forge_modpack",
                                "filename": display_filename,
                            },
                            "progress": target.min(99.0),
                            "error": null,
                        }]
                    }),
                );
            }
        },
    )
    .await?;

    if !info.failed_files.is_empty() {
        tracing::warn!(
            server_id = %server_id,
            count = info.failed_files.len(),
            "Some modpack files failed to download: {:?}",
            info.failed_files
        );
    }
    if soft && !previous_manifest.files.is_empty() {
        let next_set: HashSet<String> = info.installed_files.iter().cloned().collect();
        loaders::remove_stale_modpack_files(&directory, &previous_manifest.files, &next_set).await;
    }
    let _ = storage::save_modpack_manifest(&directory, &info.installed_files);

    if let Some(ref pack_name) = info.name
        && !pack_name.trim().is_empty()
        && config.name == "Local Minecraft Server"
    {
        config.name = pack_name.clone();
    }
    config.version = info.game_version;
    config.loader = info.loader;
    config.loader_version = info.loader_version;
    config.java_major = info.java_major;
    config.modpack_project_id = None;
    config.modpack_version_id = None;
    config.modpack_name = info.name.or_else(|| filename.clone());
    config.modpack_source = Some("curseforge".to_string());
    config.modpack_filename = filename;
    config.modpack_cf_slug = cf_slug;
    config.modpack_cf_project_id = cf_project_id;
    config.modpack_cf_file_id = cf_file_id;
    config.intro_completed = true;
    storage::replace_file(
        &directory.join("noctrinth-server.json"),
        &serde_json::to_vec_pretty(&config)?,
    )?;
    if let Some(bar) = &loading_bar {
        let _ = theseus::emit_loading(bar, (100.0 - last_percent).max(0.0), Some("Modpack ready"));
    }
    Ok(config)
}

#[tauri::command]
pub async fn check_network_v2(
    server_id: String,
    try_map: Option<bool>,
) -> Result<NetworkCheckResult> {
    let directory = server_directory(&server_id).await?;
    let config = read_config(&directory)
        .await?
        .context("local server configuration not found")?;
    let running = runtime::is_running(&server_id).await;
    Ok(upnp::check_network(config.port, running, try_map.unwrap_or(false)).await)
}

pub async fn shutdown() {
    runtime::shutdown_all().await;
}
