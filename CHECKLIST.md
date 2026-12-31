# Checklist: fs-os-activity-x11

Open items of this repo.

- [ ] L1: before the first tag the repo needs an approval repo and the R7 pin in the tool data (`fs-tool-release`), and a release caller workflow.
- [ ] Signature of the binaries: when release signing of our binaries exists (the package signature on Linux, Authenticode on Windows), "ours" additionally needs our publisher (the owning package is ours and verified).
- [ ] Consent for foreign windows: the portal or our own prompt; until then a foreign window is `Away(no-screen)`.
- [ ] Trusted windows (the core's rule SW-2): this part measures no trusted fact yet, so it must not be switched on for real before it does.
- [ ] Wayland has no window list: a separate card in the Wayland part (the portal picker).
- [ ] One copy of the BGRX conversion: `bgrx_to_rgba` here is a second copy of the one in `fs-screenshots-take` (not published, so it cannot be a dependency yet); keep ONE copy when that crate is published.
- [ ] One `Clock` type: the same alias exists in the Wayland part; move it to the core when a third part needs it.
- [ ] Row against a real X server (Xvfb with XRes) outside CI.
- [ ] The Linux node (`fs-os-linux`) returns `X11Screen` from `Node::screen()` and hands over `Install` and its boot clock.
- [ ] Trusted windows, the host fact: nothing builds the real `TrustedWindows` list yet (who marks the vault, prompt/consent and safe-zone windows). Until the host does, the composition root must not switch this part on for real.
- [ ] Client windows under a reparenting window manager are found by `WM_STATE` on a child of the root child; a window manager that sets none leaves the frame (foreign).
- [ ] `view()` costs one `QueryTree` per take (plus attribute and geometry calls per root child); cache the stack if takes repeat.

Prepared with the help of an AI assistant (Claude).
