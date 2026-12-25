//! Error type, the system backend interface, and the fixture backend (`--root <DIR>`).

use std::path::PathBuf;

use crate::format::join_display;
use crate::junk::JunkCategory;
use crate::model::{ProcessInfo, SystemInfo, canonical_json, parse_system};

/// A failure that ends the run with `error: <message>` on stderr and nothing on stdout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    /// Bad command line (exit code 2).
    Usage(String),
    /// The operation failed at runtime (exit code 1).
    Runtime(String),
}

impl AppError {
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    pub fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime(message.into())
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Usage(message) | Self::Runtime(message) => message,
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Usage(_) => 2,
            Self::Runtime(_) => 1,
        }
    }
}

/// Result of enabling or disabling a startup entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupChange {
    pub id: String,
    /// State after the operation.
    pub enabled: bool,
    /// True when the state actually changed.
    pub changed: bool,
}

/// Result of trimming working sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrimCounts {
    pub trimmed: usize,
    pub skipped: usize,
}

/// Everything the commands need from the underlying system: the fixture tree or the live
/// Windows machine.
pub trait Backend {
    /// The tool's own pid when running against the real machine; `None` in fixture mode.
    fn self_pid(&self) -> Option<u32>;

    /// Directory analyzed by `disk` when no path is given, with its display form.
    fn default_disk_dir(&self) -> Result<(PathBuf, String), AppError>;

    /// Junk category directories that exist for this backend.
    fn junk_dirs(&self) -> Vec<(JunkCategory, PathBuf)>;

    /// Current memory, disks, processes and startup entries.
    fn system(&self) -> Result<SystemInfo, AppError>;

    /// Enable or disable the startup entry with the given id.
    fn set_startup(&self, id: &str, enabled: bool) -> Result<StartupChange, AppError>;

    /// Terminate the process with the given pid and return its last known details.
    fn kill_process(&self, pid: u32) -> Result<ProcessInfo, AppError>;

    /// Trim working sets of the given candidates; failures are counted as skipped, not errors.
    fn trim_processes(&self, candidates: &[ProcessInfo]) -> Result<TrimCounts, AppError>;
}

/// Fixture mode: a fake drive rooted at `--root <DIR>` with a `system.json` and a directory
/// tree for junk and disk analysis.
#[derive(Debug, Clone)]
pub struct FixtureBackend {
    root: PathBuf,
    display: String,
}

impl FixtureBackend {
    pub fn new(root_arg: &str) -> Result<Self, AppError> {
        let root = PathBuf::from(root_arg);
        if !root.is_dir() {
            return Err(AppError::runtime(format!(
                "fixture root is not a directory: {root_arg}"
            )));
        }
        Ok(Self {
            root,
            display: crate::format::normalize_display(root_arg),
        })
    }

    fn system_file(&self) -> PathBuf {
        self.root.join("system.json")
    }

    fn system_file_display(&self) -> String {
        join_display(&self.display, "system.json")
    }

    fn load(&self) -> Result<SystemInfo, AppError> {
        let display = self.system_file_display();
        let text = std::fs::read_to_string(self.system_file()).map_err(|_| {
            AppError::runtime(format!("cannot read fixture system file: {display}"))
        })?;
        parse_system(&text)
            .map_err(|_| AppError::runtime(format!("invalid fixture system file: {display}")))
    }

    fn save(&self, system: &SystemInfo) -> Result<(), AppError> {
        let display = self.system_file_display();
        std::fs::write(self.system_file(), canonical_json(system))
            .map_err(|_| AppError::runtime(format!("cannot write fixture system file: {display}")))
    }
}

impl Backend for FixtureBackend {
    fn self_pid(&self) -> Option<u32> {
        None
    }

    fn default_disk_dir(&self) -> Result<(PathBuf, String), AppError> {
        Ok((self.root.clone(), self.display.clone()))
    }

