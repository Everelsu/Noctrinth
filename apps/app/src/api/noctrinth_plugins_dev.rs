//! Dev-mode folder linking, template scaffolding, and hot-reload file watcher
//! for Noctrinth plugins & themes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use crate::api::Result;
use notify_debouncer_full::{
    DebounceEventResult, Debouncer, RecommendedCache, new_debouncer,
    notify::{RecommendedWatcher, RecursiveMode},
};
use serde::Serialize;
use tauri::Emitter;
use tokio::sync::Mutex;

use super::{
    InstalledPlugin, PluginManifest, PluginStateEntry, STATE_LOCK, host,
    is_valid_plugin_id, load_state, now_secs, plugins_dir, read_manifest_from_dir,
    save_state, validate_manifest,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDevReloadEvent {
    pub plugin_id: String,
    pub changed_files: Vec<String>,
    pub css_only: bool,
}

struct ActiveWatcher {
    _debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
    _root: PathBuf,
}

static DEV_WATCHERS: LazyLock<Mutex<HashMap<String, ActiveWatcher>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub async fn is_watching(plugin_id: &str) -> bool {
    DEV_WATCHERS.lock().await.contains_key(plugin_id)
}

pub async fn stop_watcher(plugin_id: &str) {
    DEV_WATCHERS.lock().await.remove(plugin_id);
}

pub async fn stop_all_watchers() {
    DEV_WATCHERS.lock().await.clear();
}

fn is_watched_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "js" | "mjs" | "cjs" | "ts" | "css" | "json" | "html" | "htm" | "svg"
    )
}

fn is_ignored_path(path: &Path) -> bool {
    path.components().any(|c| {
        c.as_os_str()
            .to_str()
            .is_some_and(|s| {
                matches!(s, ".git" | "node_modules" | "target" | ".vscode")
                    || s.starts_with(".noctrinth-tmp-")
            })
    })
}

pub async fn start_watcher<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    plugin_id: &str,
    dir: PathBuf,
) -> Result<()> {
    stop_watcher(plugin_id).await;

    let app_handle = app.clone();
    let watched_id = plugin_id.to_string();
    let watch_root = dir.clone();

    let mut debouncer = new_debouncer(
        Duration::from_millis(250),
        None,
        move |result: DebounceEventResult| {
            let Ok(events) = result else {
                return;
            };
            let mut files = HashSet::new();
            for event in events {
                for path in &event.paths {
                    if is_ignored_path(path) || !is_watched_extension(path) {
                        continue;
                    }
                    let rel = path
                        .strip_prefix(&watch_root)
                        .unwrap_or(path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    if !rel.is_empty() {
                        files.insert(rel);
                    }
                }
            }
            if files.is_empty() {
                return;
            }
            let mut changed_files: Vec<String> = files.into_iter().collect();
            changed_files.sort();
            let css_only = changed_files
                .iter()
                .all(|f| f.to_ascii_lowercase().ends_with(".css"));
            let _ = app_handle.emit(
                "noctrinth-plugin-dev-reload",
                PluginDevReloadEvent {
                    plugin_id: watched_id.clone(),
                    changed_files,
                    css_only,
                },
            );
        },
    )
    .map_err(|e| {
        theseus::ErrorKind::InputError(format!("Failed to start file watcher: {e}"))
    })?;

    debouncer
        .watch(&dir, RecursiveMode::Recursive)
        .map_err(|e| {
            theseus::ErrorKind::InputError(format!(
                "Failed to watch plugin folder: {e}"
            ))
        })?;

    DEV_WATCHERS.lock().await.insert(
        plugin_id.to_string(),
        ActiveWatcher {
            _debouncer: debouncer,
            _root: dir,
        },
    );
    Ok(())
}

pub async fn link_dev_folder<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    folder_path: String,
) -> Result<InstalledPlugin> {
    let canon = tokio::fs::canonicalize(&folder_path).await?;
    let meta = tokio::fs::metadata(&canon).await?;
    if !meta.is_dir() {
        return Err(theseus::ErrorKind::InputError(
            "Selected path must be a folder containing plugin.json or theme.json"
                .into(),
        )
        .into());
    }

    let manifest = read_manifest_from_dir(&canon).await?;
    validate_manifest(&manifest)?;

    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    let mut state = load_state(&root).await;
    let prev = state.plugins.get(&manifest.id);
    let granted_folders = prev
        .map(|p| p.granted_folders.clone())
        .unwrap_or_default();
    let installed_at = now_secs();
    let dev_path_str = canon.to_string_lossy().into_owned();
    let sha256 = host::release_fingerprint(&canon).await;

    state.plugins.insert(
        manifest.id.clone(),
        PluginStateEntry {
            enabled: true,
            source: "dev".to_string(),
            sha256: sha256.clone(),
            installed_at,
            granted_folders: granted_folders.clone(),
            full_access_grant: None,
            dev_path: Some(dev_path_str.clone()),
        },
    );
    save_state(&root, &state).await?;
    drop(_guard);

    let _ = start_watcher(app, &manifest.id, canon).await;
    let dev_watching = is_watching(&manifest.id).await;

    Ok(InstalledPlugin {
        manifest,
        enabled: true,
        source: "dev".to_string(),
        sha256,
        installed_at,
        granted_folders,
        full_access_granted: true,
        full_access_grant: None,
        dev_path: Some(dev_path_str),
        dev_watching,
    })
}

