//! The cleanup of imported walls (journal/D-009): LH3D leaves walls whose ends nearly meet, nearly in line,
//! drawn twice, or a jog shorter than its thickness in a run of walls; their footprints then overlap their
//! neighbours'. The cleanup puts them right, as an edit the user asks for and undoes at will:
//!
//! * a wall drawn over another merged into the longer;
//! * a stub (a jog shorter than its thickness, running along the walls at its ends) removed, its neighbours joined
//!   across it (the user's choice, 2026-12-08);
//! * the ends of each joint brought to one point: a T's stem slid along its own axis onto the axis of the wall it
//!   stands on, other joints where their axes cross;
//! * a run of walls meeting nearly straight put in line, its two far ends kept.
//!
//! Every opening keeps its place in plan along its wall, but slides back within a wall the cleanup shortened past it.

use glam::DVec2;

use crate::id::Id;
use crate::model::{Level, OPENING_SLACK, Wall};
use crate::plan::joins::{Joint, Which, joints};
use crate::units::Length;

/// What the cleanup changed in a level, for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CleanUp {
    /// Wall ends moved onto their joint's point.
    pub joined: usize,
    /// Joints put in line, in runs of walls meeting nearly straight.
    pub aligned: usize,
    /// Walls merged into another they lay over.
    pub merged: usize,
    /// Stubs removed: jogs shorter than their thickness, joined at both ends, without opening.
    pub removed: usize,
    /// Openings slid back within a wall the cleanup shortened past them.
    pub slid: usize,
}

impl CleanUp {
    /// Whether it changed nothing.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    /// The two reports together, as for several levels.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            joined: self.joined + other.joined,
            aligned: self.aligned + other.aligned,
            merged: self.merged + other.merged,
            removed: self.removed + other.removed,
            slid: self.slid + other.slid,
        }
    }
}

/// Walls meeting at less than this angle from a straight line are put in line (lot 4f: the user's project's nearly
/// straight joints bend by about a degree at most).
pub const ALIGN: f64 = 2.0 * std::f64::consts::PI / 180.0;

/// A stub runs along the walls at its ends within this angle: a jog in a run of walls, not a step or a corner.
pub const JOG: f64 = 15.0 * std::f64::consts::PI / 180.0;

/// The sine under which two walls count as parallel when merging them (about 1°).
const PARALLEL: f64 = 0.0175;

/// The sine under which the joins take two walls as parallel, cutting them square rather than mitring them (about
/// 2.9°, as `plan::joins` does): their axes' crossing is no corner.
const JOIN_PARALLEL: f64 = 0.05;

/// Two parallel walls whose axes lie closer than this are drawn over each other, metres.
const OVER: f64 = 0.01;

/// What moves a point less than this is no change, metres: float noise.
const NOISE: f64 = 1e-9;

/// The most passes of the cleanup's steps over a level: each settles what the others left (a run put in line turns
/// a wall a T stands on; a joint seated again bends a run anew), and they settle in two or three.
const PASSES: usize = 10;

/// Cleans the walls of `level` up, its steps again until none changes anything; what it changed.
pub fn clean_up(level: &mut Level) -> CleanUp {
    let mut report = CleanUp::default();
    for _ in 0..PASSES {
        let pass = CleanUp {
            merged: merge(level),
            removed: remove_stubs(level),
            joined: join(level),
            aligned: align(level),
            slid: fit_openings(level),
        };
        if pass.is_empty() {
            break;
        }
        report = report.and(pass);
    }
    report
}

/// The slot of an end in a wall's pair of ends.
fn slot(which: Which) -> usize {
    usize::from(which == Which::End)
}

fn other(which: Which) -> Which {
    match which {
        Which::Start => Which::End,
        Which::End => Which::Start,
    }
}

/// The end `which` of `wall`.
fn end_of(wall: &Wall, which: Which) -> DVec2 {
    match which {
        Which::Start => wall.start,
        Which::End => wall.end,
    }
}

/// Moves the ends of `level.walls[index]` to `start` and `end`, its openings and its apex kept where they are in plan
/// along it.
pub(crate) fn place(level: &mut Level, index: usize, start: DVec2, end: DVec2) {
    let wall = &mut level.walls[index];
    let (old_start, old_direction) = (wall.start, wall.direction());
    wall.start = start;
    wall.end = end;
    let (id, direction) = (wall.id, wall.direction());
    if let Some(apex) = &mut wall.apex {
        let at = old_start + old_direction * apex.along.in_metres();
        apex.along = Length::metres((at - start).dot(direction));
    }
    for opening in level.openings.iter_mut().filter(|o| o.wall == id) {
        let at = old_start + old_direction * opening.position.in_metres();
        opening.position = Length::metres((at - start).dot(direction));
    }
}

