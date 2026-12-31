//! The real `Display`: the X server over x11rb, with the `XRes` extension for the owner of a window.
//!
//! Pattern: Adapter (real) of the port `Display`. The owner of a window is `XResQueryClientIds` with the `PID` mask (what the server
//! measured); `_NET_WM_PID` is never read. The windows and the cover come from `QueryTree` of the root (the server's stacking order,
//! override-redirect windows included); `_NET_CLIENT_LIST*` is never read, because a client can write it.

use fs_core_os::WindowView;
use x11rb::connection::Connection;
use x11rb::protocol::res::{self, ClientIdMask, ClientIdSpec};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, ImageFormat, ImageOrder, MapState, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;

use crate::cover::{Layer, covered};
use crate::display::{Bgrx, Display, Geometry};

/// The server of the person's session (from `DISPLAY`).
pub struct XDisplay {
    connection: RustConnection,
    root: Window,
    has_res: bool,
}

impl XDisplay {
    /// Connects to the display named by `DISPLAY`; `None` when there is none.
    #[must_use]
    pub fn connect() -> Option<Self> {
        let (connection, screen) = RustConnection::connect(None).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        // QueryClientIds exists from XRes 1.2.
        let has_res = res::query_version(&connection, 1, 2)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|version| (version.server_major, version.server_minor) >= (1, 2));
        Some(Self {
            connection,
            root,
            has_res,
        })
    }

    fn atom(&self, name: &[u8]) -> Option<Atom> {
        Some(
            self.connection
                .intern_atom(true, name)
                .ok()?
                .reply()
                .ok()?
                .atom,
        )
        .filter(|a| *a != 0)
    }

    /// The children of the root as the server stacks them, bottom to top: `(root child, client window, can cover)`. Override-redirect
    /// windows are in this list; the window manager's and the clients' own lists are never read.
    fn stack(&self) -> Vec<(Window, Window, Layer, bool)> {
        let Some(tree) = self
            .connection
            .query_tree(self.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            return Vec::new();
        };
        let state = self.atom(b"WM_STATE");
        let mut found = Vec::new();
        for child in tree.children {
            let Some(attributes) = self
                .connection
                .get_window_attributes(child)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
            else {
                continue;
            };
            let Some(geometry) = self.geometry(u64::from(child)) else {
                continue;
            };
            let mapped = attributes.map_state == MapState::VIEWABLE;
            let counts = mapped && attributes.class != WindowClass::INPUT_ONLY;
            // Under a reparenting window manager the client is a child of the frame and carries `WM_STATE`.
            let client = state.and_then(|atom| self.client_of(child, atom));
            let (client, listed) = match client {
                Some(client) => (client, true),
                None => (child, counts),
            };
            found.push((child, client, Layer { geometry, counts }, listed));
        }
        found
    }

    fn client_of(&self, frame: Window, state: Atom) -> Option<Window> {
        let has = |window: Window| {
            self.connection
                .get_property(false, window, state, AtomEnum::ANY, 0, 0)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .is_some_and(|reply| reply.type_ != u32::from(AtomEnum::NONE))
        };
        if has(frame) {
            return Some(frame);
        }
        let tree = self.connection.query_tree(frame).ok()?.reply().ok()?;
        tree.children.into_iter().find(|child| has(*child))
    }

    fn viewable(&self, window: Window) -> bool {
        self.connection
            .get_window_attributes(window)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|attributes| attributes.map_state == MapState::VIEWABLE)
    }

    fn hidden_by_manager(&self, window: Window) -> bool {
        let (Some(state), Some(hidden)) = (
            self.atom(b"_NET_WM_STATE"),
            self.atom(b"_NET_WM_STATE_HIDDEN"),
        ) else {
            return false;
        };
        self.connection
            .get_property(false, window, state, AtomEnum::ATOM, 0, 1024)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().map(|mut list| list.any(|a| a == hidden)))
            .unwrap_or(false)
    }
}

impl Display for XDisplay {
    fn available(&self) -> bool {
        self.has_res
    }

    fn window_ids(&self) -> Vec<u64> {
        self.stack()
            .into_iter()
            .filter(|(_, _, _, listed)| *listed)
            .map(|(_, client, _, _)| u64::from(client))
            .collect()
    }

    fn client_pid(&self, window: u64) -> Option<u32> {
        if !self.has_res {
            return None;
        }
        let spec = ClientIdSpec {
            client: u32::try_from(window).ok()?,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        };
        let reply = res::query_client_ids(&self.connection, &[spec])
            .ok()?
            .reply()
            .ok()?;
        reply
            .ids
            .iter()
            .find(|id| id.spec.mask == ClientIdMask::LOCAL_CLIENT_PID)
            .and_then(|id| id.value.first().copied())
    }

    fn geometry(&self, window: u64) -> Option<Geometry> {
        let window = u32::try_from(window).ok()?;
        let size = self.connection.get_geometry(window).ok()?.reply().ok()?;
        let place = self
            .connection
            .translate_coordinates(window, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        Some(Geometry {
            x: i32::from(place.dst_x),
            y: i32::from(place.dst_y),
            width: u32::from(size.width),
            height: u32::from(size.height),
        })
    }

    fn view(&self, window: u64) -> Option<WindowView> {
        let id = u32::try_from(window).ok()?;
        let stack = self.stack();
        let index = stack.iter().position(|(_, client, _, _)| *client == id)?;
        let (frame, _, _, _) = stack[index];
        if !self.viewable(frame) || self.hidden_by_manager(id) {
            return Some(WindowView::Minimized);
        }
        let layers: Vec<Layer> = stack.iter().map(|(_, _, layer, _)| *layer).collect();
        Some(if covered(&layers, index) {
            WindowView::Covered
        } else {
            WindowView::Clear
        })
    }

    fn server_pid(&self) -> Option<u32> {
        // SO_PEERCRED of the connection: the kernel names the peer, translated into our pid namespace. A TCP server has none.
        let credentials = rustix::net::sockopt::socket_peercred(self.connection.stream()).ok()?;
        u32::try_from(credentials.pid.as_raw_nonzero().get()).ok()
    }

    fn get_image(&self, window: u64) -> Option<Bgrx> {
        let id = u32::try_from(window).ok()?;
        let own = self.geometry(window)?;
        let width = u16::try_from(own.width).ok()?;
        let height = u16::try_from(own.height).ok()?;
        let reply = self
            .connection
            .get_image(ImageFormat::Z_PIXMAP, id, 0, 0, width, height, u32::MAX)
            .ok()?
            .reply()
            .ok()?;
        let setup = self.connection.setup();
        let format = setup
            .pixmap_formats
            .iter()
            .find(|f| f.depth == reply.depth)?;
        // Only 32 bits per pixel, least significant byte first (blue, green, red, unused).
        if setup.image_byte_order != ImageOrder::LSB_FIRST || format.bits_per_pixel != 32 {
            return None;
        }
        Some(Bgrx {
            width: own.width,
            height: own.height,
            bytes: reply.data,
        })
    }
}
