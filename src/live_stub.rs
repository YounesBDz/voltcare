//! Non-Windows stand-in for the live backend.
//!
//! Fixture mode (`--root <DIR>`) works on every platform; live probing is Windows-only and
//! reports a runtime error elsewhere.

use std::path::PathBuf;

use crate::backend::{AppError, Backend, StartupChange, TrimCounts};
use crate::junk::JunkCategory;
use crate::model::{ProcessInfo, SystemInfo};

pub struct LiveBackend;

fn unsupported() -> AppError {
    AppError::runtime("live mode is only supported on Windows; use --root <DIR> for fixture mode")
}

impl Backend for LiveBackend {
    fn self_pid(&self) -> Option<u32> {
        None
    }

    fn default_disk_dir(&self) -> Result<(PathBuf, String), AppError> {
        Err(unsupported())
    }

    fn junk_dirs(&self) -> Vec<(JunkCategory, PathBuf)> {
        Vec::new()
    }

    fn system(&self) -> Result<SystemInfo, AppError> {
        Err(unsupported())
    }

    fn set_startup(&self, _id: &str, _enabled: bool) -> Result<StartupChange, AppError> {
        Err(unsupported())
    }

    fn kill_process(&self, _pid: u32) -> Result<ProcessInfo, AppError> {
        Err(unsupported())
    }

    fn trim_processes(&self, _candidates: &[ProcessInfo]) -> Result<TrimCounts, AppError> {
        Err(unsupported())
    }
}
