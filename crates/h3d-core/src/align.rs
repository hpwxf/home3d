//! A storey's walls aligned with the storey below's (journal/D-009, R-new-plumb): LH3D's projects leave the walls of
//! one storey a centimetre or two off those they stand on, out of reach of an eye on the plan. The alignment lines each
//! one up on the wall under it, as an edit the user asks for and undoes at will:
//!
//! * a wall lines up on a wall of the storey below parallel to it within [`PARALLEL`], overlapping it along their
//!   lengths by half the shorter at least, whose reference line lies within [`REACH`] of its own at both its ends;
//! * the reference line is the outer face when both walls have one facing the same way (façades plumb, a difference
//!   of thickness going inside), else the axis (the user's choice);
//! * each end of the wall moves straight onto that line, then each joint holding one is seated where the lines there
//!   cross, or where the line crosses the axis of a wall there that has none: a corner stays a corner, a T's stem
//!   slides along itself, a wall joined to one aligned stretches or shrinks along its own axis;
//! * a joint that cannot be seated gives up the lines of its walls, which stay as they were, and so does a wall that
//!   would come to overlap another;
//! * of two walls in line meeting at a joint, over two walls below, the first keeps its line; the other keeps its far
//!   end, its end at the joint seated on the first's line.

use glam::DVec2;

use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{Level, Wall};
use crate::plan::joins::{Joint, Which, joints};
use crate::plan::{Shape, footprints, shapes::intersection};

/// A wall lines up on a wall below whose reference line lies within this distance of its own at both its ends,
/// metres: imported walls lie a centimetre or two off those below, a room is metres wide.
pub const REACH: f64 = 0.05;

/// A wall the user chose lines up on a wall below whose reference line lies within this distance of its own at both
/// its ends, metres: a wall's thickness or so, a thinner wall flush with the inner face of a thicker one below
/// included; still well under a room's width.
pub const WALL_REACH: f64 = 0.3;

/// The sine under which a wall counts as parallel to a wall below (about 2°).
pub const PARALLEL: f64 = 0.035;

/// A face is probed this far beyond it, metres: outside a thin wall's neighbour, inside a room.
const PROBE: f64 = 0.05;

/// Two lines in line closer than this are one, metres: float noise.
const NOISE: f64 = 1e-7;

/// A wall whose ends would move less than this stays as it was, metres: a tenth of a millimetre, far below what a
/// house is built to, and what lining up a neighbour leaves at a wall just within reach.
const SETTLED: f64 = 1e-4;

/// A wall lined up may come to overlap another wall's footprint by no more than this beyond what they overlapped
/// before, square metres: a square centimetre, what joints at an angle may shift.
const INTRUSION: f64 = 1e-4;

/// The sine under which a wall joining another is taken as in line with it (about 2.9°, as the joins take two walls
/// as parallel): their axes cross too far away to put the joint where they do.
const IN_LINE: f64 = 0.05;

/// The side of a wall, seen from its start towards its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Its left face, towards its direction turned counter-clockwise.
    Left,
    /// Its right face.
    Right,
}

impl Side {
    /// The unit normal of `wall` pointing out of this face.
    fn normal(self, wall: &Wall) -> DVec2 {
        match self {
            Side::Left => wall.direction().perp(),
            Side::Right => -wall.direction().perp(),
        }
    }
}

/// The face of `level.walls[index]` that looks out of its storey: the one whose probes, [`PROBE`] beyond it at a
/// quarter, half and three quarters of its length, mostly lie outside the outline of the storey's walls joined, while
/// the other face's mostly lie inside. `None` for a wall inside (both faces in), standing free (both out), or with no
/// length.
#[must_use]
pub fn outer_side(level: &Level, index: usize) -> Option<Side> {
    outer_sides(level).get(index).copied().flatten()
}

/// Each wall's [`outer_side`], in the walls' order, the storey's outline derived once.
fn outer_sides(level: &Level) -> Vec<Option<Side>> {
    let outlines: Vec<Polygon> = crate::plan::regions::walls(&[level])
        .into_iter()
        .map(|shape| Polygon::new(shape.outline))
        .collect();
    let out = |wall: &Wall, side: Side| {
        let beyond = side.normal(wall) * (wall.thickness.in_metres() / 2.0 + PROBE);
        [0.25, 0.5, 0.75]
            .into_iter()
            .map(|along| wall.start.lerp(wall.end, along) + beyond)
            .filter(|&probe| !outlines.iter().any(|outline| outline.contains(probe)))
            .count()
            >= 2
    };
    level
        .walls
        .iter()
        .map(|wall| {
            if wall.length().in_metres() <= 0.0 {
                return None;
            }
            match (out(wall, Side::Left), out(wall, Side::Right)) {
                (true, false) => Some(Side::Left),
                (false, true) => Some(Side::Right),
                _ => None,
            }
        })
        .collect()
}

/// Lines the walls of `level` up on those of `below`, the storey under it, as the module says; how many walls it moved,
/// those whose joints it seated included. Which face of each wall looks out is read before any moves: a few
/// centimetres change none.
pub fn with_below(level: &mut Level, below: &Level) -> usize {
    align(level, below, |_| true, REACH).moved
}