/// Moves the walls' ends to `ends` (each wall's start and end), the walls whose ends moved placed again.
fn place_all(level: &mut Level, ends: &[[DVec2; 2]]) {
    for (index, &[start, end]) in ends.iter().enumerate() {
        let wall = &level.walls[index];
        if (start, end) != (wall.start, wall.end) {
            place(level, index, start, end);
        }
    }
}

/// Where the axis of `stem` meets the axis of `wall`, if they cross within `reach` of `near`: a stem slides along
/// itself onto the wall it stands on.
fn along_onto(stem: &Wall, wall: &Wall, near: DVec2, reach: f64) -> Option<DVec2> {
    let (ds, dw) = (stem.direction(), wall.direction());
    let cross = ds.perp_dot(dw);
    if cross.abs() <= JOIN_PARALLEL {
        return None;
    }
    let point = stem.start + ds * ((wall.start - stem.start).perp_dot(dw) / cross);
    (point.distance(near) <= reach).then_some(point)
}

/// The foot of the perpendicular from `point` onto `wall`'s axis.
fn onto_axis(wall: &Wall, point: DVec2) -> DVec2 {
    wall.start + wall.direction() * (point - wall.start).dot(wall.direction())
}

/// The point the ends of `joint` go to: a stem alone slid along itself onto the wall it stands on, several ends onto
/// that wall's axis; ends meeting free, where their axes cross, else at their centre; `None` for an end alone, free,
/// or lying along the wall it stands in (two walls overlapping, not a T).
fn point_of(walls: &[Wall], joint: &Joint) -> Option<DVec2> {
    if let Some(&through) = joint.through.first() {
        let wall = &walls[through];
        let across = |&(index, _): &(usize, Which)| {
            walls[index].direction().perp_dot(wall.direction()).abs() > JOIN_PARALLEL
        };
        if !joint.ends.iter().any(across) {
            return None;
        }
        if let [(stem, _)] = joint.ends[..] {
            let reach = wall.thickness.in_metres();
            return Some(
                along_onto(&walls[stem], wall, joint.centre, reach)
                    .unwrap_or_else(|| onto_axis(wall, joint.centre)),
            );
        }
        return Some(onto_axis(wall, joint.centre));
    }
    (joint.ends.len() >= 2)
        .then(|| crossing(walls, &joint.ends, joint.centre).unwrap_or(joint.centre))
}

/// Whether moving the end `which` of `wall` to `to` keeps the wall: running the same way, long enough to join.
fn keeps(wall: &Wall, which: Which, to: DVec2) -> bool {
    let from = end_of(wall, other(which));
    let (old, new) = match which {
        Which::Start => (wall.end - wall.start, from - to),
        Which::End => (wall.end - wall.start, to - from),
    };
    new.length() >= crate::plan::joins::NODE_TOLERANCE && new.dot(old) > 0.0
}

/// Brings the ends of each joint to its point ([`point_of`]), unless that would turn a wall round or shrink it to
/// nothing. How many ends moved.
fn join(level: &mut Level) -> usize {
    let walls = level.walls.clone();
    let mut ends: Vec<[DVec2; 2]> = walls.iter().map(|wall| [wall.start, wall.end]).collect();
    let mut moved = 0;
    for joint in joints(&walls) {
        let Some(point) = point_of(&walls, &joint) else {
            continue;
        };
        if !joint
            .ends
            .iter()
            .all(|&(index, which)| keeps(&walls[index], which, point))
        {
            continue;
        }
        for &(index, which) in &joint.ends {
            let end = &mut ends[index][slot(which)];
            if end.distance(point) > NOISE {
                *end = point;
                moved += 1;
            }
        }
    }
    place_all(level, &ends);
    moved
}

/// Where the axes of the walls ending at a joint (its centre `centre`) cross: the mean of every pair's crossing, pairs
/// nearly parallel left out (by the joins' own angle) and crossings farther from the centre than half the thickest
/// wall there, the reach the joins group ends by (walls nearly in line cross far away); `None` when none is left.
fn crossing(walls: &[Wall], ends: &[(usize, Which)], centre: DVec2) -> Option<DVec2> {
    let reach = ends
        .iter()
        .map(|&(index, _)| walls[index].thickness.in_metres() / 2.0)
        .fold(0.0, f64::max);
    let mut sum = DVec2::ZERO;
    let mut count = 0.0;
    for (k, &(a, _)) in ends.iter().enumerate() {
        for &(b, _) in &ends[k + 1..] {
            if let Some(point) = along_onto(&walls[a], &walls[b], centre, reach) {
                sum += point;
                count += 1.0;
            }
        }
    }
    (count > 0.0).then(|| sum / count)
}

