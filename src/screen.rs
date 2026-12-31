//! `X11Screen`: the window part over a `Display` and `Processes`.
//!
//! Pattern: Template Method (the contract's `grab`) - this type writes only `ways`, `now`, `can_take`, `consent_of`, `window_of`,
//! `window_facts` and `pixels_of`. Every answer about "whose window" comes from the judge (server-measured process + the install on disk).
//! There is no dialog of our own here: a window of ours is consented as `OwnWindow`, a foreign window is `Away` (no trusted prompt yet).

use fs_core_os::sealed::Sealed;
use fs_core_os::{
    Answer, AwayReason, ConsentKind, ConsentRequest, Pixels, Refusal, RefusedReason, ScreenPart,
    ScreenTarget, ScreenWays, Spent, WindowFacts, WindowGrab, WindowId, WindowOwner, WindowSize,
    WindowView, away,
};
use fs_core_time::{BootId, Ticks};
use fs_core_value::ProgramName;

use crate::display::Display;
use crate::judge::{Install, program_of};
use crate::pixels::bgrx_to_rgba;
use crate::processes::Processes;
use crate::trusted::TrustedWindows;

/// The boot clock of the node, asked at every look.
pub type Clock = Box<dyn Fn() -> Answer<(BootId, Ticks)> + Send + Sync>;

/// The window part of the Linux family on X11 (windows only, no whole screen).
pub struct X11Screen {
    display: Box<dyn Display>,
    processes: Box<dyn Processes>,
    trusted: Box<dyn TrustedWindows>,
    install: Install,
    clock: Clock,
}

impl X11Screen {
    /// The part over a display, the process facts, the host's list of trusted windows (required: no trusted window is ever ours), the
    /// install and the node's boot clock.
    #[must_use]
    pub fn new(
        display: Box<dyn Display>,
        processes: Box<dyn Processes>,
        trusted: Box<dyn TrustedWindows>,
        install: Install,
        clock: Clock,
    ) -> Self {
        Self {
            display,
            processes,
            trusted,
            install,
            clock,
        }
    }

    /// `XRes` names the client in the pid namespace of the X SERVER, but /proc is read in OURS: when the two differ (a server in another
    /// container, a sandbox), a foreign window's pid could name one of our processes. Fail closed: a server pid or a namespace that cannot
    /// be read counts as different.
    fn same_pid_namespace(&self) -> bool {
        let server = self
            .display
            .server_pid()
            .and_then(|pid| self.processes.pid_namespace_of(pid));
        matches!((server, self.processes.own_pid_namespace()), (Some(theirs), Some(ours)) if theirs == ours)
    }

    /// The program of the window when it is ours (the server names the process, the OS names the file).
    /// A trusted window is judged foreign before anything else, so an own-window grab never reaches it.
    fn ours(&self, window: u64) -> Option<ProgramName> {
        if self.trusted.is_trusted(window) {
            return None;
        }
        if !self.same_pid_namespace() {
            return None;
        }
        // The pid is read from the server BEFORE the first start-time read, and asked again after the judge: a window id that changed
        // hands in between (another client, another pid) is foreign.
        let pid = self.display.client_pid(window)?;
        let program = program_of(self.processes.as_ref(), &self.install, pid)?;
        (self.display.client_pid(window)? == pid).then_some(program)
    }
}

impl std::fmt::Debug for X11Screen {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "X11Screen")
    }
}

impl Sealed for X11Screen {}

fn window_of_target(target: ScreenTarget) -> Option<u64> {
    match target {
        ScreenTarget::Window(WindowId(id)) => Some(id),
        _ => None,
    }
}

impl ScreenPart for X11Screen {
    fn ways(&self) -> Answer<ScreenWays> {
        if self.display.available() {
            Ok(ScreenWays::new(true, false))
        } else {
            away(AwayReason::NoScreen)
        }
    }

    fn now(&self) -> Answer<(BootId, Ticks)> {
        (self.clock)()
    }

    fn can_take(&self, target: ScreenTarget) -> bool {
        matches!(target, ScreenTarget::Window(_))
    }

    fn consent_of(&self, request: &ConsentRequest) -> Answer<ConsentKind> {
        let Some(window) = window_of_target(request.target) else {
            return away(AwayReason::NoScreen);
        };
        if self.ours(window).is_some() {
            Ok(ConsentKind::OwnWindow)
        } else {
            // No trusted prompt for other programs' windows yet: never a weaker substitute.
            away(AwayReason::NoScreen)
        }
    }

    fn window_of(&self, program: &ProgramName) -> Answer<WindowId> {
        if !self.display.available() {
            return away(AwayReason::NoScreen);
        }
        let mut ids = self.display.window_ids();
        // The ids come bottom to top: the topmost window of the program is the one the person sees.
        ids.reverse();
        ids.into_iter()
            .find(|id| self.ours(*id).as_ref() == Some(program))
            .map(WindowId)
            .ok_or(Refusal::Refused(RefusedReason::Gone))
    }

    fn window_facts(&self, window: WindowId) -> Answer<WindowFacts> {
        if !self.display.available() {
            return away(AwayReason::NoScreen);
        }
        let id = window.0;
        let gone = || Refusal::Refused(RefusedReason::Gone);
        let geometry = self.display.geometry(id).ok_or_else(gone)?;
        let view = self.display.view(id).ok_or_else(gone)?;
        let size = WindowSize::new(geometry.width, geometry.height).map_err(Refusal::Refused)?;
        let program = self.ours(id);
        let owner = if program.is_some() {
            WindowOwner::Ours
        } else {
            WindowOwner::Foreign
        };
        // A grab of a window is a read of the screen region: a cover would be in the picture.
        Ok(WindowFacts::new(
            owner,
            view,
            WindowGrab::Region,
            program,
            size,
        ))
    }

    fn pixels_of(&self, spent: &Spent) -> Answer<Pixels> {
        let Some(window) = window_of_target(spent.target()) else {
            return away(AwayReason::NoScreen);
        };
        // Judged again right here: the id may be reused, the process may be another one.
        if self.ours(window).is_none() {
            return Err(Refusal::Refused(RefusedReason::NotOurWindow));
        }
        let gone = || Refusal::Refused(RefusedReason::Gone);
        check_view(self.display.view(window).ok_or_else(gone)?)?;
        let image = self.display.get_image(window).ok_or_else(gone)?;
        // A cover may have come while the pixels were read.
        check_view(self.display.view(window).ok_or_else(gone)?)?;
        let rgba = bgrx_to_rgba(&image).ok_or(Refusal::Refused(RefusedReason::WrongKind))?;
        Pixels::new(image.width, image.height, rgba).map_err(Refusal::Refused)
    }
}

fn check_view(view: WindowView) -> Answer<()> {
    match view {
        WindowView::Minimized => Err(Refusal::Refused(RefusedReason::Minimized)),
        WindowView::Covered => Err(Refusal::Refused(RefusedReason::Covered)),
        WindowView::Clear => Ok(()),
    }
}
