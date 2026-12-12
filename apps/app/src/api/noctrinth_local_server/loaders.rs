use std::path::Path;
use std::time::Duration;

use anyhow::{Context, ensure};
use serde::Deserialize;
use tauri_plugin_http::reqwest::{Client, Url};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use super::models::Loader;
use super::storage;

pub const VERSION_MANIFEST: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const MAX_METADATA: u64 = 8 * 1024 * 1024;
pub const MAX_JAR: u64 = 256 * 1024 * 1024;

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
    mut file: Option<&mut File>,
) -> anyhow::Result<(Vec<u8>, u64, String)> {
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
                )
            ),
        "unexpected Minecraft download host: {:?}",
        url.host_str()
    );
    let mut response = client.get(url).send().await?.error_for_status()?;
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
    let (_, size, sha1) =
        download(&http, &asset.url, asset.size, Some(&mut jar)).await?;
    ensure!(
        size == asset.size && sha1 == asset.sha1,
        "Minecraft server download checksum mismatch"
    );
    jar.sync_all().await?;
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

async fn install_fabric(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
) -> anyhow::Result<String> {
    let http = client()?;
    let version = urlencoding::encode(game_version);
    let loader = if let Some(v) = preferred_loader {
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
    let (data, _, _) = download(&http, &jar_url, MAX_JAR, None).await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Fabric server launcher");
    storage::replace_file(&directory.join(Loader::Fabric.jar_name()), &data)?;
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

async fn install_quilt(
    directory: &Path,
    game_version: &str,
    preferred_loader: Option<&str>,
) -> anyhow::Result<String> {
    let http = client()?;
    let version = urlencoding::encode(game_version);
    let loader = if let Some(v) = preferred_loader {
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
    let (data, _, _) = download(&http, &jar_url, MAX_JAR, None).await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Quilt server launcher");
    storage::replace_file(&directory.join(Loader::Quilt.jar_name()), &data)?;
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

async fn install_paper(
    directory: &Path,
    game_version: &str,
) -> anyhow::Result<String> {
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
    let (data, _, _) = download(&http, &download_url, MAX_JAR, None).await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Paper server jar");
    storage::replace_file(&directory.join(Loader::Paper.jar_name()), &data)?;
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

async fn install_purpur(
    directory: &Path,
    game_version: &str,
) -> anyhow::Result<String> {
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
    let (data, _, _) = download(&http, &download_url, MAX_JAR, None).await?;
    ensure!(data.starts_with(b"PK\x03\x04"), "invalid Purpur server jar");
    storage::replace_file(&directory.join(Loader::Purpur.jar_name()), &data)?;
    Ok(build)
}

pub async fn install_loader(
    directory: &Path,
    loader: Loader,
    game_version: &str,
    preferred_loader: Option<&str>,
) -> anyhow::Result<Option<String>> {
    match loader {
        Loader::Vanilla => Ok(None),
        Loader::Fabric => {
            Ok(Some(install_fabric(directory, game_version, preferred_loader).await?))
        }
        Loader::Quilt => {
            Ok(Some(install_quilt(directory, game_version, preferred_loader).await?))
        }
        Loader::Paper => Ok(Some(install_paper(directory, game_version).await?)),
        Loader::Purpur => Ok(Some(install_purpur(directory, game_version).await?)),
    }
}
