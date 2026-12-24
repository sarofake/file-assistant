//! Safe file moving, `symbol_map.json`, `undo_last_batch.json` and undo.
//!
//! Safety rules:
//! - A destination file is never overwritten. On a name clash the incoming
//!   file is renamed `name_1.ext`, `name_2.ext`, ... before its extension.
//! - Cross-drive moves (rename fails, e.g. `C:\` -> `D:\`) fall back to
//!   copy + delete.
//! - Every batch records exact `from`/`to` paths so Undo Last Batch can put
//!   files back; undo never overwrites either and reports missing/skipped
//!   files instead of panicking.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::prefix::validate_folder_name;

pub const SYMBOL_MAP_FILE: &str = "symbol_map.json";
pub const UNDO_LOG_FILE: &str = "undo_last_batch.json";

/// One prefix group the user chose to move, with its (possibly edited)
/// Windows folder name.
#[derive(Debug, Clone, Deserialize)]
pub struct MoveGroup {
    pub original_prefix: String,
    pub folder_name: String,
    pub source_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MoveSummary {
    pub moved_count: usize,
    pub skipped_count: usize,
    pub groups_moved: usize,
    pub dest_root: String,
    pub symbol_map_path: String,
    pub undo_log_path: String,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UndoSummary {
    pub restored_count: usize,
    pub skipped_count: usize,
    pub missing: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UndoEntry {
    from: String,
    to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct UndoLog {
    timestamp: String,
    app: String,
    moves: Vec<UndoEntry>,
}

/// Current UTC time as `YYYY-MM-DDTHH:MM:SSZ` without a date crate.
fn utc_timestamp_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let day_secs = secs % 86_400;
    let (hour, minute, second) = (day_secs / 3600, (day_secs % 3600) / 60, day_secs % 60);

    // Civil-from-days algorithm (Howard Hinnant), days since 1970-01-01.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// First free path for `filename` inside `dir`: `name.ext`, then
/// `name_1.ext`, `name_2.ext`, ... Existing files are never overwritten.
fn unique_target(dir: &Path, filename: &str) -> PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, extension) = match filename.rfind('.') {
        Some(dot) if dot > 0 => (&filename[..dot], Some(&filename[dot + 1..])),
        _ => (filename, None),
    };
    for n in 1.. {
        let name = match extension {
            Some(ext) => format!("{stem}_{n}.{ext}"),
            None => format!("{stem}_{n}"),
        };
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!("the rename counter always finds a free name")
}

/// Move one file, falling back to copy + delete across drives/volumes.
fn move_file(from: &Path, to: &Path) -> AppResult<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(from, to).map_err(|e| {
                AppError::invalid(format!(
                    "Could not copy \"{}\" to \"{}\": {e}",
                    from.display(),
                    to.display()
                ))
            })?;
            std::fs::remove_file(from).map_err(|e| {
                AppError::invalid(format!(
                    "Copied \"{}\" to \"{}\" but could not delete the original: {e}",
                    from.display(),
                    to.display()
                ))
            })
        }
    }
}

fn read_symbol_map(dest_root: &Path) -> AppResult<BTreeMap<String, String>> {
    let path = dest_root.join(SYMBOL_MAP_FILE);
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let text = std::fs::read_to_string(&path)?;
    if text.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    serde_json::from_str(&text).map_err(|e| {
        AppError::invalid(format!(
            "Existing {} is not valid JSON ({e}). Fix or remove it before moving files, so the prefix map is not lost.",
            path.display()
        ))
    })
}

fn write_json_pretty(path: &Path, value: &impl Serialize) -> AppResult<()> {
    let text = serde_json::to_string_pretty(value)?;
    std::fs::write(path, format!("{text}\n"))?;
    Ok(())
}

