//! Shared output formatting: human-readable sizes, percentages, paths and pluralization.

use std::path::Path;

const UNITS: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];

/// Format a byte count with binary units: `<n> B` below 1024, otherwise one decimal place
/// and the largest unit that keeps the value `< 1024`.
pub fn human_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    for unit in UNITS {
        value /= 1024.0;
        if value < 1024.0 {
            return format!("{value:.1} {unit}");
        }
    }
    // Values of 1024 TiB and above stay in TiB instead of growing past the unit table.
    format!("{value:.1} TiB")
}

/// Integer percentage rounded half up; a zero total is 0%.
pub fn percent(part: u64, whole: u64) -> u64 {
    if whole == 0 {
        return 0;
    }
    let scaled = part as u128 * 100 + whole as u128 / 2;
    (scaled / whole as u128) as u64
}

/// Normalize a path for display: forward slashes, no trailing slash (except `/` and drive
/// roots such as `C:/`).
pub fn normalize_display(input: &str) -> String {
    let replaced = input.replace('\\', "/");
    let mut text = replaced.as_str();
    while text.len() > 1 && text.ends_with('/') {
        let bytes = text.as_bytes();
        let drive_root = bytes.len() == 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
        if drive_root {
            break;
        }
        text = &text[..text.len() - 1];
    }
    text.to_string()
}

/// Display form of a filesystem path.
pub fn display_path(path: &Path) -> String {
    normalize_display(&path.to_string_lossy())
}

/// Join a display root and a relative path with a single `/`.
pub fn join_display(root: &str, rel: &str) -> String {
    let base = normalize_display(root);
    let rel = rel.trim_start_matches('/');
    if base.is_empty() {
        rel.to_string()
    } else if base.ends_with('/') {
        format!("{base}{rel}")
    } else {
        format!("{base}/{rel}")
    }
}

/// `singular` only for exactly one, `plural` otherwise (including zero).
pub fn plural(count: u64, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_bytes_uses_binary_units() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(100), "100 B");
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1023), "1023 B");
        assert_eq!(human_bytes(1024), "1.0 KiB");
        assert_eq!(human_bytes(1536), "1.5 KiB");
        assert_eq!(human_bytes(2048), "2.0 KiB");
        assert_eq!(human_bytes(7780), "7.6 KiB");
        assert_eq!(human_bytes(8976), "8.8 KiB");
        assert_eq!(human_bytes(1196), "1.2 KiB");
        assert_eq!(human_bytes(1048576), "1.0 MiB");
        assert_eq!(human_bytes(524288000), "500.0 MiB");
        assert_eq!(human_bytes(943718400), "900.0 MiB");
        assert_eq!(human_bytes(8589934592), "8.0 GiB");
        assert_eq!(human_bytes(17179869184), "16.0 GiB");
        assert_eq!(human_bytes(536870912000), "500.0 GiB");
        assert_eq!(human_bytes(107374182400), "100.0 GiB");
        assert_eq!(human_bytes(1099511627776), "1.0 TiB");
        // Beyond TiB the value keeps growing in TiB instead of overflowing to a fake unit.
        assert_eq!(human_bytes(1099511627776 * 1024), "1024.0 TiB");
    }

    #[test]
    fn percent_rounds_half_up() {
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(5, 0), 0);
        assert_eq!(percent(8589934592, 17179869184), 50);
        assert_eq!(percent(107374182400, 536870912000), 20);
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(2, 3), 67);
        assert_eq!(percent(1, 8), 13); // 12.5 rounds up
        assert_eq!(percent(3, 8), 38); // 37.5 rounds up
        assert_eq!(percent(1, 200), 1); // 0.5 rounds up
        assert_eq!(percent(1, 201), 0); // 0.497... rounds down
        assert_eq!(percent(100, 100), 100);
        assert_eq!(percent(3, 2), 150);
    }

    #[test]
    fn normalize_display_uses_forward_slashes_without_trailing_slash() {
        assert_eq!(normalize_display("fixture"), "fixture");
        assert_eq!(normalize_display("fixture/"), "fixture");
        assert_eq!(normalize_display("fixture///"), "fixture");
        assert_eq!(normalize_display(r"fixture\Windows\"), "fixture/Windows");
        assert_eq!(
            normalize_display(r"C:\Users\User\Temp\a.tmp"),
            "C:/Users/User/Temp/a.tmp"
        );
        assert_eq!(normalize_display(r"C:\"), "C:/");
        assert_eq!(normalize_display("C:/"), "C:/");
        assert_eq!(normalize_display("/"), "/");
        assert_eq!(normalize_display("//"), "/");
        assert_eq!(normalize_display(""), "");
    }

    #[test]
    fn join_display_handles_roots() {
        assert_eq!(
            join_display("fixture", "system.json"),
            "fixture/system.json"
        );
        assert_eq!(
            join_display("fixture/", "system.json"),
            "fixture/system.json"
        );
        assert_eq!(
            join_display(r"fixture\", "system.json"),
            "fixture/system.json"
        );
        assert_eq!(join_display("/", "system.json"), "/system.json");
        assert_eq!(join_display("C:/", "system.json"), "C:/system.json");
        assert_eq!(join_display(r"C:\", "system.json"), "C:/system.json");
        assert_eq!(join_display("", "system.json"), "system.json");
    }

    #[test]
    fn plural_handles_zero_one_many() {
        assert_eq!(plural(0, "file", "files"), "files");
        assert_eq!(plural(1, "file", "files"), "file");
        assert_eq!(plural(2, "file", "files"), "files");
    }
}
