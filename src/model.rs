//! Data model for the fixture `system.json` file.
//!
//! Field order in these structs is the canonical order used both when reading and when
//! rewriting the fixture file and the JSON output.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskInfo {
    pub mount: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartupScope {
    HkcuRun,
    HklmRun,
    UserStartup,
    CommonStartup,
}

impl StartupScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HkcuRun => "hkcu-run",
            Self::HklmRun => "hklm-run",
            Self::UserStartup => "user-startup",
            Self::CommonStartup => "common-startup",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartupInfo {
    pub id: String,
    pub name: String,
    pub command: String,
    pub scope: StartupScope,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInfo {
    pub memory: MemoryInfo,
    pub disks: Vec<DiskInfo>,
    pub processes: Vec<ProcessInfo>,
    pub startup: Vec<StartupInfo>,
}

impl SystemInfo {
    /// Processes ordered by memory descending, ties by pid ascending.
    pub fn sorted_processes(&self) -> Vec<ProcessInfo> {
        let mut processes = self.processes.clone();
        processes.sort_by(|a, b| {
            b.memory_bytes
                .cmp(&a.memory_bytes)
                .then_with(|| a.pid.cmp(&b.pid))
        });
        processes
    }

    /// Startup entries ordered by id ascending (byte order).
    pub fn sorted_startup(&self) -> Vec<StartupInfo> {
        let mut startup = self.startup.clone();
        startup.sort_by(|a, b| a.id.cmp(&b.id));
        startup
    }
}

/// Parse and validate the fixture `system.json` text.
///
/// Rejects malformed JSON, unknown/missing/mistyped fields, unknown scopes and duplicate
/// startup ids.
pub fn parse_system(text: &str) -> Result<SystemInfo, String> {
    let system: SystemInfo = serde_json::from_str(text).map_err(|err| err.to_string())?;
    let mut seen = HashSet::new();
    for entry in &system.startup {
        if !seen.insert(entry.id.as_str()) {
            return Err(format!("duplicate startup id: {}", entry.id));
        }
    }
    Ok(system)
}

/// Canonical fixture serialization: 2-space pretty JSON, struct field order, trailing newline.
pub fn canonical_json(system: &SystemInfo) -> String {
    let mut text =
        serde_json::to_string_pretty(system).expect("serializing SystemInfo cannot fail");
    text.push('\n');
    text
}
