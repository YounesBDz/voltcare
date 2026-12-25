//! Junk file discovery and deletion.
//!
//! Junk lives in five fixed categories (fixed order: user-temp, system-temp, recycle-bin,
//! chrome-cache, edge-cache). Files are listed recursively; each category is sorted by path
//! ascending. Symlinks and reparse points are never followed or listed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::format::display_path;
use crate::fsutil::{MAX_DEPTH, is_link_like};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JunkCategory {
    UserTemp,
    SystemTemp,
    RecycleBin,
    ChromeCache,
    EdgeCache,
}

impl JunkCategory {
    /// Categories in their fixed reporting order.
    pub const ALL: [JunkCategory; 5] = [
        Self::UserTemp,
        Self::SystemTemp,
        Self::RecycleBin,
        Self::ChromeCache,
        Self::EdgeCache,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::UserTemp => "user-temp",
            Self::SystemTemp => "system-temp",
            Self::RecycleBin => "recycle-bin",
            Self::ChromeCache => "chrome-cache",
            Self::EdgeCache => "edge-cache",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JunkFile {
    pub category: JunkCategory,
    pub path: PathBuf,
    /// Path as printed in text and JSON output (`/` separators).
    pub display: String,
    pub bytes: u64,
}

/// Result of trying to delete one junk file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteOutcome {
    pub deleted: bool,
    /// Present only when the deletion failed.
    pub error: Option<String>,
}

/// Collect junk files from the given category directories.
///
/// Categories come in the fixed order, files inside a category sorted by display path.
/// Missing or unreadable directories count as empty.
pub fn scan_junk(dirs: &[(JunkCategory, PathBuf)]) -> Vec<JunkFile> {
    let mut all = Vec::new();
    for category in JunkCategory::ALL {
        for (cat, dir) in dirs {
            if *cat != category {
                continue;
            }
            let mut found = Vec::new();
            walk_junk(category, dir, 0, &mut found);
            found.sort_by(|a, b| a.display.cmp(&b.display));
            all.extend(found);
        }
    }
    all
}

fn walk_junk(category: JunkCategory, dir: &Path, depth: usize, out: &mut Vec<JunkFile>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return;
    };
    if is_link_like(&meta) || !meta.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if is_link_like(&meta) {
            continue;
        }
        let file_type = meta.file_type();
        if file_type.is_dir() {
            walk_junk(category, &path, depth + 1, out);
        } else if file_type.is_file() {
            let display = display_path(&path);
            out.push(JunkFile {
                category,
                path,
                display,
                bytes: meta.len(),
            });
        }
    }
}

/// Short, user-facing reason for a failed deletion.
pub fn delete_failure_reason(err: &io::Error) -> String {
    if let Some(code) = err.raw_os_error() {
        // ERROR_SHARING_VIOLATION / ERROR_LOCK_VIOLATION: the file is held open elsewhere.
        if code == 32 || code == 33 {
            return "file is in use".to_string();
        }
    }
    match err.kind() {
        io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        io::ErrorKind::NotFound => "not found".to_string(),
        _ => "delete failed".to_string(),
    }
}

/// Delete the given files through an injectable deleter.
///
/// Every file is attempted, in order; a failure is recorded and does not stop later files.
pub fn delete_files<F>(files: &[JunkFile], mut deleter: F) -> Vec<DeleteOutcome>
where
    F: FnMut(&JunkFile) -> io::Result<()>,
{
    files
        .iter()
        .map(|file| match deleter(file) {
            Ok(()) => DeleteOutcome {
                deleted: true,
                error: None,
            },
            Err(err) => DeleteOutcome {
                deleted: false,
                error: Some(delete_failure_reason(&err)),
            },
        })
        .collect()
}

