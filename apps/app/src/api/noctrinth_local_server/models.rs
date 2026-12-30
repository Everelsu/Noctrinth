use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    #[default]
    Vanilla,
    Fabric,
    Quilt,
    Paper,
    Purpur,
    Forge,
    NeoForge,
}

impl Loader {
    pub fn jar_name(self) -> &'static str {
        match self {
            Self::Vanilla => "server.jar",
            Self::Fabric => "fabric-server.jar",
            Self::Quilt => "quilt-server-launch.jar",
            Self::Paper => "paper-server.jar",
            Self::Purpur => "purpur-server.jar",
            Self::Forge => "forge-server.jar",
            Self::NeoForge => "neoforge-server.jar",
        }
    }

    pub fn supports_mods(self) -> bool {
        matches!(self, Self::Fabric | Self::Quilt | Self::Forge | Self::NeoForge)
    }

    pub fn supports_plugins(self) -> bool {
        matches!(self, Self::Paper | Self::Purpur)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOptions {
    #[serde(default)]
    pub split_automatic: u32,
    #[serde(default = "default_manual_backup_slots")]
    pub split_manual: u32,
    #[serde(default = "default_backup_interval_hours")]
    pub interval_hours: u32,
    #[serde(default)]
    pub last_auto_backup_at: Option<u64>,
}

fn default_manual_backup_slots() -> u32 {
    15
}

fn default_backup_interval_hours() -> u32 {
    24
}

impl Default for BackupOptions {
    fn default() -> Self {
        Self {
            split_automatic: 0,
            split_manual: default_manual_backup_slots(),
            interval_hours: default_backup_interval_hours(),
            last_auto_backup_at: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOptionsPatch {
    pub split_automatic: Option<u32>,
    pub split_manual: Option<u32>,
    pub interval_hours: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_server_name")]
    pub name: String,
    pub version: String,
    pub java_major: u32,
    #[serde(default)]
    pub java_path: Option<String>,
    pub memory_mib: u32,
    pub port: u16,
    pub allow_network: bool,
    #[serde(default)]
    pub loader: Loader,
    #[serde(default)]
    pub loader_version: Option<String>,
    #[serde(default)]
    pub startup_args: Vec<String>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub intro_completed: bool,
    #[serde(default)]
    pub auto_restart_on_crash: bool,
    #[serde(default = "default_update_channel")]
    pub update_channel: String,
    #[serde(default)]
    pub modpack_project_id: Option<String>,
    #[serde(default)]
    pub modpack_version_id: Option<String>,
    #[serde(default)]
    pub modpack_name: Option<String>,
    #[serde(default)]
    pub modpack_source: Option<String>,
    #[serde(default)]
    pub modpack_filename: Option<String>,
    #[serde(default)]
    pub modpack_cf_slug: Option<String>,
    #[serde(default)]
    pub modpack_cf_project_id: Option<u64>,
    #[serde(default)]
    pub modpack_cf_file_id: Option<u64>,
    #[serde(default)]
    pub upnp_enabled: bool,
    #[serde(default)]
    pub backup_options: BackupOptions,
}

fn default_server_name() -> String {
    "Local Minecraft Server".to_string()
}

fn default_update_channel() -> String {
    "release".to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateServer {
    pub version: String,
    pub memory_mib: u32,
    pub port: u16,
    pub allow_network: bool,
    pub accepted_eula: bool,
    #[serde(default)]
    pub loader: Loader,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMetaPatch {
    pub name: Option<String>,
    pub intro_completed: Option<bool>,
    pub startup_args: Option<Vec<String>>,
    pub memory_mib: Option<u32>,
    pub port: Option<u16>,
    pub allow_network: Option<bool>,
    pub java_major: Option<u32>,
    pub java_path: Option<String>,
    pub auto_restart_on_crash: Option<bool>,
    pub update_channel: Option<String>,
    pub clear_modpack: Option<bool>,
    pub upnp_enabled: Option<bool>,
    pub backup_options: Option<BackupOptionsPatch>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlinePlayer {
    pub name: String,
    pub uuid: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkCheckResult {
    pub lan_ip: Option<String>,
    pub external_ip: Option<String>,
    pub public_ip: Option<String>,
    pub cgnat_suspected: bool,
    pub upnp_available: bool,
    pub upnp_mapped: bool,
    pub port_available: bool,
    pub message: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub id: String,
    pub config: ServerConfig,
    pub directory: PathBuf,
    pub running: bool,
    pub starting: bool,
    pub stopping: bool,
    pub exit_code: Option<i32>,
    pub uptime_secs: u64,
    pub storage_bytes: u64,
    pub total_disk_bytes: u64,
    pub max_memory_mib: u64,
    pub lan_ip: Option<String>,
    pub icon_hash: Option<String>,
    pub icon_config: Option<Value>,
    pub players_online: Option<i32>,
    pub players_max: Option<i32>,
    pub online_players: Vec<OnlinePlayer>,
    pub console: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalServerSummary {
    pub id: String,
    pub config: ServerConfig,
    pub directory: PathBuf,
    pub running: bool,
    pub starting: bool,
    pub stopping: bool,
    pub exit_code: Option<i32>,
    pub uptime_secs: u64,
    pub storage_bytes: u64,
    pub total_disk_bytes: u64,
    pub max_memory_mib: u64,
    pub lan_ip: Option<String>,
    pub icon_hash: Option<String>,
    pub icon_config: Option<Value>,
    pub players_online: Option<i32>,
    pub players_max: Option<i32>,
    pub online_players: Vec<OnlinePlayer>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WsEventEnvelope {
    pub server_id: String,
    pub payload: Value,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModpackManifest {
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractDryRunResult {
    pub conflicting_files: Vec<String>,
}