/// Synchronous core of `apply_moves`; the Tauri command wraps it in
/// `spawn_blocking`.
pub fn apply_moves_sync(groups: &[MoveGroup], dest_root: &str) -> AppResult<MoveSummary> {
    if dest_root.trim().is_empty() {
        return Err(AppError::invalid("Select a destination folder first."));
    }
    let dest = Path::new(dest_root.trim());

    // Validate everything before touching a single file.
    let selected: Vec<&MoveGroup> = groups
        .iter()
        .filter(|g| !g.source_paths.is_empty())
        .collect();
    if selected.is_empty() {
        return Err(AppError::invalid(
            "No groups are selected. Tick at least one prefix group to move.",
        ));
    }
    let mut seen_folder_names: HashSet<String> = HashSet::new();
    for group in &selected {
        validate_folder_name(&group.folder_name)?;
        // Windows folder names are case-insensitive: "Dots" and "dots"
        // would silently merge two prefix groups.
        if !seen_folder_names.insert(group.folder_name.to_ascii_lowercase()) {
            return Err(AppError::invalid(format!(
                "Two selected groups would both use the folder \"{}\". Give each prefix group its own folder name.",
                group.folder_name
            )));
        }
    }

    std::fs::create_dir_all(dest)?;
    // Read (and validate) any existing symbol map before moving anything.
    let mut symbol_map = read_symbol_map(dest)?;

    let mut moves: Vec<UndoEntry> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut skipped_count = 0usize;
    let mut groups_moved = 0usize;

    for group in &selected {
        let target_dir = dest.join(&group.folder_name);
        std::fs::create_dir_all(&target_dir)?;
        symbol_map.insert(group.folder_name.clone(), group.original_prefix.clone());

        let mut moved_in_group = 0usize;
        for source in &group.source_paths {
            let from = Path::new(source);
            if !from.is_file() {
                skipped_count += 1;
                errors.push(format!("Skipped (not found): {source}"));
                continue;
            }
            let filename = from
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "image".to_string());
            let to = unique_target(&target_dir, &filename);
            match move_file(from, &to) {
                Ok(()) => {
                    moved_in_group += 1;
                    moves.push(UndoEntry {
                        from: from.to_string_lossy().to_string(),
                        to: to.to_string_lossy().to_string(),
                    });
                }
                Err(e) => {
                    skipped_count += 1;
                    errors.push(e.to_string());
                }
            }
        }
        if moved_in_group > 0 {
            groups_moved += 1;
        }
    }

    let symbol_map_path = dest.join(SYMBOL_MAP_FILE);
    write_json_pretty(&symbol_map_path, &symbol_map)?;

    let undo_log = UndoLog {
        timestamp: utc_timestamp_now(),
        app: "File Assistant — Created by Saro".to_string(),
        moves: moves.clone(),
    };
    let undo_log_path = dest.join(UNDO_LOG_FILE);
    write_json_pretty(&undo_log_path, &undo_log)?;

    Ok(MoveSummary {
        moved_count: moves.len(),
        skipped_count,
        groups_moved,
        dest_root: dest.to_string_lossy().to_string(),
        symbol_map_path: symbol_map_path.to_string_lossy().to_string(),
        undo_log_path: undo_log_path.to_string_lossy().to_string(),
        errors,
    })
}

