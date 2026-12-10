use super::super::options_file::sha1_bytes;
use super::archive::{self, ArchiveIndex};
use crate::ErrorKind;
use crate::state::{CachedEntry, InstanceMetadata, Project, State};
use crate::util::{fetch, io};
use anyhow::bail;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct ArchiveSource {
    pub hash: String,
    pub path: PathBuf,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Snapshot {
    pub instance_id: String,
    pub game_version: String,
    pub mods: Vec<ArchiveSource>,
}

pub(super) async fn mod_projects(
    state: &State,
    hashes: &[&str],
) -> crate::Result<HashMap<String, Project>> {
    let files = CachedEntry::get_file_many(
        hashes,
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?;
    let project_ids: std::collections::HashSet<_> =
        files.iter().map(|file| file.project_id.as_str()).collect();
    let projects = CachedEntry::get_project_many(
        &project_ids.into_iter().collect::<Vec<_>>(),
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?;
    let projects: HashMap<_, _> = projects
        .into_iter()
        .map(|project| (project.id.clone(), project))
        .collect();
    Ok(files
        .into_iter()
        .filter_map(|file| {
            projects
                .get(&file.project_id)
                .cloned()
                .map(|project| (file.hash, project))
        })
        .collect())
}

pub(super) fn root(state: &State) -> PathBuf {
    state
        .directories
        .caches_dir()
        .join("game-locales")
        .join("v1")
}

pub(super) async fn write_json<T: Serialize>(
    state: &State,
    path: &Path,
    data: &T,
) -> crate::Result<()> {
    let bytes = serde_json::to_vec(data)?;
    let compressed = tokio::task::spawn_blocking(move || {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(5));
        encoder.write_all(&bytes)?;
        encoder.finish()
    })
    .await??;
    fetch::write_atomic(path, &compressed, &state.io_semaphore).await?;
    Ok(())
}

pub(super) async fn read_json_bytes(
    path: &Path,
) -> crate::Result<(Vec<u8>, bool)> {
    let bytes = io::read(path).await?;
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok((bytes, true));
    }
    let decoded = tokio::task::spawn_blocking(move || {
        let mut decoded = Vec::new();
        GzDecoder::new(bytes.as_slice()).read_to_end(&mut decoded)?;
        Ok::<_, std::io::Error>(decoded)
    })
    .await??;
    Ok((decoded, false))
}

pub(super) async fn snapshot_instance(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<String> {
    let version = &metadata.applied_content_set.game_version;
    let instance_dir = state
        .directories
        .instances_dir()
        .join(&metadata.instance.path);
    let scanned =
        crate::state::instances::adapters::filesystem::scan_content_files(
            &state.directories.instances_dir(),
            &metadata.instance.path,
        )?;
    let scanned: Vec<_> = scanned
        .into_iter()
        .filter(|f| f.enabled && f.relative_path.starts_with("mods/"))
        .collect();
    let keys: Vec<_> =
        scanned.iter().map(|f| f.hash_cache_key.as_str()).collect();
    let hashes = CachedEntry::get_file_hash_many(
        &keys,
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?;
    let by_path: BTreeMap<_, _> =
        hashes.into_iter().map(|h| (h.path, h.hash)).collect();
    let mut mods = Vec::new();
    for file in scanned {
        let path = instance_dir.join(&file.relative_path);
        let key = format!("{}/{}", metadata.instance.path, file.relative_path);
        let hash = match by_path.get(&key) {
            Some(hash) => hash.clone(),
            None => fetch::sha1_file_async(&path).await?.1,
        };
        mods.push(ArchiveSource { hash, path });
    }
    mods.sort_by(|a, b| a.path.cmp(&b.path));
    let snapshot = Snapshot {
        instance_id: metadata.instance.id.clone(),
        game_version: version.clone(),
        mods,
    };
    let bytes = serde_json::to_vec(&snapshot)?;
    let id = sha1_bytes(&bytes);
    let path = root(state).join("snapshots").join(format!("{id}.json"));
    if !read_json_bytes(&path)
        .await
        .is_ok_and(|(cached, legacy)| !legacy && cached == bytes)
    {
        write_json(state, &path, &snapshot).await?;
    }
    Ok(id)
}

#[tracing::instrument(skip_all, fields(snapshot_id = id), err)]
pub(super) async fn load_snapshot(
    state: &State,
    id: &str,
) -> crate::Result<Snapshot> {
    if !archive::valid_hash(id) {
        bail!(ErrorKind::InputError(
            "invalid locale snapshot hash".to_string()
        ));
    }
    let (bytes, _) = read_json_bytes(
        &root(state).join("snapshots").join(format!("{id}.json")),
    )
    .await?;
    archive::checked_bytes(bytes.clone(), id).inspect_err(|error| {
		tracing::warn!(%error, expected_hash = id, actual_hash = sha1_bytes(&bytes),
			"Game setting locales: snapshot checksum mismatch");
	})?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub(super) async fn archive_index(
    state: &State,
    source: &ArchiveSource,
) -> crate::Result<ArchiveIndex> {
    if !archive::valid_hash(&source.hash) {
        bail!(ErrorKind::InputError(
            "invalid locale archive hash".to_string()
        ));
    }
    let path = root(state)
        .join("archives")
        .join(format!("{}.json", source.hash));
    if let Ok((bytes, legacy)) = read_json_bytes(&path).await {
        let source_path = source.path.clone();
        let cached = tokio::task::spawn_blocking(move || {
            serde_json::from_slice::<ArchiveIndex>(&bytes)
                .ok()
                .filter(|index| index.version >= 2 || !source_path.exists())
        })
        .await?;
        if let Some(index) = cached {
            if legacy
                && index.version == 2
                && let Err(error) = write_json(state, &path, &index).await
            {
                tracing::debug!(%error, "Could not compact legacy locale index");
            }
            return Ok(index);
        }
    }
    let source = source.clone();
    let index = tokio::task::spawn_blocking(move || {
        archive::inspect(&source.path, &source.hash)
    })
    .await??;
    write_json(state, &path, &index).await?;
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn locale_cache_reads_legacy_json_and_gzip_with_the_same_hash() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("snapshot.json");
        let json = br#"{"game_version":"26.3","mods":[]}"#;
        tokio::fs::write(&path, json).await.unwrap();
        assert_eq!(
            read_json_bytes(&path).await.unwrap(),
            (json.to_vec(), true)
        );

        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(json).unwrap();
        tokio::fs::write(&path, encoder.finish().unwrap())
            .await
            .unwrap();
        let (decoded, legacy) = read_json_bytes(&path).await.unwrap();
        assert!(!legacy);
        assert_eq!(decoded, json);
        assert_eq!(sha1_bytes(&decoded), sha1_bytes(json));
    }
}
