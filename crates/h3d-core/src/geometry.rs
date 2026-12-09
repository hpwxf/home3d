//! Plane polygons: rooms, slab openings, roof outlines, opening outlines (journal/D-005).

use glam::DVec2;
use serde::{Deserialize, Serialize};

/// A closed polygon, its last point joined to its first (not repeated).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Polygon(Vec<DVec2>);

impl Polygon {
    /// A polygon through `points`. Repeated points are dropped: consecutive duplicates, and closing points equal to
    /// the first, as LH3D's contours repeat them (sometimes twice).
    #[must_use]
    pub fn new(mut points: Vec<DVec2>) -> Self {
        // 0.01 mm: below what a house needs, above the float noise LH3D leaves (6 µm seen).
        const SAME: f64 = 1e-5;
        points.dedup_by(|a, b| a.distance(*b) < SAME);
        while points.len() > 1
            && points
                .first()
                .zip(points.last())
                .is_some_and(|(a, b)| a.distance(*b) < SAME)
        {
            points.pop();
        }
        Self(points)
    }

    /// An axis-aligned rectangle from its lower corner and its size.
    #[must_use]
    pub fn rectangle(min: DVec2, size: DVec2) -> Self {
        Self(vec![
            min,
            min + DVec2::new(size.x, 0.0),
            min + size,
            min + DVec2::new(0.0, size.y),
        ])
    }

    /// The points, in order.
    #[must_use]
    pub fn points(&self) -> &[DVec2] {
        &self.0
    }

