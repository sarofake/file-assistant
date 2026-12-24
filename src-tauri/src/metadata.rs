//! Original-prompt recovery and folder scanning.
//!
//! Recovery priority for every image (spec section 4.1):
//! 1. ImStocker Studio / Midjourney export log (JSON), matched first
//!    by the UUID Job ID inside the filename, then by filename stem.
//! 2. Embedded metadata: PNG `tEXt`/`iTXt`/`zTXt` text chunks, plus a
//!    simple XMP description scan for JPEG/WebP files.
//! 3. The filename stem itself, marked `filename_fallback` so the UI can
//!    warn that Windows may already have sanitised its symbols.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use walkdir::WalkDir;

use crate::error::{AppError, AppResult};
use crate::prefix::{
    extract_prefix, extract_suffix, to_windows_safe_folder, to_windows_safe_suffix_folder,
};

/// Image extensions File Assistant scans (compared case-insensitively).
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// Metadata keywords that may hold the original prompt, best first.
/// `Software` is last on purpose: it usually names the generator, so it is
/// only used when nothing prompt-like exists.
const PROMPT_KEYWORDS: &[&str] = &[
    "prompt",
    "parameters",
    "description",
    "comment",
    "title",
    "software",
];

fn uuid_regex() -> &'static Regex {
    static UUID_RE: OnceLock<Regex> = OnceLock::new();
    UUID_RE.get_or_init(|| {
        Regex::new(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}")
            .expect("UUID regex is a valid constant pattern")
    })
}

/// Extract the first UUID Job ID found in a string, lower-cased.
pub fn extract_job_id(text: &str) -> Option<String> {
    uuid_regex()
        .find(text)
        .map(|m| m.as_str().to_ascii_lowercase())
}

// ---------------------------------------------------------------------------
// Log loading (JSON)
// ---------------------------------------------------------------------------

/// Lookup tables built from an export log.
#[derive(Debug, Default)]
pub struct LogIndex {
    /// Lower-cased UUID Job ID -> original prompt/title.
    by_job_id: HashMap<String, String>,
    /// Lower-cased filename stem -> original prompt/title.
    by_stem: HashMap<String, String>,
}

impl LogIndex {
    pub fn is_empty(&self) -> bool {
        self.by_job_id.is_empty() && self.by_stem.is_empty()
    }

    pub fn len(&self) -> usize {
        self.by_job_id.len().max(self.by_stem.len())
    }

    fn insert(&mut self, job_id: Option<String>, filename: Option<&str>, prompt: &str) {
        let prompt = prompt.trim();
        if prompt.is_empty() {
            return;
        }
        if let Some(id) = job_id {
            self.by_job_id
                .entry(id.to_ascii_lowercase())
                .or_insert_with(|| prompt.to_string());
        }
        if let Some(name) = filename {
            if let Some(stem) = file_stem_of(name) {
                self.by_stem
                    .entry(stem.to_ascii_lowercase())
                    .or_insert_with(|| prompt.to_string());
            }
        }
    }

    /// Priority 1 lookup: Job ID from the filename, then filename stem.
    /// Returns the prompt and the Job ID that matched (if any).
    pub fn lookup(&self, filename: &str) -> Option<(String, Option<String>)> {
        if let Some(job_id) = extract_job_id(filename) {
            if let Some(prompt) = self.by_job_id.get(&job_id) {
                return Some((prompt.clone(), Some(job_id)));
            }
        }
        if let Some(stem) = file_stem_of(filename) {
            if let Some(prompt) = self.by_stem.get(&stem.to_ascii_lowercase()) {
                return Some((prompt.clone(), extract_job_id(filename)));
            }
        }
        None
    }
}

fn file_stem_of(name: &str) -> Option<String> {
    // Log entries may hold full paths with either separator.
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    if base.is_empty() {
        return None;
    }
    match base.rfind('.') {
        Some(dot) if dot > 0 => Some(base[..dot].to_string()),
        _ => Some(base.to_string()),
    }
}