/// What lining one wall up on the storey below did ([`wall_with_below`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallAligned {
    /// It lined up: this many walls moved, itself and those its joints carried; none when it was lined up already.
    Moved(usize),
    /// No wall below lies within [`WALL_REACH`] of it, parallel to it and overlapping it.
    NothingBelow,
    /// One does, but lined up on it the wall would leave a joint open or come to overlap another wall.
    Refused,
}

/// Lines the wall `wall` of `level` up on the wall of `below` under it, as [`with_below`] does every wall, the user
/// having chosen it: within [`WALL_REACH`] rather than [`REACH`]. The walls in line with it at a joint, over the same
/// wall below, line up with it (a façade in pieces). Nothing changes unless it moves.
pub fn wall_with_below(level: &mut Level, below: &Level, wall: Id) -> WallAligned {
    let done = align(level, below, |id| id == wall, WALL_REACH);
    match (done.lined, done.kept) {
        (0, _) => WallAligned::NothingBelow,
        (_, 0) => WallAligned::Refused,
        _ => WallAligned::Moved(done.moved),
    }
}

/// What [`align`] did.
struct Done {
    /// The walls lined up on one below before any was given up.
    lined: usize,
    /// Those still lined up at the end.
    kept: usize,
    /// The walls moved, those carried included.
    moved: usize,
}

/// Lines the walls of `level` that `chosen` takes up on those of `below` within `reach`, the joints holding one seated.
fn align(level: &mut Level, below: &Level, chosen: impl Fn(Id) -> bool, reach: f64) -> Done {
    let under = outer_sides(below);
    let sides = outer_sides(level);
    let before = level.walls.clone();
    let joints = joints(&before);
    let candidates: Vec<Option<Line>> = before
        .iter()
        .zip(&sides)
        .map(|(wall, &side)| line_below(wall, side, below, &under, reach))
        .collect();
    let taken = chain(&before, &joints, &candidates, |index| {
        chosen(before[index].id)
    });
    let mut lines: Vec<Option<Line>> = candidates
        .iter()
        .enumerate()
        .map(|(index, line)| line.filter(|_| taken[index]))
        .collect();
    let found = lines.iter().flatten().count();
    // Two walls in line meeting at a joint, over two walls below: the first keeps its line; the other keeps its far
    // end, its end at the joint seated on the first's line.
    for joint in &joints {
        let held: Vec<usize> = joint.ends.iter().map(|&(index, _)| index).collect();
        for (k, &first) in held.iter().enumerate() {
            for &other in &held[k + 1..] {
                if let (Some(a), Some(b)) = (lines[first], lines[other])
                    && in_line(a.direction, b.direction)
                    && (b.point - a.point).perp_dot(a.direction).abs() > NOISE
                {
                    lines[other] = None;
                }
            }
        }
    }
    // Lines given up until every joint seats and no wall is brought into another: each round drops one at least.
    let ends = loop {
        let (ends, open) = placed(&before, &lines, &joints);
        let mut dropped = false;
        for joint in open {
            for index in members(joint) {
                dropped |= lines[index].take().is_some();
            }
        }
        if !dropped {
            for index in intruding(&before, &ends, &lines, &joints) {
                dropped |= lines[index].take().is_some();
            }
        }
        if !dropped {
            break ends;
        }
    };
    // A wall whose ends would move less than a tenth of a millimetre stays as it was: lined up already.
    let mut moved = Vec::new();
    for (index, (wall, [start, end])) in before.iter().zip(ends).enumerate() {
        if wall.start.distance(start) > SETTLED || wall.end.distance(end) > SETTLED {
            crate::cleanup::place(level, index, start, end);
            moved.push(wall.id);
        }
    }
    crate::cleanup::fit_openings_of(level, |wall| moved.contains(&wall));
    Done {
        lined: found,
        kept: lines.iter().flatten().count(),
        moved: moved.len(),
    }
}

/// The walls `chosen` takes, and those in line with one at a joint over the same wall below (each with its line among
/// `candidates`, the same line): a façade in pieces lines up whole rather than one piece turning another about its far
/// end.
fn chain(
    walls: &[Wall],
    joints: &[Joint],
    candidates: &[Option<Line>],
    chosen: impl Fn(usize) -> bool,
) -> Vec<bool> {
    let mut taken: Vec<bool> = (0..walls.len()).map(chosen).collect();
    let mut grew = true;
    while grew {
        grew = false;
        for joint in joints {
            for &(a, _) in &joint.ends {
                for &(b, _) in &joint.ends {
                    if taken[a]
                        && !taken[b]
                        && let (Some(this), Some(that)) = (candidates[a], candidates[b])
                        && in_line(walls[a].direction(), walls[b].direction())
                        && this.same(that)
                    {
                        taken[b] = true;
                        grew = true;
                    }
                }
            }
        }
    }
    taken
}

/// A line in plan.
#[derive(Debug, Clone, Copy)]
struct Line {
    /// A point on it.
    point: DVec2,
    /// Its unit direction.
    direction: DVec2,
}

