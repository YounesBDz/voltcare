//! Disk usage by immediate child of a directory.

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::fsutil::{MAX_DEPTH, is_link_like};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiskEntry {
    pub name: String,
    pub bytes: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskReport {
    pub entries: Vec<DiskEntry>,
    pub total_files: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskError {
    NotFound,
    NotADirectory,
}

/// Analyze immediate children of `root`.
///
/// Directories contribute the recursive total of regular files below them, files their own
/// size. Symlinks/reparse points and unreadable entries are skipped silently. Entries are
/// sorted by bytes descending, ties by name ascending.
pub fn analyze(root: &Path) -> Result<DiskReport, DiskError> {
    let meta = match fs::metadata(root) {
        Ok(meta) => meta,
        Err(_) => return Err(DiskError::NotFound),
    };
    if !meta.is_dir() {
        return Err(DiskError::NotADirectory);
    }

    let mut collected: Vec<(DiskEntry, u64)> = Vec::new();
    if let Ok(read) = fs::read_dir(root) {
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_link_like(&meta) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if meta.is_dir() {
                let (files, bytes) = dir_totals(&path, 0);
                collected.push((
                    DiskEntry {
                        name,
                        bytes,
                        is_dir: true,
                    },
                    files,
                ));
            } else if meta.is_file() {
                collected.push((
                    DiskEntry {
                        name,
                        bytes: meta.len(),
                        is_dir: false,
                    },
                    1,
                ));
            }
        }
    }

    collected.sort_by(|a, b| {
        b.0.bytes
            .cmp(&a.0.bytes)
            .then_with(|| a.0.name.cmp(&b.0.name))
    });
    let total_files = collected.iter().map(|(_, files)| *files).sum();
    let total_bytes = collected.iter().map(|(entry, _)| entry.bytes).sum();
    let entries = collected.into_iter().map(|(entry, _)| entry).collect();
    Ok(DiskReport {
        entries,
        total_files,
        total_bytes,
    })
}

/// Recursive count of regular files and their sizes below `dir`.
fn dir_totals(dir: &Path, depth: usize) -> (u64, u64) {
    if depth > MAX_DEPTH {
        return (0, 0);
    }
    let Ok(read) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut files = 0u64;
    let mut bytes = 0u64;
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if is_link_like(&meta) {
            continue;
        }
        if meta.is_dir() {
            let (child_files, child_bytes) = dir_totals(&path, depth + 1);
            files += child_files;
            bytes += child_bytes;
        } else if meta.is_file() {
            files += 1;
            bytes += meta.len();
        }
    }
    (files, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use std::fs::File;
    use std::io::Write;

    fn write_file(path: &Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut file = File::create(path).unwrap();
        file.write_all(&vec![b'x'; bytes]).unwrap();
    }

    #[test]
    fn totals_and_sorting_match_the_spec() {
        let temp = TempDir::new("disk-analyze");
        let root = temp.path();
        write_file(&root.join("system.json"), 1196);
        write_file(&root.join("Users/User/AppData/Local/Temp/a.tmp"), 2048);
        write_file(&root.join("Users/User/AppData/Local/Temp/sub/b.tmp"), 1024);
        write_file(
            &root.join("Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/cache.bin"),
            4096,
        );
        write_file(&root.join("Windows/Temp/old.log"), 512);
        write_file(&root.join("$Recycle.Bin/$RABC123.txt"), 100);

        let report = analyze(root).unwrap();
        let listed: Vec<(String, u64, bool)> = report
            .entries
            .iter()
            .map(|e| (e.name.clone(), e.bytes, e.is_dir))
            .collect();
        assert_eq!(
            listed,
            vec![
                ("Users".to_string(), 7168, true),
                ("system.json".to_string(), 1196, false),
                ("Windows".to_string(), 512, true),
                ("$Recycle.Bin".to_string(), 100, true),
            ]
        );
        assert_eq!(report.total_files, 6);
        assert_eq!(report.total_bytes, 1196 + 7168 + 512 + 100);

        // `Windows` has one immediate child: the `Temp` directory holding old.log.
        let windows = analyze(&root.join("Windows")).unwrap();
        assert_eq!(windows.total_files, 1);
        assert_eq!(windows.total_bytes, 512);
        assert_eq!(
            windows.entries,
            vec![DiskEntry {
                name: "Temp".to_string(),
                bytes: 512,
                is_dir: true
            }]
        );

        // One level deeper, the file itself is the only entry.
        let windows_temp = analyze(&root.join("Windows/Temp")).unwrap();
        assert_eq!(windows_temp.total_files, 1);
        assert_eq!(windows_temp.total_bytes, 512);
        assert_eq!(
            windows_temp.entries,
            vec![DiskEntry {
                name: "old.log".to_string(),
                bytes: 512,
                is_dir: false
            }]
        );
    }

    #[test]
    fn ties_are_broken_by_name_ascending() {
        let temp = TempDir::new("disk-ties");
        let root = temp.path();
        write_file(&root.join("b.txt"), 10);
        write_file(&root.join("a.txt"), 10);
        write_file(&root.join("c.txt"), 20);
        let report = analyze(root).unwrap();
        let names: Vec<&str> = report.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["c.txt", "a.txt", "b.txt"]);
    }

    #[test]
    fn empty_directory_has_no_entries() {
        let temp = TempDir::new("disk-empty");
        let report = analyze(temp.path()).unwrap();
        assert!(report.entries.is_empty());
        assert_eq!(report.total_files, 0);
        assert_eq!(report.total_bytes, 0);
    }

    #[test]
    fn missing_path_and_file_path_are_distinguished() {
        let temp = TempDir::new("disk-errors");
        let root = temp.path();
        assert_eq!(analyze(&root.join("nope")), Err(DiskError::NotFound));
        let file = root.join("file.txt");
        write_file(&file, 1);
        assert_eq!(analyze(&file), Err(DiskError::NotADirectory));
    }
}
