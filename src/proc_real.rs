//! The real `Processes`: /proc and file metadata, no unsafe code.
//!
//! Pattern: Adapter (real) of the port `Processes`.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::processes::Processes;

/// Reads /proc and the file system.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcFs;

impl Processes for ProcFs {
    fn own_uid(&self) -> u32 {
        rustix::process::getuid().as_raw()
    }

    fn exe_of(&self, pid: u32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{pid}/exe")).ok()
    }

    fn own_pid_namespace(&self) -> Option<u64> {
        let meta = std::fs::metadata("/proc/self/ns/pid").ok()?;
        Some(meta.ino())
    }

    fn pid_namespace_of(&self, pid: u32) -> Option<u64> {
        let meta = std::fs::metadata(format!("/proc/{pid}/ns/pid")).ok()?;
        Some(meta.ino())
    }

    fn uid_of(&self, pid: u32) -> Option<u32> {
        std::fs::metadata(format!("/proc/{pid}"))
            .ok()
            .map(|meta| meta.uid())
    }

    fn start_time(&self, pid: u32) -> Option<u64> {
        let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        start_time_of(&text)
    }

    fn exe_identity(&self, pid: u32) -> Option<(u64, u64)> {
        let meta = std::fs::metadata(format!("/proc/{pid}/exe")).ok()?;
        Some((meta.dev(), meta.ino()))
    }

    fn identity_of(&self, path: &Path) -> Option<(u64, u64)> {
        let meta = std::fs::metadata(path).ok()?;
        Some((meta.dev(), meta.ino()))
    }

    fn resolve(&self, path: &Path) -> Option<PathBuf> {
        std::fs::canonicalize(path).ok()
    }

    fn writable_by_user(&self, path: &Path) -> bool {
        match std::fs::symlink_metadata(path) {
            Ok(meta) => {
                meta.uid() != 0 || meta.mode() & 0o022 != 0 || meta.file_type().is_symlink()
            }
            Err(_) => true,
        }
    }
}

/// Field 22 of a stat line. The name (field 2) may hold spaces and brackets, so the fields are counted after its LAST closing bracket.
pub(crate) fn start_time_of(stat: &str) -> Option<u64> {
    let after = &stat[stat.rfind(')')? + 1..];
    // After the name: field 3 (the state) is the first word, so field 22 is the 20th.
    after.split_whitespace().nth(19)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::start_time_of;

    #[test]
    fn the_name_may_hold_brackets_and_spaces() {
        let line = "42 (a) b (c) S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 777 23 24";
        assert_eq!(start_time_of(line), Some(777));
    }
}
