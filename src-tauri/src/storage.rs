// VoltCare v3.0 — Storage Management (Disk Analyzer, Large Files, SHA-256 Duplicates, Downloads, Storage Sense)
// Author: YounesBDz (https://github.com/YounesBDz)
// Repository: https://github.com/YounesBDz/voltcare
// License: MIT

use crate::core::{format_bytes, is_reparse_or_symlink, run_hidden};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use sysinfo::Disks;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskChildEntry {
    pub name: String,
    pub full_path: String,
    pub bytes: u64,
    pub size_fmt: String,
    pub pct: f32,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskAnalysisReport {
    pub path: String,
    pub parent_path: Option<String>,
    pub total_files: usize,
    pub total_bytes: u64,
    pub total_fmt: String,
    pub entries: Vec<DiskChildEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickPath {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFileEntry {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub size_fmt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash_short: String,
    pub size_bytes: u64,
    pub size_fmt: String,
    pub wasted_fmt: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadsCategory {
    pub category: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub total_fmt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadsReport {
    pub path: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub total_fmt: String,
    pub categories: Vec<DownloadsCategory>,
}

fn dir_recursive_stats(root: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, bytes)
}

pub fn quick_disk_paths() -> Vec<QuickPath> {
    let mut list = Vec::new();
    if let Ok(disks) = Disks::new_with_refreshed_list() {
        for d in &disks {
            let m = d.mount_point().to_string_lossy().to_string();
            list.push(QuickPath {
                label: format!("Drive {m}"),
                path: m,
            });
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let dl = home.join("Downloads");
        list.push(QuickPath {
            label: "User Profile".into(),
            path: home.to_string_lossy().to_string(),
        });
        if dl.exists() {
            list.push(QuickPath {
                label: "Downloads".into(),
                path: dl.to_string_lossy().to_string(),
            });
        }
    }
    let temp = std::env::var_os("TEMP")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    list.push(QuickPath {
        label: "Temp".into(),
        path: temp.to_string_lossy().to_string(),
    });
    list
}

pub fn analyze_disk(target_path: &str) -> Result<DiskAnalysisReport, String> {
    let path = PathBuf::from(target_path.trim());
    let meta = fs::symlink_metadata(&path)
        .map_err(|_| format!("Path not found or inaccessible: {target_path}"))?;
    if !meta.is_dir() {
        return Err(format!("Path is not a directory: {target_path}"));
    }

    let read =
        fs::read_dir(&path).map_err(|e| format!("Cannot read directory '{target_path}': {e}"))?;

    let mut raw: Vec<(String, String, u64, bool)> = Vec::new();
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;

    for entry in read.flatten() {
        let child_path = entry.path();
        let Ok(cmeta) = fs::symlink_metadata(&child_path) else {
            continue;
        };
        if is_reparse_or_symlink(&cmeta) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if cmeta.is_dir() {
            let (f, b) = dir_recursive_stats(&child_path);
            total_files += f;
            total_bytes += b;
            raw.push((name, child_path.to_string_lossy().to_string(), b, true));
        } else if cmeta.is_file() {
            let b = cmeta.len();
            total_files += 1;
            total_bytes += b;
            raw.push((name, child_path.to_string_lossy().to_string(), b, false));
        }
    }

    raw.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));

    let entries: Vec<DiskChildEntry> = raw
        .into_iter()
        .take(150)
        .map(|(name, full_path, bytes, is_dir)| {
            let pct = if total_bytes == 0 {
                0.0
            } else {
                ((bytes as f64 / total_bytes as f64) * 100.0) as f32
            };
            DiskChildEntry {
                name,
                full_path,
                bytes,
                size_fmt: format_bytes(bytes),
                pct,
                is_dir,
            }
        })
        .collect();

    Ok(DiskAnalysisReport {
        path: path.to_string_lossy().to_string(),
        parent_path: path.parent().map(|p| p.to_string_lossy().to_string()),
        total_files,
        total_bytes,
        total_fmt: format_bytes(total_bytes),
        entries,
    })
}

pub fn find_large_files(root_path: &str, min_mb: u64) -> Result<Vec<LargeFileEntry>, String> {
    let root = PathBuf::from(root_path.trim());
    if !root.is_dir() {
        return Err(format!("Directory not found: {root_path}"));
    }
    let min_bytes = min_mb.max(1) * 1024 * 1024;
    let mut results = Vec::new();
    let mut stack = vec![root];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() && meta.len() >= min_bytes {
                results.push(LargeFileEntry {
                    name: entry.file_name().to_string_lossy().to_string(),
                    path: path.to_string_lossy().to_string(),
                    bytes: meta.len(),
                    size_fmt: format_bytes(meta.len()),
                });
            }
        }
    }

    results.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
    results.truncate(120);
    Ok(results)
}

fn sha256_file(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn find_duplicate_files(root_path: &str, min_kb: u64) -> Result<Vec<DuplicateGroup>, String> {
    let root = PathBuf::from(root_path.trim());
    if !root.is_dir() {
        return Err(format!("Directory not found: {root_path}"));
    }
    let min_bytes = min_kb.max(1) * 1024;
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut stack = vec![root];
    let mut scanned = 0usize;

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() && meta.len() >= min_bytes {
                by_size.entry(meta.len()).or_default().push(path);
                scanned += 1;
                if scanned >= 25_000 {
                    break;
                }
            }
        }
    }

    let mut by_hash: HashMap<(u64, String), Vec<String>> = HashMap::new();
    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        for p in paths {
            if let Some(h) = sha256_file(&p) {
                by_hash
                    .entry((size, h))
                    .or_default()
                    .push(p.to_string_lossy().to_string());
            }
        }
    }

    let mut groups: Vec<DuplicateGroup> = by_hash
        .into_iter()
        .filter(|(_, files)| files.len() >= 2)
        .map(|((size, hash), mut files)| {
            files.sort();
            let wasted = size * (files.len() as u64 - 1);
            DuplicateGroup {
                hash_short: hash.chars().take(12).collect(),
                size_bytes: size,
                size_fmt: format_bytes(size),
                wasted_fmt: format_bytes(wasted),
                files,
            }
        })
        .collect();

    groups.sort_by(|a, b| {
        let wa = a.size_bytes * (a.files.len() as u64 - 1);
        let wb = b.size_bytes * (b.files.len() as u64 - 1);
        wb.cmp(&wa)
    });
    groups.truncate(80);
    Ok(groups)
}