/// Puts in line each run of walls meeting nearly straight: walls linked end to end by joints of exactly two ends,
/// standing on nothing, each bending by under [`ALIGN`]; every joint of the run moved onto the line between the run's
/// two far ends, at once, so that a second pass finds it straight. A run that would move a joint farther than its
/// thickest wall is a curve, left alone. How many joints moved.
fn align(level: &mut Level) -> usize {
    let walls = level.walls.clone();
    let mut links: Vec<[Option<(usize, Which)>; 2]> = vec![[None, None]; walls.len()];
    for joint in joints(&walls) {
        let [(a, which_a), (b, which_b)] = joint.ends[..] else {
            continue;
        };
        if !joint.through.is_empty() || a == b {
            continue;
        }
        let node = end_of(&walls[a], which_a);
        let into = (node - end_of(&walls[a], other(which_a))).normalize_or_zero();
        let out = (end_of(&walls[b], other(which_b)) - node).normalize_or_zero();
        if into.perp_dot(out).atan2(into.dot(out)).abs() < ALIGN {
            links[a][slot(which_a)] = Some((b, which_b));
            links[b][slot(which_b)] = Some((a, which_a));
        }
    }
    let mut ends: Vec<[DVec2; 2]> = walls.iter().map(|wall| [wall.start, wall.end]).collect();
    let mut seen = vec![false; walls.len()];
    let mut aligned = 0;
    for first in 0..walls.len() {
        // A run starts at a wall with a free end; a ring of walls nearly in line has none, and is left alone.
        let Some(free) = [Which::Start, Which::End]
            .into_iter()
            .find(|&which| links[first][slot(which)].is_none())
        else {
            continue;
        };
        if seen[first] || links[first][slot(other(free))].is_none() {
            continue;
        }
        let mut run = Vec::new();
        let (mut wall, mut leading) = (first, other(free));
        loop {
            seen[wall] = true;
            run.push((wall, leading));
            match links[wall][slot(leading)] {
                Some((next, entered)) if !seen[next] => {
                    wall = next;
                    leading = other(entered);
                }
                _ => break,
            }
        }
        let start = end_of(&walls[first], free);
        let &(last, last_leading) = run.last().expect("a run holds its first wall");
        let line = end_of(&walls[last], last_leading) - start;
        if line.length_squared() == 0.0 {
            continue;
        }
        let reach = run
            .iter()
            .map(|&(index, _)| walls[index].thickness.in_metres())
            .fold(0.0, f64::max);
        let targets: Vec<DVec2> = run[..run.len() - 1]
            .iter()
            .map(|&(index, leading)| {
                let node = end_of(&walls[index], leading);
                start + line * ((node - start).dot(line) / line.length_squared())
            })
            .collect();
        let nodes = run[..run.len() - 1]
            .iter()
            .map(|&(index, leading)| end_of(&walls[index], leading));
        let moves: Vec<f64> = nodes
            .zip(&targets)
            .map(|(node, target)| node.distance(*target))
            .collect();
        if moves.iter().all(|&moved| moved <= NOISE) || moves.iter().any(|&moved| moved > reach) {
            continue;
        }
        let mut placed = ends.clone();
        for (k, target) in targets.into_iter().enumerate() {
            let (index, leading) = run[k];
            placed[index][slot(leading)] = target;
            let (next, next_leading) = run[k + 1];
            placed[next][slot(other(next_leading))] = target;
        }
        // No wall of the run turned round or shrunk to nothing (a jog's piece among them).
        let kept = run.iter().all(|&(index, _)| {
            let [start, end] = placed[index];
            let old = walls[index].end - walls[index].start;
            (end - start).length() >= crate::plan::joins::NODE_TOLERANCE
                && (end - start).dot(old) > 0.0
        });
        if !kept {
            continue;
        }
        ends = placed;
        aligned += moves.iter().filter(|&&moved| moved > NOISE).count();
    }
    place_all(level, &ends);
    aligned
}

/// Removes each stub: a wall shorter than its thickness, without opening, joined at both ends, and running along
/// (within [`JOG`]) a wall at each end it shares with others: a jog in a run of walls. The walls' ends at its ends go
/// where it stood on a wall, if it did, else to its middle, to be joined there. How many went.
fn remove_stubs(level: &mut Level) -> usize {
    let mut removed = 0;
    while let Some((stub, point)) = stub(level) {
        let gone = level.walls[stub].clone();
        let others: Vec<(usize, Which)> = joints(&level.walls)
            .into_iter()
            .filter(|joint| joint.ends.iter().any(|&(index, _)| index == stub))
            .flat_map(|joint| joint.ends)
            .filter(|&(index, _)| index != stub)
            .collect();
        for (index, which) in others {
            let wall = &level.walls[index];
            let (start, end) = match which {
                Which::Start => (point, wall.end),
                Which::End => (wall.start, point),
            };
            place(level, index, start, end);
        }
        unbind(level, gone.id);
        level.walls.remove(stub);
        removed += 1;
    }
    removed
}

