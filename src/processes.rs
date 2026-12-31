//! The port `Processes`: what the operating system knows about a process and the files of its program.
//!
//! Pattern: Port (trait) with the real adapter `ProcFs` (/proc and file metadata) and a scripted one in the rows.

use std::path::{Path, PathBuf};

/// The questions the judge asks about one process and its executable.
pub trait Processes: Send + Sync {
    /// The user id of the asker (this process).
    fn own_uid(&self) -> u32;

    /// The executable of the process as the OS names it (`/proc/<pid>/exe`); a deleted file ends in `" (deleted)"`.
    fn exe_of(&self, pid: u32) -> Option<PathBuf>;

    /// The pid namespace of the asker (this process): the inode of `/proc/self/ns/pid`. `None` when it cannot be read.
    fn own_pid_namespace(&self) -> Option<u64>;

    /// The pid namespace of a process: the inode of `/proc/<pid>/ns/pid`. `None` when it cannot be read (no right, or the process is gone).
    fn pid_namespace_of(&self, pid: u32) -> Option<u64>;

    /// The user id that owns the process.
    fn uid_of(&self, pid: u32) -> Option<u32>;

    /// The start time of the process (`/proc/<pid>/stat`, field 22): a PID that is reused has another one.
    fn start_time(&self, pid: u32) -> Option<u64>;

    /// The device and inode of the OPEN executable object of the process (metadata of `/proc/<pid>/exe`, which follows the link to the
    /// object itself). The text of that link can lie across user namespaces and mounts; the object cannot.
    fn exe_identity(&self, pid: u32) -> Option<(u64, u64)>;

    /// The device and inode of the file at a path, links followed.
    fn identity_of(&self, path: &Path) -> Option<(u64, u64)>;

    /// The path with every link and `..` resolved by the file system.
    fn resolve(&self, path: &Path) -> Option<PathBuf>;

    /// Can an ordinary user change this one file or folder? True when it is not owned by root, is group- or other-writable, is a link, or
    /// cannot be read (unknown = writable).
    fn writable_by_user(&self, path: &Path) -> bool;
}
