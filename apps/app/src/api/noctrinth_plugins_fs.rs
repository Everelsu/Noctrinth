//! User-granted folder access, copy/rename/delete, and streaming file I/O
//! for Noctrinth plugins (Stage 2).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::api::Result;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use uuid::Uuid;

use super::{
    PluginInstanceFileEntry, STATE_LOCK, check_instance_file_size,
    instance_file_limit, instance_write_bytes, is_forbidden_write_extension,
    require_enabled_plugin_folder_perm, require_enabled_plugin_instance_perm,
    sanitize_relative_path,
};

pub const MAX_STREAM_CHUNK_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_STREAM_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_CONCURRENT_STREAMS_PER_PLUGIN: usize = 8;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PluginFsScope {
    #[serde(rename_all = "camelCase")]
    Instance { instance_id: String },
    #[serde(rename_all = "camelCase")]
    Folder { folder_id: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginFileChunk {
    pub data: String,
    pub offset: u64,
    pub total_size: u64,
    pub eof: bool,
}

struct ActiveWriteStream {
    plugin_id: String,
    scope: PluginFsScope,
    temp_path: PathBuf,
    dest_path: PathBuf,
    file: tokio::fs::File,
    bytes_written: u64,
}

static STREAM_WRITERS: LazyLock<
    tokio::sync::Mutex<HashMap<String, ActiveWriteStream>>,
> = LazyLock::new(|| tokio::sync::Mutex::new(HashMap::new()));

async fn resolve_scope_root(
    plugin_id: &str,
    scope: &PluginFsScope,
    require_write: bool,
) -> Result<PathBuf> {
    let perm = if require_write { "write" } else { "read" };
    let raw_root = match scope {
        PluginFsScope::Instance { instance_id } => {
            require_enabled_plugin_instance_perm(plugin_id, perm).await?;
            theseus::instance::get_full_path(instance_id).await?
        }
        PluginFsScope::Folder { folder_id } => {
            require_enabled_plugin_folder_perm(
                plugin_id,
                folder_id,
                require_write,
            )
            .await?
        }
    };
    let canon_root = tokio::fs::canonicalize(&raw_root).await?;
    let meta = tokio::fs::metadata(&canon_root).await?;
    if !meta.is_dir() {
        return Err(theseus::ErrorKind::InputError(
            "Target root is not a directory".into(),
        )
        .into());
    }
    Ok(canon_root)
}

async fn resolve_existing_in_root(
    canon_root: &Path,
    rel_path: &str,
) -> Result<PathBuf> {
    let Some(clean) = sanitize_relative_path(rel_path) else {
        return Err(
            theseus::ErrorKind::InputError("Unsafe file path".into()).into(),
        );
    };
    let candidate = canon_root.join(&clean);
    let canon_target = tokio::fs::canonicalize(&candidate).await?;
    if !canon_target.starts_with(canon_root) {
        return Err(theseus::ErrorKind::InputError(
            "Path escapes allowed directory".into(),
        )
        .into());
    }
    Ok(canon_target)
}

async fn resolve_write_in_root(
    canon_root: &Path,
    rel_path: &str,
    check_extension: bool,
) -> Result<PathBuf> {
    let Some(clean) = sanitize_relative_path(rel_path) else {
        return Err(
            theseus::ErrorKind::InputError("Unsafe file path".into()).into(),
        );
    };
    if check_extension && is_forbidden_write_extension(&clean) {
        return Err(theseus::ErrorKind::InputError(
            "Writing executable or archive files is not allowed for plugins"
                .into(),
        )
        .into());
    }
    let target = canon_root.join(&clean);

    // Ensure no existing ancestor symlink escapes `canon_root`.
    let mut ancestor = target.as_path();
    loop {
        if tokio::fs::try_exists(ancestor).await.unwrap_or(false) {
            let canon_ancestor = tokio::fs::canonicalize(ancestor).await?;
            if !canon_ancestor.starts_with(canon_root) {
                return Err(theseus::ErrorKind::InputError(
                    "Path escapes allowed directory".into(),
                )
                .into());
            }
            break;
        }
        match ancestor.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                ancestor = parent;
            }
            _ => break,
        }
    }

    Ok(target)
}

