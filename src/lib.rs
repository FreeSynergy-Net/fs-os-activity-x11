//! The window part of the Linux family on X11.
//!
//! Pattern: Adapter + Port - `X11Screen` implements the contract's `ScreenPart` for WINDOWS only, over two small ports: a `Display` (the
//! X server's view of its clients) and `Processes` (what the operating system knows about a process and its file). A window is OURS only
//! when the X server itself names the owning process (`XRes`, never a property the client writes), and that process runs an executable of
//! our install: same user, resolved path below the install root, root-owned and not group/other-writable all the way down.
//!
//! X11 has no isolation between clients: any client of the same display can read or draw over another's window. This part protects the
//! take (what is called "ours"), not the window. A limit of the check: a process that runs OUR binary can still be tampered with by the
//! same user (`LD_PRELOAD`, `ptrace`); the check proves which file runs, not that nobody changed the running process.
//! Safe code only; Linux only (an empty crate elsewhere).
#![cfg(target_os = "linux")]

mod cover;
mod display;
mod judge;
mod pixels;
mod proc_real;
mod processes;
mod screen;
mod trusted;
mod x11_display;

pub use cover::{Layer, covered};
pub use display::{Bgrx, Display, Geometry};
pub use judge::Install;
pub use pixels::bgrx_to_rgba;
pub use proc_real::ProcFs;
pub use processes::Processes;
pub use screen::{Clock, X11Screen};
pub use trusted::TrustedWindows;
pub use x11_display::XDisplay;