/// The first stub of `level` ([`remove_stubs`]), and where the walls at its ends go.
fn stub(level: &Level) -> Option<(usize, DVec2)> {
    let walls = &level.walls;
    let joints = joints(walls);
    'walls: for (index, wall) in walls.iter().enumerate() {
        if wall.length() >= wall.thickness || level.openings.iter().any(|o| o.wall == wall.id) {
            continue;
        }
        let mut stands_on = None;
        for which in [Which::Start, Which::End] {
            let Some(joint) = joints.iter().find(|j| j.ends.contains(&(index, which))) else {
                continue 'walls;
            };
            let neighbours: Vec<usize> = joint
                .ends
                .iter()
                .map(|&(other, _)| other)
                .filter(|&other| other != index)
                .collect();
            if neighbours.is_empty() {
                // Joined only by standing on a wall: a T at that end.
                let Some(&on) = joint.through.first() else {
                    continue 'walls;
                };
                stands_on = Some(onto_axis(&walls[on], end_of(wall, which)));
                continue;
            }
            let along = |other: usize| {
                wall.direction().perp_dot(walls[other].direction()).abs() < JOG.sin()
            };
            if !neighbours.into_iter().any(along) {
                continue 'walls;
            }
        }
        return Some((index, stands_on.unwrap_or((wall.start + wall.end) / 2.0)));
    }
    None
}

/// Merges each wall drawn over another (parallel, its axis on the other's, overlapping it along by more than both
/// walls' thickness and by half the shorter) into the longer: spanning both, as thick as the thicker, the other's
/// openings moved onto it where they are in plan. A door or window with a mesh on a wall running the other way stays
/// on its wall, the pair left as they are: its mesh, placed along its wall, would turn round. How many walls went.
fn merge(level: &mut Level) -> usize {
    let mut merged = 0;
    while let Some((keep, gone)) = overlapping(level) {
        let (kept, other) = (level.walls[keep].clone(), level.walls[gone].clone());
        let direction = kept.direction();
        let along = |point: DVec2| (point - kept.start).dot(direction);
        let low = along(other.start).min(along(other.end)).min(0.0);
        let high = along(other.start)
            .max(along(other.end))
            .max(kept.length().in_metres());
        let start = kept.start + direction * low;
        let end = kept.start + direction * high;
        place(level, keep, start, end);
        let wall = &mut level.walls[keep];
        if other.thickness > wall.thickness {
            wall.thickness = other.thickness;
        }
        let reversed = other.direction().dot(direction) < 0.0;
        for opening in level.openings.iter_mut().filter(|o| o.wall == other.id) {
            let at = other.start + other.direction() * opening.position.in_metres();
            opening.wall = kept.id;
            opening.position = Length::metres((at - start).dot(direction));
            if reversed {
                turn(opening);
            }
        }
        unbind(level, other.id);
        level.walls.remove(gone);
        merged += 1;
    }
    merged
}

/// Two walls of `level`, the longer first, the shorter drawn over it ([`merge`]).
fn overlapping(level: &Level) -> Option<(usize, usize)> {
    let walls = &level.walls;
    for (a, wa) in walls.iter().enumerate() {
        for (b, wb) in walls.iter().enumerate().skip(a + 1) {
            let (long, short) = if wa.length() >= wb.length() {
                ((a, wa), (b, wb))
            } else {
                ((b, wb), (a, wa))
            };
            let direction = long.1.direction();
            // A gable's wall merged would lose its apex.
            if direction.perp_dot(short.1.direction()).abs() > PARALLEL
                || wa.apex.is_some()
                || wb.apex.is_some()
            {
                continue;
            }
            let across = |point: DVec2| (point - long.1.start).perp_dot(direction).abs();
            if across(short.1.start).max(across(short.1.end)) > OVER {
                continue;
            }
            let along = |point: DVec2| (point - long.1.start).dot(direction);
            let (s, e) = (along(short.1.start), along(short.1.end));
            let overlap = s.max(e).min(long.1.length().in_metres()) - s.min(e).max(0.0);
            let thick = wa.thickness.in_metres().max(wb.thickness.in_metres());
            if overlap <= thick || overlap <= short.1.length().in_metres() / 2.0 {
                continue;
            }
            let reversed = direction.dot(short.1.direction()) < 0.0;
            let meshed = level
                .openings
                .iter()
                .any(|o| o.wall == short.1.id && o.filling.asset.is_some());
            if reversed && meshed {
                continue;
            }
            return Some((long.0, short.0));
        }
    }
    None
}

/// An opening moved onto a wall running the other way: its outline mirrored along the wall, its leaf's hinges and
/// side the same in plan. Its position, given as the plan place of its old origin, becomes that of its new one. Its
/// `mesh_hanging` stays: a turned mesh, mirrored both ways, is half-turned as the opening is (and no opening with a
/// mesh is turned so far).
pub(crate) fn turn(opening: &mut crate::model::Opening) {
    let Some((low, high)) = opening.outline.bounds() else {
        return;
    };
    let points = opening
        .outline
        .points()
        .iter()
        .map(|p| DVec2::new(low.x + high.x - p.x, p.y))
        .rev()
        .collect();
    opening.outline = crate::geometry::Polygon::new(points);
    // Along the new wall, the outline's point x lies at position - x: mirrored to low + high - x, the origin moves by
    // low + high.
    opening.position = opening.position - Length::metres(low.x + high.x);
    opening.filling.leaf.flip_hinges();
    opening.filling.leaf.flip_side();
}

