//! The façades' chained dimensions (journal/D-014): derived from a level's walls and openings when a plan is
//! printed, never stored (journal/D-003).

use glam::DVec2;

use crate::model::Level;

use super::drawing::Drawing;
use super::joins::footprints;
use super::level::dimension_line;
use super::shapes::{signed_area, union};

/// A façade shorter than this, metres, gets no dimension: a jog of the outline, a wall's end.
const SHORTEST: f64 = 0.3;
/// How far a side may turn from the one before it, as a sine, and still be the same façade; and a wall's axis from its
/// façade: about 3°, as walls nearly in line join (journal/D-007).
const IN_LINE: f64 = 0.05;
/// How far a wall's outer face may lie from the outline, where its opening's sides are, for the opening to be on
/// that façade, metres: the joins' own noise, far under a wall's thickness. Measured against the outline as it runs,
/// not against a façade's straight line, which strays from it where sides nearly in line are merged.
const ON_FACE: f64 = 0.01;
/// How close two stops of a chain may be, metres, before they are one: an opening against a corner.
const SAME_STOP: f64 = 0.005;

/// Pushes onto `drawing` the chained dimensions outside each façade of `level`; `spacing` metres of the plan from
/// the walls' outer face to the first row, and from a row to the next.
///
/// A façade is a straight side of the outline the walls make together, merged, outside (their union's outer
/// contour): its first row runs from corner to corner through the sides of the openings of the walls whose outer
/// face it is, its second the whole side; a façade without an opening gets its whole length once, on the first row.
/// Generated, tied to no element: neither a tap nor an edit finds them.
pub fn facade_dimensions(drawing: &mut Drawing, level: &Level, spacing: f64) {
    let regions: Vec<Vec<DVec2>> = footprints(&level.walls)
        .iter()
        .map(|footprint| footprint.outline().points().to_vec())
        .collect();
    for shape in union(&regions) {
        let mut outline = shape.outline.clone();
        if signed_area(&outline) < 0.0 {
            outline.reverse();
        }
        let kept = straightened(&outline);
        let n = outline.len();
        for (i, &from) in kept.iter().enumerate() {
            let to = kept[(i + 1) % kept.len()];
            // The outline as it runs from one corner kept to the next, the points merged across included.
            let steps = (to + n - from) % n;
            let path: Vec<DVec2> = (0..=steps).map(|k| outline[(from + k) % n]).collect();
            facade(drawing, level, &path, spacing);
        }
    }
}

/// The dimensions of the façade along `path`, a run of the outline turning counter-clockwise, nearly straight: measured
/// along the line from its first point to its last; outside is to its right.
fn facade(drawing: &mut Drawing, level: &Level, path: &[DVec2], spacing: f64) {
    let (Some(&a), Some(&b)) = (path.first(), path.last()) else {
        return;
    };
    let length = a.distance(b);
    if length < SHORTEST {
        return;
    }
    let along = (b - a) / length;
    let outward = -along.perp();
    let mut stops = vec![0.0, length];
    for opening in &level.openings {
        let Some(wall) = level.wall(opening.wall) else {
            continue;
        };
        let Some(extent) = opening.extent() else {
            continue;
        };
        if wall.direction().perp_dot(along).abs() > IN_LINE || !opening.lies_along(wall) {
            continue;
        }
        // The wall's outer face on this side of it, half its thickness out from its axis.
        let out = wall.direction().perp() * wall.direction().perp().dot(outward).signum();
        let first = extent.start.in_metres();
        let sides = [first, first + extent.width.in_metres()].map(|distance| {
            let axis = wall.start + wall.direction() * distance;
            let face = axis + out * (wall.thickness.in_metres() / 2.0);
            (distance_to(path, face) <= ON_FACE).then(|| (axis - a).dot(along))
        });
        // Both sides on the façade, or the opening is not its.
        if let [Some(start), Some(end)] = sides {
            stops.extend(
                [start, end]
                    .into_iter()
                    .filter(|&at| at > SAME_STOP && at < length - SAME_STOP),
            );
        }
    }
    stops.sort_by(f64::total_cmp);
    stops.dedup_by(|next, kept| *next - *kept < SAME_STOP);
    let point = |at: f64| a + along * at;
    // `dimension_line` puts its line to the left of its direction for a positive offset: outside is to the right.
    let row = |k: f64| -spacing * k;
    if stops.len() > 2 {
        for pair in stops.windows(2) {
            dimension_line(drawing, None, point(pair[0]), point(pair[1]), row(1.0));
        }
        dimension_line(drawing, None, a, b, row(2.0));
    } else {
        dimension_line(drawing, None, a, b, row(1.0));
    }
}

