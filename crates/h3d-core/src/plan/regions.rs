//! The regions a level's walls enclose (lot 4i, journal/D-009): a room's outline along the walls' inner faces,
//! made by a tap inside them; a floor slab's along their outer faces; and where a region leaks, when a tap finds none
//! (lot 9d). Derived from the walls' joined footprints, whose openings are no gaps; nothing here is stored.

use glam::DVec2;

use super::joins::footprints;
use super::shapes::{Shape, intersection, union};
use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{Level, Room};
use crate::units::Length;

/// The region the walls of `level` enclose around `point`, as a room's outline: along the walls' inner faces,
/// counter-clockwise. `None` where the point is in no closed region: outside the walls, in a wall (a free-standing
/// one too), or in a space the walls leave open. Of regions nested one in another, the innermost holding the point;
/// a block of walls standing inside a region (a pillar) is not taken out of it.
#[must_use]
pub fn enclosed(level: &Level, point: DVec2) -> Option<Polygon> {
    enclosed_among(&walls(&[level]), point)
}

/// As [`enclosed`], among the walls `shapes` already joined ([`walls`]): for a caller asking at several points.
pub(crate) fn enclosed_among(shapes: &[Shape], point: DVec2) -> Option<Polygon> {
    if shapes.iter().any(|shape| filled(shape, point)) {
        return None;
    }
    hole_around(shapes, point)
}

/// The smallest hole of `shapes` holding `point`, counter-clockwise.
fn hole_around(shapes: &[Shape], point: DVec2) -> Option<Polygon> {
    shapes
        .iter()
        .flat_map(|shape| &shape.holes)
        .map(|hole| Polygon::new(hole.clone()).counter_clockwise())
        .filter(|hole| hole.contains(point))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
}

/// The outline of the walls of `levels` around `point`, as a floor slab's: along their outer faces, counter-clockwise,
/// the largest that holds the point. A storey's floor rests on the walls below it as much as it carries its own: the
/// app gives both levels, each level's walls joined among themselves. `None` where no walls stand around it.
#[must_use]
pub fn around(levels: &[&Level], point: DVec2) -> Option<Polygon> {
    walls(levels)
        .into_iter()
        .map(|shape| Polygon::new(shape.outline).counter_clockwise())
        .filter(|outline| outline.contains(point))
        .max_by(|a, b| a.area().total_cmp(&b.area()))
}

/// What lies across a wall from a region's side: the outside, a region chosen, or one left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beyond {
    Outside,
    Chosen,
    LeftOut,
}

/// How often, metres, a region's side is sampled to tell what lies across the wall along it.
const SAMPLED: f64 = 0.05;

/// The outline a roof over the regions the walls of `level` enclose around `points` takes (lot 10e): those regions
/// (each the smallest closed one holding a point, [`enclosed`]) taken together, each side of each moved out across the
/// walls along it, whole and straight: where a region left out lies beyond any stretch of it, not at all (the roof
/// stops at the face of the wall they share: a garage's at the house's wall); else by the thickness of the thickest
/// wall along it (out to the outer face; the walls between regions chosen taken in). Each corner where two such lines
/// cross: the outline keeps its region's shape, a convex one convex. Counter-clockwise; `None` when a point lies in no
/// closed region, or the regions are not joined.
#[must_use]
pub fn over_regions(level: &Level, points: &[DVec2]) -> Option<Polygon> {
    let shapes = walls(&[level]);
    let holes: Vec<Polygon> = shapes
        .iter()
        .flat_map(|shape| &shape.holes)
        .map(|hole| Polygon::new(hole.clone()).counter_clockwise())
        .collect();
    let mut chosen: Vec<usize> = Vec::new();
    for &point in points {
        let index = (0..holes.len())
            .filter(|&k| holes[k].contains(point))
            .min_by(|&a, &b| holes[a].area().total_cmp(&holes[b].area()))?;
        if !chosen.contains(&index) {
            chosen.push(index);
        }
    }
    let first = points.first().copied()?;
    let footprints: Vec<(Polygon, f64)> = footprints(&level.walls)
        .iter()
        .filter_map(|footprint| {
            let thickness = level.wall(footprint.wall)?.thickness.in_metres();
            Some((footprint.outline().counter_clockwise(), thickness))
        })
        .collect();
    let beyond = |point: DVec2| -> Option<Beyond> {
        if chosen.iter().any(|&k| holes[k].contains(point)) {
            Some(Beyond::Chosen)
        } else if holes.iter().any(|hole| hole.contains(point)) {
            Some(Beyond::LeftOut)
        } else if footprints
            .iter()
            .any(|(footprint, _)| footprint.contains(point))
        {
            // Within a wall still (where walls cross): told by the samples around it.
            None
        } else {
            Some(Beyond::Outside)
        }
    };
    let pieces: Vec<Vec<DVec2>> = chosen
        .iter()
        .map(|&k| moved_out(&holes[k], &footprints, &beyond))
        .collect();
    let union = exact_union(&pieces);
    let shape = union
        .iter()
        .find(|shape| Polygon::new(shape.outline.clone()).contains(first))?;
    let outline = Polygon::new(shape.outline.clone()).counter_clockwise();
    // Every region chosen within it: else they are apart, no one roof's.
    points
        .iter()
        .all(|&point| outline.contains(point))
        .then(|| outline.simplified())
}

/// `region`'s outline with each side moved out across the walls along it as [`over_regions`] says: `footprints` the
/// walls' joined footprints and thicknesses, `beyond` what lies at a point.
fn moved_out(
    region: &Polygon,
    footprints: &[(Polygon, f64)],
    beyond: &dyn Fn(DVec2) -> Option<Beyond>,
) -> Vec<DVec2> {
    let points = region.points();
    let count = points.len();
    // Each side: from, to, and how far out.
    let mut sides: Vec<(DVec2, DVec2, f64)> = Vec::new();
    for side in 0..count {
        let (from, to) = (points[side], points[(side + 1) % count]);
        let length = from.distance(to);
        if length < SAME {
            continue;
        }
        // Counter-clockwise, the region's outside is on the right of its sides.
        let out = -(to - from).perp() / length;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a side of a few metres, sampled every few centimetres"
        )]
        let steps = (length / SAMPLED).ceil().max(1.0) as usize;
        let (mut left_out, mut thickest) = (false, 0.0_f64);
        for step in 0..steps {
            #[expect(clippy::cast_precision_loss, reason = "a few hundred samples")]
            let at = from + (to - from) * ((step as f64 + 0.5) / steps as f64);
            let Some(thickness) = footprints
                .iter()
                .find(|(footprint, _)| footprint.contains(at + out * 1e-4))
                .map(|(_, thickness)| *thickness)
            else {
                continue;
            };
            match beyond(at + out * (thickness + 1e-3)) {
                Some(Beyond::LeftOut) => left_out = true,
                Some(Beyond::Outside | Beyond::Chosen) => thickest = thickest.max(thickness),
                // Within crossing walls: told by the other samples.
                None => {}
            }
        }
        sides.push((from, to, if left_out { 0.0 } else { thickest }));
    }
    let total = sides.len();
    let line = |&(start, end, by): &(DVec2, DVec2, f64)| {
        let along = (end - start).normalize_or_zero();
        (start - along.perp() * by, along)
    };
    let mut outline = Vec::with_capacity(total + 2);
    for index in 0..total {
        let (here, next) = (sides[index], sides[(index + 1) % total]);
        let ((point, along), (other, onward)) = (line(&here), line(&next));
        let cross = along.perp_dot(onward);
        if cross.abs() < 1e-9 {
            // Sides in line moved apart: a step where they meet.
            outline.push(here.1 - along.perp() * here.2);
            outline.push(next.0 - onward.perp() * next.2);
        } else {
            outline.push(point + along * ((other - point).perp_dot(onward) / cross));
        }
    }
    outline
}