/// Slides back within its wall each opening reaching past an end by more than validation allows: a wall the cleanup
/// shortened under it. How many.
fn fit_openings(level: &mut Level) -> usize {
    fit_openings_of(level, |_| true)
}

/// Slides back within its wall each opening of the walls `of` takes that reaches past an end of it by more than
/// [`OPENING_SLACK`], when it fits in the wall; how many it slid.
pub(crate) fn fit_openings_of(level: &mut Level, of: impl Fn(Id) -> bool) -> usize {
    let mut slid = 0;
    let lengths: Vec<(Id, f64)> = level
        .walls
        .iter()
        .map(|w| (w.id, w.length().in_metres()))
        .collect();
    for opening in level.openings.iter_mut().filter(|o| of(o.wall)) {
        let (Some(&(_, length)), Some((low, high))) = (
            lengths.iter().find(|(id, _)| *id == opening.wall),
            opening.outline.bounds(),
        ) else {
            continue;
        };
        let (from, to) = (
            opening.position.in_metres() + low.x,
            opening.position.in_metres() + high.x,
        );
        let shift = if from < -OPENING_SLACK {
            -from
        } else if to > length + OPENING_SLACK {
            length - to
        } else {
            continue;
        };
        if to - from <= length {
            opening.position = opening.position + Length::metres(shift);
            slid += 1;
        }
    }
    slid
}

