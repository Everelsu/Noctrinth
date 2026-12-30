use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, ensure};
use serde::Deserialize;
use tauri_plugin_http::reqwest::{Client, Url};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::models::Loader;
use super::runtime;
use super::storage;

pub const VERSION_MANIFEST: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const MAX_METADATA: u64 = 8 * 1024 * 1024;
pub const MAX_JAR: u64 = 256 * 1024 * 1024;
pub const MAX_MRPACK: u64 = 512 * 1024 * 1024;
const CONCURRENT_DOWNLOADS: usize = 8;

#[derive(Deserialize)]
pub struct Manifest {
    pub versions: Vec<MinecraftRelease>,
}

#[derive(Deserialize)]
pub struct MinecraftRelease {
    pub id: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionMetadata {
    pub downloads: Downloads,
    pub java_version: Option<JavaRuntime>,
}

#[derive(Deserialize)]
pub struct Downloads {
    pub server: Option<ServerDownload>,
}

#[derive(Deserialize)]
pub struct ServerDownload {
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaRuntime {
    pub major_version: u32,
}

pub fn client() -> anyhow::Result<Client> {
    Ok(Client::builder()
        .user_agent(theseus::launcher_user_agent())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .redirect(tauri_plugin_http::reqwest::redirect::Policy::limited(8))
        .build()?)
}

pub fn is_allowed_download_host(host: Option<&str>) -> bool {
    matches!(
        host,
        Some(
            "piston-meta.mojang.com"
                | "piston-data.mojang.com"
                | "launcher.mojang.com"
                | "launchermeta.mojang.com"
                | "meta.fabricmc.net"
                | "meta.quiltmc.org"
                | "api.papermc.io"
                | "api.purpurmc.org"
                | "cdn.modrinth.com"
                | "cdn-raw.modrinth.com"
                | "maven.minecraftforge.net"
                | "files.minecraftforge.net"
                | "maven.neoforged.net"
                | "meta.modrinth.com"
                | "github.com"
                | "gitlab.com"
                | "objects.githubusercontent.com"
                | "release-assets.githubusercontent.com"
                | "raw.githubusercontent.com"
                | "edge.forgecdn.net"
                | "mediafilez.forgecdn.net"
        )
    )
}

pub async fn download(
    client: &Client,
    url: &str,
    limit: u64,
    file: Option<&mut File>,
) -> anyhow::Result<(Vec<u8>, u64, String)> {
    download_with_progress(client, url, limit, file, |_, _| {}).await
}

pub async fn download_with_progress<F>(
    client: &Client,
    url: &str,
    limit: u64,
    mut file: Option<&mut File>,
    mut on_chunk: F,
) -> anyhow::Result<(Vec<u8>, u64, String)>
where
    F: FnMut(u64, Option<u64>),
{
    let url = Url::parse(url)?;
    ensure!(
        url.scheme() == "https" && is_allowed_download_host(url.host_str()),
        "unexpected Minecraft download host: {:?}",
        url.host_str()
    );
    let mut response = client.get(url).send().await?.error_for_status()?;
    let total = response.content_length();
    let mut data = Vec::new();
    let mut size = 0;
    let mut digest = sha1_smol::Sha1::new();
    while let Some(chunk) = response.chunk().await? {
        size += chunk.len() as u64;
        ensure!(
            size <= limit,
            "Minecraft download exceeds its expected size"
        );
        digest.update(&chunk);
        if let Some(file) = &mut file {
            file.write_all(&chunk).await?;
        } else {
            data.extend_from_slice(&chunk);
        }
        on_chunk(size, total);
    }
    Ok((data, size, digest.digest().to_string()))
}

pub async fn manifest(client: &Client) -> anyhow::Result<Manifest> {
    let (data, _, _) =
        download(client, VERSION_MANIFEST, MAX_METADATA, None).await?;
    Ok(serde_json::from_slice(&data)?)
}

pub async fn reset_server_directory(directory: &Path) -> anyhow::Result<()> {
    let preserved = [
        ".noctrinth-backups",
        "noctrinth-server.json",
        "eula.txt",
        "server-icon.png",
        "server-icon-config.json",
    ];
    let mut entries = tokio::fs::read_dir(directory).await?;
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if preserved.iter().any(|keep| name.eq_ignore_ascii_case(keep)) {
            continue;
        }
        let path = entry.path();
        let meta = tokio::fs::symlink_metadata(&path).await;
        if let Ok(meta) = meta {
            if meta.is_dir() && !meta.file_type().is_symlink() {
                let _ = tokio::fs::remove_dir_all(&path).await;
            } else {
                let _ = tokio::fs::remove_file(&path).await;
            }
        }
    }
    Ok(())
}

pub async fn cleanup_old_loader_artifacts(
    directory: &Path,
    new_loader: Loader,
) {
    let all_jars = [
        (Loader::Fabric, Loader::Fabric.jar_name()),
        (Loader::Quilt, Loader::Quilt.jar_name()),
        (Loader::Paper, Loader::Paper.jar_name()),
        (Loader::Purpur, Loader::Purpur.jar_name()),
    ];
    for (loader, jar) in all_jars {
        if loader != new_loader {
            let _ = tokio::fs::remove_file(directory.join(jar)).await;
        }
    }
    if new_loader != Loader::Forge {
        let _ = tokio::fs::remove_dir_all(
            directory.join("libraries/net/minecraftforge/forge"),
        )
        .await;
        if let Ok(mut entries) = tokio::fs::read_dir(directory).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("forge-") && name.ends_with(".jar") {
                    let _ = tokio::fs::remove_file(entry.path()).await;
                }
            }
        }
    }
    if new_loader != Loader::NeoForge {
        let _ = tokio::fs::remove_dir_all(
            directory.join("libraries/net/neoforged/neoforge"),
        )
        .await;
    }
}