/// Delete the given junk files from disk (regular files only, no directory removal).
pub fn delete_files_on_disk(files: &[JunkFile]) -> Vec<DeleteOutcome> {
    delete_files(files, |file| fs::remove_file(&file.path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use std::io::Write;

    fn write_file(path: &Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut file = fs::File::create(path).unwrap();
        file.write_all(&vec![b'x'; bytes]).unwrap();
    }

    fn fixture_dirs(root: &Path) -> Vec<(JunkCategory, PathBuf)> {
        vec![
            (
                JunkCategory::UserTemp,
                root.join("Users/User/AppData/Local/Temp"),
            ),
            (JunkCategory::SystemTemp, root.join("Windows/Temp")),
            (JunkCategory::RecycleBin, root.join("$Recycle.Bin")),
            (
                JunkCategory::ChromeCache,
                root.join("Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache"),
            ),
            (
                JunkCategory::EdgeCache,
                root.join("Users/User/AppData/Local/Microsoft/Edge/User Data/Default/Cache"),
            ),
        ]
    }

    #[test]
    fn scans_categories_in_order_and_sorts_paths() {
        let temp = TempDir::new("junk-scan");
        let root = temp.path();
        let dirs = fixture_dirs(root);
        write_file(&root.join("Users/User/AppData/Local/Temp/z.tmp"), 3);
        write_file(&root.join("Users/User/AppData/Local/Temp/a.tmp"), 1);
        write_file(&root.join("Users/User/AppData/Local/Temp/sub/m.tmp"), 5);
        write_file(&root.join("Windows/Temp/old.log"), 7);
        write_file(&root.join("$Recycle.Bin/$RABC.txt"), 11);
        write_file(
            &root.join("Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/c.bin"),
            13,
        );
        write_file(
            &root.join("Users/User/AppData/Local/Microsoft/Edge/User Data/Default/Cache/e.bin"),
            17,
        );

        let files = scan_junk(&dirs);
        let listed: Vec<(JunkCategory, String, u64)> = files
            .iter()
            .map(|f| (f.category, f.display.clone(), f.bytes))
            .collect();
        let prefix = display_path(root);
        assert_eq!(
            listed,
            vec![
                (
                    JunkCategory::UserTemp,
                    format!("{prefix}/Users/User/AppData/Local/Temp/a.tmp"),
                    1
                ),
                (
                    JunkCategory::UserTemp,
                    format!("{prefix}/Users/User/AppData/Local/Temp/sub/m.tmp"),
                    5
                ),
                (
                    JunkCategory::UserTemp,
                    format!("{prefix}/Users/User/AppData/Local/Temp/z.tmp"),
                    3
                ),
                (
                    JunkCategory::SystemTemp,
                    format!("{prefix}/Windows/Temp/old.log"),
                    7
                ),
                (
                    JunkCategory::RecycleBin,
                    format!("{prefix}/$Recycle.Bin/$RABC.txt"),
                    11
                ),
                (
                    JunkCategory::ChromeCache,
                    format!(
                        "{prefix}/Users/User/AppData/Local/Google/Chrome/User Data/Default/Cache/c.bin"
                    ),
                    13
                ),
                (
                    JunkCategory::EdgeCache,
                    format!(
                        "{prefix}/Users/User/AppData/Local/Microsoft/Edge/User Data/Default/Cache/e.bin"
                    ),
                    17
                ),
            ]
        );
    }

    #[test]
    fn missing_directories_count_as_empty() {
        let temp = TempDir::new("junk-missing");
        assert!(scan_junk(&fixture_dirs(temp.path())).is_empty());
        assert!(scan_junk(&[]).is_empty());
    }

    #[test]
    fn deletes_all_files_from_disk() {
        let temp = TempDir::new("junk-delete");
        let root = temp.path();
        let dirs = fixture_dirs(root);
        write_file(&root.join("Users/User/AppData/Local/Temp/a.tmp"), 4);
        write_file(&root.join("Users/User/AppData/Local/Temp/sub/b.tmp"), 6);
        write_file(&root.join("Windows/Temp/old.log"), 8);

        let files = scan_junk(&dirs);
        assert_eq!(files.len(), 3);
        let outcomes = delete_files_on_disk(&files);
        assert!(outcomes.iter().all(|o| o.deleted && o.error.is_none()));
        assert!(scan_junk(&dirs).is_empty());
        // Only files are removed: the category directories stay.
        assert!(root.join("Users/User/AppData/Local/Temp/sub").is_dir());
        assert!(root.join("Windows/Temp").is_dir());
    }

    #[test]
    fn failures_are_recorded_without_stopping_later_files() {
        let files = vec![
            JunkFile {
                category: JunkCategory::UserTemp,
                path: PathBuf::from("a"),
                display: "a".into(),
                bytes: 1,
            },
            JunkFile {
                category: JunkCategory::UserTemp,
                path: PathBuf::from("b"),
                display: "b".into(),
                bytes: 2,
            },
            JunkFile {
                category: JunkCategory::SystemTemp,
                path: PathBuf::from("c"),
                display: "c".into(),
                bytes: 3,
            },
            JunkFile {
                category: JunkCategory::RecycleBin,
                path: PathBuf::from("d"),
                display: "d".into(),
                bytes: 4,
            },
        ];
        let mut attempted = 0;
        let outcomes = delete_files(&files, |file| {
            attempted += 1;
            match file.display.as_str() {
                "b" => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
                "c" => Err(io::Error::from_raw_os_error(32)),
                "d" => Err(io::Error::from(io::ErrorKind::Other)),
                _ => Ok(()),
            }
        });
        assert_eq!(attempted, 4);
        assert_eq!(
            outcomes[0],
            DeleteOutcome {
                deleted: true,
                error: None
            }
        );
        assert_eq!(
            outcomes[1],
            DeleteOutcome {
                deleted: false,
                error: Some("permission denied".into())
            }
        );
        assert_eq!(
            outcomes[2],
            DeleteOutcome {
                deleted: false,
                error: Some("file is in use".into())
            }
        );
        assert_eq!(
            outcomes[3],
            DeleteOutcome {
                deleted: false,
                error: Some("delete failed".into())
            }
        );
    }

    #[test]
    fn not_found_reason_is_reported() {
        let err = io::Error::from(io::ErrorKind::NotFound);
        assert_eq!(delete_failure_reason(&err), "not found");
    }
}
