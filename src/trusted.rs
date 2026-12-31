//! The port `TrustedWindows`: windows the host marks as trusted (the vault, the prompt and consent windows, the safe zone).
//!
//! Pattern: Port (trait) - the composition root hands the real list; the part never decides what is trusted, it only never calls such a
//! window ours. This part has no trusted fact of its own yet (see the card).

/// Which windows are trusted. A trusted window is judged FOREIGN, so no own-window grab ever reaches it.
pub trait TrustedWindows: Send + Sync {
    /// Is this window trusted?
    fn is_trusted(&self, window: u64) -> bool;
}