pub async fn remove_stale_modpack_files(
    directory: &Path,
    previous_files: &[String],
    next_files: &HashSet<String>,
) {
    for rel in previous_files {
        let normalized = format!("/{}", rel.trim_start_matches('/'));
        if next_files.contains(&normalized) {
            continue;
        }
        if let Ok(path) = storage::resolve(directory, &normalized, true)
            && path.is_file()
        {
            let _ = tokio::fs::remove_file(&path).await;
        }
        let disabled = format!("{normalized}.disabled");
        if let Ok(path) = storage::resolve(directory, &disabled, true)
            && path.is_file()
        {
            let _ = tokio::fs::remove_file(&path).await;
        }
    }
}

pub async fn install_vanilla(
    directory: &Path,
    game_version: &str,
) -> anyhow::Result<u32> {
    install_vanilla_with_progress(directory, game_version, |_| {}).await
}

pub async fn install_vanilla_with_progress<F>(
    directory: &Path,
    game_version: &str,
    mut on_progress: F,
) -> anyhow::Result<u32>
where
    F: FnMut(f64),
{
    let http = client()?;
    let release = manifest(&http)
        .await?
        .versions
        .into_iter()
        .find(|version| version.id == game_version)
        .context("Minecraft version not found")?;
    let (data, _, sha1) =
        download(&http, &release.url, MAX_METADATA, None).await?;
    ensure!(
        sha1 == release.sha1,
        "Minecraft version metadata checksum mismatch"
    );
    let metadata: VersionMetadata = serde_json::from_slice(&data)?;
    let asset = metadata
        .downloads
        .server
        .context("this Minecraft version has no dedicated server download")?;
    ensure!(
        asset.size > 0 && asset.size <= MAX_JAR,
        "unexpected server download size"
    );

    let mut jar = File::create(directory.join("server.jar")).await?;
    let expected = asset.size;
    let (_, size, sha1) = download_with_progress(
        &http,
        &asset.url,
        asset.size,
        Some(&mut jar),
        |downloaded, total| {
            let denom = total.unwrap_or(expected).max(1) as f64;
            on_progress((downloaded as f64 / denom).clamp(0.0, 1.0));
        },
    )
    .await?;
    ensure!(
        size == asset.size && sha1 == asset.sha1,
        "Minecraft server download checksum mismatch"
    );
    jar.sync_all().await?;
    on_progress(1.0);
    Ok(metadata.java_version.map_or(21, |java| java.major_version))
}

#[derive(Deserialize)]
struct FabricVersion {
    version: String,
    stable: bool,
}

#[derive(Deserialize)]
struct FabricLoader {
    loader: FabricVersion,
}

async fn install_fabric<F>(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
    mut on_progress: F,
) -> anyhow::Result<String>
where
    F: FnMut(f64),
{
    let http = client()?;
    let version = urlencoding::encode(game_version);
    let loader = if let Some(v) = preferred_loader.filter(|v| !v.is_empty()) {
        v.to_string()
    } else {
        let loaders =
            format!("https://meta.fabricmc.net/v2/versions/loader/{version}");
        let (data, _, _) = download(&http, &loaders, MAX_METADATA, None).await?;
        let loaders: Vec<FabricLoader> = serde_json::from_slice(&data)?;
        loaders
            .into_iter()
            .find(|entry| entry.loader.stable)
            .context("no stable Fabric Loader for this Minecraft version")?
            .loader
            .version
    };
    let (data, _, _) = download(
        &http,
        "https://meta.fabricmc.net/v2/versions/installer",
        MAX_METADATA,
        None,
    )
    .await?;
    let installers: Vec<FabricVersion> = serde_json::from_slice(&data)?;
    let installer = installers
        .into_iter()
        .find(|entry| entry.stable)
        .context("no stable Fabric installer is available")?
        .version;
    let jar_url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{version}/{}/{}/server/jar",
        urlencoding::encode(&loader),
        urlencoding::encode(&installer)
    );
    let (data, _, _) =
        download_with_progress(&http, &jar_url, MAX_JAR, None, |downloaded, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                on_progress((downloaded as f64 / t as f64).clamp(0.0, 1.0));
            }
        })
        .await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Fabric server launcher");
    storage::replace_file(&directory.join(Loader::Fabric.jar_name()), &data)?;
    on_progress(1.0);
    Ok(loader)
}

