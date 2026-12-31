# fs-os-activity-x11

The window part of the Linux family on X11: `X11Screen` implements `fs_core_os::ScreenPart` for WINDOWS only (a whole screen is not offered here), so the take command `take.window` can find and grab a window of one of our programs.

## What "ours" means

A window is ours only when the X server itself names the process that owns it (XRes `XResQueryClientIds`, the PID mask; never the `_NET_WM_PID` property, which the client writes) and that process runs an executable of our install:

1. the process belongs to the same user as the asker;
2. `/proc/<pid>/exe` is not a deleted file, has no `..`, its resolved path lies below the install root, and the open executable object (device + inode of `/proc/<pid>/exe`) is the file that path names (user namespaces and mounts can make the link text lie);
3. every component from `/` down to the file (the folders above the root, the root, the folders below it, the file) is root-owned and not group/other-writable (a copy in the home folder is foreign);
4. the process start time is the same before and after the checks (a reused PID is foreign);
5. the program name comes from the executable's file name (`fs-people` gives the short name `people`, through `fs_core_value::ProgramName::of_installed`; a file without the `fs-` prefix or a name the type refuses is foreign) and must be in the installed list handed over by the composition root (`Install { root, programs }`), never from the window.

6. the window is not trusted: the composition root hands a `TrustedWindows` list (vault, prompt and consent windows, safe zone) and a trusted window is judged foreign, so no own-window grab reaches it.

Windows and cover come from `QueryTree` of the root, the server's own stacking order with override-redirect windows; the window manager's lists (`_NET_CLIENT_LIST*`) are never read, because a client can write them. `window_of` answers the TOPMOST window of the program in that order.

A compositing manager's overlay window covers everything, so on such a session every take answers `Covered` (the part fails closed).

XRes names the client in the pid namespace of the X server, but `/proc` is read in ours, so a pid from another namespace could name one of our processes. We refuse on a mismatch (the namespace of the server, found through the peer credentials of the connection, must equal ours) and when it cannot be read, so a server in another container is never ours and every window of it is foreign.

No XRes extension means `Away`, never a fallback. A foreign window answers its facts as `Foreign` and gets no consent (`Away(no-screen)`: there is no trusted prompt for other programs' windows yet). Our own windows are consented as `OwnWindow`.

X11 has no isolation between clients: any client of the same display can read or draw over another's window. This part protects the take, not the window.

"Ours" means our binary, not our code: the same user can `LD_PRELOAD` or `ptrace` our own binary, and X11 has no isolation between clients. Limit of this check: a process that runs our binary can still be changed by the same user (`LD_PRELOAD`, `ptrace`); the check proves which file runs, not that the running process is untouched.

This part measures no trusted fact of its own yet (the trusted-window rule of the core stays in force), so it must not be switched on for real before it does.

Safe code only; Linux only (an empty crate elsewhere). The Linux node composes it through `Node::screen()`.

## Part of FreeSynergy

FreeSynergy is a family of programs that are free for everyone and keep your data yours. The documentation, the manifesto and the overall plan live in [fs-documentation](https://github.com/FreeSynergy-Net/fs-documentation).

## AI participation

This repo was built with the help of an AI assistant (Claude, by Anthropic). Texts and code written by it are marked as such, and a person reviews what is published.