impl Line {
    /// The axis of `wall`.
    fn of(wall: &Wall) -> Self {
        Self {
            point: wall.start,
            direction: wall.direction(),
        }
    }

    /// The foot of the perpendicular from `at` onto it.
    fn foot(self, at: DVec2) -> DVec2 {
        self.point + self.direction * (at - self.point).dot(self.direction)
    }

    /// Whether `other` is the same line, within float noise.
    fn same(self, other: Self) -> bool {
        in_line(self.direction, other.direction)
            && (other.point - self.point).perp_dot(self.direction).abs() <= NOISE
            && self.direction.perp_dot(other.direction).abs() <= NOISE
    }

    /// Where it crosses `other`; `None` when they are in line.
    fn crossing(self, other: Self) -> Option<DVec2> {
        (!in_line(self.direction, other.direction)).then(|| {
            self.point
                + self.direction
                    * ((other.point - self.point).perp_dot(other.direction)
                        / self.direction.perp_dot(other.direction))
        })
    }
}

/// Whether two directions are in line, as the joins take them.
fn in_line(a: DVec2, b: DVec2) -> bool {
    a.perp_dot(b).abs() <= IN_LINE
}

/// The walls at `joint`: those ending there, and those it lies on.
fn members(joint: &Joint) -> impl Iterator<Item = usize> + '_ {
    joint
        .ends
        .iter()
        .map(|&(index, _)| index)
        .chain(joint.through.iter().copied())
}

/// Each wall's ends once those with a line in `lines` lie on it and the joints holding one are seated; and the joints
/// that cannot be seated, whose walls must give their lines up.
fn placed<'a>(
    walls: &[Wall],
    lines: &[Option<Line>],
    joints: &'a [Joint],
) -> (Vec<[DVec2; 2]>, Vec<&'a Joint>) {
    let onto: Vec<Wall> = walls
        .iter()
        .zip(lines)
        .map(|(wall, line)| match line {
            Some(line) => Wall {
                start: line.foot(wall.start),
                end: line.foot(wall.end),
                ..wall.clone()
            },
            None => wall.clone(),
        })
        .collect();
    let mut ends: Vec<[DVec2; 2]> = onto.iter().map(|w| [w.start, w.end]).collect();
    let mut open = Vec::new();
    for joint in joints {
        match seat(&onto, lines, joint) {
            Seat::Untouched => {}
            Seat::At(point) => {
                for &(index, which) in &joint.ends {
                    ends[index][usize::from(which == Which::End)] = point;
                }
            }
            Seat::Open => open.push(joint),
        }
    }
    (ends, open)
}

/// The walls with a line to give up because a footprint, the ends put at `ends`, overlaps another wall's by more than
/// [`INTRUSION`] beyond what they overlapped before: of two walls, the one moved farther, or when it has no line (a
/// wall carried), the walls with one at its joints, which carried it. A wall lined up on the wall below its
/// neighbour would lie inside the neighbour (a lining against a façade).
fn intruding(
    walls: &[Wall],
    ends: &[[DVec2; 2]],
    lines: &[Option<Line>],
    joints: &[Joint],
) -> Vec<usize> {
    let after: Vec<Wall> = walls
        .iter()
        .zip(ends)
        .map(|(wall, &[start, end])| Wall {
            start,
            end,
            ..wall.clone()
        })
        .collect();
    let outlines = |walls: &[Wall]| -> Vec<Option<Vec<DVec2>>> {
        let footprints = footprints(walls);
        walls
            .iter()
            .map(|wall| {
                footprints
                    .iter()
                    .find(|f| f.wall == wall.id)
                    .map(|f| f.outline().points().to_vec())
            })
            .collect()
    };
    let (old, new) = (outlines(walls), outlines(&after));
    let shift = |index: usize| {
        walls[index]
            .start
            .distance(after[index].start)
            .max(walls[index].end.distance(after[index].end))
    };
    let shared = |outlines: &[Option<Vec<DVec2>>], a: usize, b: usize| -> f64 {
        match (&outlines[a], &outlines[b]) {
            (Some(a), Some(b)) => intersection(std::slice::from_ref(a), std::slice::from_ref(b))
                .iter()
                .map(Shape::area)
                .sum(),
            _ => 0.0,
        }
    };
    let mut intruders = Vec::new();
    for a in 0..walls.len() {
        for b in a + 1..walls.len() {
            if shift(a).max(shift(b)) <= SETTLED {
                continue;
            }
            if shared(&new, a, b) - shared(&old, a, b) > INTRUSION {
                // The one moved farther; a wall carried, without a line, by the walls with one that carried it.
                let far = if shift(a) >= shift(b) { a } else { b };
                if lines[far].is_some() {
                    intruders.push(far);
                } else {
                    intruders.extend(
                        joints
                            .iter()
                            .filter(|joint| joint.ends.iter().any(|&(index, _)| index == far))
                            .flat_map(members)
                            .filter(|&index| lines[index].is_some()),
                    );
                }
            }
        }
    }
    intruders.sort_unstable();
    intruders.dedup();
    intruders
}

