//! The cover of a window: which windows lie above it in the server's stacking order.
//!
//! Pattern: Pure Function - the rows run it on scripted layers; the real display feeds it the children of the root as `QueryTree` lists
//! them (the server's own order, bottom to top, override-redirect windows included), never a list a client or the window manager wrote.

use crate::display::Geometry;

/// One child of the root window in the stacking order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Where it is on the screen.
    pub geometry: Geometry,
    /// Mapped (viewable) and able to draw: an unmapped or input-only window covers nothing.
    pub counts: bool,
}

/// Does any counting layer ABOVE `index` overlap the layer at `index`? `false` for an index outside the stack.
#[must_use]
pub fn covered(stack: &[Layer], index: usize) -> bool {
    let Some(own) = stack.get(index).map(|layer| layer.geometry) else {
        return false;
    };
    let (left, top) = (i64::from(own.x), i64::from(own.y));
    let (right, bottom) = (left + i64::from(own.width), top + i64::from(own.height));
    stack[index + 1..]
        .iter()
        .filter(|layer| layer.counts)
        .any(|layer| {
            let (other_left, other_top) =
                (i64::from(layer.geometry.x), i64::from(layer.geometry.y));
            let other_right = other_left + i64::from(layer.geometry.width);
            let other_bottom = other_top + i64::from(layer.geometry.height);
            other_left < right && other_right > left && other_top < bottom && other_bottom > top
        })
}

#[cfg(test)]
mod tests {
    use super::{Geometry, Layer, covered};

    fn layer(x: i32, counts: bool) -> Layer {
        Layer {
            geometry: Geometry {
                x,
                y: 0,
                width: 10,
                height: 10,
            },
            counts,
        }
    }

    #[test]
    fn only_a_counting_overlap_above_covers() {
        assert!(covered(&[layer(0, true), layer(5, true)], 0));
        assert!(!covered(&[layer(0, true), layer(10, true)], 0));
        assert!(!covered(&[layer(0, true), layer(5, false)], 0));
        assert!(!covered(&[layer(5, true), layer(0, true)], 1));
    }
}