/// The room a tap at `point` makes in `level`: the region the walls enclose there ([`enclosed`]). The room that
/// overlaps that region most, by at least half the smaller of the two, is made again, keeping its identifier, its
/// name and its floor's material: a room drawn loosely is found even where the tap is not in it, and one drawn
/// across a partition is not taken for its neighbour's. Else a new room takes the identifier `fresh`, no name and
/// no floor material. `None` where the point is in no closed region.
#[must_use]
pub fn room_at(level: &Level, point: DVec2, fresh: Id) -> Option<Room> {
    let outline = enclosed(level, point)?;
    let area = outline.area();
    let room = level
        .rooms
        .iter()
        .map(|room| (overlap(&outline, &room.outline), room))
        .filter(|(shared, room)| *shared >= 0.5 * area.min(room.outline.area()))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or_else(
            || Room {
                id: fresh,
                name: String::new(),
                outline: outline.clone(),
                floor: None,
                floor_offset: Length::ZERO,
            },
            |(_, room)| room.clone(),
        );
    Some(Room { outline, ..room })
}

/// Where the region around a point leaks to the outside: the narrowest crossing between two parts of the walls'
/// outline, from a point of one to the nearest point of the other. Its ends lie on the walls' faces as the plan
/// fills them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    /// Its end on one wall's outline.
    pub from: DVec2,
    /// Its end on the other's.
    pub to: DVec2,
}

impl Gap {
    /// How wide it is.
    #[must_use]
    pub fn width(&self) -> Length {
        Length::metres(self.from.distance(self.to))
    }
}

/// The widest gap [`gaps`] names: wider, the walls are left open rather than leaking.
pub const GAP_REACH: Length = Length::metres(1.0);

/// Where the walls of `level` leak around `point`, narrowest first: gaps that, closed, make [`enclosed`] find a
/// region there, none of them needless, narrow ones preferred to wide (not always the fewest: two slits may be named
/// where one wider passage would do), none wider than [`GAP_REACH`]. Empty where there is nothing to close: `point`
/// already enclosed, in a wall, or in a space no gap that narrow would close.
#[must_use]
pub fn gaps(level: &Level, point: DVec2) -> Vec<Gap> {
    gaps_around(&[level], point)
}

/// Where the walls of `levels` leak around `point`, as [`gaps`] names them, for [`around`]: a storey's floor follows
/// the walls below it too, which may close a gap its own walls leave. Each level's walls are joined among themselves,
/// as [`around`] joins them.
#[must_use]
pub fn gaps_around(levels: &[&Level], point: DVec2) -> Vec<Gap> {
    let outlines = outlines(levels);
    let shapes = walls(levels);
    if shapes.iter().any(|shape| filled(shape, point)) || hole_around(&shapes, point).is_some() {
        return Vec::new();
    }
    let seals = |bridges: &[&Gap]| {
        let mut regions = outlines.clone();
        regions.extend(bridges.iter().map(|gap| bridge(gap)));
        hole_around(&union(&regions), point).is_some()
    };
    let candidates = crossings(&shapes);
    let mut pool: Vec<&Gap> = candidates.iter().collect();
    if !seals(&pool) {
        return Vec::new();
    }
    // The last crossing of the shortest prefix that seals the region is needed; the others needed are among those
    // before it, with it sealed. Sealing more never opens a region again, so each prefix is found by halving; the
    // prefix kept is one seen to seal, so that the gaps named always do.
    let mut needed: Vec<&Gap> = Vec::new();
    while !seals(&needed) {
        let (mut open, mut sealed) = (0, pool.len());
        while sealed - open > 1 {
            let middle = usize::midpoint(open, sealed);
            let with: Vec<&Gap> = needed.iter().chain(&pool[..middle]).copied().collect();
            if seals(&with) {
                sealed = middle;
            } else {
                open = middle;
            }
        }
        needed.push(pool[sealed - 1]);
        pool.truncate(sealed - 1);
    }
    let mut gaps: Vec<Gap> = needed.into_iter().copied().collect();
    gaps.sort_by(|a, b| a.width().in_metres().total_cmp(&b.width().in_metres()));
    gaps
}

/// Whether `point` lies in or on the walls of `level`, within a hundredth of a millimetre: on which level's walls a gap
/// that [`gaps_around`] names over several levels ends.
#[must_use]
pub fn on_walls(level: &Level, point: DVec2) -> bool {
    walls(&[level]).iter().any(|shape| {
        filled(shape, point)
            || shape.contours().any(|contour| {
                (0..contour.len()).any(|i| {
                    let (start, end) = (contour[i], contour[(i + 1) % contour.len()]);
                    closest_on_segment(point, start, end).distance(point) <= SAME
                })
            })
    })
}

/// The crossings from each corner of the walls' outlines to the nearest point of every edge not its own, through
/// no wall, no wider than [`GAP_REACH`], narrowest first: where the walls might leak.
fn crossings(shapes: &[Shape]) -> Vec<Gap> {
    let contours: Vec<&[DVec2]> = shapes.iter().flat_map(Shape::contours).collect();
    let edges: Vec<(usize, usize, DVec2, DVec2)> = contours
        .iter()
        .enumerate()
        .flat_map(|(c, contour)| {
            (0..contour.len()).map(move |i| (c, i, contour[i], contour[(i + 1) % contour.len()]))
        })
        .collect();
    let mut found = Vec::new();
    for (c, contour) in contours.iter().enumerate() {
        let n = contour.len();
        for (i, &from) in contour.iter().enumerate() {
            for &(other, j, start, end) in &edges {
                if other == c && (j == i || (j + 1) % n == i) {
                    continue;
                }
                let to = closest_on_segment(from, start, end);
                let gap = Gap { from, to };
                let width = from.distance(to);
                // Narrower than the footprints grown twice over, the union has closed it already.
                if width <= 2.0 * GROWN || width > GAP_REACH.in_metres() {
                    continue;
                }
                let through_a_wall = shapes.iter().any(|shape| filled(shape, (from + to) / 2.0))
                    || edges.iter().any(|&(_, _, a, b)| crosses(from, to, a, b));
                if !through_a_wall {
                    found.push(gap);
                }
            }
        }
    }
    found.sort_by(|a, b| a.width().in_metres().total_cmp(&b.width().in_metres()));
    found
}

/// A gap closed: a sliver a millimetre wide along it, reaching as far into the walls at both ends.
fn bridge(gap: &Gap) -> Vec<DVec2> {
    const HALF: f64 = 5e-4;
    let along = (gap.to - gap.from).normalize() * HALF;
    let across = along.perp();
    let (from, to) = (gap.from - along, gap.to + along);
    vec![from - across, to - across, to + across, from + across]
}

/// The point of the segment `start`–`end` nearest `point`.
fn closest_on_segment(point: DVec2, start: DVec2, end: DVec2) -> DVec2 {
    let span = end - start;
    let length = span.length_squared();
    if length == 0.0 {
        return start;
    }
    start + span * ((point - start).dot(span) / length).clamp(0.0, 1.0)
}

/// Whether the segments `a`–`b` and `c`–`d` cross at a point inside both, away from their ends.
fn crosses(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    let (ab_c, ab_d) = (side(a, b, c), side(a, b, d));
    let (cd_a, cd_b) = (side(c, d, a), side(c, d, b));
    let tiny = SAME * SAME;
    ab_c * ab_d < -tiny && cd_a * cd_b < -tiny
}

/// The area two polygons share.
fn overlap(a: &Polygon, b: &Polygon) -> f64 {
    intersection(&[a.points().to_vec()], &[b.points().to_vec()])
        .iter()
        .map(Shape::area)
        .sum()
}