#[derive(Deserialize)]
struct QuiltLoaderEntry {
    loader: QuiltLoaderMeta,
}

#[derive(Deserialize)]
struct QuiltLoaderMeta {
    version: String,
}

async fn install_quilt<F>(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
    mut on_progress: F,
) -> anyhow::Result<String>
where
    F: FnMut(f64),
{
    let http = client()?;
    let version = urlencoding::encode(game_version);
    let loader = if let Some(v) = preferred_loader.filter(|v| !v.is_empty()) {
        v.to_string()
    } else {
        let loaders =
            format!("https://meta.quiltmc.org/v3/versions/loader/{version}");
        let (data, _, _) = download(&http, &loaders, MAX_METADATA, None).await?;
        let loaders: Vec<QuiltLoaderEntry> = serde_json::from_slice(&data)?;
        loaders
            .into_iter()
            .next()
            .context("no Quilt Loader found for this Minecraft version")?
            .loader
            .version
    };
    let jar_url = format!(
        "https://meta.quiltmc.org/v3/versions/loader/{version}/{}/server/jar",
        urlencoding::encode(&loader)
    );
    let (data, _, _) =
        download_with_progress(&http, &jar_url, MAX_JAR, None, |downloaded, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                on_progress((downloaded as f64 / t as f64).clamp(0.0, 1.0));
            }
        })
        .await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Quilt server launcher");
    storage::replace_file(&directory.join(Loader::Quilt.jar_name()), &data)?;
    on_progress(1.0);
    Ok(loader)
}

#[derive(Deserialize)]
struct PaperBuildsResponse {
    builds: Vec<u64>,
}

#[derive(Deserialize)]
struct PaperBuildDetail {
    downloads: PaperBuildDownloads,
}

#[derive(Deserialize)]
struct PaperBuildDownloads {
    application: PaperApplicationDownload,
}

#[derive(Deserialize)]
struct PaperApplicationDownload {
    name: String,
}

async fn install_paper<F>(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
    mut on_progress: F,
) -> anyhow::Result<String>
where
    F: FnMut(f64),
{
    let http = client()?;
    let version = urlencoding::encode(game_version);
    let builds_url = format!(
        "https://api.papermc.io/v2/projects/paper/versions/{version}"
    );
    let (data, _, _) = download(&http, &builds_url, MAX_METADATA, None).await?;
    let builds: PaperBuildsResponse = serde_json::from_slice(&data)?;
    let selected_build = preferred_loader
        .and_then(|raw| raw.trim().strip_prefix("Build ").unwrap_or(raw.trim()).parse::<u64>().ok())
        .filter(|b| builds.builds.contains(b))
        .or_else(|| builds.builds.into_iter().max())
        .context("no Paper builds available for this Minecraft version")?;
    let detail_url = format!(
        "https://api.papermc.io/v2/projects/paper/versions/{version}/builds/{selected_build}"
    );
    let (data, _, _) = download(&http, &detail_url, MAX_METADATA, None).await?;
    let detail: PaperBuildDetail = serde_json::from_slice(&data)?;
    let download_url = format!(
        "https://api.papermc.io/v2/projects/paper/versions/{version}/builds/{selected_build}/downloads/{}",
        urlencoding::encode(&detail.downloads.application.name)
    );
    let (data, _, _) =
        download_with_progress(&http, &download_url, MAX_JAR, None, |downloaded, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                on_progress((downloaded as f64 / t as f64).clamp(0.0, 1.0));
            }
        })
        .await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Paper server jar");
    storage::replace_file(&directory.join(Loader::Paper.jar_name()), &data)?;
    on_progress(1.0);
    Ok(selected_build.to_string())
}

#[derive(Deserialize)]
struct PurpurVersionResponse {
    builds: PurpurBuilds,
}

#[derive(Deserialize)]
struct PurpurBuilds {
    latest: String,
    #[serde(default)]
    all: Vec<String>,
}

async fn install_purpur<F>(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
    mut on_progress: F,
) -> anyhow::Result<String>
where
    F: FnMut(f64),
{
    let http = client()?;
    let version = urlencoding::encode(game_version);
    let info_url = format!("https://api.purpurmc.org/v2/purpur/{version}");
    let (data, _, _) = download(&http, &info_url, MAX_METADATA, None).await?;
    let info: PurpurVersionResponse = serde_json::from_slice(&data)?;
    let build = preferred_loader
        .map(str::trim)
        .filter(|b| !b.is_empty() && (info.builds.all.is_empty() || info.builds.all.iter().any(|x| x == b)))
        .map(str::to_string)
        .unwrap_or(info.builds.latest);
    let download_url = format!(
        "https://api.purpurmc.org/v2/purpur/{version}/{}/download",
        urlencoding::encode(&build)
    );
    let (data, _, _) =
        download_with_progress(&http, &download_url, MAX_JAR, None, |downloaded, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                on_progress((downloaded as f64 / t as f64).clamp(0.0, 1.0));
            }
        })
        .await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Purpur server jar");
    storage::replace_file(&directory.join(Loader::Purpur.jar_name()), &data)?;
    on_progress(1.0);
    Ok(build)
}

