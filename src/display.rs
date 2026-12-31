//! The port `Display`: the X server's view of its clients.
//!
//! Pattern: Port (trait) with the real adapter `XDisplay` and a scripted one in the rows.

use fs_core_os::WindowView;

/// The position and size of a window on the screen (pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    /// Left edge on the screen.
    pub x: i32,
    /// Top edge on the screen.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// The pixels of one window: four bytes per pixel, blue, green, red, unused, row after row, no padding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bgrx {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The bytes, `width * height * 4` of them.
    pub bytes: Vec<u8>,
}

/// What this part needs from an X server. Every answer is what the SERVER measured; no answer reads a property the client wrote.
pub trait Display: Send + Sync {
    /// Does the server offer the `XRes` extension (version 1.2, client ids)? Without it no owner can be measured: the part is `Away`.
    fn available(&self) -> bool;

    /// The top-level windows in the server's stacking order, BOTTOM TO TOP (`QueryTree` of the root, never a list a client or the window
    /// manager wrote). Each id is the client window, not the window manager's frame.
    fn window_ids(&self) -> Vec<u64>;

    /// The process id of the client that owns the window, measured by the server (`XRes` `QueryClientIds`, the `PID` mask).
    /// Never `_NET_WM_PID`: the client writes that one.
    fn client_pid(&self, window: u64) -> Option<u32>;

    /// The place and size of the window.
    fn geometry(&self, window: u64) -> Option<Geometry>;

    /// Minimized, covered by a mapped window above it in the stacking order (override-redirect windows included), or clear.
    fn view(&self, window: u64) -> Option<WindowView>;

    /// The process id of the X server itself, as the OS names it in OUR pid namespace (the peer credentials of the connection; only a
    /// local unix-socket server has them). `None` when they cannot be read: the part then judges every window foreign.
    fn server_pid(&self) -> Option<u32>;

    /// The window's own pixels as the server hands them out.
    fn get_image(&self, window: u64) -> Option<Bgrx>;
}