/// Whether `point` is in the filled part of `shape`: within its outline, in none of its holes.
fn filled(shape: &Shape, point: DVec2) -> bool {
    Polygon::new(shape.outline.clone()).contains(point)
        && !shape
            .holes
            .iter()
            .any(|hole| Polygon::new(hole.clone()).contains(point))
}

/// Points closer than this, metres, are one: a hundredth of a millimetre.
const SAME: f64 = 1e-5;

/// How far each footprint is grown before the union, metres: two micrometres. A wall ending at another's face (a T)
/// is trimmed there and only touches it; turned off the plan's axes, its corners round to the union's grid on either
/// side of the face, and a hairline is left between them, through which the room leaks. Grown, they overlap by more
/// than that grid's step (at most the level's half-size over 2²⁸: a tenth of a micrometre across a hundred metres, a
/// micrometre across a kilometre); the union's points are then put back on the footprints' own corners and faces
/// ([`walls`]).
const GROWN: f64 = 2e-6;

/// The outlines of the walls' joined footprints, each level's walls joined among themselves, as they are:
/// counter-clockwise, repeated points dropped.
fn footprint_outlines(levels: &[&Level]) -> Vec<Vec<DVec2>> {
    levels
        .iter()
        .flat_map(|level| footprints(&level.walls))
        .map(|footprint| footprint.outline().counter_clockwise().points().to_vec())
        .collect()
}

/// The footprints' outlines grown by [`GROWN`], so that those that touch overlap in the union.
fn outlines(levels: &[&Level]) -> Vec<Vec<DVec2>> {
    footprint_outlines(levels)
        .iter()
        .map(|outline| grown(outline))
        .collect()
}