#[derive(Deserialize)]
struct ForgePromotions {
    promos: HashMap<String, String>,
}

#[derive(Deserialize)]
struct NeoForgeVersionsResponse {
    versions: Vec<String>,
}

fn installer_java_major(game_version: &str) -> u32 {
    let parts: Vec<u32> = game_version
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    match (parts.first().copied(), parts.get(1).copied(), parts.get(2).copied()) {
        (Some(1), Some(minor), patch) if minor >= 21 || (minor == 20 && patch.unwrap_or(0) >= 5) => 21,
        (Some(1), Some(minor), _) if minor >= 17 => 17,
        (Some(major), _, _) if major >= 26 => 25,
        _ => 17,
    }
}

async fn run_java_installer(
    directory: &Path,
    installer_name: &str,
    game_version: &str,
) -> anyhow::Result<()> {
    let java = runtime::resolve_java(installer_java_major(game_version), None).await?;
    let mut cmd = tokio::process::Command::new(java);
    cmd.current_dir(directory)
        .args(["-jar", installer_name, "--installServer"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let output = cmd.output().await.context("failed to run loader installer")?;
    let _ = tokio::fs::remove_file(directory.join(installer_name)).await;
    let _ = tokio::fs::remove_file(directory.join(format!("{installer_name}.log"))).await;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            stdout.lines().rev().take(5).collect::<Vec<_>>().join("\n")
        };
        anyhow::bail!("loader installer failed: {detail}");
    }
    Ok(())
}

async fn install_forge<F>(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
    mut on_progress: F,
) -> anyhow::Result<String>
where
    F: FnMut(f64),
{
    let http = client()?;
    let forge_ver = if let Some(pref) = preferred_loader.filter(|v| !v.trim().is_empty()) {
        pref.trim()
            .strip_prefix(&format!("{game_version}-"))
            .unwrap_or(pref.trim())
            .to_string()
    } else {
        let (data, _, _) = download(
            &http,
            "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json",
            MAX_METADATA,
            None,
        )
        .await?;
        let promos: ForgePromotions = serde_json::from_slice(&data)?;
        promos
            .promos
            .get(&format!("{game_version}-recommended"))
            .or_else(|| promos.promos.get(&format!("{game_version}-latest")))
            .cloned()
            .context("no Forge version found for this Minecraft version")?
    };

    let full_version = format!("{game_version}-{forge_ver}");
    let url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{full_version}/forge-{full_version}-installer.jar"
    );
    let installer_name = ".noctrinth-forge-installer.jar";
    let (data, _, _) =
        download_with_progress(&http, &url, MAX_JAR, None, |downloaded, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                on_progress((downloaded as f64 / t as f64).clamp(0.0, 1.0) * 0.5);
            }
        })
        .await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Forge installer jar");
    storage::replace_file(&directory.join(installer_name), &data)?;
    on_progress(0.55);
    run_java_installer(directory, installer_name, game_version).await?;
    on_progress(1.0);
    Ok(forge_ver)
}

fn neoforge_prefix_for_mc(game_version: &str) -> Option<String> {
    let stripped = game_version.strip_prefix("1.")?;
    if stripped.contains('.') {
        Some(format!("{stripped}."))
    } else {
        Some(format!("{stripped}.0."))
    }
}

async fn install_neoforge<F>(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
    mut on_progress: F,
) -> anyhow::Result<String>
where
    F: FnMut(f64),
{
    let http = client()?;
    let neoforge_ver = if let Some(pref) = preferred_loader.filter(|v| !v.trim().is_empty()) {
        pref.trim().to_string()
    } else {
        let prefix = neoforge_prefix_for_mc(game_version)
            .context("NeoForge requires Minecraft 1.20.2 or newer")?;
        let (data, _, _) = download(
            &http,
            "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge",
            MAX_METADATA,
            None,
        )
        .await?;
        let resp: NeoForgeVersionsResponse = serde_json::from_slice(&data)?;
        let matching: Vec<&String> = resp
            .versions
            .iter()
            .filter(|v| v.starts_with(&prefix))
            .collect();
        matching
            .iter()
            .rev()
            .find(|v| !v.contains("beta") && !v.contains("alpha"))
            .or_else(|| matching.last())
            .map(|v| (*v).clone())
            .context("no NeoForge version found for this Minecraft version")?
    };

    let url = format!(
        "https://maven.neoforged.net/releases/net/neoforged/neoforge/{neoforge_ver}/neoforge-{neoforge_ver}-installer.jar"
    );
    let installer_name = ".noctrinth-neoforge-installer.jar";
    let (data, _, _) =
        download_with_progress(&http, &url, MAX_JAR, None, |downloaded, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                on_progress((downloaded as f64 / t as f64).clamp(0.0, 1.0) * 0.5);
            }
        })
        .await?;
    ensure!(
        data.starts_with(b"PK\x03\x04"),
        "invalid NeoForge installer jar"
    );
    storage::replace_file(&directory.join(installer_name), &data)?;
    on_progress(0.55);
    run_java_installer(directory, installer_name, game_version).await?;
    on_progress(1.0);
    Ok(neoforge_ver)
}

