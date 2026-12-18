//! Filled regions with holes, their booleans and their triangles (journal/D-007: `i_overlay`, `i_triangle`). The
//! crates work on `[f64; 2]`; this module keeps them out of the rest of the core.

use glam::DVec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::style::OutlineStyle;
use i_triangle::float::triangulatable::Triangulatable;

/// A filled region: an outline and its holes. The outline runs counter-clockwise, the holes clockwise.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    /// The outer contour.
    pub outline: Vec<DVec2>,
    /// The contours of the holes.
    pub holes: Vec<Vec<DVec2>>,
}

/// Triangles covering a shape, as a front end draws them: points and, three by three, indices into them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Triangles {
    /// The points.
    pub points: Vec<DVec2>,
    /// Three indices per triangle, counter-clockwise.
    pub indices: Vec<u32>,
}

impl Shape {
    /// Every contour, the outline first.
    pub fn contours(&self) -> impl Iterator<Item = &[DVec2]> {
        std::iter::once(self.outline.as_slice()).chain(self.holes.iter().map(Vec::as_slice))
    }

    /// The area, holes removed.
    #[must_use]
    pub fn area(&self) -> f64 {
        signed_area(&self.outline) + self.holes.iter().map(|h| signed_area(h)).sum::<f64>()
    }

    /// The triangles that fill it.
    #[must_use]
    pub fn triangles(&self) -> Triangles {
        let contours: Vec<Vec<[f64; 2]>> = self.contours().map(to_arrays).collect();
        let triangulation = contours.triangulate().to_triangulation::<u32>();
        Triangles {
            points: triangulation.points.into_iter().map(DVec2::from).collect(),
            indices: triangulation.indices,
        }
    }
}

/// The union of `regions` (simple polygons, any orientation) less the union of `cuts`, as shapes with holes.
#[must_use]
pub fn difference(regions: &[Vec<DVec2>], cuts: &[Vec<DVec2>]) -> Vec<Shape> {
    overlay(regions, cuts, OverlayRule::Difference)
}

fn overlay(regions: &[Vec<DVec2>], others: &[Vec<DVec2>], rule: OverlayRule) -> Vec<Shape> {
    let subject: Vec<Vec<[f64; 2]>> = regions.iter().map(|r| to_arrays(&oriented(r))).collect();
    let clip: Vec<Vec<[f64; 2]>> = others.iter().map(|c| to_arrays(&oriented(c))).collect();
    subject
        .overlay(&clip, rule, FillRule::NonZero)
        .into_iter()
        .filter_map(|contours| {
            let mut contours = contours
                .into_iter()
                .map(|contour| contour.into_iter().map(DVec2::from).collect::<Vec<_>>());
            Some(Shape {
                outline: contours.next()?,
                holes: contours.collect(),
            })
        })
        .collect()
}

/// The region `contours` enclose as they turn: counter-clockwise ones add, clockwise ones take away (the non-zero
/// rule on contours kept as given), as shapes with holes: a section's loops, whose holes turn the other way.
#[must_use]
pub fn wound(contours: &[Vec<DVec2>]) -> Vec<Shape> {
    let subject: Vec<Vec<[f64; 2]>> = contours.iter().map(|c| to_arrays(c)).collect();
    let none: Vec<Vec<[f64; 2]>> = Vec::new();
    subject
        .overlay(&none, OverlayRule::Subject, FillRule::NonZero)
        .into_iter()
        .filter_map(|contours| {
            let mut contours = contours
                .into_iter()
                .map(|contour| contour.into_iter().map(DVec2::from).collect::<Vec<_>>());
            Some(Shape {
                outline: contours.next()?,
                holes: contours.collect(),
            })
        })
        .collect()
}

/// The union of `regions`.
#[must_use]
pub fn union(regions: &[Vec<DVec2>]) -> Vec<Shape> {
    difference(regions, &[])
}

/// The union of `regions` within the union of `clip`, as shapes with holes.
#[must_use]
pub fn intersection(regions: &[Vec<DVec2>], clip: &[Vec<DVec2>]) -> Vec<Shape> {
    overlay(regions, clip, OverlayRule::Intersect)
}

/// The part of `shapes` within `clip`, both shapes with holes (their outlines counter-clockwise, their holes
/// clockwise, as [`Shape`] keeps them).
#[must_use]
pub fn shapes_within(shapes: &[Shape], clip: &[Shape]) -> Vec<Shape> {
    shapes_overlay(shapes, clip, OverlayRule::Intersect)
}

/// `shapes` less `cuts`, both shapes with holes, as [`shapes_within`] takes them.
#[must_use]
pub fn shapes_less(shapes: &[Shape], cuts: &[Shape]) -> Vec<Shape> {
    shapes_overlay(shapes, cuts, OverlayRule::Difference)
}

/// `shapes` grown by `by` metres all round, their corners bevelled.
#[must_use]
pub fn widened(shapes: &[Shape], by: f64) -> Vec<Shape> {
    let source: Vec<Vec<Vec<[f64; 2]>>> = shapes
        .iter()
        .map(|shape| shape.contours().map(to_arrays).collect())
        .collect();
    source
        .outline(&OutlineStyle::new(by))
        .into_iter()
        .filter_map(|contours| {
            let mut contours = contours
                .into_iter()
                .map(|contour| contour.into_iter().map(DVec2::from).collect::<Vec<_>>());
            Some(Shape {
                outline: contours.next()?,
                holes: contours.collect(),
            })
        })
        .collect()
}

