//! The helpers of the rows: a scripted display and scripted processes (nothing real is read).
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use fs_core_os::{Answer, WindowView};
use fs_core_time::{BootId, Ticks};
use fs_core_value::{CheckedName, ProgramName};
use fs_os_activity_x11::{Bgrx, Display, Geometry, Install, Processes, TrustedWindows, X11Screen};

pub const BOOT: &str = "0123456789abcdef0123456789abcdef";
pub const ROOT: &str = "/opt/freesynergy";
pub const OWN_UID: u32 = 1000;
/// The pid of the scripted X server.
pub const SERVER_PID: u32 = 1;
/// The pid namespace of the asker and (by default) of the server.
pub const OWN_NAMESPACE: u64 = 4_026_531_836;

pub fn name(text: &str) -> ProgramName {
    ProgramName::parse(text).expect("a program name")
}

#[derive(Clone)]
pub struct Win {
    /// What the server measured.
    pub pid: Option<u32>,
    /// What the client wrote into `_NET_WM_PID`: the part never reads it.
    pub claimed_pid: Option<u32>,
    /// The pid the server answers from the second ask on (the window id changed hands).
    pub later_pid: Option<u32>,
    pub geometry: Geometry,
    pub view: WindowView,
    pub grey: u8,
}

pub fn win(pid: u32, width: u32) -> Win {
    Win {
        pid: Some(pid),
        claimed_pid: None,
        later_pid: None,
        geometry: Geometry {
            x: 0,
            y: 0,
            width,
            height: 2,
        },
        view: WindowView::Clear,
        grey: 9,
    }
}

pub struct FakeDisplay {
    pub available: bool,
    /// In the stacking order, bottom to top.
    pub windows: Vec<(u64, Win)>,
    /// The pid of the server as the OS names it for us.
    pub server: Option<u32>,
    pub asked: std::sync::Mutex<HashMap<u64, u32>>,
}

impl FakeDisplay {
    fn find(&self, window: u64) -> Option<&Win> {
        self.windows
            .iter()
            .find(|(id, _)| *id == window)
            .map(|(_, win)| win)
    }
}

impl Display for FakeDisplay {
    fn available(&self) -> bool {
        self.available
    }
    fn window_ids(&self) -> Vec<u64> {
        self.windows.iter().map(|(id, _)| *id).collect()
    }
    fn client_pid(&self, window: u64) -> Option<u32> {
        let found = self.find(window)?;
        let mut asked = self.asked.lock().expect("asked");
        let turn = asked.entry(window).or_insert(0);
        *turn += 1;
        if *turn > 1 {
            found.later_pid.or(found.pid)
        } else {
            found.pid
        }
    }
    fn server_pid(&self) -> Option<u32> {
        self.server
    }
    fn geometry(&self, window: u64) -> Option<Geometry> {
        Some(self.find(window)?.geometry)
    }
    fn view(&self, window: u64) -> Option<WindowView> {
        Some(self.find(window)?.view)
    }
    fn get_image(&self, window: u64) -> Option<Bgrx> {
        let found = self.find(window)?;
        let count = (found.geometry.width * found.geometry.height) as usize;
        Some(Bgrx {
            width: found.geometry.width,
            height: found.geometry.height,
            bytes: [found.grey, found.grey, found.grey, 0].repeat(count),
        })
    }
}

#[derive(Clone)]
pub struct Proc {
    pub uid: u32,
    pub exe: PathBuf,
    /// The start times the looks answer in turn; the last one repeats.
    pub starts: Vec<u64>,
    /// Device and inode of the open executable object.
    pub identity: (u64, u64),
}

pub struct FakeProcesses {
    pub procs: HashMap<u32, Proc>,
    pub links: HashMap<PathBuf, PathBuf>,
    /// Device and inode of the file at a path (default (1, 1)).
    pub file_ids: HashMap<PathBuf, (u64, u64)>,
    /// Paths a user can write (not root-owned, or group/other-writable).
    pub writable: Vec<PathBuf>,
    /// The pid namespace per process; a process not listed is in the asker's one, `None` = unreadable.
    pub namespaces: HashMap<u32, Option<u64>>,
    /// The asker's own pid namespace; `None` = unreadable.
    pub own_namespace: Option<u64>,
    pub looks: Mutex<HashMap<u32, usize>>,
}

