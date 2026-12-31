//! The judge: is the process behind a window running an executable of OUR install?
//!
//! Pattern: Chain of Responsibility - every check can only say "foreign"; a program name comes out only when all of them pass. The name is
//! read from the executable's file name and matched against the installed list, never taken from the window.

use std::path::{Component, Path, PathBuf};

use fs_core_value::ProgramName;

use crate::processes::Processes;

/// The install the composition root hands over.
#[derive(Clone, Debug)]
pub struct Install {
    /// The folder our programs are installed below (root-owned, not writable by the user).
    pub root: PathBuf,
    /// The names of the installed programs.
    pub programs: Vec<ProgramName>,
}

const DELETED: &str = " (deleted)";

/// The program of the process `pid`, when it is ours; `None` means foreign.
pub(crate) fn program_of(
    processes: &dyn Processes,
    install: &Install,
    pid: u32,
) -> Option<ProgramName> {
    let first = processes.start_time(pid)?;
    if processes.uid_of(pid)? != processes.own_uid() {
        return None;
    }
    let exe = processes.exe_of(pid)?;
    if exe.to_string_lossy().ends_with(DELETED) || has_dots(&exe) {
        return None;
    }
    let resolved = processes.resolve(&exe)?;
    // The open object must be the file the text names (a user namespace or a mount can make the link text say anything).
    if processes.exe_identity(pid)? != processes.identity_of(&resolved)? {
        return None;
    }
    let name = resolved.file_name()?.to_str()?;
    // Our executables are named `fs-<name>`; a file without that prefix is not ours, and a name the checked type refuses is foreign.
    if !name.starts_with("fs-") {
        return None;
    }
    let program = ProgramName::of_installed(name).ok()?;
    if !install.programs.contains(&program) || !chain_is_safe(processes, &install.root, &resolved) {
        return None;
    }
    // The same process looked at twice: a PID that was reused in between has another start time.
    (processes.start_time(pid)? == first).then_some(program)
}

fn has_dots(path: &Path) -> bool {
    path.components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
}

/// The resolved file lies below the root, and EVERY component from `/` down to the file (the folders above the root, the root, the folders
/// below it and the file) is root-owned and not group/other-writable.
fn chain_is_safe(processes: &dyn Processes, root: &Path, resolved: &Path) -> bool {
    let Ok(below) = resolved.strip_prefix(root) else {
        return false;
    };
    if below.as_os_str().is_empty() || has_dots(root) {
        return false;
    }
    let mut chain: Vec<&Path> = resolved.ancestors().collect();
    chain.reverse();
    chain.iter().all(|step| !processes.writable_by_user(step))
}
