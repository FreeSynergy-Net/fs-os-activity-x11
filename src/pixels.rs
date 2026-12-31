//! The one conversion of blue-green-red-unused pixels to red-green-blue-alpha.
//!
//! Pattern: Pure Function - no state, no system call; the rows and the part call the same function.

use crate::display::Bgrx;

/// Converts the pixels of the server to RGBA rows; alpha is always opaque. `None` when the byte count is not `width * height * 4`.
#[must_use]
pub fn bgrx_to_rgba(image: &Bgrx) -> Option<Vec<u8>> {
    let expected = u64::from(image.width) * u64::from(image.height) * 4;
    if image.bytes.len() as u64 != expected {
        return None;
    }
    let mut rgba = Vec::with_capacity(image.bytes.len());
    let (pixels, _) = image.bytes.as_chunks::<4>();
    for &[blue, green, red, _] in pixels {
        rgba.extend_from_slice(&[red, green, blue, 255]);
    }
    Some(rgba)
}