pub fn analyze_downloads() -> Result<DownloadsReport, String> {
    let dl = std::env::var_os("USERPROFILE")
        .map(|h| PathBuf::from(h).join("Downloads"))
        .ok_or_else(|| "USERPROFILE not found.".to_string())?;
    if !dl.is_dir() {
        return Err("Downloads folder not found.".into());
    }

    let mut buckets: HashMap<&'static str, (usize, u64)> = HashMap::new();
    let mut total_files = 0usize;
    let mut total_bytes = 0u64;
    let mut stack = vec![dl.clone()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_or_symlink(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let sz = meta.len();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let cat = match ext.as_str() {
                    "exe" | "msi" | "msix" | "appx" | "bat" | "ps1" => "Installers & Scripts",
                    "zip" | "7z" | "rar" | "tar" | "gz" | "iso" => "Archives & ISOs",
                    "mp4" | "mkv" | "mov" | "avi" | "webm" => "Videos",
                    "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "Images",
                    "pdf" | "docx" | "doc" | "xlsx" | "pptx" | "txt" | "md" => "Documents",
                    "mp3" | "wav" | "flac" | "ogg" | "m4a" => "Audio",
                    _ => "Other Files",
                };
                let b = buckets.entry(cat).or_insert((0, 0));
                b.0 += 1;
                b.1 += sz;
                total_files += 1;
                total_bytes += sz;
            }
        }
    }

    let mut categories: Vec<DownloadsCategory> = buckets
        .into_iter()
        .map(|(cat, (cnt, bytes))| DownloadsCategory {
            category: cat.into(),
            file_count: cnt,
            total_bytes: bytes,
            total_fmt: format_bytes(bytes),
        })
        .collect();
    categories.sort_by_key(|a| std::cmp::Reverse(a.total_bytes));

    Ok(DownloadsReport {
        path: dl.to_string_lossy().to_string(),
        total_files,
        total_bytes,
        total_fmt: format_bytes(total_bytes),
        categories,
    })
}

pub fn get_storage_sense_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(
            r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy",
        )
        .and_then(|k| k.get_value::<u32, _>("01"))
        .map(|v| v == 1)
        .unwrap_or(false)
}

pub fn set_storage_sense_enabled(enable: bool) -> Result<bool, String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(
            r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy",
        )
        .map_err(|e| format!("Cannot update Storage Sense policy: {e}"))?;
    let val: u32 = if enable { 1 } else { 0 };
    key.set_value("01", &val)
        .map_err(|e| format!("Failed to write Storage Sense setting: {e}"))?;
    Ok(enable)
}

pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    let arg = format!("/select,{path}");
    run_hidden("explorer.exe", &[&arg])?;
    Ok(())
}

pub fn delete_file_confirmed(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    let meta = fs::symlink_metadata(p).map_err(|_| format!("File not found: {path}"))?;
    if is_reparse_or_symlink(&meta) || !meta.is_file() {
        return Err("Refusing to delete non-regular file or symlink.".into());
    }
    let size_fmt = format_bytes(meta.len());
    fs::remove_file(p).map_err(|e| format!("Cannot delete file: {e}"))?;
    Ok(format!(
        "Deleted {} ({size_fmt} freed).",
        p.file_name().unwrap_or_default().to_string_lossy()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_finder_detects_exact_sha256_matches() {
        let dir = std::env::temp_dir().join(format!("voltcare-dup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let payload = vec![42u8; 4096];
        fs::write(dir.join("a.bin"), &payload).unwrap();
        fs::write(dir.join("b.bin"), &payload).unwrap();
        fs::write(dir.join("c.bin"), vec![99u8; 4096]).unwrap();

        let groups = find_duplicate_files(&dir.to_string_lossy(), 1).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].files.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
}
