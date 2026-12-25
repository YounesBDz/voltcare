//! Small filesystem helpers shared by the junk walker and the disk usage analyzer.

use std::fs::Metadata;

/// Maximum directory nesting followed while walking; deeper trees are cut off.
pub const MAX_DEPTH: usize = 64;

/// True for symlinks and Windows reparse points (junctions, mount points, ...).
///
/// Such entries are never followed, listed or deleted by the walkers.
pub fn is_link_like(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}
