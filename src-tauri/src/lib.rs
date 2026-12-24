//! File Assistant — Created by Saro.
//!
//! Tauri v2 application builder and command registration. All heavy file
//! work runs inside `tokio::task::spawn_blocking` so the desktop UI stays
//! responsive while scanning or moving thousands of images.

mod error;
mod metadata;
mod mover;
mod prefix;

use metadata::ScanResult;
use mover::{MoveGroup, MoveSummary, UndoSummary};

/// Scan a source folder (optionally recursive, optionally with an
/// ImStocker/Midjourney JSON log) and return images grouped by their
/// exact leading symbol prefix.
#[tauri::command]
async fn scan_folder(
    source_dir: String,
    log_path: Option<String>,
    recursive: bool,
    group_by: String,
) -> Result<ScanResult, String> {
    tokio::task::spawn_blocking(move || {
        metadata::scan_folder_sync(&source_dir, log_path.as_deref(), recursive, &group_by)
            .map_err(String::from)
    })
    .await
    .map_err(|e| format!("Scan task failed: {e}"))?
}

/// Move the selected prefix groups into subfolders of `dest_root`.
/// Never overwrites; writes `symbol_map.json` and `undo_last_batch.json`.
#[tauri::command]
async fn apply_moves(groups: Vec<MoveGroup>, dest_root: String) -> Result<MoveSummary, String> {
    tokio::task::spawn_blocking(move || {
        mover::apply_moves_sync(&groups, &dest_root).map_err(String::from)
    })
    .await
    .map_err(|e| format!("Move task failed: {e}"))?
}

/// Undo the last recorded batch in `dest_root`, restoring original paths.
#[tauri::command]
async fn undo_last_batch(dest_root: String) -> Result<UndoSummary, String> {
    tokio::task::spawn_blocking(move || {
        mover::undo_last_batch_sync(&dest_root).map_err(String::from)
    })
    .await
    .map_err(|e| format!("Undo task failed: {e}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            scan_folder,
            apply_moves,
            undo_last_batch
        ])
        .run(tauri::generate_context!())
        .expect("error while running File Assistant");
}