    /// The edges, each from a point to the next, the last back to the first.
    pub fn edges(&self) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
        let n = self.0.len();
        (0..n).map(move |i| (self.0[i], self.0[(i + 1) % n]))
    }

    /// The area enclosed, positive when the points turn counter-clockwise (shoelace formula).
    #[must_use]
    pub fn signed_area(&self) -> f64 {
        self.edges().map(|(a, b)| a.perp_dot(b)).sum::<f64>() / 2.0
    }

    /// The area enclosed, in square metres when the points are in metres.
    #[must_use]
    pub fn area(&self) -> f64 {
        self.signed_area().abs()
    }

    /// The smallest axis-aligned box holding the polygon, as `(min, max)`; `None` when empty.
    #[must_use]
    pub fn bounds(&self) -> Option<(DVec2, DVec2)> {
        let first = *self.0.first()?;
        Some(
            self.0
                .iter()
                .fold((first, first), |(min, max), &p| (min.min(p), max.max(p))),
        )
    }

    /// Whether the polygon has at least three points and no two of its edges cross or touch, other than
    /// neighbours at their shared point.
    #[must_use]
    pub fn is_simple(&self) -> bool {
        let n = self.0.len();
        if n < 3 || self.area() < 1e-12 {
            return false;
        }
        let edges: Vec<(DVec2, DVec2)> = self.edges().collect();
        for i in 0..n {
            for j in (i + 1)..n {
                let neighbours = j == i + 1 || (i == 0 && j == n - 1);
                if !neighbours && segments_meet(edges[i], edges[j]) {
                    return false;
                }
            }
        }
        true
    }

    /// The two polygons `cut` divides it into, a line from its outline to its outline through its inside: each from
    /// one end of the cut round the outline to the other, then back along the cut. `None` when the cut's ends are not
    /// on the outline, or it leaves the inside, or either part has no area.
    #[must_use]
    pub fn split(&self, cut: &[DVec2]) -> Option<(Polygon, Polygon)> {
        /// How near the outline a cut's end must be, metres.
        const ON: f64 = 1e-6;
        let n = self.0.len();
        let (&first, &last) = (cut.first()?, cut.last()?);
        if n < 3 || cut.len() < 2 {
            return None;
        }
        // Where a point lies on the outline: its edge's index plus how far along it, from 0 to 1.
        let on_outline = |point: DVec2| -> Option<f64> {
            self.edges().enumerate().find_map(|(index, (a, b))| {
                let ab = b - a;
                let length = ab.length_squared();
                if length == 0.0 {
                    return None;
                }
                let t = ((point - a).dot(ab) / length).clamp(0.0, 1.0);
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "an edge's index, far below 2^52"
                )]
                let at = index as f64 + t;
                ((a + ab * t).distance(point) < ON).then_some(at)
            })
        };
        // A cut that closes on its start cuts nothing off: what it encloses is no part of the outline's.
        if first.distance(last) < ON {
            return None;
        }
        let (from, to) = (on_outline(first)?, on_outline(last)?);
        let inner = &cut[1..cut.len() - 1];
        if inner
            .iter()
            .any(|p| !self.contains(*p) || on_outline(*p).is_some())
        {
            return None;
        }
        // Each step of the cut inside, crossing no edge.
        for step in cut.windows(2) {
            let (a, b) = (step[0], step[1]);
            if !self.contains((a + b) / 2.0) || self.edges().any(|edge| crosses((a, b), edge)) {
                return None;
            }
        }
        // The outline's corners met going forward from `start` to `end`, positions along the outline.
        let walk = |start: f64, end: f64| -> Vec<DVec2> {
            #[expect(clippy::cast_precision_loss, reason = "a count of corners")]
            let span = (end - start).rem_euclid(n as f64);
            (1..=n)
                .map(|k| {
                    #[expect(clippy::cast_precision_loss, reason = "a count of corners")]
                    let k = k as f64;
                    start.floor() + k
                })
                .take_while(|corner| corner - start < span)
                .filter(|corner| corner - start > 1e-12)
                .map(|corner| {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a corner's index"
                    )]
                    let index = corner as usize % n;
                    self.0[index]
                })
                .collect()
        };
        let mut one = vec![last];
        one.extend(walk(to, from));
        one.push(first);
        one.extend(inner);
        let mut other = vec![first];
        other.extend(walk(from, to));
        other.push(last);
        other.extend(inner.iter().rev());
        let (one, other) = (Polygon::new(one), Polygon::new(other));
        let fine = |part: &Polygon| part.area() > 1e-9 && part.is_simple();
        (fine(&one) && fine(&other)).then_some((one, other))
    }

    /// The point of the outline nearest `point`; `None` without points.
    #[must_use]
    pub fn closest(&self, point: DVec2) -> Option<DVec2> {
        self.edges()
            .map(|(a, b)| {
                let ab = b - a;
                let length = ab.length_squared();
                let t = if length > 0.0 {
                    ((point - a).dot(ab) / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                a + ab * t
            })
            .min_by(|p, q| p.distance(point).total_cmp(&q.distance(point)))
    }

    /// The same outline without the corners that lie in line with their neighbours.
    #[must_use]
    pub fn simplified(&self) -> Self {
        let n = self.0.len();
        let kept = (0..n)
            .filter(|&i| {
                let (before, point, after) =
                    (self.0[(i + n - 1) % n], self.0[i], self.0[(i + 1) % n]);
                let (a, b) = (point - before, after - point);
                a.perp_dot(b).abs() > 1e-9 * a.length() * b.length() || a.dot(b) < 0.0
            })
            .map(|i| self.0[i])
            .collect();
        Self(kept)
    }

    /// Whether `point` is inside, by the even-odd rule; a point on an edge may count either way.
    #[must_use]
    pub fn contains(&self, point: DVec2) -> bool {
        let mut inside = false;
        for (a, b) in self.edges() {
            if (a.y > point.y) != (b.y > point.y)
                && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
            {
                inside = !inside;
            }
        }
        inside
    }

    /// The same points, counter-clockwise.
    #[must_use]
    pub fn counter_clockwise(mut self) -> Self {
        if self.signed_area() < 0.0 {
            self.0.reverse();
        }
        self
    }

    /// The polygon moved by `offset`.
    #[must_use]
    pub fn translated(&self, offset: DVec2) -> Self {
        Self(self.0.iter().map(|&p| p + offset).collect())
    }
}

/// Whether two segments cross inside both, not at an end of either.
fn crosses((start, end): (DVec2, DVec2), (from, to): (DVec2, DVec2)) -> bool {
    const INSIDE: f64 = 1e-9;
    let (one, other) = (end - start, to - from);
    let denominator = one.perp_dot(other);
    if denominator.abs() < 1e-15 {
        return false;
    }
    let along_one = (from - start).perp_dot(other) / denominator;
    let along_other = (from - start).perp_dot(one) / denominator;
    let inside = |t: f64| t > INSIDE && t < 1.0 - INSIDE;
    inside(along_one) && inside(along_other)
}

/// Whether two segments share a point (crossing, touching or overlapping).
fn segments_meet((a, b): (DVec2, DVec2), (c, d): (DVec2, DVec2)) -> bool {
    const EPSILON: f64 = 1e-12;
    let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    let on_segment = |p: DVec2, q: DVec2, r: DVec2| {
        r.x >= p.x.min(q.x) - EPSILON
            && r.x <= p.x.max(q.x) + EPSILON
            && r.y >= p.y.min(q.y) - EPSILON
            && r.y <= p.y.max(q.y) + EPSILON
    };
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    if ((d1 > EPSILON && d2 < -EPSILON) || (d1 < -EPSILON && d2 > EPSILON))
        && ((d3 > EPSILON && d4 < -EPSILON) || (d3 < -EPSILON && d4 > EPSILON))
    {
        return true;
    }
    (d1.abs() <= EPSILON && on_segment(c, d, a))
        || (d2.abs() <= EPSILON && on_segment(c, d, b))
        || (d3.abs() <= EPSILON && on_segment(a, b, c))
        || (d4.abs() <= EPSILON && on_segment(a, b, d))
}

#[cfg(test)]
mod tests {
    use super::Polygon;
    use glam::DVec2;
    use proptest::prelude::*;

    fn square() -> Polygon {
        Polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 3.0))
    }

    #[test]
    fn an_l_holds_its_inside_and_not_its_notch() {
        let l = Polygon::new(vec![
            DVec2::ZERO,
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 3.0),
            DVec2::new(0.0, 3.0),
        ]);
        assert!(l.contains(DVec2::new(0.5, 2.0)) && l.contains(DVec2::new(3.0, 0.5)));
        assert!(!l.contains(DVec2::new(2.0, 2.0)), "the notch");
        assert!(!l.contains(DVec2::new(5.0, 0.5)));
    }

    proptest! {
        /// Inside stays inside when the polygon and the point move together; either way round, counter-clockwise
        /// gives a positive area and holds the same points.
        #[test]
        fn inclusion_survives_a_move_and_a_turn_of_order(
            x in -50.0..50.0f64, y in -50.0..50.0f64, px in -1.0..5.0f64, py in -1.0..4.0f64,
        ) {
            // Off the edges, where a rounding may count a point either way.
            prop_assume!([px, px - 4.0, py, py - 3.0].iter().all(|d| d.abs() > 1e-6));
            let offset = DVec2::new(x, y);
            let point = DVec2::new(px, py);
            let inside = square().contains(point);
            prop_assert_eq!(square().translated(offset).contains(point + offset), inside);
            let reversed = Polygon::new(square().points().iter().rev().copied().collect());
            let turned = reversed.counter_clockwise();
            prop_assert!(turned.signed_area() > 0.0);
            prop_assert_eq!(turned.contains(point), inside);
        }
    }

    proptest! {
        /// A straight cut between two points of the outline, on different edges: two simple parts, their areas the
        /// whole's.
        #[test]
        fn a_cut_s_parts_make_the_whole(
            (a, s) in (0..4usize, 0.05..0.95f64), (b, t) in (0..4usize, 0.05..0.95f64),
        ) {
            prop_assume!(a != b);
            let points = square().points().to_vec();
            let on = |edge: usize, t: f64| points[edge].lerp(points[(edge + 1) % 4], t);
            let (one, other) = square().split(&[on(a, s), on(b, t)]).expect("a cut");
            prop_assert!(one.is_simple() && other.is_simple());
            prop_assert!((one.area() + other.area() - square().area()).abs() < 1e-9);
        }

        /// On an L, either way round, through a point inside or not: any cut it takes gives two simple parts, their
        /// areas the whole's; a cut closing on its start gives none.
        #[test]
        fn an_l_s_cuts_keep_its_area(
            (a, s) in (0..6usize, 0.05..0.95f64), (b, t) in (0..6usize, 0.05..0.95f64),
            inner in proptest::option::of((0.1..3.9f64, 0.1..0.9f64)), clockwise in any::<bool>(),
        ) {
            let mut points = vec![
                DVec2::ZERO, DVec2::new(4.0, 0.0), DVec2::new(4.0, 1.0),
                DVec2::new(1.0, 1.0), DVec2::new(1.0, 3.0), DVec2::new(0.0, 3.0),
            ];
            if clockwise {
                points.reverse();
            }
            let l = Polygon::new(points.clone());
            let on = |edge: usize, t: f64| points[edge].lerp(points[(edge + 1) % 6], t);
            let mut cut = vec![on(a, s)];
            cut.extend(inner.map(|(x, y)| DVec2::new(x, y)));
            cut.push(on(b, t));
            if let Some((one, other)) = l.split(&cut) {
                prop_assert!(one.is_simple() && other.is_simple());
                prop_assert!((one.area() + other.area() - l.area()).abs() < 1e-9);
            }
            let mut closing = cut.clone();
            closing.push(cut[0]);
            prop_assert!(l.split(&closing).is_none());
        }
    }

    #[test]
    fn a_polygon_splits_along_a_bent_cut() {
        // The 4 by 3 rectangle, cut from (1, 0) up to (1, 2), then across to (4, 2).
        let cut = [
            DVec2::new(1.0, 0.0),
            DVec2::new(1.0, 2.0),
            DVec2::new(4.0, 2.0),
        ];
        let (a, b) = square().split(&cut).expect("a cut");
        let mut areas = [a.area(), b.area()];
        areas.sort_by(f64::total_cmp);
        assert!(
            (areas[0] - 6.0).abs() < 1e-12 && (areas[1] - 6.0).abs() < 1e-12,
            "{areas:?}"
        );
        assert!(a.is_simple() && b.is_simple());
        // Not reaching the outline, or leaving the inside: no cut.
        assert!(
            square()
                .split(&[DVec2::new(1.0, 0.0), DVec2::new(1.0, 2.0)])
                .is_none()
        );
        assert!(
            square()
                .split(&[
                    DVec2::new(1.0, 0.0),
                    DVec2::new(1.0, 5.0),
                    DVec2::new(2.0, 3.0)
                ])
                .is_none()
        );
        // Closing on its start: nothing cut off.
        let closing = [
            DVec2::new(4.0, 0.0),
            DVec2::new(2.0, 1.0),
            DVec2::new(3.0, 2.0),
            DVec2::new(4.0, 0.0),
        ];
        assert!(square().split(&closing).is_none());
    }

    #[test]
    fn a_rectangle_has_its_area() {
        assert!((square().area() - 12.0).abs() < 1e-12);
        assert!(square().signed_area() > 0.0);
    }

    #[test]
    fn a_repeated_closing_point_is_dropped() {
        let closed = Polygon::new(vec![DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::ZERO]);
        assert_eq!(closed.points().len(), 3);
    }

    #[test]
    fn repeated_points_are_dropped() {
        let polygon = Polygon::new(vec![
            DVec2::ZERO,
            DVec2::X,
            DVec2::X,
            DVec2::ONE,
            DVec2::ZERO,
            DVec2::ZERO,
        ]);
        assert_eq!(polygon.points(), [DVec2::ZERO, DVec2::X, DVec2::ONE]);
    }

    #[test]
    fn simplicity() {
        assert!(square().is_simple());
        let bow_tie = Polygon::new(vec![
            DVec2::ZERO,
            DVec2::new(2.0, 2.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(0.0, 2.0),
        ]);
        assert!(!bow_tie.is_simple());
        assert!(!Polygon::new(vec![DVec2::ZERO, DVec2::X]).is_simple());
    }

    #[test]
    fn bounds_hold_every_point() {
        let (min, max) = square().translated(DVec2::new(-1.0, 2.0)).bounds().unwrap();
        assert_eq!((min, max), (DVec2::new(-1.0, 2.0), DVec2::new(3.0, 5.0)));
    }

    /// A point on a site of a few hundred metres, the scale the model works at (journal/D-005).
    fn point() -> impl Strategy<Value = DVec2> {
        (-100.0..100.0_f64, -100.0..100.0_f64).prop_map(|(x, y)| DVec2::new(x, y))
    }

    fn polygon() -> impl Strategy<Value = Polygon> {
        proptest::collection::vec(point(), 3..12).prop_map(Polygon::new)
    }

    proptest! {
        #[test]
        fn moving_a_polygon_keeps_its_area(polygon in polygon(), offset in point()) {
            let moved = polygon.translated(offset);
            let tolerance = 1e-9 * (1.0 + polygon.area());
            prop_assert!((moved.signed_area() - polygon.signed_area()).abs() <= tolerance);
        }

        #[test]
        fn reversing_a_polygon_flips_its_signed_area(polygon in polygon()) {
            let reversed = Polygon::new(polygon.points().iter().rev().copied().collect());
            let tolerance = 1e-9 * (1.0 + polygon.area());
            prop_assert!((reversed.signed_area() + polygon.signed_area()).abs() <= tolerance);
        }

        #[test]
        fn a_rectangle_is_simple_and_has_its_area(min in point(), width in 0.01..50.0_f64, depth in 0.01..50.0_f64) {
            let rectangle = Polygon::rectangle(min, DVec2::new(width, depth));
            prop_assert!(rectangle.is_simple());
            prop_assert!((rectangle.area() - width * depth).abs() <= 1e-9 * width * depth);
        }

        #[test]
        #[expect(clippy::float_cmp, reason = "bounds are taken from the points, so an extreme equals one exactly")]
        fn bounds_hold_every_point_and_touch_the_extremes(polygon in polygon()) {
            let (min, max) = polygon.bounds().unwrap();
            for point in polygon.points() {
                prop_assert!(point.cmpge(min).all() && point.cmple(max).all());
            }
            prop_assert!(polygon.points().iter().any(|point| point.x == min.x));
            prop_assert!(polygon.points().iter().any(|point| point.y == max.y));
        }
    }
}