/// The overlay of two sets of shapes, their contours kept as they turn, so that a hole takes away under the non-zero
/// rule.
fn shapes_overlay(shapes: &[Shape], others: &[Shape], rule: OverlayRule) -> Vec<Shape> {
    let contours = |shapes: &[Shape]| -> Vec<Vec<[f64; 2]>> {
        shapes
            .iter()
            .flat_map(|shape| shape.contours().map(to_arrays))
            .collect()
    };
    contours(shapes)
        .overlay(&contours(others), rule, FillRule::NonZero)
        .into_iter()
        .filter_map(|contours| {
            let mut contours = contours
                .into_iter()
                .map(|contour| contour.into_iter().map(DVec2::from).collect::<Vec<_>>());
            Some(Shape {
                outline: contours.next()?,
                holes: contours.collect(),
            })
        })
        .collect()
}

/// The polygon counter-clockwise, so that overlapping regions add up under the non-zero rule.
fn oriented(points: &[DVec2]) -> Vec<DVec2> {
    if signed_area(points) < 0.0 {
        points.iter().rev().copied().collect()
    } else {
        points.to_vec()
    }
}

fn to_arrays(points: &[DVec2]) -> Vec<[f64; 2]> {
    points.iter().map(DVec2::to_array).collect()
}

/// Twice the shoelace sum, halved: positive counter-clockwise.
pub(crate) fn signed_area(points: &[DVec2]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum::<f64>()
        / 2.0
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{difference, union};

    fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
        vec![
            DVec2::new(x0, y0),
            DVec2::new(x1, y0),
            DVec2::new(x1, y1),
            DVec2::new(x0, y1),
        ]
    }

    fn triangles_area(shape: &super::Shape) -> f64 {
        let t = shape.triangles();
        t.indices
            .chunks(3)
            .map(|i| {
                let [a, b, c] = [0, 1, 2].map(|k| t.points[i[k] as usize]);
                (b - a).perp_dot(c - a) / 2.0
            })
            .sum()
    }

    #[test]
    fn a_ring_of_walls_is_one_shape_with_a_hole() {
        let walls = [
            rectangle(0.0, 0.0, 5.0, 0.2),
            rectangle(4.8, 0.0, 5.0, 4.0),
            rectangle(0.0, 3.8, 5.0, 4.0),
            // Drawn clockwise: orientation does not matter.
            rectangle(0.0, 0.0, 0.2, 4.0).into_iter().rev().collect(),
        ];
        let shapes = union(&walls);
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].holes.len(), 1);
        let area = 5.0 * 4.0 - 4.6 * 3.6;
        assert!((shapes[0].area() - area).abs() < 1e-6);
        assert!((triangles_area(&shapes[0]) - area).abs() < 1e-6);
    }

    #[test]
    fn a_door_opens_the_ring() {
        let walls = [
            rectangle(0.0, 0.0, 5.0, 0.2),
            rectangle(4.8, 0.0, 5.0, 4.0),
            rectangle(0.0, 3.8, 5.0, 4.0),
            rectangle(0.0, 0.0, 0.2, 4.0),
        ];
        let shapes = difference(&walls, &[rectangle(1.0, -0.1, 1.9, 0.3)]);
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].holes.len(), 0);
        let area = 5.0 * 4.0 - 4.6 * 3.6 - 0.9 * 0.2;
        assert!((triangles_area(&shapes[0]) - area).abs() < 1e-6);
    }

    #[test]
    fn an_intersection_keeps_what_both_cover() {
        let shapes = super::intersection(
            &[rectangle(0.0, 0.0, 4.0, 2.0), rectangle(3.0, 1.0, 6.0, 3.0)],
            &[rectangle(2.0, -1.0, 5.0, 1.5)],
        );
        // [2, 4] × [0, 1.5] and [3, 5] × [1, 1.5], overlapping on [3, 4] × [1, 1.5]: one region.
        assert_eq!(shapes.len(), 1);
        let area = 2.0 * 1.5 + 2.0 * 0.5 - 1.0 * 0.5;
        assert!((shapes[0].area() - area).abs() < 1e-9);
        assert_eq!(
            super::intersection(
                &[rectangle(0.0, 0.0, 1.0, 1.0)],
                &[rectangle(2.0, 2.0, 3.0, 3.0)]
            ),
            []
        );
    }

    proptest::proptest! {
        #[test]
        fn triangles_cover_what_the_booleans_leave(
            w in 1.0..10.0_f64, h in 1.0..10.0_f64, t in 0.05..0.5_f64,
            cx in 0.0..1.0_f64, cw in 0.1..0.9_f64,
        ) {
            // A ring of walls, a cut across its south wall.
            let walls = [
                rectangle(0.0, 0.0, w, t),
                rectangle(w - t, 0.0, w, h),
                rectangle(0.0, h - t, w, h),
                rectangle(0.0, 0.0, t, h),
            ];
            // Between the east and west walls, up to the middle of the room: `cw` of its width, at `cx` of what is
            // left.
            let width = cw * (w - 2.0 * t);
            let left = t + (w - 2.0 * t - width) * cx;
            let cut = rectangle(left, -0.1, left + width, h / 2.0);
            let shapes = difference(&walls, &[cut]);
            let area: f64 = shapes.iter().map(super::Shape::area).sum();
            let ring = w * h - (w - 2.0 * t) * (h - 2.0 * t);
            let expected = ring - width * t;
            proptest::prop_assert!((area - expected).abs() < 1e-6 * ring, "{area} {expected}");
            let triangles: f64 = shapes.iter().map(triangles_area).sum();
            proptest::prop_assert!((triangles - area).abs() < 1e-6 * ring, "{triangles} {area}");
        }
    }
}
