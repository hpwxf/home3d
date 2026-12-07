//! Where a room's label goes: the pole of inaccessibility, the point inside a polygon farthest from its outline
//! (journal/D-007). A box's centre or a centroid can fall outside an L-shaped room; the pole stays inside.
//!
//! The search refines square cells, best first: a cell is split while the best distance inside it may still beat
//! the best found by more than the precision (the "polylabel" method).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::DVec2;

/// The point inside the region bounded by `contours` (an outline, then its holes) farthest from all of them, found
/// to within `precision` metres; `None` without an outline.
#[must_use]
pub fn pole(contours: &[&[DVec2]], precision: f64) -> Option<DVec2> {
    let outline = contours.first().filter(|c| c.len() >= 3)?;
    let (min, max) = outline
        .iter()
        .fold((outline[0], outline[0]), |(lo, hi), &p| {
            (lo.min(p), hi.max(p))
        });
    let size = max - min;
    if size.x.min(size.y) <= 0.0 {
        return Some(min);
    }
    // Never finer than the precision: a sliver would otherwise seed cells by the billion.
    let cell = size.x.min(size.y).max(precision);
    let mut queue = BinaryHeap::new();
    let mut y = min.y;
    while y < max.y {
        let mut x = min.x;
        while x < max.x {
            queue.push(Cell::new(
                DVec2::new(x, y) + cell / 2.0,
                cell / 2.0,
                contours,
            ));
            x += cell;
        }
        y += cell;
    }
    // Start from the centroid, a good guess, and the box's centre.
    let mut best = Cell::new(centroid(outline), 0.0, contours);
    let centre = Cell::new((min + max) / 2.0, 0.0, contours);
    if centre.distance > best.distance {
        best = centre;
    }
    while let Some(candidate) = queue.pop() {
        if candidate.distance > best.distance {
            best = candidate;
        }
        if candidate.potential - best.distance <= precision {
            continue;
        }
        let half = candidate.half / 2.0;
        for offset in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let centre = candidate.centre + DVec2::from(offset) * half;
            queue.push(Cell::new(centre, half, contours));
        }
    }
    Some(best.centre)
}

/// A square cell of the search.
#[derive(Debug, Clone, Copy)]
struct Cell {
    centre: DVec2,
    half: f64,
    /// The signed distance from the centre to the polygon, positive inside.
    distance: f64,
    /// The best distance any point of the cell may have.
    potential: f64,
}

impl Cell {
    fn new(centre: DVec2, half: f64, contours: &[&[DVec2]]) -> Self {
        let distance = signed_distance(centre, contours);
        Cell {
            centre,
            half,
            distance,
            potential: distance + half * std::f64::consts::SQRT_2,
        }
    }
}

impl PartialEq for Cell {
    fn eq(&self, other: &Self) -> bool {
        self.potential.total_cmp(&other.potential) == Ordering::Equal
    }
}

impl Eq for Cell {}

