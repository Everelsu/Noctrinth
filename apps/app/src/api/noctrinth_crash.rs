//! The launcher's own reading of what a bad run left behind.
//!
//! A plugin of the fork's own so that upstream's stay upstream's. What it
//! exposes is the analysis in `theseus::crash_analysis` — see that module for
//! why the words a player reads are not in it.

use crate::api::Result;
use theseus::crash_analysis::{
    self, CrashBundleFile, CrashDiagnosis, CrashSourceKind,
};
use theseus::crash_culprits::ModClassReference;

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("noctrinth-crash")
        .invoke_handler(tauri::generate_handler![
            crash_analyze_instance,
            crash_analyze_text,
            crash_analyze_file,
            crash_delete_config,
            crash_add_jvm_arg,
            crash_fix_ferritecore,
            crash_keep_latest_duplicate,
            crash_find_class_dependents,
            crash_collect_logs,
        ])
        .build()
}

/// Reads the crash report, the JVM's own error file and the tail of the log an
/// instance last wrote, and reports what it recognised.
#[tauri::command]
pub async fn crash_analyze_instance(
    instance_id: &str,
) -> Result<CrashDiagnosis> {
    Ok(crash_analysis::analyze_instance(instance_id).await?)
}

/// The same rules, against text the interface already has in hand: the log
/// being looked at, or the console of a run whose files are not written yet.
#[tauri::command]
pub async fn crash_analyze_text(
    text: String,
    kind: CrashSourceKind,
    source_name: String,
) -> Result<CrashDiagnosis> {
    Ok(crash_analysis::analyze_text(&text, kind, &source_name))
}

/// The same rules against a file of one instance's, with that instance's mods
/// to name a culprit from.
#[tauri::command]
pub async fn crash_analyze_file(
    instance_id: &str,
    text: String,
    kind: CrashSourceKind,
    source_name: String,
) -> Result<CrashDiagnosis> {
    Ok(crash_analysis::analyze_text_for_instance(
        instance_id,
        &text,
        kind,
        &source_name,
    )
    .await?)
}

#[tauri::command]
pub async fn crash_delete_config(
    instance_id: &str,
    relative_path: String,
) -> Result<()> {
    Ok(
        crash_analysis::delete_broken_config(instance_id, &relative_path)
            .await?,
    )
}

#[tauri::command]
pub async fn crash_add_jvm_arg(instance_id: &str, arg: String) -> Result<()> {
    Ok(crash_analysis::add_jvm_arg(instance_id, &arg).await?)
}

#[tauri::command]
pub async fn crash_fix_ferritecore(instance_id: &str) -> Result<()> {
    Ok(crash_analysis::fix_ferritecore_config(instance_id).await?)
}

#[tauri::command]
pub async fn crash_keep_latest_duplicate(
    instance_id: &str,
    files: Vec<String>,
) -> Result<String> {
    Ok(crash_analysis::keep_latest_duplicate(instance_id, files).await?)
}

#[tauri::command]
pub async fn crash_find_class_dependents(
    instance_id: &str,
    symbol: String,
) -> Result<Vec<ModClassReference>> {
    Ok(crash_analysis::find_class_dependents(instance_id, &symbol).await?)
}

#[tauri::command]
pub async fn crash_collect_logs(
    instance_id: &str,
) -> Result<Vec<CrashBundleFile>> {
    Ok(crash_analysis::collect_crash_logs(instance_id).await?)
}