pub async fn unlink_dev_folder(id: &str) -> Result<()> {
    if !is_valid_plugin_id(id) {
        return Err(
            theseus::ErrorKind::InputError("Invalid plugin id".into()).into(),
        );
    }
    stop_watcher(id).await;
    host::stop_host(id).await;
    let root = plugins_dir().await?;
    let _guard = STATE_LOCK.lock().await;
    let mut state = load_state(&root).await;
    state.plugins.remove(id);
    save_state(&root, &state).await
}

pub async fn create_template<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    parent_dir: String,
    id: String,
    name: String,
    plugin_type: String,
) -> Result<InstalledPlugin> {
    if !is_valid_plugin_id(&id) {
        return Err(theseus::ErrorKind::InputError(
            "Plugin ID must be 3-64 lowercase letters, digits, or hyphens".into(),
        )
        .into());
    }
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(theseus::ErrorKind::InputError(
            "Plugin name cannot be empty".into(),
        )
        .into());
    }
    if !matches!(plugin_type.as_str(), "theme" | "extension" | "content-source")
    {
        return Err(theseus::ErrorKind::InputError(format!(
            "Unsupported plugin type '{plugin_type}'"
        ))
        .into());
    }

    let base = tokio::fs::canonicalize(&parent_dir).await?;
    let target = base.join(&id);
    if tokio::fs::try_exists(&target).await.unwrap_or(false) {
        return Err(theseus::ErrorKind::InputError(format!(
            "Folder '{}' already exists",
            target.display()
        ))
        .into());
    }
    tokio::fs::create_dir_all(&target).await?;

    if plugin_type == "theme" {
        let manifest = serde_json::json!({
            "id": id,
            "name": clean_name,
            "version": "0.1.0",
            "apiVersion": 2,
            "type": "theme",
            "author": "You",
            "description": "Custom configurable Noctrinth theme",
            "styles": ["theme.css"],
            "settings": [
                {
                    "key": "accent",
                    "type": "color",
                    "label": "Accent color",
                    "default": "#8b5cf6",
                    "cssVar": "--color-brand"
                },
                {
                    "key": "radius",
                    "type": "slider",
                    "label": "Corner radius",
                    "default": 14,
                    "min": 4,
                    "max": 24,
                    "step": 2,
                    "unit": "px",
                    "cssVar": "--radius-md"
                },
                {
                    "key": "compact",
                    "type": "boolean",
                    "label": "Compact cards",
                    "default": false,
                    "dataAttr": "compact"
                }
            ],
            "presets": [
                {
                    "id": "violet",
                    "name": "Nocturne Violet",
                    "values": { "accent": "#8b5cf6", "radius": 14, "compact": false }
                },
                {
                    "id": "emerald",
                    "name": "Emerald Sharp",
                    "values": { "accent": "#1bd96a", "radius": 8, "compact": true }
                }
            ]
        });
        let css = format!(
            "/* {clean_name} — Noctrinth Theme (Hot-Reload ready) */\n\
             :root {{\n\
               /* Adjust custom variables or override surfaces here */\n\
             }}\n\n\
             :root[data-noctrinth-theme-{id}-compact=\"true\"] .card-surface {{\n\
               padding: 0.75rem;\n\
             }}\n"
        );
        tokio::fs::write(
            target.join("theme.json"),
            serde_json::to_string_pretty(&manifest)?,
        )
        .await?;
        tokio::fs::write(target.join("theme.css"), css).await?;
    } else {
        let manifest = serde_json::json!({
            "id": id,
            "name": clean_name,
            "version": "0.1.0",
            "apiVersion": 2,
            "execution": "webview",
            "type": plugin_type,
            "author": "You",
            "description": "Custom Noctrinth v2 plugin with full WebView access",
            "entry": "index.js",
            "styles": ["style.css"],
            "settings": [
                {
                    "key": "greeting",
                    "type": "string",
                    "label": "Greeting message",
                    "default": "Hello from Noctrinth v2!"
                },
                {
                    "key": "logLaunches",
                    "type": "boolean",
                    "label": "Log instance launches",
                    "default": true
                }
            ]
        });
        let entry_js = format!(
            "// {clean_name} — Noctrinth v2 Plugin (ES Module in WebView)\n\
             export default {{\n\
               async onLoad(ctx) {{\n\
                 ctx.log('{clean_name} loaded!');\n\
                 const greeting = await ctx.settings.get('greeting');\n\n\
                 ctx.ui.registerAction(\n\
                   {{ id: 'hello', slot: 'sidebar', label: '{clean_name}', tooltip: String(greeting || '{clean_name}') }},\n\
                   async () => {{\n\
                     const msg = await ctx.settings.get('greeting');\n\
                     ctx.notify({{ title: '{clean_name}', text: String(msg || 'Hello!'), type: 'success' }});\n\
                   }},\n\
                 );\n\n\
                 ctx.hooks.register('beforeInstanceLaunch', async (payload) => {{\n\
                   if (await ctx.settings.get('logLaunches')) {{\n\
                     ctx.log('Launching instance:', payload.instanceId);\n\
                   }}\n\
                   return {{ action: 'continue' }};\n\
                 }});\n\
               }},\n\
               onUnload() {{\n\
                 // Disposables registered via ctx are cleaned up automatically.\n\
               }},\n\
             }};\n"
        );
        let style_css = format!("/* Optional styles for {clean_name} */\n");
        tokio::fs::write(
            target.join("plugin.json"),
            serde_json::to_string_pretty(&manifest)?,
        )
        .await?;
        tokio::fs::write(target.join("index.js"), entry_js).await?;
        tokio::fs::write(target.join("style.css"), style_css).await?;
    }

    let _manifest_check: PluginManifest = read_manifest_from_dir(&target).await?;
    link_dev_folder(app, target.to_string_lossy().into_owned()).await
}