/// Load a JSON export log. CSV and other formats are not supported.
pub fn load_log(path: &Path) -> AppResult<LogIndex> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if extension != "json" {
        return Err(AppError::invalid(format!(
            "Only JSON export logs are supported. \"{}\" is not a .json file.",
            path.display()
        )));
    }
    load_log_json(path)
}

/// Column-name hints, best first. Matching is case-insensitive and ignores
/// spaces/underscores, so `Job ID`, `job_id` and `jobId` all match.
const PROMPT_COLUMNS: &[&str] = &[
    "prompt",
    "originalprompt",
    "fullprompt",
    "title",
    "description",
    "caption",
    "text",
    "name",
];
const FILENAME_COLUMNS: &[&str] = &[
    "filename",
    "file",
    "filepath",
    "path",
    "image",
    "imagename",
    "outputfile",
];
const JOB_ID_COLUMNS: &[&str] = &["jobid", "job", "uuid", "id"];

fn normalise_key(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn load_log_json(path: &Path) -> AppResult<LogIndex> {
    let text = std::fs::read_to_string(path)?;
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let mut index = LogIndex::default();
    collect_json_entries(&value, None, &mut index);
    if index.is_empty() {
        return Err(AppError::invalid(format!(
            "No usable entries were found in the log file \"{}\". Expected objects with job_id / filename and prompt / title fields.",
            path.display()
        )));
    }
    Ok(index)
}

/// Walk any reasonable JSON log shape: an array of objects, an object
/// wrapping such an array (`data`/`items`/`results`/...), or a map of
/// Job ID -> prompt / Job ID -> object.
fn collect_json_entries(value: &Value, key_hint: Option<&str>, index: &mut LogIndex) {
    match value {
        Value::Array(items) => {
            for item in items {
                collect_json_entries(item, None, index);
            }
        }
        Value::Object(map) => {
            // A wrapper object holding the real list.
            let mut descended = false;
            for (key, inner) in map {
                let normalised = normalise_key(key);
                if matches!(
                    normalised.as_str(),
                    "data" | "items" | "results" | "logs" | "entries" | "images" | "jobs"
                ) && inner.is_array()
                {
                    collect_json_entries(inner, None, index);
                    descended = true;
                }
            }
            if descended {
                return;
            }

            let prompt = find_json_string(map, PROMPT_COLUMNS);
            match prompt {
                Some(prompt) => {
                    let job_id = find_json_string(map, JOB_ID_COLUMNS)
                        .and_then(|s| extract_job_id(&s))
                        .or_else(|| key_hint.and_then(extract_job_id))
                        .or_else(|| {
                            map.values()
                                .filter_map(|v| v.as_str())
                                .find_map(extract_job_id)
                        });
                    let filename = find_json_string(map, FILENAME_COLUMNS);
                    index.insert(job_id, filename.as_deref(), &prompt);
                }
                None => {
                    // Map shape: { "<uuid>": { ... } } or nested groups.
                    for (key, inner) in map {
                        collect_json_entries(inner, Some(key), index);
                    }
                }
            }
        }
        Value::String(text) => {
            // Map shape: { "<uuid>": "the prompt" }
            if let Some(hint) = key_hint {
                if let Some(job_id) = extract_job_id(hint) {
                    index.insert(Some(job_id), None, text);
                }
            }
        }
        _ => {}
    }
}

fn find_json_string(map: &serde_json::Map<String, Value>, candidates: &[&str]) -> Option<String> {
    for candidate in candidates {
        for (key, value) in map {
            if normalise_key(key) == *candidate {
                if let Some(text) = value.as_str() {
                    let text = text.trim();
                    if !text.is_empty() {
                        return Some(text.to_string());
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Embedded metadata (PNG text chunks + simple XMP scan)
// ---------------------------------------------------------------------------

/// Pick the best prompt-like value from keyword/value metadata pairs.
/// Prompt-like keywords win in `PROMPT_KEYWORDS` order; a long value is used
/// as-is (Midjourney `parameters` text is long by nature).
fn pick_metadata_prompt(pairs: &[(String, String)]) -> Option<String> {
    for keyword in PROMPT_KEYWORDS {
        for (key, value) in pairs {
            if key.trim().eq_ignore_ascii_case(keyword) {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

/// Read PNG `tEXt` / `zTXt` / `iTXt` text chunks via the `png` crate.
/// Returns `None` (never an error) when the file has no usable text, so a
/// damaged image simply falls through to the filename fallback.
pub fn read_png_prompt(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let decoder = png::Decoder::new(file);
    let reader = decoder.read_info().ok()?;
    let info = reader.info();

    let mut pairs: Vec<(String, String)> = Vec::new();
    for chunk in &info.uncompressed_latin1_text {
        pairs.push((chunk.keyword.clone(), chunk.text.clone()));
    }
    for chunk in &info.compressed_latin1_text {
        if let Ok(text) = chunk.get_text() {
            pairs.push((chunk.keyword.clone(), text));
        }
    }
    for chunk in &info.utf8_text {
        if let Ok(text) = chunk.get_text() {
            pairs.push((chunk.keyword.clone(), text));
        }
    }
    pick_metadata_prompt(&pairs)
}

/// Minimal XMP scan for JPEG/WebP: look for a `dc:description` (or
/// `photoshop:Headline` / `dc:title`) value in the first chunk of the file.
/// This is deliberately simple string scanning, not a full EXIF parser.
pub fn read_xmp_prompt(path: &Path) -> Option<String> {
    const MAX_SCAN_BYTES: u64 = 2 * 1024 * 1024;
    let mut file = File::open(path).ok()?;
    let mut buffer = Vec::new();
    file.by_ref()
        .take(MAX_SCAN_BYTES)
        .read_to_end(&mut buffer)
        .ok()?;
    let text = String::from_utf8_lossy(&buffer);
    extract_xmp_description(&text)
}

fn extract_xmp_description(text: &str) -> Option<String> {
    for tag in ["dc:description", "dc:title", "photoshop:Headline"] {
        // Attribute form: dc:description="..."
        if let Some(value) = xmp_attribute_value(text, tag) {
            return Some(value);
        }
        // Element form: <dc:description><rdf:Alt><rdf:li ...>...</rdf:li>
        if let Some(start) = text.find(&format!("<{tag}")) {
            let rest = &text[start..];
            if let Some(li_start) = rest.find("<rdf:li") {
                let after_li = &rest[li_start..];
                if let Some(open_end) = after_li.find('>') {
                    let content = &after_li[open_end + 1..];
                    if let Some(close) = content.find("</rdf:li>") {
                        let value = unescape_xml(content[..close].trim());
                        if !value.is_empty() {
                            return Some(value);
                        }
                    }
                }
            }
        }
    }
    None
}

fn xmp_attribute_value(text: &str, tag: &str) -> Option<String> {
    let needle = format!("{tag}=\"");
    let start = text.find(&needle)? + needle.len();
    let end = text[start..].find('"')? + start;
    let value = unescape_xml(text[start..end].trim());
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn unescape_xml(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Priority 2: embedded metadata for one image file.
pub fn read_embedded_prompt(path: &Path) -> Option<String> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "png" => read_png_prompt(path),
        "jpg" | "jpeg" | "webp" => read_xmp_prompt(path),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Scanning
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct ScannedFile {
    pub source_path: String,
    pub filename: String,
    pub original_prompt: String,
    /// `"log"`, `"metadata"` or `"filename_fallback"`.
    pub source_type: String,
    pub job_id: Option<String>,
    pub original_prefix: String,
    pub safe_folder_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrefixGroup {
    pub original_prefix: String,
    pub safe_folder_name: String,
    pub count: usize,
    pub files: Vec<ScannedFile>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanResult {
    pub source_dir: String,
    pub total_files: usize,
    pub group_count: usize,
    pub groups: Vec<PrefixGroup>,
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .map(|e| IMAGE_EXTENSIONS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn collect_image_paths(source_dir: &Path, recursive: bool) -> AppResult<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> = Vec::new();
    if recursive {
        for entry in WalkDir::new(source_dir).follow_links(false) {
            let entry = entry.map_err(|e| AppError::invalid(e.to_string()))?;
            if entry.file_type().is_file() && is_image(entry.path()) {
                paths.push(entry.path().to_path_buf());
            }
        }
    } else {
        for entry in std::fs::read_dir(source_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && is_image(&path) {
                paths.push(path);
            }
        }
    }
    paths.sort();
    Ok(paths)
}

/// Scan a folder and group its images by exact leading prefix or trailing
/// suffix (`group_by` is `"prefix"` or `"suffix"`).
/// This is the synchronous core; the Tauri command runs it in
/// `spawn_blocking` so the UI never freezes.
pub fn scan_folder_sync(
    source_dir: &str,
    log_path: Option<&str>,
    recursive: bool,
    group_by: &str,
) -> AppResult<ScanResult> {
    let use_suffix = match group_by {
        "prefix" => false,
        "suffix" => true,
        _ => {
            return Err(AppError::invalid(
                "Group by must be either \"prefix\" or \"suffix\".",
            ))
        }
    };
    let source = Path::new(source_dir.trim());
    if source_dir.trim().is_empty() {
        return Err(AppError::invalid("Select a source folder first."));
    }
    if !source.is_dir() {
        return Err(AppError::not_found(format!(
            "Source folder does not exist or is not a folder: {}",
            source.display()
        )));
    }

    let log_index = match log_path {
        Some(path) if !path.trim().is_empty() => {
            let log_file = Path::new(path.trim());
            if !log_file.is_file() {
                return Err(AppError::not_found(format!(
                    "Log file does not exist: {}",
                    log_file.display()
                )));
            }
            Some(load_log(log_file)?)
        }
        _ => None,
    };

    let paths = collect_image_paths(source, recursive)?;

    // Groups keep first-appearance order (paths are sorted, so this is
    // deterministic) and are keyed by exact prefix string equality.
    let mut groups: Vec<PrefixGroup> = Vec::new();
    let mut group_index: HashMap<String, usize> = HashMap::new();

    for path in &paths {
        let filename = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let stem = path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| filename.clone());

        let (original_prompt, source_type, job_id) =
            recover_prompt(path, &filename, &stem, &log_index);
        let group_key = if use_suffix {
            extract_suffix(&original_prompt)
        } else {
            extract_prefix(&original_prompt)
        };
        let safe_folder_name = if use_suffix {
            to_windows_safe_suffix_folder(&group_key)
        } else {
            to_windows_safe_folder(&group_key)
        };

        let file = ScannedFile {
            source_path: path.to_string_lossy().to_string(),
            filename,
            original_prompt,
            source_type,
            job_id,
            original_prefix: group_key.clone(),
            safe_folder_name: safe_folder_name.clone(),
        };

        let index = *group_index
            .entry(group_key.clone())
            .or_insert_with(|| {
                groups.push(PrefixGroup {
                    original_prefix: group_key.clone(),
                    safe_folder_name: safe_folder_name.clone(),
                    count: 0,
                    files: Vec::new(),
                });
                groups.len() - 1
            });
        groups[index].files.push(file);
        groups[index].count = groups[index].files.len();
    }

    // Present real groups first; "No_Prefix" / "No_Suffix" always goes last.
    let no_key = if use_suffix {
        crate::prefix::NO_SUFFIX
    } else {
        crate::prefix::NO_PREFIX
    };
    groups.sort_by_key(|g| g.original_prefix == no_key);

    Ok(ScanResult {
        source_dir: source.to_string_lossy().to_string(),
        total_files: paths.len(),
        group_count: groups.len(),
        groups,
    })
}

fn recover_prompt(
    path: &Path,
    filename: &str,
    stem: &str,
    log_index: &Option<LogIndex>,
) -> (String, String, Option<String>) {
    // Priority 1: export log, by Job ID then filename stem.
    if let Some(index) = log_index {
        if let Some((prompt, job_id)) = index.lookup(filename) {
            return (prompt, "log".to_string(), job_id);
        }
    }
    // Priority 2: embedded metadata.
    if let Some(prompt) = read_embedded_prompt(path) {
        return (prompt, "metadata".to_string(), extract_job_id(filename));
    }
    // Priority 3: filename fallback (Windows may have sanitised symbols).
    (
        stem.to_string(),
        "filename_fallback".to_string(),
        extract_job_id(filename),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "file-assistant-test-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    const UUID_A: &str = "8f0c5c48-7e04-466a-9c91-62c5b90e200d";
    const UUID_B: &str = "1b2c3d4e-5f60-4a7b-8c9d-0e1f2a3b4c5d";

    #[test]
    fn extracts_uuid_job_ids() {
        assert_eq!(
            extract_job_id(&format!("saro_{UUID_A}_0.png")).as_deref(),
            Some(UUID_A)
        );
        assert_eq!(extract_job_id("no id here.png"), None);
    }

    #[test]
    fn rejects_csv_and_other_non_json_logs() {
        let dir = temp_dir("csv-rejected");
        let log_path = dir.join("log.csv");
        std::fs::write(
            &log_path,
            format!("job_id,filename,prompt\n{UUID_A},ignored.png,\"_: Template\"\n"),
        )
        .unwrap();
        assert!(
            load_log(&log_path).is_err(),
            "CSV logs must be rejected"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn loads_json_log_array_and_map_shapes() {
        let dir = temp_dir("json-log");

        let array_path = dir.join("log.json");
        std::fs::write(
            &array_path,
            format!(
                r#"[{{"jobId": "{UUID_A}", "title": "_! Neon city poster"}},
                    {{"filename": "beach.jpg", "prompt": "._ Beach template"}}]"#
            ),
        )
        .unwrap();
        let index = load_log(&array_path).expect("json array log loads");
        assert_eq!(
            index.lookup(&format!("x_{UUID_A}.png")).unwrap().0,
            "_! Neon city poster"
        );
        assert_eq!(index.lookup("beach.jpg").unwrap().0, "._ Beach template");

        let map_path = dir.join("map.json");
        std::fs::write(
            &map_path,
            format!(r#"{{"{UUID_B}": "..._ Forest concept art"}}"#),
        )
        .unwrap();
        let index = load_log(&map_path).expect("json map log loads");
        assert_eq!(
            index.lookup(&format!("y_{UUID_B}_1.webp")).unwrap().0,
            "..._ Forest concept art"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn write_png_with_text(path: &Path, keyword: &str, text: &str) {
        let file = File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, 2, 2);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .add_text_chunk(keyword.to_string(), text.to_string())
            .expect("add tEXt chunk");
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0])
            .unwrap();
        writer.finish().unwrap();
    }

    #[test]
    fn reads_png_text_metadata() {
        let dir = temp_dir("png-meta");
        let png_path = dir.join("image.png");
        write_png_with_text(&png_path, "Description", "...._ Deep space template");
        assert_eq!(
            read_png_prompt(&png_path).as_deref(),
            Some("...._ Deep space template")
        );

        // Prompt-like keywords beat Software even when Software comes first.
        let pairs = vec![
            ("Software".to_string(), "Midjourney".to_string()),
            ("prompt".to_string(), "_: Real prompt".to_string()),
        ];
        assert_eq!(
            pick_metadata_prompt(&pairs).as_deref(),
            Some("_: Real prompt")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_xmp_description() {
        let xmp = r#"<x:xmpmeta><rdf:RDF><rdf:Description>
            <dc:description><rdf:Alt><rdf:li xml:lang="x-default">_. Spirit concept &amp; art</rdf:li></rdf:Alt></dc:description>
            </rdf:Description></rdf:RDF></x:xmpmeta>"#;
        assert_eq!(
            extract_xmp_description(xmp).as_deref(),
            Some("_. Spirit concept & art")
        );
        assert_eq!(extract_xmp_description("no xmp here"), None);
    }

    #[test]
    fn scan_groups_by_exact_prefix_with_log_priority() {
        let dir = temp_dir("scan");
        let log_path = dir.join("log.json");
        std::fs::write(
            &log_path,
            format!(
                r#"[{{"job_id":"{UUID_A}","prompt":"._ Dot underscore template"}},
                    {{"job_id":"{UUID_B}","prompt":".._ Double dot template"}}]"#
            ),
        )
        .unwrap();

        // Two log-matched PNGs (empty files are fine: the log wins first),
        // one metadata PNG, one filename-fallback JPG, one ignored text file.
        File::create(dir.join(format!("a_{UUID_A}.png"))).unwrap();
        File::create(dir.join(format!("b_{UUID_B}.png"))).unwrap();
        write_png_with_text(
            &dir.join("c_meta.png"),
            "Description",
            "_: Metadata template",
        );
        File::create(dir.join("plain_poster.jpg")).unwrap();
        let mut txt = File::create(dir.join("notes.txt")).unwrap();
        writeln!(txt, "not an image").unwrap();

        let result = scan_folder_sync(
            dir.to_str().unwrap(),
            Some(log_path.to_str().unwrap()),
            false,
            "prefix",
        )
        .expect("scan succeeds");

        assert_eq!(result.total_files, 4);
        assert_eq!(result.group_count, 4);
        let prefixes: Vec<&str> = result
            .groups
            .iter()
            .map(|g| g.original_prefix.as_str())
            .collect();
        assert!(prefixes.contains(&"._"));
        assert!(prefixes.contains(&".._"));
        assert!(prefixes.contains(&"_:"));
        assert!(prefixes.contains(&"No_Prefix"));

        let metadata_group = result
            .groups
            .iter()
            .find(|g| g.original_prefix == "_:")
            .unwrap();
        assert_eq!(metadata_group.files[0].source_type, "metadata");

        let fallback_group = result
            .groups
            .iter()
            .find(|g| g.original_prefix == "No_Prefix")
            .unwrap();
        assert_eq!(fallback_group.files[0].source_type, "filename_fallback");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_groups_by_exact_suffix_when_selected() {
        let dir = temp_dir("scan-suffix");
        write_png_with_text(&dir.join("a.png"), "Description", "Alpha title ..");
        write_png_with_text(&dir.join("b.png"), "Description", "Beta title ..");
        write_png_with_text(&dir.join("c.png"), "Description", "Gamma title _:");
        write_png_with_text(&dir.join("d.png"), "Description", "Delta ends with a letter");

        let result = scan_folder_sync(dir.to_str().unwrap(), None, false, "suffix")
            .expect("suffix scan succeeds");
        assert_eq!(result.total_files, 4);
        assert_eq!(result.group_count, 3);
        let keys: Vec<&str> = result
            .groups
            .iter()
            .map(|g| g.original_prefix.as_str())
            .collect();
        assert!(keys.contains(&".."));
        assert!(keys.contains(&"_:"));
        assert!(keys.contains(&"No_Suffix"));
        // No_Suffix always comes last.
        assert_eq!(result.groups.last().unwrap().original_prefix, "No_Suffix");
        assert_eq!(result.groups.last().unwrap().safe_folder_name, "Group_No_Suffix");
        let dots = result
            .groups
            .iter()
            .find(|g| g.original_prefix == "..")
            .unwrap();
        assert_eq!(dots.files.len(), 2);
        assert!(dots.safe_folder_name.starts_with("sfx_dot_dot_"));

        assert!(scan_folder_sync(dir.to_str().unwrap(), None, false, "other").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