/// `outline`, counter-clockwise, moved out by [`GROWN`] along each side, its corners mitred, point for point and
/// side for side; a mitre is held to a few times that where the sides fold back on each other.
fn grown(outline: &[DVec2]) -> Vec<DVec2> {
    let n = outline.len();
    if n < 3 {
        return outline.to_vec();
    }
    // Counter-clockwise, a side's outer normal is its direction turned clockwise.
    let normal = |a: DVec2, b: DVec2| -(b - a).normalize_or_zero().perp();
    (0..n)
        .map(|i| {
            let (previous, here, next) =
                (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
            let (a, b) = (normal(previous, here), normal(here, next));
            let mitre = (a + b) / (1.0 + a.dot(b)).max(0.25);
            here + mitre * GROWN
        })
        .collect()
}

/// How far from a point of the union [`put_back`] may move it to where two exact sides cross: a millimetre. Grown
/// sides crossing at an angle θ cross about 2·[`GROWN`]/θ from there, within it above a quarter of a degree; at a
/// hair's angle the point goes onto one side instead.
const CROSSING: f64 = 1e-3;

/// How far from a footprint's grown bounds a point of the union may lie and be put back on it: past [`CROSSING`],
/// onto a corner within [`SAME`].
const NEAR: f64 = CROSSING + SAME;

/// The union of the walls' joined footprints, each level's walls joined among themselves: the walls as the plan fills
/// them, openings no gaps. The union is of the footprints grown by [`GROWN`]; each of its points is put back where the
/// footprints themselves have it: a grown corner on its corner, a crossing of grown sides where those sides cross.
pub(crate) fn walls(levels: &[&Level]) -> Vec<Shape> {
    exact_union(&footprint_outlines(levels))
}

/// The union of the outlines `exact` (counter-clockwise) that touch or overlap, its points where the outlines have
/// them: each grown by [`GROWN`] for the union, then put back ([`walls`]).
fn exact_union(exact: &[Vec<DVec2>]) -> Vec<Shape> {
    let grown: Vec<Vec<DVec2>> = exact.iter().map(|outline| grown(outline)).collect();
    // Each footprint's bounds, grown, so that a point is put back among those near it only.
    let bounds: Vec<(DVec2, DVec2)> = grown
        .iter()
        .map(|outline| {
            let (low, high) = outline.iter().fold(
                (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
                |(low, high), &point| (low.min(point), high.max(point)),
            );
            let margin = DVec2::splat(NEAR);
            (low - margin, high + margin)
        })
        .collect();
    let back = |contour: Vec<DVec2>| -> Vec<DVec2> {
        without_spikes(
            contour
                .into_iter()
                .map(|point| {
                    let (exact, grown): (Vec<&[DVec2]>, Vec<&[DVec2]>) = exact
                        .iter()
                        .zip(&grown)
                        .zip(&bounds)
                        .filter(|(_, (low, high))| {
                            point.cmpge(*low).all() && point.cmple(*high).all()
                        })
                        .map(|((exact, grown), _)| (exact.as_slice(), grown.as_slice()))
                        .unzip();
                    put_back(point, &exact, &grown)
                })
                .collect(),
        )
    };
    union(&grown)
        .into_iter()
        .map(|shape| Shape {
            outline: back(shape.outline),
            holes: shape.holes.into_iter().map(back).collect(),
        })
        .collect()
}

/// `contour` without its spikes: a point where the contour turns back on itself, the spike narrower than [`SAME`]
/// (a repeated point too). Walls overlapping in line where another meets them leave such a hairline in their
/// footprints, which the union of them grown keeps and [`put_back`] flattens; so may a wedge between two faces at a
/// hair's angle, which the growth closes away from where the faces cross.
fn without_spikes(mut contour: Vec<DVec2>) -> Vec<DVec2> {
    let spike = |before: DVec2, here: DVec2, after: DVec2| {
        let (into, out) = (here - before, after - here);
        let (lengths, turn) = (into.length() * out.length(), into.dot(out));
        lengths == 0.0
            || (turn < 0.0
                && into.length().min(out.length()) * into.perp_dot(out).abs() / lengths < SAME)
    };
    let mut at = 0;
    let mut kept = 0;
    // Each removal may make its neighbour a spike: go round until a whole turn removes nothing.
    while contour.len() > 3 && kept < contour.len() {
        let count = contour.len();
        let here = at % count;
        let (before, after) = (
            contour[(here + count - 1) % count],
            contour[(here + 1) % count],
        );
        if spike(before, contour[here], after) {
            contour.remove(here);
            kept = 0;
            // Its neighbour before it next.
            at = (here + count - 2) % (count - 1);
        } else {
            kept += 1;
            at = (here + 1) % count;
        }
    }
    contour
}

/// Where a point of the union of the `grown` outlines lies on the `exact` ones, side for side: the corner whose grown
/// corner it is; else where the exact sides cross whose grown sides it lies on, the most across each other, when that
/// is near and on both sides, onto a corner within [`SAME`]; else on the exact side of a grown side it lies on.
/// Within the union's grid of them.
fn put_back(point: DVec2, exact: &[&[DVec2]], grown: &[&[DVec2]]) -> DVec2 {
    const ON: f64 = GROWN / 2.0;
    let corner = grown
        .iter()
        .zip(exact)
        .flat_map(|(grown, exact)| grown.iter().zip(exact.iter()))
        .map(|(grown, exact)| (grown.distance(point), *exact))
        .filter(|(distance, _)| *distance < ON)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, corner)) = corner {
        return corner;
    }
    let side = |outline: &[DVec2], i: usize| (outline[i], outline[(i + 1) % outline.len()]);
    let on: Vec<(DVec2, DVec2)> = grown
        .iter()
        .zip(exact)
        .flat_map(|(grown, exact)| {
            (0..grown.len())
                .filter(move |&i| {
                    let (start, end) = side(grown, i);
                    closest_on_segment(point, start, end).distance(point) < ON
                })
                .map(move |i| side(exact, i))
        })
        .collect();
    let direction = |(start, end): (DVec2, DVec2)| (end - start).normalize_or_zero();
    let across = on
        .iter()
        .enumerate()
        .flat_map(|(i, a)| on[i + 1..].iter().map(move |b| (*a, *b)))
        .map(|(a, b)| (direction(a).perp_dot(direction(b)).abs(), a, b))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let onto_line = |(start, end): (DVec2, DVec2)| {
        let along = direction((start, end));
        start + along * (point - start).dot(along)
    };
    // Where two exact sides cross, if near the point and on both: sides at a hair's angle cross far from where
    // their grown sides do, perhaps past an end; the point then goes onto one of them.
    let crossing = across.and_then(|(across, first, second)| {
        let (along_first, along_second) = (direction(first), direction(second));
        let crossing = (across > 1e-9).then(|| {
            first.0
                + along_first
                    * ((second.0 - first.0).perp_dot(along_second)
                        / along_first.perp_dot(along_second))
        })?;
        let on_side = |(start, end): (DVec2, DVec2)| {
            closest_on_segment(crossing, start, end).distance(crossing) < SAME
        };
        (crossing.distance(point) < CROSSING && on_side(first) && on_side(second))
            .then_some(crossing)
    });
    let found = match (crossing, on.first()) {
        (Some(crossing), _) => crossing,
        (None, Some(&side)) => onto_line(side),
        (None, None) => return point,
    };
    exact
        .iter()
        .flat_map(|outline| outline.iter())
        .copied()
        .map(|corner| (corner.distance(found), corner))
        .filter(|(distance, _)| *distance < SAME)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(found, |(_, corner)| corner)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{
        Gap, around, bridge, enclosed, gaps, gaps_around, hole_around, on_walls, outlines, room_at,
    };
    use crate::id::Id;
    use crate::plan::shapes::union;
    use crate::sample;

    /// The bounds of `polygon`, and its area.
    fn bounds_and_area(polygon: &crate::geometry::Polygon) -> (DVec2, DVec2, f64) {
        let (low, high) = polygon.bounds().expect("points");
        (low, high, polygon.signed_area())
    }

    fn near(a: DVec2, b: DVec2) -> bool {
        a.distance(b) < 1e-12
    }

    /// A house of 8 by 6 m on its walls' axes, a garage of 8 by 4 m north of it against its north wall, a utility room
    /// of 2 by 2 m in the garage's east corner: walls 20 cm thick.
    fn house_and_garage() -> crate::model::Level {
        let segments: [([f64; 2], [f64; 2]); 9] = [
            ([0.0, 0.0], [8.0, 0.0]),
            ([8.0, 0.0], [8.0, 6.0]),
            ([8.0, 6.0], [8.0, 10.0]),
            ([8.0, 10.0], [0.0, 10.0]),
            ([0.0, 10.0], [0.0, 6.0]),
            ([0.0, 6.0], [0.0, 0.0]),
            ([0.0, 6.0], [8.0, 6.0]),
            ([6.0, 6.0], [6.0, 8.0]),
            ([6.0, 8.0], [8.0, 8.0]),
        ];
        crate::model::Level {
            walls: segments
                .iter()
                .enumerate()
                .map(|(k, &(start, end))| crate::model::Wall {
                    id: Id::from_u128(u128::try_from(k).unwrap() + 1),
                    start: start.into(),
                    end: end.into(),
                    thickness: crate::units::Length::metres(0.2),
                    height_start: crate::units::Length::metres(2.5),
                    height_end: crate::units::Length::metres(2.5),
                    materials: crate::model::WallMaterials::default(),
                    apex: None,
                    closes: None,
                    roof: None,
                })
                .collect(),
            ..crate::model::Level::default()
        }
    }

    #[test]
    fn a_roof_over_regions_goes_out_to_the_outer_faces_and_stops_at_a_wall_shared() {
        let level = house_and_garage();
        let (garage, utility, house) = (
            DVec2::new(2.0, 8.0),
            DVec2::new(7.0, 7.0),
            DVec2::new(3.0, 3.0),
        );
        // The garage with its utility room: a rectangle out to the outer faces, stopping at the house's wall's face.
        let both = super::over_regions(&level, &[garage, utility]).expect("closed regions");
        assert_eq!(both.points().len(), 4, "{both:?}");
        let (low, high, _) = bounds_and_area(&both);
        assert!(low.abs_diff_eq(DVec2::new(-0.1, 6.1), 1e-6), "{low}");
        assert!(high.abs_diff_eq(DVec2::new(8.1, 10.1), 1e-6), "{high}");
        // The house alone: up to the face of the wall it shares with the garage.
        let alone = super::over_regions(&level, &[house]).expect("a closed region");
        let (low, high, _) = bounds_and_area(&alone);
        assert!(low.abs_diff_eq(DVec2::new(-0.1, -0.1), 1e-6), "{low}");
        assert!(high.abs_diff_eq(DVec2::new(8.1, 5.9), 1e-6), "{high}");
        // The garage alone: an L round the utility room, the walls they share left out.
        let l = super::over_regions(&level, &[garage]).expect("a closed region");
        assert_eq!(l.points().len(), 6, "{l:?}");
        // Everything: the walls' whole outline. Outside the walls: none.
        let all = super::over_regions(&level, &[garage, utility, house]).expect("closed regions");
        let (low, high, _) = bounds_and_area(&all);
        assert!(
            low.abs_diff_eq(DVec2::new(-0.1, -0.1), 1e-6)
                && high.abs_diff_eq(DVec2::new(8.1, 10.1), 1e-6)
        );
        assert_eq!(super::over_regions(&level, &[DVec2::new(20.0, 20.0)]), None);
    }

    /// A level of the walls `segments`, each with its thickness.
    fn walls_of(segments: &[([f64; 2], [f64; 2], f64)]) -> crate::model::Level {
        crate::model::Level {
            walls: segments
                .iter()
                .enumerate()
                .map(|(k, &(start, end, thickness))| crate::model::Wall {
                    id: Id::from_u128(u128::try_from(k).unwrap() + 1),
                    start: start.into(),
                    end: end.into(),
                    thickness: crate::units::Length::metres(thickness),
                    height_start: crate::units::Length::metres(2.5),
                    height_end: crate::units::Length::metres(2.5),
                    materials: crate::model::WallMaterials::default(),
                    apex: None,
                    closes: None,
                    roof: None,
                })
                .collect(),
            ..crate::model::Level::default()
        }
    }

    #[test]
    fn a_roof_over_regions_takes_each_side_as_its_wall_lies() {
        let (garage, utility, house) = (
            DVec2::new(2.0, 8.0),
            DVec2::new(7.0, 7.0),
            DVec2::new(3.0, 3.0),
        );
        let bounds = |level: &crate::model::Level, taps: &[DVec2]| {
            let outline = super::over_regions(level, taps).expect("closed regions");
            let (low, high, _) = bounds_and_area(&outline);
            (outline, low, high)
        };
        // Outer walls 30 cm, the shared wall 20 cm, partitions 10 cm: each side out by its own wall.
        let mixed = walls_of(&[
            ([0.0, 0.0], [8.0, 0.0], 0.3),
            ([8.0, 0.0], [8.0, 6.0], 0.3),
            ([8.0, 6.0], [8.0, 10.0], 0.3),
            ([8.0, 10.0], [0.0, 10.0], 0.3),
            ([0.0, 10.0], [0.0, 6.0], 0.3),
            ([0.0, 6.0], [0.0, 0.0], 0.3),
            ([0.0, 6.0], [8.0, 6.0], 0.2),
            ([6.0, 6.0], [6.0, 8.0], 0.1),
            ([6.0, 8.0], [8.0, 8.0], 0.1),
        ]);
        let (outline, low, high) = bounds(&mixed, &[garage, utility]);
        assert_eq!(outline.points().len(), 4, "{outline:?}");
        assert!(low.abs_diff_eq(DVec2::new(-0.15, 6.1), 1e-6), "{low}");
        assert!(high.abs_diff_eq(DVec2::new(8.15, 10.15), 1e-6), "{high}");
        let (outline, ..) = bounds(&mixed, &[house]);
        assert_eq!(outline.points().len(), 4, "{outline:?}");
        // Façade walls running along the house and the garage, one wall each: out to their outer faces still.
        let long = walls_of(&[
            ([0.0, 0.0], [8.0, 0.0], 0.2),
            ([8.0, 0.0], [8.0, 10.0], 0.2),
            ([8.0, 10.0], [0.0, 10.0], 0.2),
            ([0.0, 10.0], [0.0, 0.0], 0.2),
            ([0.0, 6.0], [8.0, 6.0], 0.2),
            ([6.0, 6.0], [6.0, 8.0], 0.2),
            ([6.0, 8.0], [8.0, 8.0], 0.2),
        ]);
        let (_, low, high) = bounds(&long, &[garage, utility]);
        assert!(low.abs_diff_eq(DVec2::new(-0.1, 6.1), 1e-6), "{low}");
        assert!(high.abs_diff_eq(DVec2::new(8.1, 10.1), 1e-6), "{high}");
        // A partition across the house and the garage, both halves of the garage chosen: taken in, one rectangle.
        let across = walls_of(&[
            ([0.0, 0.0], [8.0, 0.0], 0.2),
            ([8.0, 0.0], [8.0, 10.0], 0.2),
            ([8.0, 10.0], [0.0, 10.0], 0.2),
            ([0.0, 10.0], [0.0, 0.0], 0.2),
            ([0.0, 6.0], [8.0, 6.0], 0.2),
            ([4.0, 0.0], [4.0, 10.0], 0.1),
        ]);
        let (outline, low, high) = bounds(&across, &[DVec2::new(2.0, 8.0), DVec2::new(6.0, 8.0)]);
        assert_eq!(outline.points().len(), 4, "{outline:?}");
        assert!(
            low.abs_diff_eq(DVec2::new(-0.1, 6.1), 1e-6)
                && high.abs_diff_eq(DVec2::new(8.1, 10.1), 1e-6)
        );
        // The house narrower than the garage: the wall between them shared over the house only, outer beyond it.
        let narrow = walls_of(&[
            ([0.0, 0.0], [5.0, 0.0], 0.2),
            ([5.0, 0.0], [5.0, 6.0], 0.2),
            ([0.0, 6.0], [0.0, 0.0], 0.2),
            ([0.0, 6.0], [5.0, 6.0], 0.2),
            ([5.0, 6.0], [8.0, 6.0], 0.2),
            ([8.0, 6.0], [8.0, 10.0], 0.2),
            ([8.0, 10.0], [0.0, 10.0], 0.2),
            ([0.0, 10.0], [0.0, 6.0], 0.2),
        ]);
        // A side stays straight: at the house's wall's face all along, beyond the house too.
        let (outline, low, high) = bounds(&narrow, &[garage]);
        assert_eq!(outline.points().len(), 4, "{outline:?}");
        assert!(
            low.abs_diff_eq(DVec2::new(-0.1, 6.1), 1e-6)
                && high.abs_diff_eq(DVec2::new(8.1, 10.1), 1e-6)
        );
    }

    #[test]
    fn a_garage_s_roof_over_regions_stays_convex_and_is_built() {
        // A garage of 6 by 4 m, its north wall skewed, a utility room in its south-west corner, an extension south of
        // its west part (enclosed, left out), its south wall outside beyond that: the roof's south side at the
        // extension's wall's face all along, the outline convex, a shed roof built over it.
        let level = walls_of(&[
            ([0.0, 0.0], [6.0, 0.0], 0.2),
            ([6.0, 0.0], [6.0, 4.5], 0.2),
            ([6.0, 4.5], [0.0, 4.0], 0.2),
            ([0.0, 4.0], [0.0, 0.0], 0.2),
            ([0.0, 1.0], [2.5, 1.0], 0.2),
            ([2.5, 1.0], [2.5, 0.0], 0.2),
            ([0.0, 0.0], [0.0, -3.0], 0.2),
            ([0.0, -3.0], [5.5, -3.0], 0.2),
            ([5.5, -3.0], [5.5, 0.0], 0.2),
        ]);
        let outline = super::over_regions(&level, &[DVec2::new(4.0, 2.0), DVec2::new(1.0, 0.5)])
            .expect("closed regions");
        assert_eq!(outline.points().len(), 4, "{outline:?}");
        let (low, _, _) = bounds_and_area(&outline);
        assert!(
            (low.y - 0.1).abs() < 1e-6,
            "at the extension's wall's face: {outline:?}"
        );
        let roof = crate::roofing::over(
            Id::from_u128(0x500),
            outline,
            crate::units::Length::metres(2.5),
            &crate::roofing::RoofSettings {
                shape: crate::roofing::RoofShape::Shed,
                pitch: crate::units::Angle::degrees(10.0),
                overhang: crate::units::Length::metres(0.3),
                thickness: crate::units::Length::metres(0.15),
                turned: false,
                level_ridges: true,
            },
        );
        assert_eq!(crate::solid::generates(&roof), Ok(()));
    }

    #[test]
    fn a_roof_over_regions_lies_on_a_skewed_wall_s_face_and_its_gables_close() {
        // The garage's east wall skewed, from (8, 6) to (8.5, 10).
        let mut level = walls_of(&[
            ([0.0, 0.0], [8.0, 0.0], 0.2),
            ([8.0, 0.0], [8.0, 6.0], 0.2),
            ([8.0, 6.0], [8.5, 10.0], 0.2),
            ([8.5, 10.0], [0.0, 10.0], 0.2),
            ([0.0, 10.0], [0.0, 6.0], 0.2),
            ([0.0, 6.0], [0.0, 0.0], 0.2),
            ([0.0, 6.0], [8.0, 6.0], 0.2),
        ]);
        let outline =
            super::over_regions(&level, &[DVec2::new(3.0, 8.0)]).expect("a closed region");
        let skewed = &level.walls[2];
        let axis_distance = |p: DVec2| skewed.direction().perp_dot(p - skewed.start).abs();
        let east: Vec<DVec2> = outline
            .points()
            .iter()
            .copied()
            .filter(|p| p.x > 7.0)
            .collect();
        assert_eq!(east.len(), 2, "{outline:?}");
        for corner in east {
            assert!(
                (axis_distance(corner) - 0.1).abs() < 1e-6,
                "on its outer face: {corner}"
            );
        }
        // A shed roof over it, its low side along the house: its gables closed by the walls there, raised.
        let roof = crate::roofing::over(
            Id::from_u128(0x500),
            outline,
            crate::units::Length::metres(2.5),
            &crate::roofing::RoofSettings {
                shape: crate::roofing::RoofShape::Shed,
                pitch: crate::units::Angle::degrees(10.0),
                overhang: crate::units::Length::metres(0.3),
                thickness: crate::units::Length::metres(0.15),
                turned: false,
                level_ridges: true,
            },
        );
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        level.roofs.push(roof.clone());
        let mut project = crate::sample::bundle().project;
        project.storeys[0].level = level;
        let at = crate::edit::LevelRef::Storey(project.storeys[0].id);
        crate::edit::apply(
            &mut project,
            &crate::edit::Edit::CloseGables {
                level: at,
                roof: roof.id,
                fresh: Id::from_u128(0x900),
            },
        )
        .expect("its gables closed");
        let walls = &project.storeys[0].level.walls;
        assert!(
            walls.iter().filter(|w| w.closes.is_some()).count() >= 2,
            "{walls:#?}"
        );
        assert!(
            walls
                .iter()
                .all(|w| w.thickness == crate::units::Length::metres(0.2)),
            "none put beside"
        );
    }

    #[test]
    fn a_tap_inside_walls_makes_the_room_their_faces_enclose() {
        // The sample's ground floor: outer walls 0.25 m thick around (0, 0) to (9, 7), a partition 0.1 m thick at
        // x = 5.7, a door in the south wall that is no gap.
        let level = &sample::house().storeys[0].level;
        let living = enclosed(level, DVec2::new(1.0, 0.3)).expect("a closed region");
        let (low, high, area) = bounds_and_area(&living);
        assert!(
            near(low, DVec2::new(0.125, 0.125)) && near(high, DVec2::new(5.65, 6.875)),
            "{living:?}"
        );
        assert!(
            (area - 5.525 * 6.75).abs() < 1e-9,
            "counter-clockwise, its area: {area}"
        );
        let kitchen = enclosed(level, DVec2::new(8.0, 6.0)).expect("a closed region");
        let (low, high, _) = bounds_and_area(&kitchen);
        assert!(
            near(low, DVec2::new(5.75, 0.125)) && near(high, DVec2::new(8.875, 6.875)),
            "{kitchen:?}"
        );
    }

    #[test]
    fn a_tap_in_a_room_makes_it_again_keeping_its_name() {
        let mut level = sample::house().storeys[0].level.clone();
        let living = level.rooms[0].clone();
        // Its outline drawn loosely: made again along the walls' faces.
        level.rooms[0].outline =
            crate::geometry::Polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(2.0, 2.0));
        let room =
            room_at(&level, DVec2::new(2.0, 2.0), Id::from_u128(99)).expect("a closed region");
        assert_eq!(
            (room.id, &room.name, room.floor),
            (living.id, &living.name, living.floor)
        );
        let (low, high, _) = bounds_and_area(&room.outline);
        assert!(near(low, DVec2::new(0.125, 0.125)) && near(high, DVec2::new(5.65, 6.875)));
        // Where no room is: a new one.
        level.rooms.clear();
        let room =
            room_at(&level, DVec2::new(2.0, 2.0), Id::from_u128(99)).expect("a closed region");
        assert_eq!(
            (room.id, room.name.as_str(), room.floor),
            (Id::from_u128(99), "", None)
        );
    }

    #[test]
    fn a_tap_outside_any_closed_region_makes_nothing() {
        let mut level = sample::house().storeys[0].level.clone();
        assert_eq!(enclosed(&level, DVec2::new(-3.0, 2.0)), None, "outside");
        assert_eq!(enclosed(&level, DVec2::new(0.0, 3.0)), None, "in a wall");
        // The east wall gone: the kitchen is open.
        let east = level.walls[1].id;
        level.walls.retain(|wall| wall.id != east);
        level.openings.retain(|opening| opening.wall != east);
        assert_eq!(
            enclosed(&level, DVec2::new(8.0, 6.0)),
            None,
            "open to the outside"
        );
        assert_eq!(
            room_at(&level, DVec2::new(8.0, 6.0), Id::from_u128(99)),
            None
        );
        assert!(
            enclosed(&level, DVec2::new(1.0, 1.0)).is_some(),
            "the living room still closed"
        );
    }

    #[test]
    fn a_floor_runs_along_the_walls_outer_faces() {
        let level = &sample::house().storeys[0].level;
        let floor = around(&[level], DVec2::new(2.0, 2.0)).expect("walls around");
        let (low, high, area) = bounds_and_area(&floor);
        assert!(
            near(low, DVec2::new(-0.125, -0.125)) && near(high, DVec2::new(9.125, 7.125)),
            "{floor:?}"
        );
        assert!(area > 0.0);
        // In a wall too, and nowhere outside.
        assert!(around(&[level], DVec2::new(0.0, 3.0)).is_some());
        assert_eq!(around(&[level], DVec2::new(-3.0, 2.0)), None);
    }

    /// A wall from `start` to `end`, 0.2 m thick, identified by `n`.
    fn wall(n: u128, start: [f64; 2], end: [f64; 2]) -> crate::model::Wall {
        crate::model::Wall {
            id: Id::from_u128(n),
            start: DVec2::from(start),
            end: DVec2::from(end),
            thickness: crate::units::Length::metres(0.2),
            height_start: crate::units::Length::metres(2.5),
            height_end: crate::units::Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        }
    }

    /// The four walls of a square from `low` to `high`, their identifiers from `n`.
    fn square(n: u128, low: f64, high: f64) -> Vec<crate::model::Wall> {
        vec![
            wall(n, [low, low], [high, low]),
            wall(n + 1, [high, low], [high, high]),
            wall(n + 2, [high, high], [low, high]),
            wall(n + 3, [low, high], [low, low]),
        ]
    }

    #[test]
    fn of_regions_one_in_another_the_innermost_is_taken_and_a_wall_is_none() {
        let mut walls = square(1, 0.0, 10.0);
        walls.extend(square(5, 3.0, 7.0));
        let level = crate::model::Level {
            walls,
            ..crate::model::Level::default()
        };
        let inner = enclosed(&level, DVec2::new(5.0, 5.0)).expect("the inner ring");
        let (low, high, _) = bounds_and_area(&inner);
        assert!(
            near(low, DVec2::new(3.1, 3.1)) && near(high, DVec2::new(6.9, 6.9)),
            "{inner:?}"
        );
        // Between the rings: the outer region, the inner block of walls not taken out.
        let outer = enclosed(&level, DVec2::new(1.0, 1.0)).expect("the outer region");
        assert!(near(outer.bounds().unwrap().1, DVec2::new(9.9, 9.9)));
        // On the inner ring's wall: in no region.
        assert_eq!(enclosed(&level, DVec2::new(3.0, 5.0)), None);
    }

    #[test]
    fn the_room_made_again_is_the_one_overlapping_the_region_most() {
        use crate::geometry::Polygon;
        let mut level = sample::house().storeys[0].level.clone();
        // The living room drawn across the partition, a metre into the kitchen.
        level.rooms[0].outline =
            Polygon::rectangle(DVec2::new(0.125, 0.125), DVec2::new(6.6, 6.75));
        let kitchen = level.rooms[1].clone();
        let room = room_at(&level, DVec2::new(6.0, 3.0), Id::from_u128(99)).unwrap();
        assert_eq!((room.id, &room.name), (kitchen.id, &kitchen.name));
        // A room drawn small, away from the tap: found all the same.
        level.rooms[1].outline = Polygon::rectangle(DVec2::new(8.0, 6.0), DVec2::new(0.5, 0.5));
        let room = room_at(&level, DVec2::new(6.5, 1.0), Id::from_u128(99)).unwrap();
        assert_eq!(room.id, kitchen.id);
    }

    #[test]
    fn a_floor_rests_on_the_walls_below_as_on_its_own() {
        // A storey whose own walls stand on part of the one below.
        let ground = &sample::house().storeys[0].level;
        let upper = crate::model::Level {
            walls: square(50, 0.0, 4.0),
            ..crate::model::Level::default()
        };
        let floor = around(&[&upper, ground], DVec2::new(2.0, 2.0)).expect("walls around");
        let (low, high, _) = bounds_and_area(&floor);
        assert!(
            near(low, DVec2::new(-0.125, -0.125)) && near(high, DVec2::new(9.125, 7.125)),
            "{floor:?}"
        );
        // With no walls of its own, the ones below.
        let empty = crate::model::Level::default();
        assert!(around(&[&empty, ground], DVec2::new(2.0, 2.0)).is_some());
    }

    #[test]
    fn a_leaking_region_names_its_gap() {
        // A square room whose east wall stops 3 cm short of the south wall's face, the south wall running on past
        // it: too far for any join, a slit to the outside.
        let walls = vec![
            wall(1, [0.0, 0.0], [5.0, 0.0]),
            wall(2, [4.0, 4.0], [4.0, 0.13]),
            wall(3, [4.0, 4.0], [0.0, 4.0]),
            wall(4, [0.0, 4.0], [0.0, 0.0]),
        ];
        let mut level = crate::model::Level {
            walls,
            ..crate::model::Level::default()
        };
        let inside = DVec2::new(2.0, 2.0);
        assert_eq!(enclosed(&level, inside), None, "it leaks");
        let [gap] = gaps(&level, inside)[..] else {
            panic!("one gap: {:?}", gaps(&level, inside));
        };
        assert!((gap.width().in_metres() - 0.03).abs() < 1e-6, "{gap:?}");
        assert!(sealed(&level, inside, &[gap]), "closed, it seals the room");
        let middle = (gap.from + gap.to) / 2.0;
        assert!(
            (middle.y - 0.115).abs() < 1e-6 && (middle.x - 4.0).abs() <= 0.1 + 1e-9,
            "between the east wall's end and the south wall's face: {gap:?}"
        );
        // Closed, nothing to name; in a wall or out of every wall either.
        level.walls[1].end = DVec2::new(4.0, 0.0);
        assert!(enclosed(&level, inside).is_some());
        assert_eq!(gaps(&level, inside), []);
        assert_eq!(gaps(&level, DVec2::new(0.0, 2.0)), [], "in a wall");
    }

    #[test]
    fn the_storey_below_closes_a_gap_for_the_floor() {
        // The room of `a_leaking_region_names_its_gap` over a storey whose walls close it.
        let leaking = crate::model::Level {
            walls: vec![
                wall(1, [0.0, 0.0], [5.0, 0.0]),
                wall(2, [4.0, 4.0], [4.0, 0.13]),
                wall(3, [4.0, 4.0], [0.0, 4.0]),
                wall(4, [0.0, 4.0], [0.0, 0.0]),
            ],
            ..crate::model::Level::default()
        };
        let below = crate::model::Level {
            walls: vec![wall(5, [4.0, 4.0], [4.0, 0.0])],
            ..crate::model::Level::default()
        };
        let inside = DVec2::new(2.0, 2.0);
        assert_eq!(gaps_around(&[&leaking], inside), gaps(&leaking, inside));
        assert_eq!(gaps_around(&[&leaking], inside).len(), 1);
        assert!(around(&[&leaking], inside).is_none(), "it leaks alone");
        assert!(around(&[&leaking, &below], inside).is_some());
        assert_eq!(gaps_around(&[&leaking, &below], inside), []);
    }

    #[test]
    fn a_gap_on_the_storey_below_is_named_over_both_levels() {
        // A 4 m square whose east wall stops 50 cm short of the south wall, over a ring from -2 to 6 whose north wall
        // stops 30 cm short of the east wall's face (the review's case): over both levels, only the gap below leaks.
        let upper = crate::model::Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.0, 0.0]),
                wall(2, [4.0, 4.0], [4.0, 0.6]),
                wall(3, [4.0, 4.0], [0.0, 4.0]),
                wall(4, [0.0, 4.0], [0.0, 0.0]),
            ],
            ..crate::model::Level::default()
        };
        let below = crate::model::Level {
            walls: vec![
                wall(11, [-2.0, -2.0], [6.0, -2.0]),
                wall(12, [6.0, -2.0], [6.0, 6.0]),
                wall(13, [5.6, 6.0], [-2.0, 6.0]),
                wall(14, [-2.0, 6.0], [-2.0, -2.0]),
            ],
            ..crate::model::Level::default()
        };
        let inside = DVec2::new(2.0, 2.0);
        let [own] = gaps(&upper, inside)[..] else {
            panic!("one gap: {:?}", gaps(&upper, inside));
        };
        assert!((own.width().in_metres() - 0.5).abs() < 1e-6, "{own:?}");
        assert!(on_walls(&upper, own.from) && on_walls(&upper, own.to));
        let [across] = gaps_around(&[&upper, &below], inside)[..] else {
            panic!("one gap: {:?}", gaps_around(&[&upper, &below], inside));
        };
        assert!(
            (across.width().in_metres() - 0.3).abs() < 1e-6,
            "{across:?}"
        );
        assert!(
            (across.from.y - 6.0).abs() < 0.1 && (across.to.y - 6.0).abs() < 0.1,
            "{across:?}"
        );
        assert!(on_walls(&below, across.from) && on_walls(&below, across.to));
        assert!(!on_walls(&upper, across.from) && !on_walls(&upper, across.to));
        assert!(!on_walls(&upper, inside), "in the room, on no wall");
    }

    /// A room whose two side walls stand on the face of a wall running on past them (a T at each), the far wall
    /// joining their tops, turned by `angle` about `origin`: an extension against a house's wall, drawn a little
    /// askew. Its walls, and a point inside.
    fn standing_room(
        angle: f64,
        origin: DVec2,
        thick: f64,
        thin: f64,
    ) -> (crate::model::Level, DVec2) {
        let turn = DVec2::from_angle(angle);
        let at = |x: f64, y: f64| (origin + turn.rotate(DVec2::new(x, y))).to_array();
        let with = |n: u128, start: [f64; 2], end: [f64; 2], thickness: f64| crate::model::Wall {
            thickness: crate::units::Length::metres(thickness),
            ..wall(n, start, end)
        };
        let face = thick / 2.0;
        let walls = vec![
            with(1, at(-1.0, 0.0), at(5.5, 0.0), thick),
            with(2, at(4.5, face), at(4.5, 3.2), thin),
            with(3, at(4.5, 3.2), at(0.0, 3.2), thin),
            with(4, at(0.0, 3.2), at(0.0, face), thin),
        ];
        let level = crate::model::Level {
            walls,
            ..crate::model::Level::default()
        };
        (level, DVec2::from(at(2.25, 1.6)))
    }

    #[test]
    fn walls_standing_on_a_turned_wall_close_the_room() {
        // Square to the axes, the room was always found; turned by a few centimetres over its length, the walls
        // standing on the long one only touched its face, and the union, rounding to its grid, left them apart.
        for angle in [0.0, 0.01, -0.0157, 0.2] {
            let (level, inside) = standing_room(angle, DVec2::new(3.0, 2.0), 0.4, 0.2);
            let room = enclosed(&level, inside);
            assert!(
                room.is_some(),
                "turned by {angle} rad: it leaks at {:?}",
                gaps(&level, inside)
            );
            let area = room.unwrap().area();
            assert!(
                (area - 4.3 * (3.1 - 0.2)).abs() < 1e-6,
                "turned by {angle} rad: {area}"
            );
        }
    }

    proptest::proptest! {
        #[test]
        fn a_room_standing_on_a_wall_is_enclosed_however_turned(
            angle in -std::f64::consts::PI..std::f64::consts::PI,
            x in -50.0..50.0_f64, y in -50.0..50.0_f64,
            thick in 0.1..0.5_f64, thin in 0.05..0.4_f64,
        ) {
            let (level, inside) = standing_room(angle, DVec2::new(x, y), thick, thin);
            let room = enclosed(&level, inside);
            let area = room.as_ref().map(crate::geometry::Polygon::area);
            let expected = (4.5 - thin) * (3.2 - thin / 2.0 - thick / 2.0);
            proptest::prop_assert!(
                area.is_some_and(|area| (area - expected).abs() < 1e-6 * expected),
                "{area:?}, {expected}"
            );
            let room = room.unwrap();
            proptest::prop_assert!(room.is_simple() && on_faces(&level, &room), "{room:?}");
        }
    }

    /// A level of `walls`, each given as its start, its end and its thickness.
    fn level_of(walls: &[([f64; 2], [f64; 2], f64)]) -> crate::model::Level {
        crate::model::Level {
            walls: walls
                .iter()
                .zip(1..)
                .map(|(&(start, end, thickness), n)| crate::model::Wall {
                    thickness: crate::units::Length::metres(thickness),
                    ..wall(n, start, end)
                })
                .collect(),
            ..crate::model::Level::default()
        }
    }

    /// Whether the region around `point` is enclosed once `gaps` are closed, as [`gaps`] closes them.
    fn sealed(level: &crate::model::Level, point: DVec2, gaps: &[Gap]) -> bool {
        let mut regions = outlines(&[level]);
        regions.extend(gaps.iter().map(bridge));
        hole_around(&union(&regions), point).is_some()
    }

    /// Whether every corner of `polygon` lies on a face of the walls of `level`, as their footprints have them.
    fn on_faces(level: &crate::model::Level, polygon: &crate::geometry::Polygon) -> bool {
        let footprints = crate::plan::joins::footprints(&level.walls);
        polygon.points().iter().all(|&point| {
            footprints.iter().any(|footprint| {
                footprint.outline().edges().any(|(start, end)| {
                    super::closest_on_segment(point, start, end).distance(point) < 1e-9
                })
            })
        })
    }

    #[test]
    fn a_region_s_corners_lie_on_its_walls_faces() {
        // A partition 0.1 m thick standing on the south wall's face at a sharp angle, free at its other end: the
        // room's corner in the acute angle, and every other, lies on the walls' faces as their footprints have them.
        for degrees in [20.0_f64, 10.0, 160.0] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let mut level = level_of(&[]);
            level.walls = square(1, 0.0, 6.0);
            level.walls.push(crate::model::Wall {
                thickness: crate::units::Length::metres(0.1),
                ..wall(9, [3.0, 0.1], [3.0 + 2.5 * cos, 0.1 + 2.5 * sin])
            });
            let room = enclosed(&level, DVec2::new(3.0, 5.0)).expect("a closed region");
            assert!(
                on_faces_and_simple(&level, &room),
                "at {degrees}°: {room:?}"
            );
            let floor = around(&[&level], DVec2::new(3.0, 5.0)).expect("walls around");
            assert!(
                on_faces_and_simple(&level, &floor),
                "at {degrees}°: {floor:?}"
            );
        }
        // Walls standing on a turned wall: where their faces cross the long one's.
        for angle in [0.01, 0.2] {
            let (level, inside) = standing_room(angle, DVec2::new(3.0, 2.0), 0.4, 0.2);
            let room = enclosed(&level, inside).expect("a closed region");
            assert!(
                on_faces_and_simple(&level, &room),
                "turned by {angle} rad: {room:?}"
            );
        }
        // A wall lining another's face at a hair's angle, their faces crossing 3 m west of the first's end, or 0.2 mm:
        // the grown union closes the wedge between them away from where the faces cross, past the end.
        for (angle, west) in [(1e-6_f64, 3.0), (1e-2, 2e-4)] {
            let normal = DVec2::new(-angle, 1.0).normalize() * 0.1;
            let face = |x: f64| DVec2::new(x, 0.1 + angle * (x - (3.0 - west))) + normal;
            let level = level_of(&[
                ([3.0, 0.0], [10.0, 0.0], 0.2),
                (face(0.0).to_array(), face(10.0).to_array(), 0.2),
            ]);
            let floor = around(&[&level], DVec2::new(5.0, 0.0)).expect("walls around");
            assert!(
                on_faces_and_simple(&level, &floor),
                "at {angle} rad: {floor:?}"
            );
        }
        // Walls overlapping in line where a third meets them: the footprints' own hairline spike, which the union
        // grown keeps, is not drawn either.
        let level = level_of(&[
            ([3.0, 3.0], [0.0, 0.0], 0.222_809_589_680_059_65),
            ([0.0, 3.0], [6.0, 3.0], 0.188_553_663_040_365_1),
            ([3.0, 3.0], [9.0, 3.000_002_204_444_775_6], 0.05),
        ]);
        let floor = around(&[&level], DVec2::new(4.5, 3.0)).expect("walls around");
        assert!(on_faces_and_simple(&level, &floor), "{floor:?}");
    }

    /// Whether `polygon` is simple and its corners lie on the walls' faces ([`on_faces`]).
    fn on_faces_and_simple(
        level: &crate::model::Level,
        polygon: &crate::geometry::Polygon,
    ) -> bool {
        polygon.is_simple() && on_faces(level, polygon)
    }

    #[test]
    fn the_gaps_named_are_a_minimal_set_narrow_first() {
        // A room open by a 0.9 m passage into a vestibule whose far wall has two slits of 0.3 m: the passage alone
        // would close the room, the two slits close it too and are narrower; each of them is needed.
        let level = level_of(&[
            ([0.0, 0.0], [6.0, 0.0], 0.2),
            ([6.0, 4.0], [0.0, 4.0], 0.2),
            ([0.0, 4.0], [0.0, 0.0], 0.2),
            ([4.0, 0.0], [4.0, 1.5], 0.2),
            ([4.0, 2.4], [4.0, 4.0], 0.2),
            ([6.0, 0.0], [6.0, 1.0], 0.2),
            ([6.0, 1.3], [6.0, 2.7], 0.2),
            ([6.0, 3.0], [6.0, 4.0], 0.2),
        ]);
        let inside = DVec2::new(2.0, 2.0);
        let found = gaps(&level, inside);
        let [first, second] = found[..] else {
            panic!("two slits: {found:?}");
        };
        for gap in [first, second] {
            assert!((gap.width().in_metres() - 0.3).abs() < 1e-9, "{gap:?}");
            let middle = (gap.from + gap.to) / 2.0;
            assert!(
                (middle.x - 6.0).abs() <= 0.1 + 1e-9,
                "in the far wall: {gap:?}"
            );
        }
        assert!(sealed(&level, inside, &found), "both close it");
        assert!(!sealed(&level, inside, &[first]) && !sealed(&level, inside, &[second]));
    }

    #[test]
    fn a_gap_wider_than_the_reach_is_not_named() {
        // The east wall 1.2 m short of the south wall's face, which runs on: open, not leaking.
        let level = level_of(&[
            ([0.0, 0.0], [5.0, 0.0], 0.2),
            ([4.0, 4.0], [4.0, 1.3], 0.2),
            ([4.0, 4.0], [0.0, 4.0], 0.2),
            ([0.0, 4.0], [0.0, 0.0], 0.2),
        ]);
        assert_eq!(gaps(&level, DVec2::new(2.0, 2.0)), []);
    }

    #[test]
    fn a_slit_of_micrometres_is_named_where_it_is() {
        // Two walls in line, the second 8 µm above the first's face where they overlap: a slit too thin for the
        // plan, named there rather than somewhere near it.
        let level = level_of(&[
            ([0.0, 0.0], [2.5, 0.0], 0.2),
            ([2.0, 0.200_008], [4.0, 0.200_008], 0.2),
            ([4.0, 0.200_008], [4.0, 3.0], 0.2),
            ([4.0, 3.0], [0.0, 3.0], 0.2),
            ([0.0, 3.0], [0.0, 0.0], 0.2),
        ]);
        let inside = DVec2::new(1.0, 1.5);
        assert_eq!(enclosed(&level, inside), None, "it leaks");
        let found = gaps(&level, inside);
        let [gap] = found[..] else {
            panic!("one slit: {found:?}");
        };
        assert!(gap.width().in_metres() < 1e-5, "{gap:?}");
        assert!(sealed(&level, inside, &found));
    }
}
