//! Exact leading-prefix extraction and Windows-safe folder naming.
//!
//! The one rule that must never be broken: prefixes are compared by exact
//! string equality. `._`, `.._`, `..._` and `...._` are four different
//! groups, and so are `_:`, `_!`, `_.` and `_..`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::error::{AppError, AppResult};

/// Prefix assigned when a prompt starts directly with a letter.
pub const NO_PREFIX: &str = "No_Prefix";

/// Suffix assigned when a prompt ends directly with a letter.
pub const NO_SUFFIX: &str = "No_Suffix";

/// Characters Windows NTFS forbids inside a file or folder name.
pub const FORBIDDEN_CHARS: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// Extract the exact leading symbol prefix of a recovered prompt.
///
/// Leading whitespace is trimmed, then every character up to (but not
/// including) the first alphabetic character is collected. Trailing
/// whitespace is trimmed from the collected slice. If nothing is left
/// (the prompt starts with a letter) the result is `"No_Prefix"`.
pub fn extract_prefix(prompt: &str) -> String {
    let trimmed = prompt.trim_start();
    let prefix: String = trimmed.chars().take_while(|c| !c.is_alphabetic()).collect();
    let prefix = prefix.trim_end();
    if prefix.is_empty() {
        NO_PREFIX.to_string()
    } else {
        prefix.to_string()
    }
}

/// Extract the exact trailing symbol suffix of a recovered prompt.
///
/// Mirror of `extract_prefix`: trailing whitespace is trimmed, then every
/// character after the last alphabetic character is collected and leading
/// whitespace is trimmed from it. If nothing is left (the prompt ends with
/// a letter) the result is `"No_Suffix"`.
pub fn extract_suffix(prompt: &str) -> String {
    let trimmed = prompt.trim_end();
    let reversed: Vec<char> = trimmed
        .chars()
        .rev()
        .take_while(|c| !c.is_alphabetic())
        .collect();
    let suffix: String = reversed.into_iter().rev().collect();
    let suffix = suffix.trim_start();
    if suffix.is_empty() {
        NO_SUFFIX.to_string()
    } else {
        suffix.to_string()
    }
}

/// Spell every symbol out (`dot_`, `us_`, `colon_`, `bang_`, ...).
fn encode_symbols(symbols: &str) -> String {
    let mut encoded = String::new();
    for ch in symbols.chars() {
        match ch {
            '.' => encoded.push_str("dot_"),
            '_' => encoded.push_str("us_"),
            ':' => encoded.push_str("colon_"),
            '!' => encoded.push_str("bang_"),
            '\\' => encoded.push_str("bslash_"),
            '/' => encoded.push_str("fslash_"),
            '*' => encoded.push_str("star_"),
            '?' => encoded.push_str("qmark_"),
            '"' => encoded.push_str("quote_"),
            '<' => encoded.push_str("lt_"),
            '>' => encoded.push_str("gt_"),
            '|' => encoded.push_str("pipe_"),
            ' ' => encoded.push_str("sp_"),
            other => {
                encoded.push_str("ch_");
                encoded.push(other);
            }
        }
    }
    encoded
}

/// 4-hex-digit hash of the exact group key, so distinct keys never collide.
fn short_hash(key: &str) -> u16 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    (hasher.finish() & 0xFFFF) as u16
}

/// Encode a prefix into a collision-free, Windows-safe folder name.
///
/// Every symbol is spelled out (`dot_`, `us_`, `colon_`, `bang_`, ...) and a
/// 4-hex-digit hash of the exact prefix is appended, so distinct prefixes
/// such as `._` and `.._` can never land in the same folder and no NTFS
/// forbidden character or trailing dot can appear.
pub fn to_windows_safe_folder(prefix: &str) -> String {
    if prefix == NO_PREFIX {
        return "Group_No_Prefix".to_string();
    }
    format!(
        "pfx_{}_{:04x}",
        encode_symbols(prefix).trim_end_matches('_'),
        short_hash(prefix)
    )
}

