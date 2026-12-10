//! What the writers share: sizes on paper, and where a text's lines sit on its anchor.

use h3d_core::plan::{Anchor, Size};

/// An output point (1/72 inch), millimetres.
pub(crate) const POINT_MM: f64 = 25.4 / 72.0;

/// A size on paper, millimetres.
pub(crate) fn millimetres(size: Size) -> f64 {
    match size {
        Size::Metres(metres) => metres * 1000.0,
        Size::Points(points) => points * POINT_MM,
    }
}

/// The baselines of a text's `lines` lines, `size` a line, from its anchor down the text (its frame's `y` down), in the
/// unit of `size`: the plan's texts sit on their anchor as the screen draws them (journal/D-007).
pub(crate) fn baselines(lines: usize, size: f64, anchor: Anchor, unit_per_point: f64) -> Vec<f64> {
    let count = f64::from(u32::try_from(lines).unwrap_or(u32::MAX));
    let below = size * (count - 1.0).max(0.0);
    let first = match anchor {
        Anchor::Centre => -below / 2.0 + size * 0.35,
        Anchor::Bottom => -below - size * 0.2,
        Anchor::Under(points) => f64::from(points) * unit_per_point + size * 0.8,
    };
    (0..lines)
        .map(|line| first + size * f64::from(u32::try_from(line).unwrap_or(u32::MAX)))
        .collect()
}