/// How far `point` lies from the polyline `path`.
fn distance_to(path: &[DVec2], point: DVec2) -> f64 {
    path.windows(2)
        .map(|pair| {
            let (from, along) = (pair[0], pair[1] - pair[0]);
            let t = ((point - from).dot(along) / along.length_squared().max(f64::MIN_POSITIVE))
                .clamp(0.0, 1.0);
            point.distance(from + along * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The indices of the points of `outline` kept: those where it does not go on nearly straight (within [`IN_LINE`]), as imported walls meet at a
/// slight turn and a union leaves points where walls in line meet: each turn measured from the last point kept, so
/// that a gentle curve keeps a point now and then rather than collapsing. Starts from the sharpest turn, a corner.
fn straightened(outline: &[DVec2]) -> Vec<usize> {
    let n = outline.len();
    if n < 3 {
        return (0..n).collect();
    }
    let turn = |from: DVec2, here: DVec2, to: DVec2| {
        (here - from)
            .normalize_or_zero()
            .perp_dot((to - here).normalize_or_zero())
            .abs()
    };
    let sharpest = (0..n)
        .max_by(|&i, &j| {
            let at = |k: usize| turn(outline[(k + n - 1) % n], outline[k], outline[(k + 1) % n]);
            at(i).total_cmp(&at(j))
        })
        .unwrap_or(0);
    let mut kept = vec![sharpest];
    for k in 1..n {
        let (index, next) = ((sharpest + k) % n, outline[(sharpest + k + 1) % n]);
        let last = kept.last().map_or(outline[index], |&last| outline[last]);
        if turn(last, outline[index], next) > IN_LINE {
            kept.push(index);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::facade_dimensions;
    use crate::Id;
    use crate::model::{FillingKind, Level, Opening, Wall, WallMaterials};
    use crate::plan::{Drawing, Family, Primitive};
    use crate::units::Length;

    fn wall(id: u128, start: [f64; 2], end: [f64; 2]) -> Wall {
        Wall {
            id: Id::from_u128(id),
            start: start.into(),
            end: end.into(),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        }
    }

    /// The dimensions' values and where each is written.
    fn values(drawing: &Drawing) -> Vec<(String, DVec2)> {
        drawing
            .items
            .iter()
            .filter(|item| item.family == Family::Dimensions)
            .filter_map(|item| match &item.primitive {
                Primitive::Text { text, at, .. } => Some((text.clone(), *at)),
                _ => None,
            })
            .collect()
    }

    fn sorted(mut texts: Vec<&str>) -> Vec<&str> {
        texts.sort_unstable();
        texts
    }

    /// A box of 6 m by 4 m on its axes, walls 0.2 m thick, counter-clockwise from the south-west corner.
    fn box_level() -> Level {
        let corners = [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]];
        Level {
            walls: (0..4)
                .map(|i| wall(i as u128 + 1, corners[i], corners[(i + 1) % 4]))
                .collect(),
            ..Level::default()
        }
    }

    #[test]
    fn each_facade_gets_a_chain_through_its_openings() {
        let mut level = box_level();
        // A window 1.2 m wide in the south wall, its middle 3 m from the wall's start: from 2.4 m to 3.6 m.
        let south = level.walls[0].clone();
        level.openings.push(Opening::new(
            Id::from_u128(9),
            &south,
            FillingKind::Window,
            Length::metres(3.0),
        ));
        // A partition inside: no façade.
        level.walls.push(wall(10, [3.0, 0.1], [3.0, 3.9]));
        let mut drawing = Drawing::default();
        facade_dimensions(&mut drawing, &level, 0.8);
        let found = values(&drawing);
        let texts: Vec<&str> = found.iter().map(|(text, _)| text.as_str()).collect();
        // South: the chain from the outer corner to the window, the window, the window to the corner, then the whole
        // façade; the three others, without an opening, their whole length once.
        assert_eq!(
            sorted(texts),
            sorted(vec!["2.50", "1.20", "2.50", "6.20", "6.20", "4.20", "4.20"]),
            "{found:?}"
        );
        // Outside the walls: the south chain below the south wall's outer face, the overall row farther out (within a
        // micrometre: the union's grid).
        let at = |value: &str| {
            found
                .iter()
                .filter(|(text, _)| text == value)
                .map(|(_, at)| *at)
                .collect::<Vec<_>>()
        };
        let window = at("1.20")[0];
        assert!((window.y - (-0.1 - 0.8)).abs() < 1e-6, "{window}");
        let south_overall = at("6.20")
            .into_iter()
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .expect("two façades of 6.2 m");
        assert!(
            (south_overall.y - (-0.1 - 1.6)).abs() < 1e-6,
            "{south_overall}"
        );
        let east = at("4.20")
            .into_iter()
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .expect("two façades of 4.2 m");
        assert!((east.x - (6.1 + 0.8)).abs() < 1e-6, "{east}");
    }

    #[test]
    fn the_overall_dimension_matches_the_outer_faces() {
        let project = crate::sample::house();
        let mut drawing = Drawing::default();
        facade_dimensions(&mut drawing, &project.storeys[0].level, 1.0);
        let texts: Vec<String> = values(&drawing).into_iter().map(|(text, _)| text).collect();
        // The sample's box of 9 m by 7 m on its walls' axes, walls 0.25 m thick: 9.25 m by 7.25 m outside.
        assert_eq!(
            texts.iter().filter(|text| *text == "9.25").count(),
            2,
            "{texts:?}"
        );
        assert_eq!(
            texts.iter().filter(|text| *text == "7.25").count(),
            2,
            "{texts:?}"
        );
    }

    #[test]
    fn walls_nearly_in_line_make_one_facade() {
        // The south side turns by about 1° halfway, as imported walls often do: one façade, measured once.
        let corners = [[0.0, 0.0], [3.0, 0.0], [6.0, 0.05], [6.0, 4.0], [0.0, 4.0]];
        let level = Level {
            walls: (0..5)
                .map(|i| wall(i as u128 + 1, corners[i], corners[(i + 1) % 5]))
                .collect(),
            ..Level::default()
        };
        let mut drawing = Drawing::default();
        facade_dimensions(&mut drawing, &level, 0.8);
        let south: Vec<(String, DVec2)> = values(&drawing)
            .into_iter()
            .filter(|(_, at)| at.y < -0.5)
            .collect();
        assert_eq!(south.len(), 1, "{south:?}");
    }

    #[test]
    fn a_long_side_turning_slightly_keeps_its_openings() {
        // Two walls of 10 m turning by 2.5°: their merged façade's line strays some 20 cm from the first wall's face,
        // whose two windows (1.2 m wide, their middles at 2 m and 9 m) still cut the chain, both sides of each.
        let corners = [
            [0.0, 0.0],
            [10.0, 0.0],
            [20.0, 0.436],
            [20.0, 8.0],
            [0.0, 8.0],
        ];
        let mut level = Level {
            walls: (0..5)
                .map(|i| wall(i as u128 + 1, corners[i], corners[(i + 1) % 5]))
                .collect(),
            ..Level::default()
        };
        let first = level.walls[0].clone();
        for (id, centre) in [(20, 2.0), (21, 9.0)] {
            level.openings.push(Opening::new(
                Id::from_u128(id),
                &first,
                FillingKind::Window,
                Length::metres(centre),
            ));
        }
        let mut drawing = Drawing::default();
        facade_dimensions(&mut drawing, &level, 0.8);
        let south: Vec<String> = values(&drawing)
            .into_iter()
            .filter(|(_, at)| at.y < -0.5)
            .map(|(text, _)| text)
            .collect();
        // Corner, window, between, window, to the far corner: five on the first row; the whole side on the second.
        assert_eq!(south.len(), 6, "{south:?}");
        assert_eq!(
            south.iter().filter(|text| *text == "1.20").count(),
            2,
            "{south:?}"
        );
    }

    #[test]
    fn a_level_without_walls_has_no_facade() {
        let mut drawing = Drawing::default();
        facade_dimensions(&mut drawing, &Level::default(), 1.0);
        assert_eq!(drawing.items, Vec::new());
    }
}