/// Mirror of `to_windows_safe_folder` for suffix groups: uses the `sfx_`
/// marker so suffix folders never collide with prefix folders.
pub fn to_windows_safe_suffix_folder(suffix: &str) -> String {
    if suffix == NO_SUFFIX {
        return "Group_No_Suffix".to_string();
    }
    format!(
        "sfx_{}_{:04x}",
        encode_symbols(suffix).trim_end_matches('_'),
        short_hash(suffix)
    )
}

/// Validate a (possibly user-edited) destination folder name.
///
/// Rejects empty names, NTFS forbidden characters, path separators and
/// traversal (`"."`, `".."`, embedded `/` or `\`), trailing dots/spaces
/// (which Windows silently strips), leading spaces, control characters and
/// reserved Windows device names. The error message names the exact problem
/// so the UI can show it as-is.
pub fn validate_folder_name(name: &str) -> AppResult<()> {
    if name.is_empty() {
        return Err(AppError::invalid("Folder name cannot be empty."));
    }
    if name != name.trim() {
        return Err(AppError::invalid(format!(
            "Folder name \"{name}\" cannot start or end with a space."
        )));
    }
    if name == "." || name == ".." {
        return Err(AppError::invalid(format!(
            "Folder name \"{name}\" is not allowed."
        )));
    }
    if name.ends_with('.') {
        return Err(AppError::invalid(format!(
            "Folder name \"{name}\" cannot end with a dot (Windows strips trailing dots)."
        )));
    }
    for ch in name.chars() {
        if FORBIDDEN_CHARS.contains(&ch) {
            return Err(AppError::invalid(format!(
                "Folder name \"{name}\" contains \"{ch}\", which Windows does not allow in folder names."
            )));
        }
        if ch.is_control() {
            return Err(AppError::invalid(format!(
                "Folder name \"{name}\" contains a control character, which Windows does not allow."
            )));
        }
    }
    // Reserved DOS device names are still illegal on modern Windows, with or
    // without an extension ("CON", "con.txt", "COM1", ...).
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if reserved {
        return Err(AppError::invalid(format!(
            "Folder name \"{name}\" is a reserved Windows device name."
        )));
    }
    if name.chars().count() > 200 {
        return Err(AppError::invalid(format!(
            "Folder name \"{name}\" is too long (200 characters maximum)."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every row of the specification's Required Test Cases table.
    #[test]
    fn extracts_exact_prefixes_from_spec_table() {
        let cases: &[(&str, &str)] = &[
            ("_: Abstract Modern social media template...", "_:"),
            ("_! Abstract Modern social media template...", "_!"),
            ("._ Modern social media template...", "._"),
            (".._ Modern social media template...", ".._"),
            ("..._ Modern social media template...", "..._"),
            ("...._ Modern social media template...", "...._"),
            ("_. Spirit concept art...", "_."),
            ("_.. Pandora landscape...", "_.."),
            ("Abstract Modern background...", "No_Prefix"),
        ];
        for (prompt, expected) in cases {
            assert_eq!(
                extract_prefix(prompt),
                *expected,
                "prompt {prompt:?} should give prefix {expected:?}"
            );
        }
    }

    #[test]
    fn extracts_exact_suffixes() {
        assert_eq!(extract_suffix("Title ends with .."), "..");
        assert_eq!(extract_suffix("Title ends with _:"), "_:");
        assert_eq!(extract_suffix("Title ends with !!"), "!!");
        assert_eq!(extract_suffix("Title ends with a letter"), "No_Suffix");
        assert_eq!(extract_suffix("   ..   "), "..");
        assert_eq!(extract_suffix(""), "No_Suffix");
        assert_eq!(extract_suffix("ends with 123"), "123");
    }

    #[test]
    fn suffix_folder_names_are_unique_windows_safe_and_distinct_from_prefix() {
        let suffixes = ["..", ".._", "_:", "!!", "No_Suffix"];
        let names: Vec<String> = suffixes
            .iter()
            .map(|s| to_windows_safe_suffix_folder(s))
            .collect();
        let unique: HashSet<&String> = names.iter().collect();
        assert_eq!(unique.len(), names.len());
        assert!(to_windows_safe_suffix_folder("..").starts_with("sfx_dot_dot_"));
        assert_eq!(to_windows_safe_suffix_folder("No_Suffix"), "Group_No_Suffix");
        for name in &names {
            validate_folder_name(name)
                .unwrap_or_else(|e| panic!("generated suffix folder {name:?} should validate: {e}"));
        }
        // Same string as a prefix gets a different folder name.
        assert_ne!(to_windows_safe_folder(".."), to_windows_safe_suffix_folder(".."));
    }

    #[test]
    fn repeated_symbols_are_never_collapsed() {
        let prefixes = ["._", ".._", "..._", "...._", "_:", "_!", "_.", "_.."];
        let unique: HashSet<&str> = prefixes.iter().copied().collect();
        assert_eq!(unique.len(), prefixes.len());
        // Each one really is what extraction returns for a matching prompt.
        for prefix in prefixes {
            assert_eq!(extract_prefix(&format!("{prefix} Title")), prefix);
        }
    }

    #[test]
    fn leading_and_trailing_whitespace_is_handled() {
        assert_eq!(extract_prefix("   _: Title"), "_:");
        assert_eq!(extract_prefix("\t.._  Title"), ".._");
        assert_eq!(extract_prefix("   Title"), "No_Prefix");
        assert_eq!(extract_prefix(""), "No_Prefix");
        assert_eq!(extract_prefix("123 numbers first"), "123");
    }

    #[test]
    fn safe_folder_names_are_unique_and_windows_safe() {
        let prefixes = [
            "_:",
            "_!",
            "._",
            ".._",
            "..._",
            "...._",
            "_.",
            "_..",
            "No_Prefix",
        ];
        let names: Vec<String> = prefixes.iter().map(|p| to_windows_safe_folder(p)).collect();

        let unique: HashSet<&String> = names.iter().collect();
        assert_eq!(
            unique.len(),
            names.len(),
            "folder names must be unique: {names:?}"
        );

        for name in &names {
            assert!(!name.is_empty());
            assert!(
                !name.ends_with('.') && !name.ends_with(' '),
                "no trailing dot/space: {name}"
            );
            for ch in name.chars() {
                assert!(
                    !FORBIDDEN_CHARS.contains(&ch),
                    "folder name {name:?} contains forbidden character {ch:?}"
                );
            }
            validate_folder_name(name)
                .unwrap_or_else(|e| panic!("generated name {name:?} should validate: {e}"));
        }
    }

    #[test]
    fn safe_folder_name_encoding_is_lossless_and_readable() {
        assert!(to_windows_safe_folder("_:").starts_with("pfx_us_colon_"));
        assert!(to_windows_safe_folder("_!").starts_with("pfx_us_bang_"));
        assert!(to_windows_safe_folder("._").starts_with("pfx_dot_us_"));
        assert!(to_windows_safe_folder(".._").starts_with("pfx_dot_dot_us_"));
        assert_eq!(to_windows_safe_folder("No_Prefix"), "Group_No_Prefix");
        // Same prefix in, same folder out (deterministic).
        assert_eq!(
            to_windows_safe_folder("..._"),
            to_windows_safe_folder("..._")
        );
    }

    #[test]
    fn validate_folder_name_rejects_unsafe_names() {
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a\\b",
            "../escape",
            "name:",
            "name*",
            "name?",
            "name\"",
            "name<",
            "name>",
            "name|",
            "trailing.",
            "trailing ",
            " leading",
            "CON",
            "con.txt",
            "COM1",
        ] {
            assert!(
                validate_folder_name(bad).is_err(),
                "{bad:?} should be rejected"
            );
        }
        for good in [
            "Group_No_Prefix",
            "pfx_dot_us_1a2b",
            "My Folder 2026",
            "a.b",
        ] {
            assert!(
                validate_folder_name(good).is_ok(),
                "{good:?} should be accepted"
            );
        }
    }
}