pub async fn install_loader(
    directory: &Path,
    loader: Loader,
    game_version: &str,
    preferred_loader: Option<&str>,
) -> anyhow::Result<Option<String>> {
    install_loader_with_progress(directory, loader, game_version, preferred_loader, |_| {}).await
}

pub async fn install_loader_with_progress<F>(
    directory: &Path,
    loader: Loader,
    game_version: &str,
    preferred_loader: Option<&str>,
    on_progress: F,
) -> anyhow::Result<Option<String>>
where
    F: FnMut(f64),
{
    match loader {
        Loader::Vanilla => Ok(None),
        Loader::Fabric => {
            Ok(Some(install_fabric(directory, game_version, preferred_loader, on_progress).await?))
        }
        Loader::Quilt => {
            Ok(Some(install_quilt(directory, game_version, preferred_loader, on_progress).await?))
        }
        Loader::Paper => Ok(Some(install_paper(directory, game_version, preferred_loader, on_progress).await?)),
        Loader::Purpur => Ok(Some(install_purpur(directory, game_version, preferred_loader, on_progress).await?)),
        Loader::Forge => {
            Ok(Some(install_forge(directory, game_version, preferred_loader, on_progress).await?))
        }
        Loader::NeoForge => {
            Ok(Some(install_neoforge(directory, game_version, preferred_loader, on_progress).await?))
        }
    }
}

#[derive(Deserialize)]
pub struct MrpackIndex {
    pub name: Option<String>,
    pub files: Vec<MrpackFile>,
    pub dependencies: HashMap<String, String>,
}

#[derive(Deserialize)]
pub struct MrpackFile {
    pub path: String,
    pub hashes: HashMap<String, String>,
    pub env: Option<MrpackEnv>,
    pub downloads: Vec<String>,
}

#[derive(Deserialize)]
pub struct MrpackEnv {
    pub server: Option<String>,
}

pub struct InstalledMrpackInfo {
    pub name: Option<String>,
    pub game_version: String,
    pub loader: Loader,
    pub loader_version: Option<String>,
    pub java_major: u32,
    pub installed_files: Vec<String>,
    pub failed_files: Vec<String>,
}

pub async fn install_mrpack<F>(
    directory: &Path,
    mrpack_url: &str,
    mut on_progress: F,
) -> anyhow::Result<InstalledMrpackInfo>
where
    F: FnMut(f64, &str),
{
    let http = client()?;
    on_progress(0.02, "Downloading modpack archive...");
    let (mrpack_bytes, _, _) =
        download_with_progress(&http, mrpack_url, MAX_MRPACK, None, |downloaded, total| {
            if let Some(t) = total.filter(|&t| t > 0) {
                let frac = (downloaded as f64 / t as f64).clamp(0.0, 1.0);
                on_progress(0.02 + frac * 0.13, "Downloading modpack archive...");
            }
        })
        .await?;

    install_mrpack_bytes(directory, mrpack_bytes, |frac, msg| {
        on_progress(0.15 + frac * 0.85, msg);
    })
    .await
}