/// What becomes of a joint's ends.
enum Seat {
    /// No wall there has a line: they stay.
    Untouched,
    /// They go to this point.
    At(DVec2),
    /// No point fits: they would move too far, or turn a wall round.
    Open,
}

/// Where the ends of `joint` go once the walls with a line in `lines` lie on it: where two of those lines cross (the
/// most square pair), else where the one line crosses the axis of a wall there without one (ending there or running
/// through, the most square), else the joint's centre's foot on it. Open when the point lies farther from an end than
/// twice the joint's own offset onto the lines (a neighbour meeting it at less than 30° would slide farther), or
/// than twice [`REACH`] when it is the foot (a neighbour in line with a wall lined up would turn), or when it would
/// turn a wall round or shrink it to nothing.
fn seat(walls: &[Wall], lines: &[Option<Line>], joint: &Joint) -> Seat {
    let with_line: Vec<Line> = members(joint).filter_map(|index| lines[index]).collect();
    let free: Vec<Line> = members(joint)
        .filter(|&index| lines[index].is_none())
        .map(|index| Line::of(&walls[index]))
        .collect();
    let Some(&first) = with_line.first() else {
        return Seat::Untouched;
    };
    let most_square = |with: &[Line]| {
        with_line
            .iter()
            .flat_map(|&a| with.iter().map(move |&b| (a, b)))
            .filter_map(|(a, b)| Some((a.direction.perp_dot(b.direction).abs(), a.crossing(b)?)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, point)| point)
    };
    let offset = with_line
        .iter()
        .map(|line| line.foot(joint.centre).distance(joint.centre))
        .fold(REACH, f64::max);
    let (point, limit) = match most_square(&with_line).or_else(|| most_square(&free)) {
        Some(point) => (point, 2.0 * offset),
        None => (first.foot(joint.centre), 2.0 * REACH),
    };
    let fits = joint.ends.iter().all(|&(index, which)| {
        let wall = &walls[index];
        let (at, new) = match which {
            Which::Start => (wall.start, wall.end - point),
            Which::End => (wall.end, point - wall.start),
        };
        at.distance(point) <= limit
            && new.length() >= crate::plan::joins::NODE_TOLERANCE
            && new.dot(wall.end - wall.start) > 0.0
    });
    if fits { Seat::At(point) } else { Seat::Open }
}