impl Default for FakeProcesses {
    fn default() -> Self {
        Self {
            procs: HashMap::new(),
            links: HashMap::new(),
            file_ids: HashMap::new(),
            writable: Vec::new(),
            namespaces: HashMap::new(),
            own_namespace: Some(OWN_NAMESPACE),
            looks: Mutex::default(),
        }
    }
}

impl Processes for FakeProcesses {
    fn own_uid(&self) -> u32 {
        OWN_UID
    }
    fn own_pid_namespace(&self) -> Option<u64> {
        self.own_namespace
    }
    fn pid_namespace_of(&self, pid: u32) -> Option<u64> {
        self.namespaces
            .get(&pid)
            .copied()
            .unwrap_or(Some(OWN_NAMESPACE))
    }
    fn exe_of(&self, pid: u32) -> Option<PathBuf> {
        Some(self.procs.get(&pid)?.exe.clone())
    }
    fn uid_of(&self, pid: u32) -> Option<u32> {
        Some(self.procs.get(&pid)?.uid)
    }
    fn start_time(&self, pid: u32) -> Option<u64> {
        let found = self.procs.get(&pid)?;
        let mut looks = self.looks.lock().expect("looks");
        let turn = looks.entry(pid).or_insert(0);
        let value = found.starts[(*turn).min(found.starts.len() - 1)];
        *turn += 1;
        Some(value)
    }
    fn exe_identity(&self, pid: u32) -> Option<(u64, u64)> {
        Some(self.procs.get(&pid)?.identity)
    }
    fn identity_of(&self, path: &Path) -> Option<(u64, u64)> {
        Some(self.file_ids.get(path).copied().unwrap_or((1, 1)))
    }
    fn resolve(&self, path: &Path) -> Option<PathBuf> {
        let mut out = PathBuf::new();
        for part in path.components() {
            match part {
                Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other),
            }
        }
        Some(self.links.get(&out).cloned().unwrap_or(out))
    }
    fn writable_by_user(&self, path: &Path) -> bool {
        self.writable.iter().any(|p| p == path)
    }
}

pub fn clock() -> fs_os_activity_x11::Clock {
    Box::new(|| -> Answer<(BootId, Ticks)> {
        Ok((
            BootId::parse(BOOT).expect("boot id"),
            Ticks::since_boot(Duration::from_secs(10)),
        ))
    })
}

pub fn install() -> Install {
    Install {
        root: PathBuf::from(ROOT),
        programs: vec![name("people"), name("tasks")],
    }
}

pub fn ours_proc(program: &str) -> Proc {
    Proc {
        uid: OWN_UID,
        exe: PathBuf::from(format!("{ROOT}/bin/{program}")),
        starts: vec![5],
        identity: (1, 1),
    }
}

pub struct FakeTrusted(pub Vec<u64>);

impl TrustedWindows for FakeTrusted {
    fn is_trusted(&self, window: u64) -> bool {
        self.0.contains(&window)
    }
}

pub fn part(
    available: bool,
    windows: Vec<(u64, Win)>,
    procs: Vec<(u32, Proc)>,
    tweak: impl FnOnce(&mut FakeProcesses),
) -> X11Screen {
    part_with(available, windows, procs, vec![], tweak)
}

pub fn part_with(
    available: bool,
    windows: Vec<(u64, Win)>,
    procs: Vec<(u32, Proc)>,
    trusted: Vec<u64>,
    tweak: impl FnOnce(&mut FakeProcesses),
) -> X11Screen {
    part_served(available, windows, procs, trusted, Some(SERVER_PID), tweak)
}

pub fn part_served(
    available: bool,
    windows: Vec<(u64, Win)>,
    procs: Vec<(u32, Proc)>,
    trusted: Vec<u64>,
    server: Option<u32>,
    tweak: impl FnOnce(&mut FakeProcesses),
) -> X11Screen {
    let mut processes = FakeProcesses {
        procs: procs.into_iter().collect(),
        ..FakeProcesses::default()
    };
    tweak(&mut processes);
    X11Screen::new(
        Box::new(FakeDisplay {
            available,
            windows,
            server,
            asked: Mutex::default(),
        }),
        Box::new(processes),
        Box::new(FakeTrusted(trusted)),
        install(),
        clock(),
    )
}