/// Synchronous core of `undo_last_batch`; the Tauri command wraps it in
/// `spawn_blocking`.
pub fn undo_last_batch_sync(dest_root: &str) -> AppResult<UndoSummary> {
    if dest_root.trim().is_empty() {
        return Err(AppError::invalid(
            "Select the destination folder that contains undo_last_batch.json first.",
        ));
    }
    let dest = Path::new(dest_root.trim());
    let undo_log_path = dest.join(UNDO_LOG_FILE);
    if !undo_log_path.is_file() {
        return Err(AppError::not_found(format!(
            "No undo log found at {}. There is no recorded batch to undo in this destination folder.",
            undo_log_path.display()
        )));
    }

    let text = std::fs::read_to_string(&undo_log_path)?;
    let log: UndoLog = serde_json::from_str(&text).map_err(|e| {
        AppError::invalid(format!(
            "{} is not a valid undo log: {e}",
            undo_log_path.display()
        ))
    })?;

    let mut restored_count = 0usize;
    let mut missing: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut remaining: Vec<UndoEntry> = Vec::new();

    // Reverse order, so nested renames unwind the way they were made.
    for entry in log.moves.iter().rev() {
        let current = Path::new(&entry.to);
        let original = Path::new(&entry.from);
        if !current.is_file() {
            missing.push(entry.to.clone());
            remaining.push(entry.clone());
            continue;
        }
        if original.exists() {
            errors.push(format!(
                "Skipped (a file already exists at the original path): {}",
                entry.from
            ));
            remaining.push(entry.clone());
            continue;
        }
        if let Some(parent) = original.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                errors.push(format!(
                    "Skipped (could not recreate {}): {e}",
                    parent.display()
                ));
                remaining.push(entry.clone());
                continue;
            }
        }
        match move_file(current, original) {
            Ok(()) => restored_count += 1,
            Err(e) => {
                errors.push(e.to_string());
                remaining.push(entry.clone());
            }
        }
    }

    let skipped_count = missing.len() + errors.len();
    if remaining.is_empty() {
        // Fully undone: remove the log so a second Undo reports cleanly
        // that there is nothing left to undo.
        let _ = std::fs::remove_file(&undo_log_path);
    } else {
        // Keep only the entries that could not be restored, so Undo can be
        // retried after the user fixes the problem.
        remaining.reverse();
        let kept = UndoLog {
            timestamp: log.timestamp.clone(),
            app: log.app.clone(),
            moves: remaining,
        };
        let _ = write_json_pretty(&undo_log_path, &kept);
    }

    Ok(UndoSummary {
        restored_count,
        skipped_count,
        missing,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "file-assistant-mover-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn timestamp_has_iso_shape() {
        let ts = utc_timestamp_now();
        assert_eq!(ts.len(), 20, "timestamp {ts}");
        assert!(ts.ends_with('Z') && ts.as_bytes()[10] == b'T');
    }

    #[test]
    fn move_never_overwrites_and_writes_persistence_files() {
        let dir = temp_dir("move");
        let source = dir.join("source");
        let dest = dir.join("dest");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(dest.join("pfx_dot_us_test")).unwrap();

        std::fs::write(source.join("poster.png"), b"new").unwrap();
        std::fs::write(source.join("second.png"), b"second").unwrap();
        // A file with the same name already sits in the target folder.
        std::fs::write(dest.join("pfx_dot_us_test").join("poster.png"), b"old").unwrap();
        // An existing symbol map must be merged, not replaced.
        std::fs::write(dest.join(SYMBOL_MAP_FILE), r#"{"earlier_folder":"_:"}"#).unwrap();

        let groups = vec![MoveGroup {
            original_prefix: "._".to_string(),
            folder_name: "pfx_dot_us_test".to_string(),
            source_paths: vec![
                source.join("poster.png").to_string_lossy().to_string(),
                source.join("second.png").to_string_lossy().to_string(),
                source.join("missing.png").to_string_lossy().to_string(),
            ],
        }];

        let summary = apply_moves_sync(&groups, dest.to_str().unwrap()).expect("move succeeds");
        assert_eq!(summary.moved_count, 2);
        assert_eq!(summary.skipped_count, 1);
        assert_eq!(summary.groups_moved, 1);

        // Existing file untouched; incoming one renamed with _1.
        assert_eq!(
            std::fs::read(dest.join("pfx_dot_us_test").join("poster.png")).unwrap(),
            b"old"
        );
        assert_eq!(
            std::fs::read(dest.join("pfx_dot_us_test").join("poster_1.png")).unwrap(),
            b"new"
        );
        assert!(!source.join("poster.png").exists());

        // symbol_map.json merged; undo log written with from/to pairs.
        let map: BTreeMap<String, String> =
            serde_json::from_str(&std::fs::read_to_string(dest.join(SYMBOL_MAP_FILE)).unwrap())
                .unwrap();
        assert_eq!(map.get("earlier_folder").map(String::as_str), Some("_:"));
        assert_eq!(map.get("pfx_dot_us_test").map(String::as_str), Some("._"));
        let undo_text = std::fs::read_to_string(dest.join(UNDO_LOG_FILE)).unwrap();
        assert!(undo_text.contains("poster_1.png"));
        assert!(undo_text.contains("Created by Saro"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_round_trip_restores_files() {
        let dir = temp_dir("undo");
        let source = dir.join("source");
        let dest = dir.join("dest");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("a.png"), b"a").unwrap();
        std::fs::write(source.join("b.jpg"), b"b").unwrap();

        let groups = vec![MoveGroup {
            original_prefix: "_!".to_string(),
            folder_name: "bang_group".to_string(),
            source_paths: vec![
                source.join("a.png").to_string_lossy().to_string(),
                source.join("b.jpg").to_string_lossy().to_string(),
            ],
        }];
        apply_moves_sync(&groups, dest.to_str().unwrap()).unwrap();
        assert!(!source.join("a.png").exists());

        let summary = undo_last_batch_sync(dest.to_str().unwrap()).expect("undo succeeds");
        assert_eq!(summary.restored_count, 2);
        assert_eq!(summary.skipped_count, 0);
        assert_eq!(std::fs::read(source.join("a.png")).unwrap(), b"a");
        assert_eq!(std::fs::read(source.join("b.jpg")).unwrap(), b"b");
        // Log removed after a clean undo; a second undo errors clearly.
        assert!(!dest.join(UNDO_LOG_FILE).exists());
        assert!(undo_last_batch_sync(dest.to_str().unwrap()).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_reports_missing_and_never_overwrites() {
        let dir = temp_dir("undo-missing");
        let source = dir.join("source");
        let dest = dir.join("dest");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("keep.png"), b"keep").unwrap();
        std::fs::write(source.join("gone.png"), b"gone").unwrap();

        let groups = vec![MoveGroup {
            original_prefix: ".._".to_string(),
            folder_name: "dots".to_string(),
            source_paths: vec![
                source.join("keep.png").to_string_lossy().to_string(),
                source.join("gone.png").to_string_lossy().to_string(),
            ],
        }];
        apply_moves_sync(&groups, dest.to_str().unwrap()).unwrap();

        // One moved file is deleted; a new file appears at the other's
        // original path. Undo must report both and overwrite nothing.
        std::fs::remove_file(dest.join("dots").join("gone.png")).unwrap();
        std::fs::write(source.join("keep.png"), b"impostor").unwrap();

        let summary = undo_last_batch_sync(dest.to_str().unwrap()).expect("undo does not panic");
        assert_eq!(summary.restored_count, 0);
        assert_eq!(summary.missing.len(), 1);
        assert_eq!(summary.skipped_count, 2);
        assert_eq!(std::fs::read(source.join("keep.png")).unwrap(), b"impostor");
        // Remaining entries stay in the log for a later retry.
        assert!(dest.join(UNDO_LOG_FILE).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_or_duplicate_folder_names_are_rejected_before_moving() {
        let dir = temp_dir("validate");
        let source = dir.join("source");
        let dest = dir.join("dest");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("a.png"), b"a").unwrap();
        let path = source.join("a.png").to_string_lossy().to_string();

        for bad_name in ["bad:name", "../escape", "trailing.", ""] {
            let groups = vec![MoveGroup {
                original_prefix: "_:".to_string(),
                folder_name: bad_name.to_string(),
                source_paths: vec![path.clone()],
            }];
            assert!(
                apply_moves_sync(&groups, dest.to_str().unwrap()).is_err(),
                "{bad_name:?} should be rejected"
            );
            assert!(source.join("a.png").exists(), "nothing may move on error");
        }

        let duplicate = vec![
            MoveGroup {
                original_prefix: "._".to_string(),
                folder_name: "Same".to_string(),
                source_paths: vec![path.clone()],
            },
            MoveGroup {
                original_prefix: ".._".to_string(),
                folder_name: "same".to_string(),
                source_paths: vec![path.clone()],
            },
        ];
        assert!(apply_moves_sync(&duplicate, dest.to_str().unwrap()).is_err());
        assert!(source.join("a.png").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