async fn atomic_replace(temp_path: &Path, dest_path: &Path) -> Result<()> {
    // `tokio::fs::rename` uses `rename(2)` on Unix and `MoveFileExW` with
    // `MOVEFILE_REPLACE_EXISTING` on Windows, replacing an existing file
    // atomically without deleting the destination beforehand.
    tokio::fs::rename(temp_path, dest_path).await?;
    Ok(())
}

async fn atomic_write_bytes(dest_path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let parent = dest_path.parent().unwrap_or_else(|| Path::new("."));
    let temp_path = parent.join(format!(".noctrinth-tmp-{}", Uuid::new_v4()));
    let write_res: std::io::Result<()> = async {
        let mut file = tokio::fs::File::create(&temp_path).await?;
        file.write_all(bytes).await?;
        file.flush().await?;
        Ok(())
    }
    .await;
    if let Err(err) = write_res {
        let _ = tokio::fs::remove_file(&temp_path).await;
        return Err(err.into());
    }
    if let Err(err) = atomic_replace(&temp_path, dest_path).await {
        let _ = tokio::fs::remove_file(&temp_path).await;
        return Err(err);
    }
    Ok(())
}

async fn reject_if_symlink(path: &Path) -> Result<()> {
    match tokio::fs::symlink_metadata(path).await {
        Ok(meta) if meta.file_type().is_symlink() => Err(
            theseus::ErrorKind::InputError(
                "Destination path must not be a symbolic link".into(),
            )
            .into(),
        ),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

async fn ensure_dir_inside_root(dir: &Path, canon_root: &Path) -> Result<PathBuf> {
    reject_if_symlink(dir).await?;
    tokio::fs::create_dir_all(dir).await?;
    let canon_dir = tokio::fs::canonicalize(dir).await?;
    if !canon_dir.starts_with(canon_root) {
        return Err(theseus::ErrorKind::InputError(
            "Destination directory escapes allowed folder".into(),
        )
        .into());
    }
    Ok(canon_dir)
}

pub async fn list_files(
    plugin_id: &str,
    scope: PluginFsScope,
    rel_dir: Option<String>,
) -> Result<Vec<PluginInstanceFileEntry>> {
    let canon_root = resolve_scope_root(plugin_id, &scope, false).await?;
    list_files_in_root(&canon_root, rel_dir.as_deref()).await
}

async fn list_files_in_root(
    canon_root: &Path,
    rel_dir: Option<&str>,
) -> Result<Vec<PluginInstanceFileEntry>> {
    let (target_dir, prefix) = match rel_dir.map(str::trim) {
        None | Some("") | Some(".") => (canon_root.to_path_buf(), String::new()),
        Some(raw) => {
            let Some(clean) = sanitize_relative_path(raw) else {
                return Err(theseus::ErrorKind::InputError(
                    "Unsafe directory path".into(),
                )
                .into());
            };
            let canon_target = resolve_existing_in_root(canon_root, raw).await?;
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
        if name.starts_with(".noctrinth-tmp-")
            || name.starts_with(".noctrinth-stream-")
        {
            continue;
        }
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

pub async fn read_file(
    plugin_id: &str,
    scope: PluginFsScope,
    rel_path: String,
    binary: bool,
) -> Result<String> {
    let canon_root = resolve_scope_root(plugin_id, &scope, false).await?;
    let canon_target = resolve_existing_in_root(&canon_root, &rel_path).await?;
    let limit = instance_file_limit(binary);
    let metadata = tokio::fs::metadata(&canon_target).await?;
    if !metadata.is_file() {
        return Err(theseus::ErrorKind::InputError(
            "Target path is not a regular file".into(),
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

pub async fn write_file(
    plugin_id: &str,
    scope: PluginFsScope,
    rel_path: String,
    content: String,
    binary: bool,
) -> Result<()> {
    let bytes = instance_write_bytes(content, binary)?;
    let canon_root = resolve_scope_root(plugin_id, &scope, true).await?;
    let dest = resolve_write_in_root(&canon_root, &rel_path, true).await?;
    atomic_write_bytes(&dest, &bytes).await
}

pub async fn copy_path(
    plugin_id: &str,
    from_scope: PluginFsScope,
    from_rel_path: String,
    to_scope: PluginFsScope,
    to_rel_path: String,
    overwrite: bool,
) -> Result<u64> {
    let from_root = resolve_scope_root(plugin_id, &from_scope, false).await?;
    let to_root = resolve_scope_root(plugin_id, &to_scope, true).await?;
    copy_between_roots(
        &from_root,
        &from_rel_path,
        &to_root,
        &to_rel_path,
        overwrite,
    )
    .await
}

async fn copy_between_roots(
    from_root: &Path,
    from_rel_path: &str,
    to_root: &Path,
    to_rel_path: &str,
    overwrite: bool,
) -> Result<u64> {
    let src = resolve_existing_in_root(from_root, from_rel_path).await?;
    let src_meta = tokio::fs::metadata(&src).await?;
    let dst =
        resolve_write_in_root(to_root, to_rel_path, src_meta.is_file()).await?;

    if src == dst {
        return Err(theseus::ErrorKind::InputError(
            "Source and destination paths are identical".into(),
        )
        .into());
    }
    if dst.starts_with(&src) || src.starts_with(&dst) {
        return Err(theseus::ErrorKind::InputError(
            "Cannot copy between overlapping paths".into(),
        )
        .into());
    }
    if !overwrite && tokio::fs::try_exists(&dst).await.unwrap_or(false) {
        return Err(theseus::ErrorKind::InputError(
            "Destination path already exists".into(),
        )
        .into());
    }

    if src_meta.is_file() {
        if src_meta.len() > MAX_STREAM_FILE_BYTES {
            return Err(theseus::ErrorKind::InputError(
                "Source file exceeds 4 GiB copy limit".into(),
            )
            .into());
        }
        reject_if_symlink(&dst).await?;
        if let Some(parent) = dst.parent() {
            ensure_dir_inside_root(parent, to_root).await?;
        }
        let copied = tokio::fs::copy(&src, &dst).await?;
        return Ok(copied);
    }

    if !src_meta.is_dir() {
        return Err(theseus::ErrorKind::InputError(
            "Only regular files and directories can be copied".into(),
        )
        .into());
    }

    let mut total_bytes: u64 = 0;
    let mut stack = vec![(src, dst)];
    while let Some((cur_src, cur_dst)) = stack.pop() {
        let canon_cur_dst = ensure_dir_inside_root(&cur_dst, to_root).await?;
        let mut entries = tokio::fs::read_dir(&cur_src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let entry_path = entry.path();
            let canon_entry = tokio::fs::canonicalize(&entry_path).await?;
            if !canon_entry.starts_with(from_root) {
                return Err(theseus::ErrorKind::InputError(
                    "Symlink escapes source directory".into(),
                )
                .into());
            }
            let file_name = entry.file_name();
            let next_dst = canon_cur_dst.join(&file_name);
            reject_if_symlink(&next_dst).await?;
            let meta = tokio::fs::metadata(&canon_entry).await?;
            if meta.is_dir() {
                stack.push((canon_entry, next_dst));
            } else if meta.is_file() {
                if is_forbidden_write_extension(&next_dst) {
                    return Err(theseus::ErrorKind::InputError(
                        "Copying executable or archive files is not allowed for plugins"
                            .into(),
                    )
                    .into());
                }
                total_bytes = total_bytes.saturating_add(meta.len());
                if total_bytes > MAX_STREAM_FILE_BYTES {
                    return Err(theseus::ErrorKind::InputError(
                        "Directory copy exceeds 4 GiB limit".into(),
                    )
                    .into());
                }
                if !overwrite
                    && tokio::fs::try_exists(&next_dst).await.unwrap_or(false)
                {
                    return Err(theseus::ErrorKind::InputError(
                        "Destination file already exists".into(),
                    )
                    .into());
                }
                tokio::fs::copy(&canon_entry, &next_dst).await?;
            }
        }
    }
    Ok(total_bytes)
}

pub async fn rename_path(
    plugin_id: &str,
    scope: PluginFsScope,
    from_rel_path: String,
    to_rel_path: String,
    overwrite: bool,
) -> Result<()> {
    let canon_root = resolve_scope_root(plugin_id, &scope, true).await?;
    rename_in_root(&canon_root, &from_rel_path, &to_rel_path, overwrite).await
}

async fn rename_in_root(
    canon_root: &Path,
    from_rel_path: &str,
    to_rel_path: &str,
    overwrite: bool,
) -> Result<()> {
    let src = resolve_existing_in_root(canon_root, from_rel_path).await?;
    if src == canon_root {
        return Err(theseus::ErrorKind::InputError(
            "Cannot rename root directory".into(),
        )
        .into());
    }
    let src_meta = tokio::fs::metadata(&src).await?;
    let dst =
        resolve_write_in_root(canon_root, to_rel_path, src_meta.is_file())
            .await?;
    if src == dst {
        return Ok(());
    }
    if dst.starts_with(&src) || src.starts_with(&dst) {
        return Err(theseus::ErrorKind::InputError(
            "Cannot rename or move between overlapping paths".into(),
        )
        .into());
    }
    reject_if_symlink(&dst).await?;
    if tokio::fs::try_exists(&dst).await.unwrap_or(false) {
        if !overwrite {
            return Err(theseus::ErrorKind::InputError(
                "Destination path already exists".into(),
            )
            .into());
        }
        let dst_meta = tokio::fs::metadata(&dst).await?;
        if src_meta.is_dir() != dst_meta.is_dir() {
            return Err(theseus::ErrorKind::InputError(
                "Cannot overwrite a file with a directory or vice versa".into(),
            )
            .into());
        }
        if dst_meta.is_dir() {
            return Err(theseus::ErrorKind::InputError(
                "Overwriting an existing directory on rename is not supported"
                    .into(),
            )
            .into());
        }
    }
    if let Some(parent) = dst.parent() {
        ensure_dir_inside_root(parent, canon_root).await?;
    }
    atomic_replace(&src, &dst).await?;
    Ok(())
}

pub async fn delete_path(
    plugin_id: &str,
    scope: PluginFsScope,
    rel_path: String,
    recursive: bool,
) -> Result<()> {
    let canon_root = resolve_scope_root(plugin_id, &scope, true).await?;
    let target = resolve_existing_in_root(&canon_root, &rel_path).await?;
    if target == canon_root {
        return Err(theseus::ErrorKind::InputError(
            "Cannot delete root directory".into(),
        )
        .into());
    }
    let meta = tokio::fs::metadata(&target).await?;
    if meta.is_dir() {
        if recursive {
            tokio::fs::remove_dir_all(&target).await?;
        } else {
            tokio::fs::remove_dir(&target).await?;
        }
    } else {
        tokio::fs::remove_file(&target).await?;
    }
    Ok(())
}

pub async fn read_chunk(
    plugin_id: &str,
    scope: PluginFsScope,
    rel_path: String,
    offset: u64,
    length: Option<u32>,
) -> Result<PluginFileChunk> {
    let canon_root = resolve_scope_root(plugin_id, &scope, false).await?;
    let canon_target = resolve_existing_in_root(&canon_root, &rel_path).await?;
    read_chunk_from_file(&canon_target, offset, length).await
}

async fn read_chunk_from_file(
    path: &Path,
    offset: u64,
    length: Option<u32>,
) -> Result<PluginFileChunk> {
    let meta = tokio::fs::metadata(path).await?;
    if !meta.is_file() {
        return Err(theseus::ErrorKind::InputError(
            "Target path is not a regular file".into(),
        )
        .into());
    }
    let total_size = meta.len();
    if offset >= total_size {
        return Ok(PluginFileChunk {
            data: String::new(),
            offset: total_size,
            total_size,
            eof: true,
        });
    }
    let requested = length.unwrap_or(512 * 1024) as usize;
    let to_read = requested.clamp(1, MAX_STREAM_CHUNK_BYTES);
    let mut file = tokio::fs::File::open(path).await?;
    file.seek(std::io::SeekFrom::Start(offset)).await?;
    let mut buf = Vec::with_capacity(to_read.min((total_size - offset) as usize));
    file.take(to_read as u64).read_to_end(&mut buf).await?;
    let next_offset = offset.saturating_add(buf.len() as u64);
    Ok(PluginFileChunk {
        data: base64::engine::general_purpose::STANDARD.encode(&buf),
        offset: next_offset,
        total_size,
        eof: next_offset >= total_size,
    })
}

pub async fn write_stream_open(
    plugin_id: &str,
    scope: PluginFsScope,
    rel_path: String,
) -> Result<String> {
    // Serialize with folder revocation/read-only updates so no temp file is
    // created after permission has been revoked (lock order: STATE_LOCK -> STREAM_WRITERS).
    let _state_guard = STATE_LOCK.lock().await;
    let canon_root = resolve_scope_root(plugin_id, &scope, true).await?;
    let dest = resolve_write_in_root(&canon_root, &rel_path, true).await?;
    reject_if_symlink(&dest).await?;
    if let Some(parent) = dest.parent() {
        ensure_dir_inside_root(parent, &canon_root).await?;
    }
    open_write_stream_at(plugin_id, scope, dest).await
}

async fn open_write_stream_at(
    plugin_id: &str,
    scope: PluginFsScope,
    dest_path: PathBuf,
) -> Result<String> {
    let mut writers = STREAM_WRITERS.lock().await;
    let active_for_plugin = writers
        .values()
        .filter(|w| w.plugin_id == plugin_id)
        .count();
    if active_for_plugin >= MAX_CONCURRENT_STREAMS_PER_PLUGIN {
        return Err(theseus::ErrorKind::InputError(
            "Too many open write streams for plugin".into(),
        )
        .into());
    }
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let handle_id = Uuid::new_v4().to_string();
    let parent = dest_path.parent().unwrap_or_else(|| Path::new("."));
    let temp_path = parent.join(format!(".noctrinth-stream-{handle_id}.tmp"));
    let file = tokio::fs::File::create(&temp_path).await?;
    writers.insert(
        handle_id.clone(),
        ActiveWriteStream {
            plugin_id: plugin_id.to_string(),
            scope,
            temp_path,
            dest_path,
            file,
            bytes_written: 0,
        },
    );
    Ok(handle_id)
}

async fn abort_stream_handle(handle_id: &str) {
    let removed = STREAM_WRITERS.lock().await.remove(handle_id);
    if let Some(stream) = removed {
        drop(stream.file);
        let _ = tokio::fs::remove_file(&stream.temp_path).await;
    }
}

pub async fn write_stream_chunk(
    plugin_id: &str,
    handle_id: &str,
    data_base64: &str,
) -> Result<u64> {
    // Serialize with folder permission revocation/read-only updates (lock order:
    // STATE_LOCK -> STREAM_WRITERS).
    let _state_guard = STATE_LOCK.lock().await;
    let scope = {
        let writers = STREAM_WRITERS.lock().await;
        let Some(stream) = writers.get(handle_id) else {
            return Err(theseus::ErrorKind::InputError(
                "Unknown or closed write stream handle".into(),
            )
            .into());
        };
        if stream.plugin_id != plugin_id {
            return Err(theseus::ErrorKind::InputError(
                "Write stream handle belongs to another plugin".into(),
            )
            .into());
        }
        stream.scope.clone()
    };
    if let Err(err) = resolve_scope_root(plugin_id, &scope, true).await {
        abort_stream_handle(handle_id).await;
        return Err(err);
    }
    write_stream_chunk_unchecked(plugin_id, handle_id, data_base64).await
}

async fn write_stream_chunk_unchecked(
    plugin_id: &str,
    handle_id: &str,
    data_base64: &str,
) -> Result<u64> {
    if data_base64.len() > MAX_STREAM_CHUNK_BYTES.div_ceil(3) * 4 {
        return Err(theseus::ErrorKind::InputError(
            "Stream chunk exceeds 2 MiB limit".into(),
        )
        .into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64)
        .map_err(|_| {
            theseus::ErrorKind::InputError("Invalid base64 stream chunk".into())
        })?;
    if bytes.len() > MAX_STREAM_CHUNK_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Stream chunk exceeds 2 MiB limit".into(),
        )
        .into());
    }
    let mut writers = STREAM_WRITERS.lock().await;
    let Some(stream) = writers.get_mut(handle_id) else {
        return Err(theseus::ErrorKind::InputError(
            "Unknown or closed write stream handle".into(),
        )
        .into());
    };
    if stream.plugin_id != plugin_id {
        return Err(theseus::ErrorKind::InputError(
            "Write stream handle belongs to another plugin".into(),
        )
        .into());
    }
    let next_total = stream.bytes_written.saturating_add(bytes.len() as u64);
    if next_total > MAX_STREAM_FILE_BYTES {
        return Err(theseus::ErrorKind::InputError(
            "Streamed file exceeds 4 GiB limit".into(),
        )
        .into());
    }
    stream.file.write_all(&bytes).await?;
    stream.bytes_written = next_total;
    Ok(stream.bytes_written)
}

pub async fn write_stream_close(
    plugin_id: &str,
    handle_id: &str,
    abort: bool,
) -> Result<()> {
    write_stream_close_inner(plugin_id, handle_id, abort, true).await
}

async fn write_stream_close_inner(
    plugin_id: &str,
    handle_id: &str,
    abort: bool,
    verify_permission: bool,
) -> Result<()> {
    // Hold STATE_LOCK across permission check + final atomic rename so a
    // concurrent folder revoke or read-only toggle cannot commit after revoke
    // (lock order: STATE_LOCK -> STREAM_WRITERS).
    let _state_guard = if verify_permission && !abort {
        Some(STATE_LOCK.lock().await)
    } else {
        None
    };
    let stream = {
        let mut writers = STREAM_WRITERS.lock().await;
        match writers.get(handle_id) {
            Some(entry) if entry.plugin_id == plugin_id => {
                writers.remove(handle_id)
            }
            Some(_) => {
                return Err(theseus::ErrorKind::InputError(
                    "Write stream handle belongs to another plugin".into(),
                )
                .into());
            }
            None => {
                return Err(theseus::ErrorKind::InputError(
                    "Unknown or closed write stream handle".into(),
                )
                .into());
            }
        }
    };
    let Some(mut stream) = stream else {
        return Ok(());
    };
    if abort {
        drop(stream.file);
        let _ = tokio::fs::remove_file(&stream.temp_path).await;
        return Ok(());
    }
    if verify_permission
        && let Err(err) =
            resolve_scope_root(plugin_id, &stream.scope, true).await
    {
        drop(stream.file);
        let _ = tokio::fs::remove_file(&stream.temp_path).await;
        return Err(err);
    }
    stream.file.flush().await?;
    drop(stream.file);
    if let Err(err) = atomic_replace(&stream.temp_path, &stream.dest_path).await
    {
        let _ = tokio::fs::remove_file(&stream.temp_path).await;
        return Err(err);
    }
    Ok(())
}

pub async fn cleanup_plugin_streams(plugin_id: &str) {
    let removed: Vec<ActiveWriteStream> = {
        let mut writers = STREAM_WRITERS.lock().await;
        let keys: Vec<String> = writers
            .iter()
            .filter_map(|(k, v)| {
                (v.plugin_id == plugin_id).then(|| k.clone())
            })
            .collect();
        keys.into_iter()
            .filter_map(|k| writers.remove(&k))
            .collect()
    };
    for stream in removed {
        drop(stream.file);
        let _ = tokio::fs::remove_file(&stream.temp_path).await;
    }
}

pub async fn cleanup_plugin_folder_streams(plugin_id: &str, folder_id: &str) {
    let removed: Vec<ActiveWriteStream> = {
        let mut writers = STREAM_WRITERS.lock().await;
        let keys: Vec<String> = writers
            .iter()
            .filter_map(|(k, v)| {
                let matches_folder = matches!(
                    &v.scope,
                    PluginFsScope::Folder { folder_id: fid } if fid == folder_id
                );
                (v.plugin_id == plugin_id && matches_folder)
                    .then(|| k.clone())
            })
            .collect();
        keys.into_iter()
            .filter_map(|k| writers.remove(&k))
            .collect()
    };
    for stream in removed {
        drop(stream.file);
        let _ = tokio::fs::remove_file(&stream.temp_path).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn copy_rename_and_streaming_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let src_root = dir.path().join("src");
        let dst_root = dir.path().join("dst");
        tokio::fs::create_dir_all(src_root.join("nested")).await.unwrap();
        tokio::fs::create_dir_all(&dst_root).await.unwrap();
        let canon_src = tokio::fs::canonicalize(&src_root).await.unwrap();
        let canon_dst = tokio::fs::canonicalize(&dst_root).await.unwrap();

        tokio::fs::write(canon_src.join("nested/world.dat"), b"hello-world-data")
            .await
            .unwrap();

        // Copy directory across two roots
        let copied = copy_between_roots(
            &canon_src,
            "nested",
            &canon_dst,
            "backup",
            false,
        )
        .await
        .unwrap();
        assert_eq!(copied, 16);
        assert_eq!(
            tokio::fs::read(canon_dst.join("backup/world.dat"))
                .await
                .unwrap(),
            b"hello-world-data"
        );

        // Reject overwrite when overwrite == false
        assert!(
            copy_between_roots(&canon_src, "nested", &canon_dst, "backup", false)
                .await
                .is_err()
        );

        // Rename inside dst root
        rename_in_root(&canon_dst, "backup/world.dat", "backup/level.dat", false)
            .await
            .unwrap();
        assert!(!canon_dst.join("backup/world.dat").exists());
        assert!(canon_dst.join("backup/level.dat").exists());

        // Reject forbidden extension on rename
        assert!(
            rename_in_root(&canon_dst, "backup/level.dat", "backup/evil.exe", false)
                .await
                .is_err()
        );

        // Streaming chunk read
        let c1 = read_chunk_from_file(
            &canon_dst.join("backup/level.dat"),
            0,
            Some(5),
        )
        .await
        .unwrap();
        assert_eq!(c1.offset, 5);
        assert!(!c1.eof);
        let c2 = read_chunk_from_file(
            &canon_dst.join("backup/level.dat"),
            c1.offset,
            Some(64),
        )
        .await
        .unwrap();
        assert!(c2.eof);
        let mut combined =
            base64::engine::general_purpose::STANDARD.decode(c1.data).unwrap();
        combined.extend(
            base64::engine::general_purpose::STANDARD.decode(c2.data).unwrap(),
        );
        assert_eq!(combined, b"hello-world-data");

        // Streaming multi-chunk write + atomic commit
        let scope = PluginFsScope::Folder {
            folder_id: "folder-1".into(),
        };
        let dest_stream = canon_dst.join("streamed.bin");
        let handle =
            open_write_stream_at("test-plugin", scope.clone(), dest_stream.clone())
                .await
                .unwrap();
        write_stream_chunk_unchecked(
            "test-plugin",
            &handle,
            &base64::engine::general_purpose::STANDARD.encode(b"part1-"),
        )
        .await
        .unwrap();
        write_stream_chunk_unchecked(
            "test-plugin",
            &handle,
            &base64::engine::general_purpose::STANDARD.encode(b"part2"),
        )
        .await
        .unwrap();
        write_stream_close_inner("test-plugin", &handle, false, false)
            .await
            .unwrap();
        assert_eq!(tokio::fs::read(&dest_stream).await.unwrap(), b"part1-part2");

        // Aborted stream leaves no destination file
        let aborted_dest = canon_dst.join("aborted.bin");
        let handle2 = open_write_stream_at(
            "test-plugin",
            scope.clone(),
            aborted_dest.clone(),
        )
        .await
        .unwrap();
        write_stream_chunk_unchecked(
            "test-plugin",
            &handle2,
            &base64::engine::general_purpose::STANDARD.encode(b"nope"),
        )
        .await
        .unwrap();
        write_stream_close_inner("test-plugin", &handle2, true, false)
            .await
            .unwrap();
        assert!(!aborted_dest.exists());

        // Revoking folder access immediately closes open write stream and removes its temp file
        let revoked_dest = canon_dst.join("revoked.bin");
        let handle3 = open_write_stream_at(
            "test-plugin",
            scope,
            revoked_dest.clone(),
        )
        .await
        .unwrap();
        let temp_file = canon_dst.join(format!(".noctrinth-stream-{handle3}.tmp"));
        assert!(temp_file.exists());
        cleanup_plugin_folder_streams("test-plugin", "folder-1").await;
        assert!(!temp_file.exists());
        assert!(
            write_stream_close_inner("test-plugin", &handle3, false, false)
                .await
                .is_err()
        );
        assert!(!revoked_dest.exists());
    }

    #[tokio::test]
    async fn rename_rejects_overlapping_parent_and_child_paths() {
        let dir = tempfile::tempdir().unwrap();
        let canon = tokio::fs::canonicalize(dir.path()).await.unwrap();
        tokio::fs::create_dir_all(canon.join("parent/child"))
            .await
            .unwrap();
        tokio::fs::write(canon.join("parent/child/data.txt"), b"keep")
            .await
            .unwrap();

        // Moving child onto its own parent must fail and keep source intact
        assert!(
            rename_in_root(&canon, "parent/child", "parent", true)
                .await
                .is_err()
        );
        assert_eq!(
            tokio::fs::read(canon.join("parent/child/data.txt"))
                .await
                .unwrap(),
            b"keep"
        );

        // Moving parent into its own child must also fail
        assert!(
            rename_in_root(&canon, "parent", "parent/child/sub", true)
                .await
                .is_err()
        );

        // Overwriting an existing sibling directory must fail and preserve it
        tokio::fs::create_dir_all(canon.join("other"))
            .await
            .unwrap();
        tokio::fs::write(canon.join("other/existing.txt"), b"safe")
            .await
            .unwrap();
        assert!(
            rename_in_root(&canon, "parent", "other", true)
                .await
                .is_err()
        );
        assert_eq!(
            tokio::fs::read(canon.join("other/existing.txt"))
                .await
                .unwrap(),
            b"safe"
        );
    }

    #[tokio::test]
    async fn rejects_path_traversal_on_write_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let canon = tokio::fs::canonicalize(dir.path()).await.unwrap();
        assert!(resolve_write_in_root(&canon, "../escape.txt", true).await.is_err());
        assert!(resolve_write_in_root(&canon, "ok/script.bat", true).await.is_err());
        assert!(resolve_write_in_root(&canon, "ok/data.zip", true).await.is_ok());
    }
}
