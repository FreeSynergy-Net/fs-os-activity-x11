# Security

Please report security problems privately to **support@freesynergy.net**. Releases are signed with the OpenPGP key `16A4 A3EE 563A EF51 FCF0  C55D ED7B 57C4 A190 4342` ([public key](https://github.com/FreeSynergy-Net/fs-tool-release/blob/main/release-signing-key.asc)).

## What "ours" means here

A window is "ours" when the process behind it runs our binary, not when it runs only our code: the same user can `LD_PRELOAD` or `ptrace` our own binary, and X11 has no isolation between clients. The check protects the take, not the window.

## The pid namespace

XRes names the owning process in the pid namespace of the X server, but `/proc` is read in ours. We refuse on a mismatch: the namespace of the server (its pid from the peer credentials of the connection, then `/proc/<serverpid>/ns/pid`) must be the one of this process, and when the server pid or either namespace cannot be read, every window is judged foreign (fail closed); a server in another container is never ours.