impl PartialOrd for Cell {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cell {
    fn cmp(&self, other: &Self) -> Ordering {
        self.potential.total_cmp(&other.potential)
    }
}

/// The distance from `point` to the nearest contour, positive inside (even-odd), negative outside.
fn signed_distance(point: DVec2, contours: &[&[DVec2]]) -> f64 {
    let mut inside = false;
    let mut nearest = f64::INFINITY;
    for contour in contours {
        let n = contour.len();
        for i in 0..n {
            let (a, b) = (contour[i], contour[(i + 1) % n]);
            if (a.y > point.y) != (b.y > point.y)
                && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
            {
                inside = !inside;
            }
            nearest = nearest.min(segment_distance(point, a, b));
        }
    }
    if inside { nearest } else { -nearest }
}

fn segment_distance(point: DVec2, a: DVec2, b: DVec2) -> f64 {
    let along = b - a;
    let length = along.length_squared();
    let t = if length > 0.0 {
        ((point - a).dot(along) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(a + along * t)
}

/// The area centroid of a contour; its first point when it has no area.
fn centroid(contour: &[DVec2]) -> DVec2 {
    let n = contour.len();
    let (mut sum, mut area) = (DVec2::ZERO, 0.0);
    for i in 0..n {
        let (a, b) = (contour[i], contour[(i + 1) % n]);
        let cross = a.perp_dot(b);
        sum += (a + b) * cross;
        area += cross;
    }
    if area.abs() < 1e-12 {
        contour[0]
    } else {
        sum / (3.0 * area)
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::pole;

    fn points(list: &[(f64, f64)]) -> Vec<DVec2> {
        list.iter().map(|&(x, y)| DVec2::new(x, y)).collect()
    }

    #[test]
    fn a_rectangle_s_pole_is_on_its_middle_line() {
        let room = points(&[(0.0, 0.0), (6.0, 0.0), (6.0, 2.0), (0.0, 2.0)]);
        let p = pole(&[&room], 0.01).unwrap();
        assert!((p.y - 1.0).abs() < 0.02, "{p}");
        assert!(p.x > 1.0 && p.x < 5.0, "{p}");
    }

    #[test]
    fn an_l_shaped_room_keeps_its_label_inside() {
        // The box's centre (3, 3) and the centroid fall in the missing corner's reach; the pole is inside, 1 m off
        // every wall at least.
        let room = points(&[
            (0.0, 0.0),
            (6.0, 0.0),
            (6.0, 2.0),
            (2.0, 2.0),
            (2.0, 6.0),
            (0.0, 6.0),
        ]);
        let p = pole(&[&room], 0.01).unwrap();
        let inside = (p.x < 6.0 && p.y < 2.0) || (p.x < 2.0 && p.y < 6.0);
        assert!(inside, "{p}");
        assert!(p.x > 0.98 && p.y > 0.98, "{p}");
    }

    #[test]
    fn a_hole_pushes_the_pole_away() {
        let outer = points(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]);
        let hole = points(&[(1.5, 1.5), (1.5, 2.5), (2.5, 2.5), (2.5, 1.5)]);
        let p = pole(&[&outer, &hole], 0.01).unwrap();
        assert!(
            !(1.5..=2.5).contains(&p.x) || !(1.5..=2.5).contains(&p.y),
            "{p}"
        );
    }

    #[test]
    fn nothing_has_no_pole() {
        assert!(pole(&[], 0.01).is_none());
        assert!(pole(&[&points(&[(0.0, 0.0), (1.0, 0.0)])], 0.01).is_none());
    }

    #[test]
    fn a_sliver_is_searched_in_cells_of_the_precision() {
        // 10 m by 0.1 µm: cells as small as its width would never end.
        let sliver = [
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 1e-7),
            DVec2::new(0.0, 1e-7),
        ];
        let pole = pole(&[&sliver], 0.01).unwrap();
        assert!(
            pole.x >= 0.0 && pole.x <= 10.0 && pole.y.abs() <= 0.01,
            "{pole}"
        );
    }

    proptest::proptest! {
        #[test]
        fn a_rectangle_s_pole_is_inside_and_central(
            x in -50.0..50.0_f64, y in -50.0..50.0_f64, w in 0.5..20.0_f64, h in 0.5..20.0_f64,
        ) {
            let rectangle = [
                DVec2::new(x, y),
                DVec2::new(x + w, y),
                DVec2::new(x + w, y + h),
                DVec2::new(x, y + h),
            ];
            let p = pole(&[&rectangle], 0.01).unwrap();
            // Inside, and as far from the outline as the shorter side's half, to the precision.
            let distance = (p.x - x).min(x + w - p.x).min(p.y - y).min(y + h - p.y);
            proptest::prop_assert!((distance - w.min(h) / 2.0).abs() <= 0.01, "{p} {distance}");
        }
    }
}