    fn junk_dirs(&self) -> Vec<(JunkCategory, PathBuf)> {
        let user_local = self
            .root
            .join("Users")
            .join("User")
            .join("AppData")
            .join("Local");
        vec![
            (JunkCategory::UserTemp, user_local.join("Temp")),
            (
                JunkCategory::SystemTemp,
                self.root.join("Windows").join("Temp"),
            ),
            (JunkCategory::RecycleBin, self.root.join("$Recycle.Bin")),
            (
                JunkCategory::ChromeCache,
                user_local
                    .join("Google")
                    .join("Chrome")
                    .join("User Data")
                    .join("Default")
                    .join("Cache"),
            ),
            (
                JunkCategory::EdgeCache,
                user_local
                    .join("Microsoft")
                    .join("Edge")
                    .join("User Data")
                    .join("Default")
                    .join("Cache"),
            ),
        ]
    }

    fn system(&self) -> Result<SystemInfo, AppError> {
        self.load()
    }

    fn set_startup(&self, id: &str, enabled: bool) -> Result<StartupChange, AppError> {
        let mut system = self.load()?;
        let entry = system
            .startup
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| AppError::runtime(format!("startup entry not found: {id}")))?;
        if entry.enabled == enabled {
            return Ok(StartupChange {
                id: id.to_string(),
                enabled,
                changed: false,
            });
        }
        entry.enabled = enabled;
        self.save(&system)?;
        Ok(StartupChange {
            id: id.to_string(),
            enabled,
            changed: true,
        })
    }

    fn kill_process(&self, pid: u32) -> Result<ProcessInfo, AppError> {
        let mut system = self.load()?;
        let index = system
            .processes
            .iter()
            .position(|process| process.pid == pid)
            .ok_or_else(|| AppError::runtime(format!("process not found: {pid}")))?;
        let removed = system.processes.remove(index);
        self.save(&system)?;
        Ok(removed)
    }

    fn trim_processes(&self, candidates: &[ProcessInfo]) -> Result<TrimCounts, AppError> {
        // Fixture mode never touches real processes: every candidate counts as trimmed.
        Ok(TrimCounts {
            trimmed: candidates.len(),
            skipped: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MemoryInfo, StartupScope};
    use crate::testutil::TempDir;

    fn sample_system() -> SystemInfo {
        SystemInfo {
            memory: MemoryInfo {
                total_bytes: 1000,
                used_bytes: 500,
            },
            disks: vec![],
            processes: vec![ProcessInfo {
                pid: 10,
                name: "app.exe".into(),
                memory_bytes: 100,
            }],
            startup: vec![crate::model::StartupInfo {
                id: "spotify".into(),
                name: "Spotify".into(),
                command: "C:\\Spotify.exe".into(),
                scope: StartupScope::HkcuRun,
                enabled: true,
            }],
        }
    }

    fn fixture_with(system: &SystemInfo) -> TempDir {
        let temp = TempDir::new("backend");
        std::fs::write(temp.path().join("system.json"), canonical_json(system)).unwrap();
        temp
    }

    #[test]
    fn missing_root_is_a_runtime_error() {
        let temp = TempDir::new("backend-root");
        let missing = temp.path().join("nope");
        let arg = missing.to_string_lossy().into_owned();
        let err = FixtureBackend::new(&arg).unwrap_err();
        assert_eq!(err.exit_code(), 1);
        assert_eq!(
            err.message(),
            format!("fixture root is not a directory: {arg}")
        );
    }

    #[test]
    fn loads_and_rewrites_canonical_fixture_json() {
        let temp = TempDir::new("backend-roundtrip");
        let system = sample_system();
        let text = canonical_json(&system);
        std::fs::write(temp.path().join("system.json"), &text).unwrap();
        let arg = temp.path().to_string_lossy().into_owned();
        let backend = FixtureBackend::new(&arg).unwrap();

        let loaded = backend.system().unwrap();
        assert_eq!(loaded, system);
        assert_eq!(canonical_json(&loaded), text);

        let change = backend.set_startup("spotify", false).unwrap();
        assert_eq!(
            change,
            StartupChange {
                id: "spotify".into(),
                enabled: false,
                changed: true
            }
        );
        // The rewrite is canonical: the disabled flag changed in place, everything else intact.
        let rewritten = std::fs::read_to_string(temp.path().join("system.json")).unwrap();
        assert_eq!(rewritten, text.replace("true", "false"));
        assert_eq!(rewritten, canonical_json(&backend.system().unwrap()));
    }

    #[test]
    fn startup_change_reports_noop_without_rewriting() {
        let temp = fixture_with(&sample_system());
        // Make the file non-canonical so any rewrite would be visible.
        let original = "{\"memory\":{\"total_bytes\":1000,\"used_bytes\":500},\"disks\":[],\"processes\":[{\"pid\":10,\"name\":\"app.exe\",\"memory_bytes\":100}],\"startup\":[{\"id\":\"spotify\",\"name\":\"Spotify\",\"command\":\"C:\\\\Spotify.exe\",\"scope\":\"hkcu-run\",\"enabled\":true}]}";
        std::fs::write(temp.path().join("system.json"), original).unwrap();
        let arg = temp.path().to_string_lossy().into_owned();
        let backend = FixtureBackend::new(&arg).unwrap();

        let change = backend.set_startup("spotify", true).unwrap();
        assert_eq!(
            change,
            StartupChange {
                id: "spotify".into(),
                enabled: true,
                changed: false
            }
        );
        assert_eq!(
            std::fs::read_to_string(temp.path().join("system.json")).unwrap(),
            original
        );
    }

    #[test]
    fn unknown_startup_and_process_are_reported() {
        let temp = fixture_with(&sample_system());
        let arg = temp.path().to_string_lossy().into_owned();
        let backend = FixtureBackend::new(&arg).unwrap();

        let err = backend.set_startup("nope", false).unwrap_err();
        assert_eq!(
            err,
            AppError::Runtime("startup entry not found: nope".into())
        );
        let err = backend.kill_process(9999).unwrap_err();
        assert_eq!(err, AppError::Runtime("process not found: 9999".into()));
    }

    #[test]
    fn kill_removes_the_process_and_rewrites_canonically() {
        let system = sample_system();
        let temp = fixture_with(&system);
        let arg = temp.path().to_string_lossy().into_owned();
        let backend = FixtureBackend::new(&arg).unwrap();

        let removed = backend.kill_process(10).unwrap();
        assert_eq!(removed.pid, 10);
        assert_eq!(removed.name, "app.exe");
        let after = backend.system().unwrap();
        assert!(after.processes.is_empty());
        let text = std::fs::read_to_string(temp.path().join("system.json")).unwrap();
        assert_eq!(text, canonical_json(&after));
    }

    #[test]
    fn missing_and_invalid_fixture_files_use_specific_messages() {
        let temp = TempDir::new("backend-errors");
        let arg = temp.path().to_string_lossy().into_owned();
        let display = crate::format::normalize_display(&arg);
        let backend = FixtureBackend::new(&arg).unwrap();
        let err = backend.system().unwrap_err();
        assert_eq!(
            err.message(),
            format!("cannot read fixture system file: {display}/system.json")
        );

        std::fs::write(temp.path().join("system.json"), "{ not json").unwrap();
        let err = backend.system().unwrap_err();
        assert_eq!(
            err.message(),
            format!("invalid fixture system file: {display}/system.json")
        );
    }

    #[test]
    fn fixture_trim_counts_every_candidate_as_trimmed() {
        let temp = fixture_with(&sample_system());
        let arg = temp.path().to_string_lossy().into_owned();
        let backend = FixtureBackend::new(&arg).unwrap();
        let counts = backend
            .trim_processes(&[sample_system().processes[0].clone()])
            .unwrap();
        assert_eq!(
            counts,
            TrimCounts {
                trimmed: 1,
                skipped: 0
            }
        );
    }
}