/// Measurements' ends bound to the wall `gone` unbound, their points kept, as when a wall is removed.
pub(crate) fn unbind(level: &mut Level, gone: Id) {
    for binding in level.measurements.iter_mut().flat_map(|m| &mut m.bindings) {
        if binding.is_some_and(|b| b.element == gone) {
            *binding = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use proptest::prelude::*;

    use super::{CleanUp, clean_up};
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{AssetRef, Filling, FillingKind, Leaf, Level, Opening, Wall, WallMaterials};
    use crate::sample;
    use crate::units::Length;

    fn wall(n: u128, start: [f64; 2], end: [f64; 2]) -> Wall {
        Wall {
            id: Id::from_u128(n),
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

    /// A window 1 m wide on the wall `wall`, its outline from `from` along it (LH3D gives `-1` when the opening's
    /// sense runs against its wall's).
    fn window(n: u128, wall: u128, position: f64, from: f64) -> Opening {
        Opening {
            id: Id::from_u128(n),
            wall: Id::from_u128(wall),
            position: Length::metres(position),
            outline: Polygon::rectangle(DVec2::new(from, 0.9), DVec2::new(1.0, 1.2)),
            filling: Filling {
                kind: FillingKind::Window,
                name: String::new(),
                asset: None,
                leaf: Leaf::default(),
                leaves: 1,
                sliding: false,
                fitted: None,
                mesh_hanging: None,
                leaf_kind: crate::model::LeafKind::Rigid,
            },
        }
    }

    /// The stretch of its wall an opening covers, in plan, as the plan's `x` from and to (walls along `x`).
    fn span(level: &Level, opening: &Opening) -> (f64, f64) {
        let wall = level.wall(opening.wall).unwrap();
        let (low, high) = opening.outline.bounds().unwrap();
        let [a, b] = [low.x, high.x]
            .map(|x| (wall.start + wall.direction() * (opening.position.in_metres() + x)).x);
        (a.min(b), a.max(b))
    }

    /// Cleans `level` up, and checks that a second pass finds nothing to do.
    fn clean(level: &mut Level) -> CleanUp {
        let report = clean_up(level);
        let once = level.clone();
        assert_eq!(clean_up(level), CleanUp::default(), "a second pass");
        assert_eq!(*level, once);
        report
    }

    #[test]
    fn ends_a_hair_apart_are_joined() {
        // An L whose ends miss each other by two centimetres, one overshooting: both put where the axes cross.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.02, 0.0]),
                wall(2, [4.0, 0.015], [4.0, 3.0]),
            ],
            ..Level::default()
        };
        assert_eq!(clean(&mut level).joined, 2);
        assert_eq!(level.walls[0].end, DVec2::new(4.0, 0.0));
        assert_eq!(level.walls[1].start, DVec2::new(4.0, 0.0));
        // A T standing a hair off its wall's axis: put on it.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [6.0, 0.0]),
                wall(2, [3.0, 0.07], [3.0, 3.0]),
            ],
            ..Level::default()
        };
        clean(&mut level);
        assert_eq!(level.walls[1].start, DVec2::new(3.0, 0.0));
        // A T at 45° drawn to the wall's face: slid along itself onto the axis, not turned.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [6.0, 0.0]),
                wall(2, [3.1, 0.1], [5.1, 2.1]),
            ],
            ..Level::default()
        };
        clean(&mut level);
        let stem = &level.walls[1];
        assert!(
            (stem.start - DVec2::new(3.0, 0.0)).length() < 1e-12,
            "{stem:?}"
        );
        assert_eq!(stem.end, DVec2::new(5.1, 2.1));
    }

    #[test]
    fn walls_nearly_in_line_are_put_in_line() {
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.0, 0.0]),
                wall(2, [4.0, 0.0], [8.0, 0.1]),
            ],
            openings: vec![window(10, 1, 1.0, 0.0), window(11, 2, 1.0, 0.0)],
            ..Level::default()
        };
        let before: Vec<(f64, f64)> = level.openings.iter().map(|o| span(&level, o)).collect();
        assert_eq!(
            clean(&mut level),
            CleanUp {
                aligned: 1,
                ..CleanUp::default()
            }
        );
        let (a, b) = (&level.walls[0], &level.walls[1]);
        assert_eq!(a.end, b.start);
        assert!(
            a.direction().perp_dot(b.direction()).abs() < 1e-12,
            "in line"
        );
        assert_eq!(
            (a.start, b.end),
            (DVec2::ZERO, DVec2::new(8.0, 0.1)),
            "the far ends stay"
        );
        // The windows where they were along their walls, within the joint's move.
        for (opening, was) in level.openings.iter().zip(before) {
            let now = span(&level, opening);
            assert!(
                (now.0 - was.0).abs() < 1e-3 && (now.1 - was.1).abs() < 1e-3,
                "{was:?} {now:?}"
            );
        }
        // A run of four, each joint bending by under 2°: put in line at once, from its two far ends.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [3.0, 0.0]),
                wall(2, [3.0, 0.0], [6.0, 0.05]),
                wall(3, [6.0, 0.05], [9.0, 0.0]),
                wall(4, [9.0, 0.0], [12.0, 0.08]),
            ],
            ..Level::default()
        };
        assert!(clean(&mut level).aligned >= 3);
        let line = DVec2::new(12.0, 0.08).normalize();
        assert!(
            level
                .walls
                .iter()
                .all(|w| w.direction().perp_dot(line).abs() < 1e-12)
        );
        // A bend of ten degrees is a corner, not a slip.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.0, 0.0]),
                wall(2, [4.0, 0.0], [8.0, 0.7]),
            ],
            ..Level::default()
        };
        assert!(clean(&mut level).is_empty());
    }

    #[test]
    fn a_t_on_a_wall_put_in_line_stands_on_it_after() {
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.0, 0.0]),
                wall(2, [4.0, 0.0], [8.0, 0.1]),
                wall(3, [2.0, 0.0], [2.0, 3.0]),
            ],
            ..Level::default()
        };
        clean(&mut level);
        let (a, stem) = (&level.walls[0], &level.walls[2]);
        let across = (stem.start - a.start).perp_dot(a.direction());
        assert!(across.abs() < 1e-9, "on the turned wall's axis: {across}");
    }

    #[test]
    fn a_duplicate_wall_is_merged_and_its_openings_kept() {
        // A wall drawn again, backwards, over most of another and past its end, two windows in it: one whose outline
        // runs back from its origin (LH3D's way when its sense is against the wall's), one centred.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [5.0, 0.0]),
                wall(2, [6.0, 0.004], [1.0, 0.004]),
            ],
            openings: vec![window(10, 2, 1.5, -1.0), window(11, 2, 3.0, -0.5)],
            ..Level::default()
        };
        level.walls[1].thickness = Length::metres(0.3);
        let before: Vec<(f64, f64)> = level.openings.iter().map(|o| span(&level, o)).collect();
        assert_eq!(clean(&mut level).merged, 1);
        assert_eq!(level.walls.len(), 1);
        let kept = &level.walls[0];
        assert_eq!((kept.start, kept.end), (DVec2::ZERO, DVec2::new(6.0, 0.0)));
        assert_eq!(kept.thickness, Length::metres(0.3));
        for (opening, was) in level.openings.iter().zip(before) {
            assert_eq!(opening.wall, kept.id);
            let now = span(&level, opening);
            assert!(
                (now.0 - was.0).abs() < 1e-9 && (now.1 - was.1).abs() < 1e-9,
                "{was:?} {now:?}"
            );
            let flipped = Leaf {
                hinges: crate::model::HingeEnd::End,
                opens: crate::model::WallFace::Right,
            };
            assert_eq!(opening.filling.leaf, flipped, "hung the same way in plan");
        }
        // A door with its mesh on a duplicate running the other way: its mesh would turn round; the pair stays.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [5.0, 0.0]),
                wall(2, [6.0, 0.004], [1.0, 0.004]),
            ],
            openings: vec![window(10, 2, 1.5, -1.0)],
            ..Level::default()
        };
        level.openings[0].filling.asset = Some(AssetRef::Bundle("meshes/window.glb".to_owned()));
        assert_eq!(clean(&mut level).merged, 0);
    }

    #[test]
    fn a_wall_overshooting_in_line_is_joined_not_merged() {
        // A thick wall running two centimetres into a thinner one in line, with its own slope: two walls still.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.02, 0.0]),
                wall(2, [4.0, 0.0], [8.0, 0.0]),
            ],
            ..Level::default()
        };
        level.walls[0].thickness = Length::metres(0.3);
        level.walls[1].height_end = Length::metres(4.0);
        let report = clean(&mut level);
        assert_eq!(report.merged, 0);
        assert_eq!(level.walls.len(), 2);
        assert_eq!(level.walls[0].end, level.walls[1].start);
        assert_eq!(level.walls[1].height_end, Length::metres(4.0));
    }

    #[test]
    fn a_stub_shorter_than_its_thickness_is_removed() {
        // A jog in a run of walls nearly in line: a piece shorter than it is thick, its neighbours joined across it.
        let jog = |thickness: f64| {
            let mut level = Level {
                walls: vec![
                    wall(1, [0.0, 0.0], [4.0, 0.0]),
                    wall(2, [4.0, 0.0], [4.2, 0.02]),
                    wall(3, [4.2, 0.02], [8.0, 0.04]),
                ],
                ..Level::default()
            };
            level.walls[1].thickness = Length::metres(thickness);
            level
        };
        let mut level = jog(0.35);
        assert_eq!(clean(&mut level).removed, 1);
        assert_eq!(level.walls.len(), 2);
        assert_eq!(level.walls[0].end, level.walls[1].start);
        // As long as it is thick, or with an opening: it stays.
        assert_eq!(clean(&mut jog(0.2)).removed, 0);
        let mut level = jog(0.35);
        level.openings.push(window(10, 2, 0.0, 0.0));
        level.openings[0].outline = Polygon::rectangle(DVec2::new(0.0, 0.9), DVec2::new(0.1, 1.2));
        assert_eq!(clean_up(&mut level).removed, 0);
        // Free at an end: it stays.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.0, 0.0]),
                wall(2, [4.0, 0.0], [4.2, 0.0]),
            ],
            ..Level::default()
        };
        level.walls[1].thickness = Length::metres(0.35);
        assert_eq!(clean(&mut level).removed, 0);
        // A step between two parallel walls, square to them: a step, not a jog; it stays.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.0, 0.0]),
                wall(2, [4.0, 0.0], [4.0, 0.15]),
                wall(3, [4.0, 0.15], [8.0, 0.15]),
            ],
            ..Level::default()
        };
        assert_eq!(clean(&mut level).removed, 0);
        // A stub standing on a wall, a wall rising from it: that wall stands on the first one after.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [6.0, 0.0]),
                wall(2, [3.0, 0.0], [3.0, 0.15]),
                wall(3, [3.0, 0.15], [3.0, 3.0]),
            ],
            ..Level::default()
        };
        level.walls[1].thickness = Length::metres(0.3);
        assert_eq!(clean(&mut level).removed, 1);
        assert_eq!(level.walls[1].start, DVec2::new(3.0, 0.0));
    }

    #[test]
    fn an_opening_past_a_shortened_wall_slides_back() {
        // A wall overshooting its corner by five centimetres, a window reaching its end: the wall pulled back to the
        // corner, the window slid back within it rather than the cleanup refused.
        let mut level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [4.05, 0.0]),
                wall(2, [4.0, 0.0], [4.0, 3.0]),
            ],
            openings: vec![window(10, 1, 3.05, 0.0)],
            ..Level::default()
        };
        let report = clean(&mut level);
        assert_eq!(report.slid, 1);
        let opening = &level.openings[0];
        assert!(
            (opening.position.in_metres() - 3.0).abs() < 1e-9,
            "{opening:?}"
        );
    }

    /// A level LH3D could give: a run of walls bending a little at each joint, a wall standing on one of them, a jog
    /// in the run maybe, every end moved by up to a centimetre, windows on some walls.
    #[derive(Debug, Clone)]
    struct Drawn {
        bends: Vec<f64>,
        lengths: Vec<f64>,
        stem: (usize, f64, f64),
        jog: Option<usize>,
        jitter: Vec<(f64, f64)>,
    }

    fn drawn() -> impl Strategy<Value = Drawn> {
        (2..6usize)
            .prop_flat_map(|walls| {
                (
                    prop::collection::vec(-1.9f64..1.9, walls),
                    prop::collection::vec(2.0f64..5.0, walls),
                    (0..walls, 0.3f64..0.7, 60.0f64..120.0),
                    prop::option::of(0..walls),
                    prop::collection::vec((-0.01f64..0.01, -0.01f64..0.01), 2 * walls + 4),
                )
            })
            .prop_map(|(bends, lengths, stem, jog, jitter)| Drawn {
                bends,
                lengths,
                stem,
                jog,
                jitter,
            })
    }

    fn level_of(drawn: &Drawn) -> Level {
        let mut level = Level::default();
        let (mut at, mut heading) = (DVec2::ZERO, 0.0f64);
        let mut n = 1;
        for (k, (bend, length)) in drawn.bends.iter().zip(&drawn.lengths).enumerate() {
            if drawn.jog == Some(k) {
                // A jog: a piece shorter than it is thick, along the run.
                let end = at + DVec2::from_angle((heading + 4.0).to_radians()) * 0.15;
                let mut piece = wall(n, at.into(), end.into());
                piece.thickness = Length::metres(0.35);
                level.walls.push(piece);
                n += 1;
                at = end;
            }
            heading += bend;
            let end = at + DVec2::from_angle(heading.to_radians()) * *length;
            level.walls.push(wall(n, at.into(), end.into()));
            if k % 2 == 0 {
                level
                    .openings
                    .push(window(100 + n, n, length / 2.0 - 0.5, 0.0));
            }
            n += 1;
            at = end;
        }
        let (on, t, angle) = drawn.stem;
        let host = level
            .walls
            .iter()
            .filter(|w| w.thickness == Length::metres(0.2))
            .nth(on % drawn.lengths.len())
            .unwrap()
            .clone();
        let foot = host.start + (host.end - host.start) * t;
        let direction = DVec2::from_angle(host.direction().to_angle() + angle.to_radians());
        level
            .walls
            .push(wall(n, foot.into(), (foot + direction * 3.0).into()));
        let ends = level
            .walls
            .iter_mut()
            .flat_map(|w| [&mut w.start, &mut w.end]);
        for (end, (dx, dy)) in ends.zip(drawn.jitter.iter().cycle()) {
            *end += DVec2::new(*dx, *dy);
        }
        level
    }

    #[test]
    fn a_jog_at_a_run_s_start_settles() {
        // Found by the property test: a jog first in a run of two walls bending, a wall standing on the run; a pass
        // seating the stand again bent the run anew.
        let drawn = Drawn {
            bends: vec![0.903_423_005_144_482_3, -1.735_674_905_377_457_2],
            lengths: vec![2.0, 2.0],
            stem: (0, 0.3, 60.0),
            jog: Some(0),
            jitter: vec![
                (0.0, 0.006_514_688_017_893_797),
                (0.0, -0.009_783_106_297_102_233),
                (0.0, -0.000_928_740_646_275_521_5),
                (0.0, 0.0),
            ],
        };
        clean(&mut level_of(&drawn));
    }

    /// The sample's storeys, each wall end moved by up to a centimetre.
    fn jittered(moves: &[(f64, f64)]) -> crate::model::Project {
        let mut house = sample::house();
        let ends = house
            .storeys
            .iter_mut()
            .flat_map(|s| &mut s.level.walls)
            .flat_map(|w| [&mut w.start, &mut w.end]);
        for (end, (dx, dy)) in ends.zip(moves.iter().cycle()) {
            *end += DVec2::new(*dx, *dy);
        }
        house
    }

    proptest! {
        #[test]
        fn cleaning_twice_changes_nothing(drawn in drawn(), moves in prop::collection::vec((-0.01f64..0.01, -0.01f64..0.01), 1..16)) {
            let mut level = level_of(&drawn);
            clean_up(&mut level);
            let once = level.clone();
            prop_assert_eq!(clean_up(&mut level), CleanUp::default());
            prop_assert_eq!(&level, &once);
            let mut house = jittered(&moves);
            for storey in &mut house.storeys {
                clean_up(&mut storey.level);
                let once = storey.level.clone();
                prop_assert!(clean_up(&mut storey.level).is_empty());
                prop_assert_eq!(&storey.level, &once);
            }
        }

        #[test]
        fn cleaning_keeps_every_opening_on_its_wall(drawn in drawn()) {
            let mut level = level_of(&drawn);
            let mut project = crate::model::Project {
                site: level.clone(),
                ..crate::model::Project::default()
            };
            let issues = project.validate().len();
            let before: Vec<(Id, f64)> = level.openings.iter().map(|o| (o.id, span(&level, o).0)).collect();
            clean_up(&mut level);
            project.site = level.clone();
            prop_assert!(project.validate().len() <= issues, "{:?}", project.validate());
            for (id, was) in before {
                let opening = level.openings.iter().find(|o| o.id == id).unwrap();
                // Where it was along its wall, but for the joints' moves (a centimetre each, a jog's length).
                prop_assert!((span(&level, opening).0 - was).abs() < 0.3);
            }
        }
    }
}