/// The line the axis of `wall`, whose outer face is `side`, goes onto to line up on the nearest wall of `below` it
/// lines up on (each of `below`'s walls with its outer face in `under`): a point and a unit direction. `None` when
/// none is within reach.
fn line_below(
    wall: &Wall,
    side: Option<Side>,
    below: &Level,
    under: &[Option<Side>],
    reach: f64,
) -> Option<Line> {
    let (direction, length) = (wall.direction(), wall.length().in_metres());
    if length <= 0.0 {
        return None;
    }
    let across = direction.perp();
    below
        .walls
        .iter()
        .zip(under)
        .filter_map(|(below, &below_side)| {
            let below_length = below.length().in_metres();
            let below_direction = below.direction();
            if below_length <= 0.0 || direction.perp_dot(below_direction).abs() > PARALLEL {
                return None;
            }
            let (a, b) = (
                (below.start - wall.start).dot(direction),
                (below.end - wall.start).dot(direction),
            );
            let overlap = length.min(a.max(b)) - a.min(b).max(0.0);
            if overlap < 0.5 * length.min(below_length) {
                return None;
            }
            // The reference lines: the outer faces when both look out the same way, else the axes.
            let half = |wall: &Wall| wall.thickness.in_metres() / 2.0;
            let (from, onto) = match (side, below_side) {
                (Some(side), Some(below_side))
                    if side.normal(wall).dot(below_side.normal(below)) > 0.0 =>
                {
                    // Both offsets across the line below: the line stays put as the wall turns onto it.
                    let out = below_side.normal(below);
                    (out * half(wall), out * half(below))
                }
                _ => (DVec2::ZERO, DVec2::ZERO),
            };
            // The axis's line: the reference line below, less the reference's offset from the axis.
            let point = below.start + onto - from;
            let normal = below_direction.perp();
            let off = |end: DVec2| ((point - end).dot(normal) / across.dot(normal)).abs();
            let farthest = off(wall.start).max(off(wall.end));
            (farthest <= reach).then_some((
                farthest,
                Line {
                    point,
                    direction: below_direction,
                },
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, line)| line)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use proptest::prelude::*;

    use super::{Side, WallAligned, outer_side, wall_with_below, with_below};
    use crate::id::Id;
    use crate::model::{Level, Opening, Wall};
    use crate::units::Length;

    fn wall(id: u128, start: [f64; 2], end: [f64; 2], thickness: f64) -> Wall {
        Wall {
            id: Id::from_u128(id),
            start: start.into(),
            end: end.into(),
            thickness: Length::metres(thickness),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
        }
    }

    /// Four walls round the box from `low` to `high` (their axes), counter-clockwise from its south-west corner:
    /// their right faces look out. Identifiers from `first`.
    fn boxed(first: u128, low: [f64; 2], high: [f64; 2], thickness: f64) -> Vec<Wall> {
        let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
        (0..4)
            .map(|k| {
                wall(
                    first + k as u128,
                    corners[k],
                    corners[(k + 1) % 4],
                    thickness,
                )
            })
            .collect()
    }

    fn level(walls: Vec<Wall>) -> Level {
        Level {
            walls,
            ..Level::default()
        }
    }

    /// The storey below: a box of 40 cm walls round (0, 0) to (9, 7), their outer faces 20 cm beyond, and a 10 cm
    /// partition at x = 5.7.
    fn ground() -> Level {
        let mut walls = boxed(1, [0.0, 0.0], [9.0, 7.0], 0.4);
        walls.push(wall(5, [5.7, 0.0], [5.7, 7.0], 0.1));
        level(walls)
    }

    fn near(a: DVec2, b: [f64; 2]) -> bool {
        a.distance(b.into()) < 1e-9
    }

    #[test]
    fn a_box_s_walls_look_out_by_their_right_faces_and_a_partition_by_neither() {
        let ground = ground();
        for index in 0..4 {
            assert_eq!(
                outer_side(&ground, index),
                Some(Side::Right),
                "wall {index}"
            );
        }
        assert_eq!(outer_side(&ground, 4), None);
        // Clockwise, the box looks out by its left faces.
        let mut turned = ground.clone();
        for wall in &mut turned.walls {
            std::mem::swap(&mut wall.start, &mut wall.end);
        }
        assert_eq!(outer_side(&turned, 0), Some(Side::Left));
        // A wall standing free looks out on both sides.
        assert_eq!(
            outer_side(&level(vec![wall(9, [0.0, 0.0], [4.0, 0.0], 0.2)]), 0),
            None
        );
    }

    #[test]
    fn thinner_walls_a_little_off_line_up_on_the_outer_faces_and_a_partition_on_its_axis() {
        // Upstairs, 20 cm walls whose outer faces lie 1 to 3 cm off those below (at -0.2 and 9.2, -0.2 and 7.2),
        // and a 15 cm partition 3 cm east of the one below.
        let mut walls = boxed(11, [-0.085, -0.09], [9.08, 7.13], 0.2);
        walls.push(wall(15, [5.73, -0.09], [5.73, 7.13], 0.15));
        let mut upper = level(walls);
        assert_eq!(with_below(&mut upper, &ground()), 5);
        // The outer faces plumb: the axes 10 cm inside them.
        let corners = [[-0.1, -0.1], [9.1, -0.1], [9.1, 7.1], [-0.1, 7.1]];
        for (k, wall) in upper.walls[..4].iter().enumerate() {
            assert!(near(wall.start, corners[k]), "{k}: {:?}", wall.start);
            assert!(near(wall.end, corners[(k + 1) % 4]), "{k}: {:?}", wall.end);
        }
        // The partition on the one below's axis, its ends carried along the walls it stands on.
        let partition = &upper.walls[4];
        assert!(near(partition.start, [5.7, -0.1]), "{:?}", partition.start);
        assert!(near(partition.end, [5.7, 7.1]), "{:?}", partition.end);
        // Aligned, nothing moves again.
        assert_eq!(with_below(&mut upper, &ground()), 0);
    }

    #[test]
    fn walls_too_far_askew_or_over_nothing_stay() {
        let ground = ground();
        // 6 cm off, beyond the reach.
        let mut far = level(vec![wall(21, [5.76, 1.0], [5.76, 6.0], 0.1)]);
        // Turned 3° about its middle.
        let turn = 3f64.to_radians();
        let half = DVec2::new(turn.sin(), turn.cos()) * 2.5;
        let middle = DVec2::new(5.71, 3.5);
        let askew_wall = Wall {
            start: middle - half,
            end: middle + half,
            ..wall(22, [0.0, 0.0], [1.0, 0.0], 0.1)
        };
        let mut askew = level(vec![askew_wall]);
        // In line with the partition below but past its end: no overlap.
        let mut beyond = level(vec![wall(23, [5.71, 7.5], [5.71, 9.0], 0.1)]);
        for upper in [&mut far, &mut askew, &mut beyond] {
            let before = upper.clone();
            assert_eq!(with_below(upper, &ground), 0);
            assert_eq!(*upper, before);
        }
    }

    /// A wall below along y = 0 from x = 0 to 6, 20 cm thick, standing free: walls over it line up on its axis.
    fn beam() -> Level {
        level(vec![wall(50, [0.0, 0.0], [6.0, 0.0], 0.2)])
    }

    /// The point `opening` starts at, in plan, on `wall`.
    fn start_of(opening: &Opening, wall: &Wall) -> DVec2 {
        wall.start + wall.direction() * opening.position.in_metres()
    }

    #[test]
    fn openings_keep_their_place_in_plan_slid_back_only_on_walls_moved() {
        // Upstairs, 3 cm north of the beam, a wall from (0, 0.03) to (5, 0.03), joined at its start to a wall coming
        // down at 60° from the west and at its end to one going up at 60° to the east: lined up, its start goes east
        // and its end west along those walls, by 1.7 cm each.
        let fall = DVec2::new(1.0, 3f64.sqrt());
        let lined = wall(51, [0.0, 0.03], [5.0, 0.03], 0.2);
        let west = Wall {
            start: lined.start + DVec2::new(-fall.x, fall.y),
            end: lined.start,
            ..wall(52, [0.0, 0.0], [1.0, 0.0], 0.2)
        };
        let east = Wall {
            start: lined.end,
            end: lined.end + fall,
            ..wall(53, [0.0, 0.0], [1.0, 0.0], 0.2)
        };
        // Far north, a wall over nothing whose door reaches 5 cm past its end, as an import may leave one.
        let apart = wall(54, [0.0, 5.0], [3.0, 5.0], 0.2);
        let mut upper = level(vec![lined.clone(), west.clone(), east, apart.clone()]);
        let door = |id, wall: &Wall, centre| {
            Opening::new(
                Id::from_u128(id),
                wall,
                crate::model::FillingKind::Door,
                Length::metres(centre),
            )
        };
        let middle = door(55, &lined, 2.0);
        let last = door(56, &lined, 5.0);
        let mut past = door(57, &apart, 3.0);
        past.position = past.position + Length::metres(0.05);
        upper.openings = vec![middle.clone(), last.clone(), past.clone()];
        assert_eq!(with_below(&mut upper, &beam()), 3);
        let moved = &upper.walls[0];
        let shift = 0.03 / 3f64.sqrt();
        assert!(near(moved.start, [shift, 0.0]), "{:?}", moved.start);
        assert!(near(moved.end, [5.0 - shift, 0.0]), "{:?}", moved.end);
        // The wall joined at the start stretched along its own axis, its far end kept.
        assert_eq!(upper.walls[1].start, west.start);
        assert!(upper.walls[1].direction().perp_dot(west.direction()).abs() < 1e-12);
        // The middle door where it was in plan along the wall, its start's x kept.
        let at = start_of(&upper.openings[0], moved);
        assert!((at.x - start_of(&middle, &lined).x).abs() < 1e-9, "{at:?}");
        // The last door slid back within the wall shortened past it.
        let (_, high) = last.outline.bounds().unwrap();
        let reach = upper.openings[1].position.in_metres() + high.x;
        assert!(reach <= moved.length().in_metres() + 1e-9, "{reach}");
        // The wall over nothing and its door untouched.
        assert_eq!(upper.walls[3], apart);
        assert_eq!(upper.openings[2], past);
    }

    #[test]
    fn a_joint_that_cannot_be_seated_leaves_its_walls_as_they_were() {
        // Two walls below meeting at 5° at (5, 0); upstairs, two walls meeting at (5.69, 0.03), one 3 cm north of
        // the first's axis, the other 3 cm south of the second's: their lines cross 69 cm from the joint.
        let turn = DVec2::from_angle(5f64.to_radians());
        let below = level(vec![
            wall(60, [0.0, 0.0], [5.0, 0.0], 0.2),
            Wall {
                start: DVec2::new(5.0, 0.0),
                end: DVec2::new(5.0, 0.0) + turn * 5.0,
                ..wall(61, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
        ]);
        let x = 5.0 + (0.03 + 0.03 * turn.x) / turn.y;
        let joint = DVec2::new(x, 0.03);
        let mut upper = level(vec![
            Wall {
                end: joint,
                ..wall(62, [0.0, 0.03], [1.0, 0.0], 0.2)
            },
            Wall {
                start: joint,
                end: joint + turn * 5.0,
                ..wall(63, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
        ]);
        let before = upper.clone();
        assert_eq!(with_below(&mut upper, &below), 0);
        assert_eq!(upper, before);
    }

    #[test]
    fn of_two_walls_in_line_over_two_walls_below_the_first_lines_up() {
        // Below, a 4 cm jog at x = 5; upstairs, one straight line 2 cm north of the first stretch.
        let below = level(vec![
            wall(70, [0.0, 0.0], [5.0, 0.0], 0.2),
            wall(71, [5.0, 0.04], [10.0, 0.04], 0.2),
        ]);
        let mut upper = level(vec![
            wall(72, [0.0, 0.02], [5.0, 0.02], 0.2),
            wall(73, [5.0, 0.02], [10.0, 0.02], 0.2),
        ]);
        assert_eq!(with_below(&mut upper, &below), 2);
        // The first on its line; the second's end at the joint seated on it, its far end kept.
        assert!(near(upper.walls[0].start, [0.0, 0.0]) && near(upper.walls[0].end, [5.0, 0.0]));
        assert!(near(upper.walls[1].start, [5.0, 0.0]) && near(upper.walls[1].end, [10.0, 0.02]));
    }

    #[test]
    fn outer_faces_line_up_whichever_way_the_walls_run_and_however_thick() {
        // Upstairs clockwise, 50 cm thick over the ground's 40 cm, its outer faces 2 cm inside those below.
        let mut walls = boxed(80, [0.07, 0.07], [8.93, 6.93], 0.5);
        walls.reverse();
        for wall in &mut walls {
            std::mem::swap(&mut wall.start, &mut wall.end);
        }
        let mut upper = level(walls);
        assert_eq!(outer_side(&upper, 0), Some(Side::Left));
        assert_eq!(with_below(&mut upper, &ground()), 4);
        // Outer faces at -0.2 and 9.2, -0.2 and 7.2: the axes 25 cm inside.
        let xs: Vec<f64> = upper
            .walls
            .iter()
            .flat_map(|w| [w.start.x, w.end.x])
            .collect();
        assert!(
            xs.iter()
                .all(|x| (x - 0.05).abs() < 1e-9 || (x - 8.95).abs() < 1e-9),
            "{xs:?}"
        );
    }

    #[test]
    fn nothing_moves_without_walls_on_either_storey() {
        let mut empty = Level::default();
        assert_eq!(with_below(&mut empty, &ground()), 0);
        let mut upper = level(boxed(90, [0.01, 0.0], [9.0, 7.0], 0.4));
        let before = upper.clone();
        assert_eq!(with_below(&mut upper, &Level::default()), 0);
        assert_eq!(upper, before);
    }

    #[test]
    fn a_wall_never_lines_up_into_another_wall() {
        // Upstairs, 20 cm façades flush outside with the ground's 40 cm walls, the south one 1 cm off; a 6 cm lining
        // against the south façade's inner face, its axis 4 cm north of the ground wall's axis: on it, it would lie
        // inside the façade.
        let mut walls = boxed(100, [-0.1, -0.09], [9.1, 7.1], 0.2);
        let lining = wall(104, [1.0, 0.04], [8.0, 0.04], 0.06);
        walls.push(lining.clone());
        let mut upper = level(walls);
        assert_eq!(with_below(&mut upper, &ground()), 3);
        assert!(
            near(upper.walls[0].start, [-0.1, -0.1]),
            "{:?}",
            upper.walls[0].start
        );
        assert_eq!(upper.walls[4], lining);
    }

    #[test]
    fn a_wall_chosen_lines_up_from_farther_its_neighbours_carried() {
        // Upstairs, 20 cm façades flush with the ground's 40 cm walls but the west one, 20 cm inside: out of the
        // storey's reach, within a chosen wall's.
        let mut upper = level(boxed(110, [0.1, -0.1], [9.1, 7.1], 0.2));
        let storey = upper.clone();
        assert_eq!(with_below(&mut upper.clone(), &ground()), 0);
        let west = upper.walls[3].id;
        assert_eq!(
            wall_with_below(&mut upper, &ground(), west),
            WallAligned::Moved(3)
        );
        // Its outer face on theirs; the south and north walls stretched to it along their axes.
        assert!(near(upper.walls[3].start, [-0.1, 7.1]) && near(upper.walls[3].end, [-0.1, -0.1]));
        assert!(near(upper.walls[0].start, [-0.1, -0.1]) && near(upper.walls[0].end, [9.1, -0.1]));
        assert!(near(upper.walls[2].end, [-0.1, 7.1]));
        // Lined up, it moves nothing again.
        assert_eq!(
            wall_with_below(&mut upper, &ground(), west),
            WallAligned::Moved(0)
        );
        // 40 cm off, nothing below within reach; the storey as it was.
        let mut far = storey.clone();
        for wall in &mut far.walls {
            for end in [&mut wall.start, &mut wall.end] {
                if (end.x - 0.1).abs() < 1e-9 {
                    end.x = 0.3;
                }
            }
        }
        let before = far.clone();
        assert_eq!(
            wall_with_below(&mut far, &ground(), west),
            WallAligned::NothingBelow
        );
        assert_eq!(far, before);
    }

    #[test]
    fn a_façade_split_in_two_lines_up_whole() {
        // Upstairs, the south façade in two pieces meeting at x = 5, 20 cm inside the ground's; the other three
        // flush. Choosing one piece lines up both, rather than turning the other about its far end.
        let mut upper = level(vec![
            wall(130, [-0.1, 0.1], [5.0, 0.1], 0.2),
            wall(131, [5.0, 0.1], [9.1, 0.1], 0.2),
            wall(132, [9.1, 0.1], [9.1, 7.1], 0.2),
            wall(133, [9.1, 7.1], [-0.1, 7.1], 0.2),
            wall(134, [-0.1, 7.1], [-0.1, 0.1], 0.2),
        ]);
        let chosen = Id::from_u128(130);
        assert_eq!(
            wall_with_below(&mut upper, &ground(), chosen),
            WallAligned::Moved(4)
        );
        assert!(near(upper.walls[0].start, [-0.1, -0.1]) && near(upper.walls[0].end, [5.0, -0.1]));
        assert!(near(upper.walls[1].start, [5.0, -0.1]) && near(upper.walls[1].end, [9.1, -0.1]));
        assert!(near(upper.walls[2].start, [9.1, -0.1]) && near(upper.walls[4].end, [-0.1, -0.1]));
    }

    #[test]
    fn a_wall_chosen_is_refused_when_a_joint_would_open() {
        // Below, a free 20 cm wall along y = -0.1; upstairs one along y = 0.1, its axis on the line below 20 cm off.
        let below = level(vec![wall(140, [0.0, -0.1], [6.0, -0.1], 0.2)]);
        let chosen = Id::from_u128(141);
        let lined = wall(141, [0.0, 0.1], [5.0, 0.1], 0.2);
        // A stub going south from its end, 8 cm long: lined up, it would turn round.
        let mut turned = level(vec![lined.clone(), wall(142, [5.0, 0.1], [5.0, 0.02], 0.2)]);
        // A wall meeting it at 10°: its end would slide more than a metre along it.
        let glancing = DVec2::from_angle(10f64.to_radians()) * 3.0;
        let mut far = level(vec![
            lined.clone(),
            Wall {
                start: lined.end,
                end: lined.end + glancing,
                ..wall(143, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
        ]);
        for upper in [&mut turned, &mut far] {
            let before = upper.clone();
            assert_eq!(wall_with_below(upper, &below, chosen), WallAligned::Refused);
            assert_eq!(*upper, before);
        }
    }

    #[test]
    fn a_wall_chosen_lines_up_on_the_nearest_wall_below() {
        // Two free walls below, along y = 0 and y = 0.25; a wall upstairs along y = 0.17, within reach of both.
        let below = level(vec![
            wall(150, [0.0, 0.0], [6.0, 0.0], 0.1),
            wall(151, [0.0, 0.25], [6.0, 0.25], 0.1),
        ]);
        let mut upper = level(vec![wall(152, [1.0, 0.17], [5.0, 0.17], 0.1)]);
        let chosen = Id::from_u128(152);
        assert_eq!(
            wall_with_below(&mut upper, &below, chosen),
            WallAligned::Moved(1)
        );
        assert!(
            near(upper.walls[0].start, [1.0, 0.25]),
            "{:?}",
            upper.walls[0].start
        );
    }

    #[test]
    fn a_thicker_wall_chosen_lines_up_on_the_outer_face() {
        // Upstairs, 50 cm walls over the ground's 40 cm, flush outside but the west one, 20 cm inside.
        let mut upper = level(boxed(160, [0.25, 0.05], [8.95, 6.95], 0.5));
        let west = upper.walls[3].id;
        assert_eq!(
            wall_with_below(&mut upper, &ground(), west),
            WallAligned::Moved(3)
        );
        // Its outer face at -0.2: the axis 25 cm inside.
        assert!(near(upper.walls[3].start, [0.05, 6.95]) && near(upper.walls[3].end, [0.05, 0.05]));
    }

    #[test]
    fn a_wall_carried_into_another_gives_up_the_line_that_carried_it() {
        // A wall with a line, `s`; a wall carried by it, `a`, joined at its end; a wall `b`, with a line of its own,
        // that `a` comes to overlap once carried: `s` gives its line up, not `b`.
        let walls = vec![
            wall(170, [0.0, 0.0], [5.0, 0.0], 0.2),
            wall(171, [5.0, 0.0], [5.0, 3.0], 0.2),
            wall(172, [6.0, -2.0], [6.0, 2.0], 0.2),
        ];
        let lines = [
            Some(super::Line::of(&walls[0])),
            None,
            Some(super::Line::of(&walls[2])),
        ];
        // `a` slid 0.9 m east, into `b`; `s` stretched with it.
        let ends = [
            [walls[0].start, DVec2::new(5.9, 0.0)],
            [DVec2::new(5.9, 0.0), DVec2::new(5.9, 3.0)],
            [walls[2].start, walls[2].end],
        ];
        let joints = super::joints(&walls);
        assert_eq!(super::intruding(&walls, &ends, &lines, &joints), vec![0]);
    }

    #[test]
    fn a_wall_chosen_never_lines_up_into_another() {
        // The lining against the south façade's inner face, as in `a_wall_never_lines_up_into_another_wall`.
        let mut walls = boxed(120, [-0.1, -0.1], [9.1, 7.1], 0.2);
        walls.push(wall(124, [1.0, 0.04], [8.0, 0.04], 0.06));
        let mut upper = level(walls);
        let before = upper.clone();
        let lining = Id::from_u128(124);
        assert_eq!(
            wall_with_below(&mut upper, &ground(), lining),
            WallAligned::Refused
        );
        assert_eq!(upper, before);
    }

    proptest! {
        /// Whatever their offsets within the reach, the box's outer faces end plumb over the ground's, and a second
        /// alignment moves nothing.
        #[test]
        fn aligned_walls_stay_aligned(
            west in -0.04f64..0.04, south in -0.04f64..0.04, east in -0.04f64..0.04, north in -0.04f64..0.04,
        ) {
            let mut upper = level(boxed(41, [-0.1 + west, -0.1 + south], [9.1 + east, 7.1 + north], 0.2));
            with_below(&mut upper, &ground());
            let corners = [[-0.1, -0.1], [9.1, -0.1], [9.1, 7.1], [-0.1, 7.1]];
            for (k, wall) in upper.walls.iter().enumerate() {
                prop_assert!(wall.start.distance(corners[k].into()) < 1e-6, "{k}: {:?}", wall.start);
            }
            prop_assert_eq!(with_below(&mut upper, &ground()), 0);
        }
    }
}