pub async fn install_mrpack_bytes<F>(
    directory: &Path,
    mrpack_bytes: Vec<u8>,
    mut on_progress: F,
) -> anyhow::Result<InstalledMrpackInfo>
where
    F: FnMut(f64, &str),
{
    let http = Arc::new(client()?);
    on_progress(0.02, "Reading modpack archive...");
    let (index, overrides) = tokio::task::spawn_blocking(move || -> anyhow::Result<(MrpackIndex, Vec<(String, Vec<u8>)>)> {
        let mut archive = zip::ZipArchive::new(Cursor::new(mrpack_bytes))?;
        let mut index_raw = Vec::new();
        archive
            .by_name("modrinth.index.json")
            .context("modrinth.index.json missing in .mrpack")?
            .read_to_end(&mut index_raw)?;
        let index: MrpackIndex = serde_json::from_slice(&index_raw)?;

        let mut override_files = Vec::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let normalized = enclosed.to_string_lossy().replace('\\', "/");
            let rel = normalized
                .strip_prefix("server-overrides/")
                .or_else(|| normalized.strip_prefix("overrides/"));
            if let Some(rel) = rel.filter(|r| !r.is_empty()) {
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf)?;
                override_files.push((rel.to_string(), buf));
            }
        }
        Ok((index, override_files))
    })
    .await??;

    let game_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .context("modpack is missing minecraft version dependency")?;

    let (loader, preferred_loader_version) = if let Some(v) = index.dependencies.get("fabric-loader")
    {
        (Loader::Fabric, Some(v.as_str()))
    } else if let Some(v) = index.dependencies.get("quilt-loader") {
        (Loader::Quilt, Some(v.as_str()))
    } else if let Some(v) = index.dependencies.get("forge") {
        (Loader::Forge, Some(v.as_str()))
    } else if let Some(v) = index.dependencies.get("neoforge") {
        (Loader::NeoForge, Some(v.as_str()))
    } else if index.dependencies.contains_key("paper") {
        (Loader::Paper, None)
    } else if index.dependencies.contains_key("purpur") {
        (Loader::Purpur, None)
    } else {
        (Loader::Vanilla, None)
    };

    on_progress(0.16, &format!("Downloading Minecraft {game_version}..."));
    let java_major = install_vanilla_with_progress(directory, &game_version, |frac| {
        on_progress(0.16 + frac * 0.24, &format!("Downloading Minecraft {game_version}..."));
    })
    .await?;

    on_progress(0.42, "Installing modloader...");
    cleanup_old_loader_artifacts(directory, loader).await;
    let loader_version = install_loader_with_progress(
        directory,
        loader,
        &game_version,
        preferred_loader_version,
        |frac| {
            on_progress(0.42 + frac * 0.13, "Installing modloader...");
        },
    )
    .await?;

    let server_files: Vec<(String, Vec<String>, Option<String>)> = index
        .files
        .iter()
        .filter(|file| {
            file.env
                .as_ref()
                .and_then(|env| env.server.as_deref())
                != Some("unsupported")
        })
        .map(|file| {
            let normalized = file.path.replace('\\', "/");
            let vpath = format!("/{}", normalized.trim_start_matches('/'));
            let mut urls = file.downloads.clone();
            urls.sort_by_key(|u| !u.starts_with("https://cdn.modrinth.com/"));
            let expected_sha1 = file
                .hashes
                .get("sha1")
                .filter(|h| !h.is_empty())
                .cloned();
            (vpath, urls, expected_sha1)
        })
        .collect();

    let total_files = server_files.len().max(1);
    let semaphore = Arc::new(Semaphore::new(CONCURRENT_DOWNLOADS));
    let mut join_set = JoinSet::new();
    let dir_arc = Arc::new(directory.to_path_buf());

    for (vpath, urls, expected_sha1) in server_files {
        let http = Arc::clone(&http);
        let sem = Arc::clone(&semaphore);
        let dir = Arc::clone(&dir_arc);
        join_set.spawn(async move {
            let _permit = sem.acquire_owned().await.ok()?;
            let target = match storage::resolve(&dir, &vpath, true) {
                Ok(t) => t,
                Err(_) => return Some((vpath, false)),
            };
            if let Some(ref expected) = expected_sha1
                && target.is_file()
                && let Ok(existing) = tokio::fs::read(&target).await
                && sha1_smol::Sha1::from(&existing).digest().to_string() == *expected
            {
                return Some((vpath, true));
            }
            for url in urls {
                if let Ok((bytes, _, sha1)) = download(&http, &url, MAX_JAR, None).await {
                    if let Some(ref expected) = expected_sha1
                        && sha1 != *expected
                    {
                        continue;
                    }
                    let target_clone = target.clone();
                    if tokio::task::spawn_blocking(move || storage::replace_file(&target_clone, &bytes))
                        .await
                        .ok()
                        .and_then(|r| r.ok())
                        .is_some()
                    {
                        return Some((vpath, true));
                    }
                }
            }
            Some((vpath, false))
        });
    }

    let mut installed_files = Vec::new();
    let mut failed_files = Vec::new();
    let mut done = 0usize;
    while let Some(res) = join_set.join_next().await {
        done += 1;
        let frac = 0.55 + (done as f64 / total_files as f64) * 0.35;
        on_progress(
            frac,
            &format!("Downloading mods ({done}/{total_files})..."),
        );
        if let Ok(Some((vpath, ok))) = res {
            if ok {
                installed_files.push(vpath);
            } else {
                failed_files.push(vpath);
            }
        }
    }

    on_progress(0.92, "Extracting modpack overrides...");
    let dir_owned = directory.to_path_buf();
    let override_vpaths = tokio::task::spawn_blocking(move || {
        let mut written = Vec::new();
        for (rel, data) in overrides {
            let vpath = format!("/{}", rel.trim_start_matches('/'));
            if let Ok(target) = storage::resolve(&dir_owned, &vpath, true)
                && storage::replace_file(&target, &data).is_ok()
            {
                written.push(vpath);
            }
        }
        written
    })
    .await?;
    installed_files.extend(override_vpaths);

    on_progress(1.0, "Modpack installed");
    Ok(InstalledMrpackInfo {
        name: index.name,
        game_version,
        loader,
        loader_version,
        java_major,
        installed_files,
        failed_files,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeManifest {
    name: Option<String>,
    minecraft: CurseForgeMinecraft,
    #[serde(default)]
    files: Vec<CurseForgeManifestFile>,
    #[serde(default = "default_overrides")]
    overrides: String,
}

fn default_overrides() -> String {
    "overrides".to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeMinecraft {
    version: String,
    #[serde(default)]
    mod_loaders: Vec<CurseForgeModLoader>,
}

#[derive(Deserialize)]
struct CurseForgeModLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeManifestFile {
    #[serde(rename = "projectID")]
    project_id: i64,
    #[serde(rename = "fileID")]
    file_id: i64,
    #[serde(default = "default_true")]
    required: bool,
}

fn default_true() -> bool {
    true
}

fn parse_cf_loader(loaders: &[CurseForgeModLoader]) -> (Loader, Option<String>) {
    let chosen = loaders
        .iter()
        .find(|l| l.primary)
        .or_else(|| loaders.first());
    let Some(entry) = chosen else {
        return (Loader::Vanilla, None);
    };
    let id = entry.id.trim();
    if let Some(ver) = id.strip_prefix("fabric-") {
        (Loader::Fabric, Some(ver.to_string()))
    } else if let Some(ver) = id.strip_prefix("quilt-") {
        (Loader::Quilt, Some(ver.to_string()))
    } else if let Some(ver) = id.strip_prefix("neoforge-") {
        (Loader::NeoForge, Some(ver.to_string()))
    } else if let Some(ver) = id.strip_prefix("forge-") {
        (Loader::Forge, Some(ver.to_string()))
    } else {
        (Loader::Vanilla, None)
    }
}

pub async fn install_curseforge_pack_bytes<F>(
    directory: &Path,
    player_pack_bytes: Option<Vec<u8>>,
    server_pack_bytes: Option<Vec<u8>>,
    mut on_progress: F,
) -> anyhow::Result<InstalledMrpackInfo>
where
    F: FnMut(f64, &str),
{
    let http = Arc::new(client()?);
    on_progress(0.03, "Inspecting CurseForge modpack...");

    let parsed_manifest: Option<(CurseForgeManifest, Vec<(String, Vec<u8>)>)> =
        if let Some(bytes) = player_pack_bytes {
            tokio::task::spawn_blocking(move || -> anyhow::Result<Option<(CurseForgeManifest, Vec<(String, Vec<u8>)>)>> {
                let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
                let manifest: CurseForgeManifest = match archive.by_name("manifest.json") {
                    Ok(mut entry) => {
                        let mut raw = Vec::new();
                        entry.read_to_end(&mut raw)?;
                        serde_json::from_slice(&raw)?
                    }
                    Err(_) => return Ok(None),
                };
                let prefix = format!("{}/", manifest.overrides.trim_matches('/'));
                let mut override_files = Vec::new();
                for i in 0..archive.len() {
                    let mut entry = archive.by_index(i)?;
                    if entry.is_dir() {
                        continue;
                    }
                    let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                        continue;
                    };
                    let normalized = enclosed.to_string_lossy().replace('\\', "/");
                    if let Some(rel) = normalized.strip_prefix(&prefix).filter(|r| !r.is_empty()) {
                        let mut buf = Vec::new();
                        entry.read_to_end(&mut buf)?;
                        override_files.push((rel.to_string(), buf));
                    }
                }
                Ok(Some((manifest, override_files)))
            })
            .await??
        } else {
            None
        };

    let mut installed_files = Vec::new();
    let mut failed_files = Vec::new();

    if let Some(sp_bytes) = server_pack_bytes {
        on_progress(0.12, "Extracting CurseForge server pack...");
        let dir_owned = directory.to_path_buf();
        let extracted = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<String>> {
            let mut archive = zip::ZipArchive::new(Cursor::new(sp_bytes))?;
            let mut paths = Vec::new();
            let mut top_dirs = HashSet::new();
            for i in 0..archive.len() {
                if let Ok(entry) = archive.by_index(i)
                    && let Some(enclosed) = entry.enclosed_name()
                {
                    let norm = enclosed.to_string_lossy().replace('\\', "/");
                    if let Some((first, _)) = norm.split_once('/') {
                        top_dirs.insert(first.to_string());
                    } else if !norm.is_empty() {
                        top_dirs.insert(String::new());
                    }
                }
            }
            let strip_prefix = if top_dirs.len() == 1 {
                top_dirs.into_iter().next().filter(|s| !s.is_empty()).map(|s| format!("{s}/"))
            } else {
                None
            };
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i)?;
                if entry.is_dir() {
                    continue;
                }
                let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                    continue;
                };
                let normalized = enclosed.to_string_lossy().replace('\\', "/");
                let rel = match &strip_prefix {
                    Some(pref) => normalized.strip_prefix(pref).unwrap_or(&normalized),
                    None => &normalized,
                };
                if rel.is_empty() {
                    continue;
                }
                let vpath = format!("/{}", rel.trim_start_matches('/'));
                if let Ok(target) = storage::resolve(&dir_owned, &vpath, true) {
                    let mut buf = Vec::new();
                    entry.read_to_end(&mut buf)?;
                    if storage::replace_file(&target, &buf).is_ok() {
                        paths.push(vpath);
                    }
                }
            }
            Ok(paths)
        })
        .await??;
        installed_files.extend(extracted);
    }

    let (pack_name, game_version, loader, preferred_loader_ver, manifest_files, overrides) =
        if let Some((manifest, overrides)) = parsed_manifest {
            let (loader, loader_ver) = parse_cf_loader(&manifest.minecraft.mod_loaders);
            (
                manifest.name,
                manifest.minecraft.version,
                loader,
                loader_ver,
                manifest.files,
                overrides,
            )
        } else {
            anyhow::bail!("CurseForge modpack is missing manifest.json");
        };

    on_progress(0.25, &format!("Downloading Minecraft {game_version}..."));
    let java_major = install_vanilla_with_progress(directory, &game_version, |frac| {
        on_progress(0.25 + frac * 0.2, &format!("Downloading Minecraft {game_version}..."));
    })
    .await?;

    on_progress(0.46, "Installing modloader...");
    cleanup_old_loader_artifacts(directory, loader).await;
    let loader_version = install_loader_with_progress(
        directory,
        loader,
        &game_version,
        preferred_loader_ver.as_deref(),
        |frac| {
            on_progress(0.46 + frac * 0.14, "Installing modloader...");
        },
    )
    .await?;

    // If no server pack was extracted, download required mods from CurseForge manifest
    if installed_files.is_empty() && !manifest_files.is_empty() {
        let required_files: Vec<CurseForgeManifestFile> =
            manifest_files.into_iter().filter(|f| f.required).collect();
        let total = required_files.len().max(1);
        let sem = Arc::new(Semaphore::new(CONCURRENT_DOWNLOADS));
        let mut join_set = JoinSet::new();
        let dir_arc = Arc::new(directory.to_path_buf());
        let folder = if loader.supports_plugins() {
            "/plugins"
        } else {
            "/mods"
        };

        for mf in required_files {
            let http = Arc::clone(&http);
            let sem = Arc::clone(&sem);
            let dir = Arc::clone(&dir_arc);
            join_set.spawn(async move {
                let _permit = sem.acquire_owned().await.ok()?;
                let project_id = format!("cf-{}", mf.project_id);
                let file_id_str = mf.file_id.to_string();
                let version = match theseus::curseforge_browse::get_version(&project_id, &file_id_str).await {
                    Ok(v) => v,
                    Err(_) => return Some((format!("{project_id}-{file_id_str}"), false)),
                };
                if !version.file.launcher_download {
                    return Some((version.file.file_name, false));
                }
                let url = format!(
                    "https://edge.forgecdn.net/files/{}/{}/{}",
                    mf.file_id / 1000,
                    mf.file_id % 1000,
                    urlencoding::encode(&version.file.file_name)
                );
                let vpath = format!("{folder}/{}", version.file.file_name);
                let target = match storage::resolve(&dir, &vpath, true) {
                    Ok(t) => t,
                    Err(_) => return Some((vpath, false)),
                };
                match download(&http, &url, MAX_JAR, None).await {
                    Ok((bytes, _, _)) => {
                        let target_clone = target.clone();
                        let ok = tokio::task::spawn_blocking(move || {
                            storage::replace_file(&target_clone, &bytes)
                        })
                        .await
                        .ok()
                        .and_then(|r| r.ok())
                        .is_some();
                        Some((vpath, ok))
                    }
                    Err(_) => Some((vpath, false)),
                }
            });
        }

        let mut done = 0usize;
        while let Some(res) = join_set.join_next().await {
            done += 1;
            let frac = 0.60 + (done as f64 / total as f64) * 0.30;
            on_progress(frac, &format!("Downloading CurseForge mods ({done}/{total})..."));
            if let Ok(Some((vpath, ok))) = res {
                if ok {
                    installed_files.push(vpath);
                } else {
                    failed_files.push(vpath);
                }
            }
        }
    }

    if !overrides.is_empty() {
        on_progress(0.92, "Extracting modpack overrides...");
        let dir_owned = directory.to_path_buf();
        let written = tokio::task::spawn_blocking(move || {
            let mut paths = Vec::new();
            for (rel, data) in overrides {
                let vpath = format!("/{}", rel.trim_start_matches('/'));
                if let Ok(target) = storage::resolve(&dir_owned, &vpath, true)
                    && !target.exists()
                    && storage::replace_file(&target, &data).is_ok()
                {
                    paths.push(vpath);
                }
            }
            paths
        })
        .await?;
        installed_files.extend(written);
    }

    on_progress(1.0, "CurseForge modpack installed");
    Ok(InstalledMrpackInfo {
        name: pack_name,
        game_version,
        loader,
        loader_version,
        java_major,
        installed_files,
        failed_files,
    })
}
