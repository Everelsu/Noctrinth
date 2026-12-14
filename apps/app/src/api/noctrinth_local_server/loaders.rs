use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, ensure};
use serde::Deserialize;
use tauri_plugin_http::reqwest::{Client, Url};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use super::models::Loader;
use super::runtime;
use super::storage;

pub const VERSION_MANIFEST: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const MAX_METADATA: u64 = 8 * 1024 * 1024;
pub const MAX_JAR: u64 = 256 * 1024 * 1024;
pub const MAX_MRPACK: u64 = 512 * 1024 * 1024;

#[derive(Deserialize)]
pub struct Manifest {
    pub versions: Vec<MinecraftRelease>,
}

#[derive(Deserialize)]
pub struct MinecraftRelease {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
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
        .redirect(tauri_plugin_http::reqwest::redirect::Policy::limited(5))
        .build()?)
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
        url.scheme() == "https"
            && matches!(
                url.host_str(),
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
                        | "maven.minecraftforge.net"
                        | "files.minecraftforge.net"
                        | "maven.neoforged.net"
                        | "meta.modrinth.com"
                )
            ),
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
        .find(|version| version.id == game_version && version.kind == "release")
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
    let latest_build = builds
        .builds
        .into_iter()
        .max()
        .context("no Paper builds available for this Minecraft version")?;
    let detail_url = format!(
        "https://api.papermc.io/v2/projects/paper/versions/{version}/builds/{latest_build}"
    );
    let (data, _, _) = download(&http, &detail_url, MAX_METADATA, None).await?;
    let detail: PaperBuildDetail = serde_json::from_slice(&data)?;
    let download_url = format!(
        "https://api.papermc.io/v2/projects/paper/versions/{version}/builds/{latest_build}/downloads/{}",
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
    Ok(latest_build.to_string())
}

#[derive(Deserialize)]
struct PurpurVersionResponse {
    builds: PurpurBuilds,
}

#[derive(Deserialize)]
struct PurpurBuilds {
    latest: String,
}

async fn install_purpur<F>(
    directory: &Path,
    game_version: &str,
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
    let build = info.builds.latest;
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
    let java = runtime::resolve_java(installer_java_major(game_version)).await?;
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
        Loader::Paper => Ok(Some(install_paper(directory, game_version, on_progress).await?)),
        Loader::Purpur => Ok(Some(install_purpur(directory, game_version, on_progress).await?)),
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
    let http = client()?;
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

    let server_files: Vec<&MrpackFile> = index
        .files
        .iter()
        .filter(|file| {
            file.env
                .as_ref()
                .and_then(|env| env.server.as_deref())
                != Some("unsupported")
        })
        .collect();

    let total_files = server_files.len().max(1);
    for (idx, entry) in server_files.iter().enumerate() {
        let Some(url) = entry
            .downloads
            .iter()
            .find(|u| u.starts_with("https://cdn.modrinth.com/"))
            .or_else(|| entry.downloads.first())
        else {
            continue;
        };
        let normalized = entry.path.replace('\\', "/");
        let vpath = format!("/{}", normalized.trim_start_matches('/'));
        let Ok(target) = storage::resolve(directory, &vpath, true) else {
            continue;
        };
        let frac = 0.55 + (idx as f64 / total_files as f64) * 0.35;
        on_progress(
            frac,
            &format!("Downloading mods ({}/{total_files})...", idx + 1),
        );
        if let Ok((bytes, _, sha1)) = download(&http, url, MAX_JAR, None).await {
            if let Some(expected_sha1) = entry.hashes.get("sha1")
                && !expected_sha1.is_empty()
                && sha1 != *expected_sha1
            {
                continue;
            }
            let _ = storage::replace_file(&target, &bytes);
        }
    }

    on_progress(0.92, "Extracting modpack overrides...");
    let dir_owned = directory.to_path_buf();
    tokio::task::spawn_blocking(move || {
        for (rel, data) in overrides {
            let vpath = format!("/{}", rel.trim_start_matches('/'));
            if let Ok(target) = storage::resolve(&dir_owned, &vpath, true) {
                let _ = storage::replace_file(&target, &data);
            }
        }
    })
    .await?;

    on_progress(1.0, "Modpack installed");
    Ok(InstalledMrpackInfo {
        name: index.name,
        game_version,
        loader,
        loader_version,
        java_major,
    })
}
