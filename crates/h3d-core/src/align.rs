//! A storey's walls aligned with the storey below's (journal/D-009, R13, R17): LH3D's projects leave the
//! walls of one storey a centimetre or two off those they stand on, out of reach of an eye on the plan, and walls drawn
//! by hand lie a few centimetres askew. The alignment lines each one up on the wall under it, or squares it, as an edit
//! the user asks for and undoes at will:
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
//! * of two walls in line meeting at a joint on two lines, the first by identifier keeps its line (a wall squared gives
//!   its up before one lined up); the other keeps its far end, its end at the joint seated on the first's line;
//! * with the storey's command, not one wall alone, a wall that lines up on none below is squared (R17):
//!   the walls joined to each other clustered by direction (within [`SQUARE`] of each other), each cluster onto the
//!   storey below's bearing within [`SQUARE`] of its mean (the bearing carrying the most length below first), else
//!   onto its mean when two of its walls meet at a corner, else left as drawn (a bay, a wall alone at its angle); a
//!   curve drawn in pieces left out, moved whole with the place it hangs from; a wall over a wall below parallel to
//!   it. Walls meeting end to end on one direction share one line; the joints are seated once, their neighbours
//!   sliding along their own axes, and the storey lined up once more. Decided once from the storey as it is, ties by
//!   identifier: a second alignment moves nothing, which [`squared_with_below`] checks, falling back to lining up
//!   only, or to the storey as it was.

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

/// The sine under which a wall that lines up on none below is squared, turned onto a direction of its storey's frame
/// or at right angles to one (about 2°, as a wall counts parallel to one below): more than a hand leaves between two
/// taps a few centimetres askew over a few metres, less than a wall meant at an angle.
pub const SQUARE: f64 = PARALLEL;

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

/// The sine a wall of a curve turns by at least from the wall in line before it, and to the one after it, the same
/// way ([`curved`]): half a degree, more than a hand leaves between pieces drawn in line.
const BENT: f64 = 0.0087;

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
pub(crate) fn outer_sides(level: &Level) -> Vec<Option<Side>> {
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

/// Lines the walls of `level` up on those of `below`, the storey under it, and squares the others, as
/// [`squared_with_below`] does; how many walls it moved.
pub fn with_below(level: &mut Level, below: &Level) -> usize {
    squared_with_below(level, below).moved
}

/// What aligning a storey with the storey below did ([`squared_with_below`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aligned {
    /// The walls moved, those whose joints were seated included.
    pub moved: usize,
    /// Whether the walls were squared too: `false` when squared they would not have settled (aligned again, some
    /// would have moved), the walls then only lined up on those below, or left as they were when that would not
    /// settle either.
    pub squared: bool,
}

/// Lines the walls of `level` up on those of `below`, the storey under it, and squares the others, as the module
/// says, in one pass decided from the storey as it is: each wall's direction, then each run's line, then the joints
/// seated. Which face of each wall looks out is read before any moves: a few centimetres change none. A second
/// alignment would then find every wall on its direction and every run on its line, and move nothing; the pass is
/// checked so. When it would move something, the storey is lined up only and squared once more from there, as the
/// next press would; failing that, lined up only if lining up again moves nothing (`squared` false); failing that,
/// left as it was. Whichever it keeps, the next press finds it again and moves nothing.
pub fn squared_with_below(level: &mut Level, below: &Level) -> Aligned {
    let before = level.clone();
    // Squared and lined up, settled: a third pass moves nothing.
    let settled = |storey: &mut Level| {
        align(storey, below, |_| true, REACH, true);
        align(storey, below, |_| true, REACH, true);
        align(&mut storey.clone(), below, |_| true, REACH, true).moved == 0
    };
    let mut squared = settled(level);
    if !squared {
        // Lined up only, then squared once more from there, as the next press would.
        let mut lined = before.clone();
        align(&mut lined, below, |_| true, REACH, false);
        let mut again = lined.clone();
        squared = settled(&mut again);
        *level = if squared {
            again
        } else if align(&mut lined.clone(), below, |_| true, REACH, false).moved == 0 {
            lined
        } else {
            // Nothing settles: the storey as it was, which the next press finds again.
            before.clone()
        };
    }
    let moved = before
        .walls
        .iter()
        .zip(&level.walls)
        .filter(|(was, wall)| {
            was.start.distance(wall.start) > SETTLED || was.end.distance(wall.end) > SETTLED
        })
        .count();
    Aligned { moved, squared }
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
    let done = align(level, below, |id| id == wall, WALL_REACH, false);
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

/// Lines the walls of `level` that `chosen` takes up on those of `below` within `reach`, and when `square` turns the
/// others onto the storey's frame, the joints holding one seated.
fn align(
    level: &mut Level,
    below: &Level,
    chosen: impl Fn(Id) -> bool,
    reach: f64,
    square: bool,
) -> Done {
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
    let holds = if square {
        let reach = Reach {
            below,
            under: &under,
            sides: &sides,
        };
        squaring(&before, &reach, &joints, &mut lines)
    } else {
        vec![Hold::Below; before.len()]
    };
    give_up_in_line(&before, &joints, &mut lines, &holds);
    // Lines given up until every joint seats and no wall is brought into another: each round drops one at least.
    let ends = loop {
        let (mut ends, open) = placed(&before, &lines, &joints);
        hung(&before, &mut ends, &holds, &joints);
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
    // A wall whose ends would move less than a tenth of a millimetre stays as it was: lined up already. Unless a wall
    // ending at one of its joints moves: then it moves too, by however little, so that the joint stays one point.
    let mut placing: Vec<bool> = before
        .iter()
        .zip(&ends)
        .map(|(wall, [start, end])| {
            wall.start.distance(*start) > SETTLED || wall.end.distance(*end) > SETTLED
        })
        .collect();
    let mut grew = true;
    while grew {
        grew = false;
        for joint in &joints {
            if joint.ends.iter().any(|&(index, _)| placing[index]) {
                for &(index, _) in &joint.ends {
                    grew |= !std::mem::replace(&mut placing[index], true);
                }
            }
        }
    }
    let mut moved = Vec::new();
    for (index, (wall, [start, end])) in before.iter().zip(ends).enumerate() {
        if placing[index] && (wall.start != start || wall.end != end) {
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

/// The storey below and which face of each wall looks out, for [`line_below`].
struct Reach<'a> {
    /// The storey below.
    below: &'a Level,
    /// Its walls' outer faces.
    under: &'a [Option<Side>],
    /// The storey's walls' outer faces.
    sides: &'a [Option<Side>],
}

/// The bearings of the storey below: its walls' directions grouped by [`heaviest`].
fn bearings_below(below: &Level) -> Vec<DVec2> {
    let all: Vec<usize> = (0..below.walls.len()).collect();
    heaviest(&below.walls, &all)
        .into_iter()
        .map(|(seed, _)| below.walls[seed].direction())
        .collect()
}

/// `walls` among `among` grouped by direction, a direction and its right angles alike: the direction that the most
/// length lies within [`SQUARE`] of (of equal lengths, the one the most length lies exactly along, then the first wall
/// by identifier) takes those walls, and so on with the rest; no wall carries a group on to a third. Each group's seed
/// and its walls, the heaviest first. A long wall a little off square below a house carries less than the house.
fn heaviest(walls: &[Wall], among: &[usize]) -> Vec<(usize, Vec<usize>)> {
    let mut left: Vec<usize> = among
        .iter()
        .copied()
        .filter(|&index| walls[index].length().in_metres() > 0.0)
        .collect();
    let within = |a: DVec2, b: DVec2, by: f64| nearest_turn(a, b).perp_dot(b).abs() <= by;
    // Micrometres, so that a sum taken in another order, a bit apart, ties as it should.
    let weight = |left: &[usize], seed: usize, by: f64| -> f64 {
        let metres: f64 = left
            .iter()
            .filter(|&&other| within(walls[seed].direction(), walls[other].direction(), by))
            .map(|&other| walls[other].length().in_metres())
            .sum();
        (metres * 1e6).round()
    };
    let mut groups = Vec::new();
    while !left.is_empty() {
        let seed = left
            .iter()
            .copied()
            .max_by(|&a, &b| {
                weight(&left, a, SQUARE)
                    .total_cmp(&weight(&left, b, SQUARE))
                    .then(weight(&left, a, NOISE).total_cmp(&weight(&left, b, NOISE)))
                    .then(walls[b].id.cmp(&walls[a].id))
            })
            .expect("some wall is left");
        let (taken, rest): (Vec<usize>, Vec<usize>) = left
            .iter()
            .partition(|&&other| within(walls[seed].direction(), walls[other].direction(), SQUARE));
        groups.push((seed, taken));
        left = rest;
    }
    groups
}

/// `bearing`, or a right angle of it, the nearest to `direction` and pointing its way.
fn nearest_turn(bearing: DVec2, direction: DVec2) -> DVec2 {
    [bearing, bearing.perp(), -bearing, -bearing.perp()]
        .into_iter()
        .max_by(|a, b| a.dot(direction).total_cmp(&b.dot(direction)))
        .expect("four turns")
}

/// The angle of `direction` from x folded into [0°, 90°), radians: a direction and its right angles alike.
fn folded(direction: DVec2) -> f64 {
    direction
        .y
        .atan2(direction.x)
        .rem_euclid(std::f64::consts::FRAC_PI_2)
}

/// The storey's frames: its walls joined to each other (a room, a house; not rooms apart), but the pieces of a curve
/// ([`curved`]), grouped by direction, a direction and its right angles alike, two walls within [`SQUARE`] of each
/// other in one group and those within it of either. Each wall's group, by its first wall, and each group's
/// direction: the bearing below within [`SQUARE`] of the group's mean direction (weighted by the walls' lengths; the
/// heaviest bearing first, not the nearest); else, when two of its walls meet at a joint (the corners of a room), the
/// direction the most of its length lies exactly along; else none (a bay's sides, walls apart at their angles).
fn frames(
    walls: &[Wall],
    below: &Level,
    joints: &[Joint],
    curve: &[bool],
) -> (Vec<usize>, Vec<Option<DVec2>>) {
    let mut group: Vec<usize> = (0..walls.len()).collect();
    let root = |group: &[usize], mut index: usize| {
        while group[index] != index {
            index = group[index];
        }
        index
    };
    let join = |group: &mut Vec<usize>, a: usize, b: usize| {
        let (ra, rb) = (root(group, a), root(group, b));
        group[ra.max(rb)] = ra.min(rb);
    };
    // The walls joined to each other, whatever their angles: a room, a house; not two rooms apart.
    let mut joined: Vec<usize> = (0..walls.len()).collect();
    for joint in joints {
        let at: Vec<usize> = members(joint).filter(|&index| !curve[index]).collect();
        for pair in at.windows(2) {
            join(&mut joined, pair[0], pair[1]);
        }
    }
    // Within them, walls within [`SQUARE`] of each other, and those within it of either.
    let limit = SQUARE.asin();
    for a in (0..walls.len()).filter(|&index| !curve[index]) {
        for b in (a + 1..walls.len()).filter(|&index| !curve[index]) {
            let apart = (folded(walls[a].direction()) - folded(walls[b].direction())).abs();
            if root(&joined, a) == root(&joined, b)
                && apart.min(std::f64::consts::FRAC_PI_2 - apart) <= limit
                && walls[a].length().in_metres() > 0.0
                && walls[b].length().in_metres() > 0.0
            {
                join(&mut group, a, b);
            }
        }
    }
    let group: Vec<usize> = (0..walls.len()).map(|index| root(&group, index)).collect();
    let mut direction = vec![None; walls.len()];
    let bearings = bearings_below(below);
    for seed in (0..walls.len()).filter(|&index| group[index] == index && !curve[index]) {
        let members: Vec<usize> = (0..walls.len())
            .filter(|&index| group[index] == seed && walls[index].length().in_metres() > 0.0)
            .collect();
        if members.is_empty() {
            continue;
        }
        // The mean of the folded angles, as the mean of four times them round the circle.
        let sum = members
            .iter()
            .map(|&index| {
                DVec2::from_angle(4.0 * folded(walls[index].direction()))
                    * walls[index].length().in_metres()
            })
            .sum::<DVec2>();
        let mean = DVec2::from_angle(sum.y.atan2(sum.x) / 4.0);
        let below = bearings
            .iter()
            .copied()
            .find(|&b| nearest_turn(b, mean).perp_dot(mean).abs() <= SQUARE);
        let cornered = joints.iter().any(|joint| {
            members
                .iter()
                .filter(|index| self::members(joint).any(|at| at == **index))
                .count()
                >= 2
        });
        // With no bearing below, the direction carrying the most length exactly, then within [`SQUARE`], then the
        // first wall by identifier: a body drawn on the axes stays, its extension a little off turns to it.
        let own = || {
            let weight = |seed: usize, by: f64| -> f64 {
                let metres: f64 = members
                    .iter()
                    .filter(|&&other| {
                        let (a, b) = (walls[seed].direction(), walls[other].direction());
                        nearest_turn(a, b).perp_dot(b).abs() <= by
                    })
                    .map(|&other| walls[other].length().in_metres())
                    .sum();
                (metres * 1e6).round()
            };
            members
                .iter()
                .copied()
                .max_by(|&a, &b| {
                    weight(a, NOISE)
                        .total_cmp(&weight(b, NOISE))
                        .then(weight(a, SQUARE).total_cmp(&weight(b, SQUARE)))
                        .then(walls[b].id.cmp(&walls[a].id))
                })
                .map(|index| walls[index].direction())
        };
        direction[seed] = below.or_else(|| own().filter(|_| cornered));
    }
    (group, direction)
}

/// The pieces of a curve: a wall that turns the same way at both its ends, from the wall in line before it and to the
/// wall in line after it (end to end, within [`IN_LINE`]), by [`BENT`] or more at each, and the walls in line with
/// such a wall, when the run they make strays from its chord by more than [`REACH`]. Squared onto a frame, a curve
/// drawn in pieces would come out kinked; a façade a few centimetres off turns one way then the other, or strays less.
fn curved(walls: &[Wall], joints: &[Joint]) -> Vec<bool> {
    // Each wall's neighbour in line at its start and at its end, with the way it runs from there.
    let mut beside: Vec<[Option<DVec2>; 2]> = vec![[None, None]; walls.len()];
    let mut linked: Vec<Vec<usize>> = vec![Vec::new(); walls.len()];
    for joint in joints {
        let [(a, which_a), (b, which_b)] = joint.ends[..] else {
            continue;
        };
        if a == b
            || !joint.through.is_empty()
            || !in_line(walls[a].direction(), walls[b].direction())
        {
            continue;
        }
        // The way each runs away from the joint.
        let away = |index: usize, which: Which| match which {
            Which::Start => walls[index].direction(),
            Which::End => -walls[index].direction(),
        };
        if away(a, which_a).dot(away(b, which_b)) >= 0.0 {
            continue;
        }
        beside[a][usize::from(which_a == Which::End)] = Some(-away(b, which_b));
        beside[b][usize::from(which_b == Which::End)] = Some(-away(a, which_a));
        linked[a].push(b);
        linked[b].push(a);
    }
    let bent: Vec<bool> = walls
        .iter()
        .zip(&beside)
        .map(|(wall, &[before, after])| {
            let (Some(before), Some(after)) = (before, after) else {
                return false;
            };
            // `before` runs into the wall's start; `after` is the next wall's direction reversed, into its end.
            let (into, out) = (before, -after);
            let (first, second) = (
                into.perp_dot(wall.direction()),
                wall.direction().perp_dot(out),
            );
            first.abs() >= BENT && second.abs() >= BENT && first.signum() == second.signum()
        })
        .collect();
    let mut curve: Vec<bool> = (0..walls.len())
        .map(|index| bent[index] || linked[index].iter().any(|&other| bent[other]))
        .collect();
    // A run in line that strays from its chord by no more than the reach is a façade drawn unevenly: squared, it moves
    // less than a wall lined up would.
    let beside = &beside;
    let mut seen = vec![false; walls.len()];
    for first in 0..walls.len() {
        if !curve[first] || seen[first] {
            continue;
        }
        let mut run = vec![first];
        seen[first] = true;
        let mut next = 0;
        while next < run.len() {
            for &other in &linked[run[next]] {
                if !seen[other] {
                    seen[other] = true;
                    run.push(other);
                }
            }
            next += 1;
        }
        // The run's two loose ends, those joined in line to nothing; a loop has none, and stays a curve.
        let loose: Vec<DVec2> = run
            .iter()
            .flat_map(|&index| {
                [(0, walls[index].start), (1, walls[index].end)]
                    .into_iter()
                    .filter(move |&(end, _)| beside[index][end].is_none())
                    .map(|(_, at)| at)
            })
            .collect();
        if let [a, b] = loose[..]
            && a.distance(b) > 0.0
        {
            let chord = Line {
                point: a,
                direction: (b - a).normalize(),
            };
            let strays = run
                .iter()
                .flat_map(|&index| [walls[index].start, walls[index].end])
                .any(|at| chord.foot(at).distance(at) > REACH);
            if !strays {
                for &index in &run {
                    curve[index] = false;
                }
            }
        }
    }
    curve
}

/// The direction each wall of `walls` without a line in `lines` squares onto: its frame's ([`frames`]), turned to
/// point its way, when within twice [`SQUARE`] of it, or the direction of the wall below it stands over when that is
/// within [`SQUARE`] of the frame's (a storey below a little off square keeps its walls' own); with no frame, the wall
/// below's. `None` when neither, or for a piece of a curve: the wall stays as drawn.
fn targets(
    walls: &[Wall],
    below: &Level,
    joints: &[Joint],
    lines: &[Option<Line>],
    curve: &[bool],
) -> Vec<Option<DVec2>> {
    let (cluster, frame) = frames(walls, below, joints, curve);
    walls
        .iter()
        .enumerate()
        .map(|(index, wall)| {
            if lines[index].is_some() || curve[index] || wall.length().in_metres() <= 0.0 {
                return None;
            }
            let drawn = wall.direction();
            let under = direction_below(wall, below);
            match frame[cluster[index]] {
                Some(frame) => {
                    let onto = nearest_turn(frame, drawn);
                    match under {
                        Some(under) if onto.perp_dot(under).abs() <= SQUARE => Some(under),
                        _ => (onto.perp_dot(drawn).abs() <= 2.0 * SQUARE).then_some(onto),
                    }
                }
                None => under,
            }
        })
        .collect()
}

/// Gives each wall of `walls` that squares ([`targets`]) a line, which ones it gave one. Walls meeting at
/// a joint end to end, each with a line below or squared onto one direction, the same, share one line: the line of
/// the first by identifier lined up below among them; else the line they lie on already; else through their middles
/// weighted by their lengths, along the first's direction. A wall alone, one end seated by two other lines crossing
/// there and the other not, turns about that end rather than its middle, so that the corner does not turn it again
/// at the next press.
fn squaring(
    walls: &[Wall],
    reach: &Reach<'_>,
    joints: &[Joint],
    lines: &mut [Option<Line>],
) -> Vec<Hold> {
    let curve = curved(walls, joints);
    let mut own = targets(walls, reach.below, joints, lines, &curve);
    line_up_turned(walls, reach, &mut own, lines);
    follow_lined(walls, joints, &mut own, lines);
    let run = runs(walls, joints, &own, lines);
    let mut single = vec![false; walls.len()];
    for index in 0..walls.len() {
        let Some(drawn) = own[index] else {
            continue;
        };
        let mut members: Vec<usize> = (0..walls.len())
            .filter(|&other| run[other] == run[index])
            .collect();
        members.sort_by_key(|&other| walls[other].id);
        single[index] = members.len() == 1;
        let below_line = members
            .iter()
            .find_map(|&other| lines[other].filter(|_| own[other].is_none()));
        let line = below_line.unwrap_or_else(|| run_line(walls, &members, &own, drawn));
        lines[index] = Some(line);
    }
    // A wall that squares onto nothing keeps its direction: its own axis, as a line, so that a corner seated
    // elsewhere slides it along itself rather than turning it (it might come within a frame's reach at the next press).
    let holds: Vec<Hold> = (0..walls.len())
        .map(|index| {
            if own[index].is_some() {
                Hold::Squared
            } else if lines[index].is_some() {
                Hold::Below
            } else if curve[index] {
                Hold::Curve
            } else {
                if walls[index].length().in_metres() > 0.0 {
                    lines[index] = Some(Line::of(&walls[index]));
                }
                Hold::Kept
            }
        })
        .collect();
    // A wall squared alone, or kept, whose one end a corner of two other lines holds turns about that end.
    let pinned: Vec<(usize, DVec2)> = (0..walls.len())
        .filter(|&index| {
            holds[index] == Hold::Kept || (holds[index] == Hold::Squared && single[index])
        })
        .filter_map(|index| Some((index, pinned_end(walls, joints, lines, index)?)))
        .collect();
    for (index, point) in pinned {
        if let Some(line) = &mut lines[index] {
            line.point = point;
        }
    }
    holds
}

/// How a wall holds its line in [`squaring`], the strongest first: of two lines in line at a joint, the weaker gives
/// up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hold {
    /// Lined up on the wall below, or no line.
    Below,
    /// Squared onto its frame.
    Squared,
    /// Kept as drawn, along its own axis.
    Kept,
    /// A piece of a curve: no line, the curve moved whole with the one place it hangs from ([`hung`]).
    Curve,
}

/// A wall that, squared about its middle onto `own`, would come within reach of the wall below lines up on it
/// instead: its line below in `lines`, no longer squared.
fn line_up_turned(
    walls: &[Wall],
    reach: &Reach<'_>,
    own: &mut [Option<DVec2>],
    lines: &mut [Option<Line>],
) {
    for (index, wall) in walls.iter().enumerate() {
        if let Some(along) = own[index] {
            let middle = wall.start.lerp(wall.end, 0.5);
            let half = along * wall.length().in_metres() / 2.0;
            let turned = Wall {
                start: middle - half,
                end: middle + half,
                ..wall.clone()
            };
            if let Some(line) =
                line_below(&turned, reach.sides[index], reach.below, reach.under, REACH)
            {
                lines[index] = Some(line);
                own[index] = None;
            }
        }
    }
}

/// A wall squared in line, end to end, with a wall lined up below takes that wall's direction when within
/// [`SQUARE`] of its own (`own`): a façade going on past a wall below a little off square stays straight. Of several,
/// the first by identifier.
fn follow_lined(
    walls: &[Wall],
    joints: &[Joint],
    own: &mut [Option<DVec2>],
    lines: &[Option<Line>],
) {
    let away = |index: usize, which: Which| match which {
        Which::Start => walls[index].direction(),
        Which::End => -walls[index].direction(),
    };
    let (fixed, targeted) = (lines, &*own);
    let follow: Vec<Option<DVec2>> = (0..walls.len())
        .map(|index| {
            let (lines, own) = (fixed, targeted);
            let along = own[index]?;
            joints
                .iter()
                .filter_map(|joint| {
                    let &(_, which) = joint.ends.iter().find(|&&(at, _)| at == index)?;
                    Some((joint, which))
                })
                .flat_map(|(joint, which)| {
                    joint.ends.iter().filter_map(move |&(other, other_which)| {
                        let line =
                            lines[other].filter(|_| own[other].is_none() && other != index)?;
                        let parallel = line.direction * line.direction.dot(along).signum();
                        (in_line(walls[index].direction(), walls[other].direction())
                            && away(index, which).dot(away(other, other_which)) < 0.0
                            && along.perp_dot(parallel).abs() <= SQUARE)
                            .then_some((walls[other].id, parallel))
                    })
                })
                .min_by_key(|&(id, _)| id)
                .map(|(_, parallel)| parallel)
        })
        .collect();
    for (index, direction) in follow.into_iter().enumerate() {
        if direction.is_some() {
            own[index] = direction;
        }
    }
}

/// The line of a run of walls squared (`members`, by identifier, with no line below among them), `drawn` the
/// direction of the wall it is for: the line they lie on already; else the line of the longest among them square
/// already (it keeps its place); else through their middles weighted by their lengths.
fn run_line(walls: &[Wall], members: &[usize], own: &[Option<DVec2>], drawn: DVec2) -> Line {
    let first = own[members[0]].unwrap_or(drawn);
    let direction = first * first.dot(drawn).signum();
    // Square on one line already: that line, kept as it is, so that a second alignment finds it there.
    let settled = Line {
        point: walls[members[0]].start,
        direction,
    };
    let on_it = members.iter().all(|&other| {
        let wall = &walls[other];
        [wall.start, wall.end]
            .iter()
            .all(|&end| settled.foot(end).distance(end) <= NOISE)
    });
    // Else the line of the longest wall among them square already (the first by identifier): it keeps its place.
    let square = members
        .iter()
        .copied()
        .filter(|&other| walls[other].direction().perp_dot(direction).abs() <= NOISE)
        .max_by(|&a, &b| {
            let length = |index: usize| (walls[index].length().in_metres() * 1e6).round();
            length(a)
                .total_cmp(&length(b))
                .then(walls[b].id.cmp(&walls[a].id))
        })
        .map(|other| Line {
            point: walls[other].start,
            direction,
        });
    on_it.then_some(settled).or(square).unwrap_or_else(|| {
        let (sum, weight) = members
            .iter()
            .map(|&other| {
                let length = walls[other].length().in_metres();
                (
                    walls[other].start.lerp(walls[other].end, 0.5) * length,
                    length,
                )
            })
            .fold((DVec2::ZERO, 0.0), |(s, w), (p, l)| (s + p, w + l));
        Line {
            point: sum / weight,
            direction,
        }
    })
}

/// Each wall's run, named by its first wall: the walls meeting end to end at a joint, one squared at least (`own`,
/// the directions they square onto), each with a direction (squared, or its line below in `lines`), the same.
fn runs(
    walls: &[Wall],
    joints: &[Joint],
    own: &[Option<DVec2>],
    lines: &[Option<Line>],
) -> Vec<usize> {
    let direction = |index: usize| own[index].or(lines[index].map(|line| line.direction));
    let away = |index: usize, which: Which| match which {
        Which::Start => walls[index].direction(),
        Which::End => -walls[index].direction(),
    };
    let mut run: Vec<usize> = (0..walls.len()).collect();
    let root = |run: &[usize], mut index: usize| {
        while run[index] != index {
            index = run[index];
        }
        index
    };
    for joint in joints {
        for &(a, which_a) in &joint.ends {
            for &(b, which_b) in &joint.ends {
                if let (Some(da), Some(db)) = (direction(a), direction(b))
                    && a != b
                    && (own[a].is_some() || own[b].is_some())
                    && da.perp_dot(db).abs() <= NOISE
                    && away(a, which_a).dot(away(b, which_b)) < 0.0
                {
                    let (ra, rb) = (root(&run, a), root(&run, b));
                    run[ra.max(rb)] = ra.min(rb);
                }
            }
        }
    }
    (0..walls.len()).map(|index| root(&run, index)).collect()
}

/// The end of the wall `index` that two other lines of `lines` hold, crossing where its joint is seated off the
/// wall's own line; `None` when neither or both are held.
fn pinned_end(
    walls: &[Wall],
    joints: &[Joint],
    lines: &[Option<Line>],
    index: usize,
) -> Option<DVec2> {
    let line = lines[index]?;
    let held: Vec<DVec2> = joints
        .iter()
        .filter(|joint| joint.ends.iter().any(|&(at, _)| at == index))
        .filter_map(|joint| {
            let point = seat_point(walls, lines, joint)?;
            let others: Vec<Line> = members(joint)
                .filter(|&other| other != index)
                .filter_map(|other| lines[other])
                .collect();
            let crossed = others.iter().any(|a| {
                others
                    .iter()
                    .any(|b| a.crossing(*b).is_some_and(|at| at.distance(point) <= NOISE))
            });
            (crossed && line.foot(point).distance(point) > NOISE).then_some(point)
        })
        .collect();
    match held[..] {
        [point] => Some(point),
        _ => None,
    }
}

/// Two walls in line meeting at a joint on two lines, which cannot cross there: one gives its line up (the rule in
/// the module's list).
fn give_up_in_line(before: &[Wall], joints: &[Joint], lines: &mut [Option<Line>], holds: &[Hold]) {
    // Two walls in line meeting at a joint, over two walls below: one keeps its line; the other keeps its far end,
    // its end at the joint seated on the first's line. A wall kept as drawn gives its line up first, then one squared,
    // then one lined up, then the later by identifier: whatever the walls' order, and the same at the next press (a
    // length would change).
    // Every pair decided on the lines as they stand, then given up: whatever the order of a joint's ends.
    let mut given_up = Vec::new();
    for joint in joints {
        let held: Vec<usize> = joint.ends.iter().map(|&(index, _)| index).collect();
        // A wall held as drawn slides about the point where another line crosses theirs: it keeps its line.
        let crossed = |line: Line| {
            members(joint)
                .filter_map(|index| lines[index])
                .any(|other| !in_line(other.direction, line.direction))
        };
        for (k, &first) in held.iter().enumerate() {
            for &other in &held[k + 1..] {
                if let (Some(a), Some(b)) = (lines[first], lines[other])
                    && in_line(a.direction, b.direction)
                    && !a.same(b)
                    && !((holds[first] == Hold::Kept || holds[other] == Hold::Kept) && crossed(a))
                {
                    let first_kept = holds[first]
                        .cmp(&holds[other])
                        .then(before[first].id.cmp(&before[other].id))
                        .is_lt();
                    given_up.push(if first_kept { other } else { first });
                }
            }
        }
    }
    for index in given_up {
        lines[index] = None;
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

    /// The foot of the perpendicular from `at` onto it, or `at` itself when it lies on it within float noise: a wall
    /// squared onto its own axis keeps its ends to the bit.
    fn onto(self, at: DVec2) -> DVec2 {
        let foot = self.foot(at);
        if foot.distance(at) <= NOISE { at } else { foot }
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
                start: line.onto(wall.start),
                end: line.onto(wall.end),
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

/// Moves each curve, the pieces [`Hold::Curve`] joined end to end, whole by the move of the one joint it hangs from
/// (where a piece meets a wall of another kind), seated already in `ends`: its pieces keep their angles. A curve hung
/// from two places that moved apart, or from none, stays as `ends` has it.
fn hung(walls: &[Wall], ends: &mut [[DVec2; 2]], holds: &[Hold], joints: &[Joint]) {
    let curve = |index: usize| holds[index] == Hold::Curve;
    let mut piece: Vec<usize> = (0..walls.len()).collect();
    let root = |piece: &[usize], mut index: usize| {
        while piece[index] != index {
            index = piece[index];
        }
        index
    };
    for joint in joints {
        let pieces: Vec<usize> = members(joint).filter(|&index| curve(index)).collect();
        for pair in pieces.windows(2) {
            let (a, b) = (root(&piece, pair[0]), root(&piece, pair[1]));
            piece[a.max(b)] = a.min(b);
        }
    }
    let original = |index: usize, which: Which| match which {
        Which::Start => walls[index].start,
        Which::End => walls[index].end,
    };
    for first in (0..walls.len()).filter(|&index| curve(index) && root(&piece, index) == index) {
        let moves: Vec<DVec2> = joints
            .iter()
            .filter(|joint| members(joint).any(|index| !curve(index)))
            .flat_map(|joint| joint.ends.iter())
            .filter(|&&(index, _)| curve(index) && root(&piece, index) == first)
            .map(|&(index, which)| {
                ends[index][usize::from(which == Which::End)] - original(index, which)
            })
            .collect();
        let Some(&by) = moves.first() else {
            continue;
        };
        if moves.iter().any(|other| other.distance(by) > NOISE) {
            continue;
        }
        for index in (0..walls.len()).filter(|&index| curve(index) && root(&piece, index) == first)
        {
            ends[index] = [walls[index].start + by, walls[index].end + by];
        }
    }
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
    let Some((point, limit)) = seat_and_limit(walls, lines, joint) else {
        return Seat::Untouched;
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

/// Where [`seat`] puts the ends of `joint`, `None` when no wall there has a line.
fn seat_point(walls: &[Wall], lines: &[Option<Line>], joint: &Joint) -> Option<DVec2> {
    seat_and_limit(walls, lines, joint).map(|(point, _)| point)
}

/// Where [`seat`] puts the ends of `joint`, and how far an end may go there; `None` when no wall there has a line.
/// The walls taken in their identifiers' order, so that the point does not hang on the level's.
fn seat_and_limit(walls: &[Wall], lines: &[Option<Line>], joint: &Joint) -> Option<(DVec2, f64)> {
    let mut at: Vec<usize> = members(joint).collect();
    at.sort_by_key(|&index| walls[index].id);
    let with_line: Vec<Line> = at.iter().filter_map(|&index| lines[index]).collect();
    let free: Vec<Line> = at
        .iter()
        .filter(|&&index| lines[index].is_none())
        .map(|&index| Line::of(&walls[index]))
        .collect();
    let &first = with_line.first()?;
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
    Some(
        match most_square(&with_line).or_else(|| most_square(&free)) {
            Some(point) => (point, 2.0 * offset),
            None => (first.onto(joint.centre), 2.0 * REACH),
        },
    )
}

/// Whether `wall` stands over `below`, a wall of the storey under it: parallel to it within [`PARALLEL`], overlapping
/// it along their lengths by half the shorter at least, at any distance. Neither of no length.
fn over(wall: &Wall, below: &Wall) -> bool {
    let (direction, length) = (wall.direction(), wall.length().in_metres());
    let below_length = below.length().in_metres();
    if length <= 0.0
        || below_length <= 0.0
        || direction.perp_dot(below.direction()).abs() > PARALLEL
    {
        return false;
    }
    let (a, b) = (
        (below.start - wall.start).dot(direction),
        (below.end - wall.start).dot(direction),
    );
    let overlap = length.min(a.max(b)) - a.min(b).max(0.0);
    overlap >= 0.5 * length.min(below_length)
}

/// The direction of the wall of `below` that `wall` stands over ([`over`]) whose axis lies nearest its middle, within
/// [`WALL_REACH`], turned to point its way: a wall squared keeps parallel to the wall under it, which a storey below
/// a degree off square may not be to its frame. `None` when none is.
fn direction_below(wall: &Wall, below: &Level) -> Option<DVec2> {
    let middle = wall.start.lerp(wall.end, 0.5);
    below
        .walls
        .iter()
        .filter(|below| over(wall, below))
        .map(|below| {
            (
                Line::of(below),
                (middle - below.start).perp_dot(below.direction()).abs(),
            )
        })
        .filter(|&(_, off)| off <= WALL_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(line, _)| line.direction * line.direction.dot(wall.direction()).signum())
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
    let across = wall.direction().perp();
    below
        .walls
        .iter()
        .zip(under)
        .filter_map(|(below, &below_side)| {
            if !over(wall, below) {
                return None;
            }
            let below_direction = below.direction();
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
            apex: None,
            closes: None,
            roof: None,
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

    /// Whether `direction` runs along x or y, within float noise.
    fn square(direction: DVec2) -> bool {
        direction.x.abs() < 1e-9 || direction.y.abs() < 1e-9
    }

    #[test]
    fn walls_a_degree_off_square_come_out_square() {
        // Upstairs, over nothing below, a room drawn by hand: each wall about a degree off the ground's frame, the
        // south side in two pieces nearly in line. Out of the reach at their ends, none lines up on a wall below.
        let corners = [
            [20.0, 0.0],
            [22.5, 0.03],
            [25.0, 0.08],
            [25.06, 4.0],
            [20.05, 3.95],
        ];
        let walls = (0..5)
            .map(|k| wall(180 + k as u128, corners[k], corners[(k + 1) % 5], 0.2))
            .collect();
        let mut upper = level(walls);
        assert_eq!(with_below(&mut upper, &ground()), 5);
        for (k, wall) in upper.walls.iter().enumerate() {
            assert!(square(wall.direction()), "{k}: {:?}", wall.direction());
            // Still joined, each end on the next wall's start.
            let next = &upper.walls[(k + 1) % 5];
            assert!(wall.end.distance(next.start) < 1e-9, "{k}");
        }
        // The two pieces of the south side on one line.
        assert!((upper.walls[0].start.y - upper.walls[1].end.y).abs() < 1e-9);
        // Squared, nothing moves again.
        assert_eq!(with_below(&mut upper, &ground()), 0);
    }

    #[test]
    fn a_squared_wall_s_neighbours_stay_joined() {
        // Upstairs, over nothing below: a wall about a degree off the ground's frame; at its end, a wall at 60°; a
        // partition standing on its middle, square already.
        let skew = wall(190, [20.0, 0.0], [25.0, 0.08], 0.2);
        let steep = DVec2::new(0.5, 3f64.sqrt() / 2.0) * 3.0;
        let sixty = Wall {
            start: skew.end,
            end: skew.end + steep,
            ..wall(191, [0.0, 0.0], [1.0, 0.0], 0.2)
        };
        let stem = wall(192, [22.5, 2.0], [22.5, 0.04], 0.1);
        let mut upper = level(vec![skew, sixty.clone(), stem.clone()]);
        assert_eq!(with_below(&mut upper, &ground()), 2);
        let [skew, moved, still] = &upper.walls[..] else {
            unreachable!()
        };
        // Square about its middle, its end where the wall at 60° crosses its line.
        assert!(square(skew.direction()), "{:?}", skew.direction());
        assert!(near(skew.start, [20.0, 0.04]), "{:?}", skew.start);
        assert!((skew.end.y - 0.04).abs() < 1e-9, "{:?}", skew.end);
        // The wall at 60° slid along itself to stay joined, its far end kept.
        assert!(near(moved.start, skew.end.into()), "{:?}", moved.start);
        assert_eq!(moved.end, sixty.end);
        assert!(moved.direction().perp_dot(sixty.direction()).abs() < 1e-12);
        // The partition on its axis still.
        assert_eq!(*still, stem);
    }

    #[test]
    fn a_wall_squared_keeps_parallel_to_the_wall_under_it() {
        // Below, beside the ground's square box, a wall a degree off its frame; upstairs over it, 13 cm off at its
        // middle (out of reach), a wall a third of a degree off it again.
        let mut below = ground();
        let skew = wall(200, [20.0, 0.0], [25.0, 5.0 * 1f64.to_radians().tan()], 0.2);
        below.walls.push(skew.clone());
        let turn = 1.3f64.to_radians();
        let mut upper = level(vec![wall(
            201,
            [20.0, 0.12],
            [25.0, 0.12 + 5.0 * turn.tan()],
            0.2,
        )]);
        let middle = upper.walls[0].start.lerp(upper.walls[0].end, 0.5);
        assert_eq!(with_below(&mut upper, &below), 1);
        let squared = &upper.walls[0];
        assert!(squared.direction().perp_dot(skew.direction()).abs() < 1e-12);
        assert!(near(squared.start.lerp(squared.end, 0.5), middle.into()));
    }

    /// The unit direction `degrees` from x, counter-clockwise.
    fn towards(degrees: f64) -> DVec2 {
        DVec2::from_angle(degrees.to_radians())
    }

    /// Below, a long wall along x setting the frame and a wall `skew` degrees off it, from the origin to x = 10.
    fn skewed_below(skew: f64) -> Level {
        level(vec![
            wall(210, [0.0, 10.0], [20.0, 10.0], 0.2),
            Wall {
                end: towards(skew) * 10.0,
                ..wall(211, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
        ])
    }

    /// Upstairs over `skewed_below(skew)`: a 9 m wall `over` degrees from x, its middle `off` across the wall below's
    /// middle, and a 4 m wall `beyond` degrees from x going on from its end in line, over nothing.
    fn in_line_over(skew: f64, over: f64, off: f64, beyond: f64) -> [Wall; 2] {
        let middle = towards(skew) * 5.0 + towards(skew + 90.0) * off;
        let (start, end) = (middle - towards(over) * 4.5, middle + towards(over) * 4.5);
        [
            Wall {
                start,
                end,
                ..wall(212, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
            Wall {
                start: end,
                end: end + towards(beyond) * 4.0,
                ..wall(213, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
        ]
    }

    #[test]
    fn walls_in_line_squared_onto_two_directions_come_out_alike_whatever_their_order() {
        // Upstairs, a wall 1° off the wall under it, its middle 2 cm off it; going on from it in line, a wall
        // 1.5° off the frame over nothing: the first squares parallel to the wall below, the second to the frame.
        // Two directions, two lines: the longer keeps its own, the other gives it up, its end seated on the first's.
        let below = skewed_below(1.0);
        let walls = in_line_over(1.0, 2.0, 0.02, 1.5);
        let mut results = Vec::new();
        for order in [[0, 1], [1, 0]] {
            let mut upper = level(order.map(|k| walls[k].clone()).to_vec());
            assert!(with_below(&mut upper, &below) > 0);
            assert_eq!(with_below(&mut upper, &below), 0, "{order:?}");
            upper.walls.sort_by_key(|wall| wall.id);
            let [over, beyond] = &upper.walls[..] else {
                unreachable!()
            };
            assert!(over.direction().perp_dot(below.walls[1].direction()).abs() < 1e-9);
            assert!(over.end.distance(beyond.start) < 1e-9);
            results.push(upper);
        }
        for (a, b) in results[0].walls.iter().zip(&results[1].walls) {
            assert!(
                a.start.distance(b.start) < 1e-9 && a.end.distance(b.end) < 1e-9,
                "{a:?} {b:?}"
            );
        }
    }

    #[test]
    fn a_room_squares_to_the_longest_wall_below_before_a_nearer_one() {
        // Below, a long wall along x and a short one 2.5° off it: two bearings, the long one's first. Upstairs, over
        // nothing, a room whose walls lie about 1.6° off x, within 2° of both: it squares to x, the first, rather
        // than to the nearer bearing the short wall makes.
        let below = level(vec![
            wall(220, [0.0, 0.0], [20.0, 0.0], 0.2),
            Wall {
                end: DVec2::new(0.0, 5.0) + towards(2.5) * 2.0,
                ..wall(221, [0.0, 5.0], [1.0, 5.0], 0.2)
            },
        ]);
        let a = DVec2::new(40.0, 0.0);
        let b = a + towards(1.4) * 4.0;
        let c = b + towards(91.8) * 3.0;
        let d = c + towards(181.6) * 4.0;
        let mut upper = level(
            [(a, b), (b, c), (c, d), (d, a)]
                .iter()
                .enumerate()
                .map(|(k, &(start, end))| Wall {
                    start,
                    end,
                    ..wall(222 + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
                })
                .collect(),
        );
        with_below(&mut upper, &below);
        for wall in &upper.walls {
            assert!(square(wall.direction()), "{:?}", wall.direction());
        }
    }

    #[test]
    fn walls_meant_at_an_angle_stay_at_their_angle() {
        // Upstairs, over nothing below: a wall 3° off the frame, then a wall at 45°, then one at 90.8°, which
        // squares (more than 2° from the wall at 3°, so not in its cluster).
        let below = level(vec![wall(230, [0.0, 0.0], [20.0, 0.0], 0.2)]);
        let a = DVec2::new(30.0, 0.0);
        let b = a + towards(3.0) * 4.0;
        let c = b + towards(45.0) * 2.0;
        let d = c + towards(90.8) * 3.0;
        let ends = [(a, b), (b, c), (c, d)];
        let walls: Vec<Wall> = ends
            .iter()
            .enumerate()
            .map(|(k, &(start, end))| Wall {
                start,
                end,
                ..wall(231 + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
            })
            .collect();
        let mut upper = level(walls.clone());
        with_below(&mut upper, &below);
        for k in 0..2 {
            let turn = upper.walls[k].direction().perp_dot(walls[k].direction());
            assert!(turn.abs() < 1e-12, "{k}: {turn}");
        }
        assert!(square(upper.walls[2].direction()));
        assert!(upper.walls[1].end.distance(upper.walls[2].start) < 1e-9);
    }

    #[test]
    fn a_wall_squared_within_reach_then_lines_up() {
        // Upstairs over the beam, a wall 1.5° off it whose ends lie 6 and 7 cm off its axis, its middle half a
        // centimetre: squared, it comes within reach, and lines up.
        let mut upper = level(vec![wall(240, [0.5, -0.06], [5.5, 0.07], 0.2)]);
        assert_eq!(with_below(&mut upper, &beam()), 1);
        assert!(
            near(upper.walls[0].start, [0.5, 0.0]),
            "{:?}",
            upper.walls[0].start
        );
        assert!(
            near(upper.walls[0].end, [5.5, 0.0]),
            "{:?}",
            upper.walls[0].end
        );
    }

    #[test]
    fn a_wall_chosen_is_not_squared() {
        // A wall a degree off square over nothing within reach, chosen: nothing below, nothing moves.
        let mut upper = level(vec![wall(250, [20.0, 0.0], [25.0, 0.08], 0.2)]);
        let before = upper.clone();
        assert_eq!(
            wall_with_below(&mut upper, &ground(), Id::from_u128(250)),
            WallAligned::NothingBelow
        );
        assert_eq!(upper, before);
    }

    /// The walls of a grid of `columns` by `rows` rooms 4 m square, from the origin, each node moved by `off` of its
    /// index: the rows' walls first, then the columns'. Identifiers from `first`.
    fn grid(columns: usize, rows: usize, off: impl Fn(usize) -> DVec2, first: u128) -> Vec<Wall> {
        let node = |i: usize, j: usize| {
            #[expect(clippy::cast_precision_loss, reason = "a handful of rooms")]
            let at = DVec2::new(4.0 * i as f64, 4.0 * j as f64);
            at + off(i * (rows + 1) + j)
        };
        let mut ends = Vec::new();
        for j in 0..=rows {
            for i in 0..columns {
                ends.push((node(i, j), node(i + 1, j)));
            }
        }
        for i in 0..=columns {
            for j in 0..rows {
                ends.push((node(i, j), node(i, j + 1)));
            }
        }
        ends.into_iter()
            .enumerate()
            .map(|(k, (start, end))| Wall {
                start,
                end,
                ..wall(first + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
            })
            .collect()
    }

    /// A number in [-0.5, 0.5) drawn from `k` and `salt`, the same every run.
    fn noise(k: usize, salt: u64) -> f64 {
        let mut x = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt;
        x ^= x >> 31;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 29;
        #[expect(clippy::cast_precision_loss, reason = "under ten thousand")]
        let unit = (x % 10_000) as f64 / 10_000.0;
        unit - 0.5
    }

    /// `upper` aligned with `below` from its walls in a few orders (reversed, turned round): the same walls, by
    /// identifier, within float noise; and a second alignment moving nothing.
    fn aligns_alike_in_any_order(upper: &Level, below: &Level) -> Result<(), String> {
        let aligned = |walls: Vec<Wall>| {
            let mut level = level(walls);
            with_below(&mut level, below);
            let again = with_below(&mut level.clone(), below);
            level.walls.sort_by_key(|wall| wall.id);
            (level.walls, again)
        };
        let (first, again) = aligned(upper.walls.clone());
        if again != 0 {
            return Err(format!("a second alignment moved {again} walls"));
        }
        let count = upper.walls.len();
        for turn in [1, 2, 3, count / 2]
            .into_iter()
            .filter(|&turn| turn < count)
        {
            let mut walls = upper.walls.clone();
            walls.rotate_left(turn);
            if turn % 2 == 1 {
                walls.reverse();
            }
            let (other, _) = aligned(walls);
            for (a, b) in first.iter().zip(&other) {
                if a.start.distance(b.start).max(a.end.distance(b.end)) > 1e-9 {
                    return Err(format!("turned by {turn}: {a:?} against {b:?}"));
                }
            }
        }
        Ok(())
    }

    /// A storey below with one wall along x, far away.
    fn far_below() -> Level {
        level(vec![wall(300, [-100.0, -100.0], [-80.0, -100.0], 0.2)])
    }

    #[test]
    fn walls_a_little_more_than_square_s_tolerance_apart_stay_as_drawn() {
        // Over nothing below: a wall along x joined in line to one 2.6° off it, beyond the squaring's 2° but within
        // the joins' 2.9°; walls at 30° and 32.6°; a gentle curve, ten walls each 2.5° more than the last. None
        // shares a direction of the frame with another wall within 2°: each stays as drawn.
        let chain = |first: u128, angles: &[f64], length: f64| -> Level {
            let mut at = DVec2::ZERO;
            level(
                angles
                    .iter()
                    .enumerate()
                    .map(|(k, &angle)| {
                        let start = at;
                        at += towards(angle) * length;
                        Wall {
                            start,
                            end: at,
                            ..wall(first + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
                        }
                    })
                    .collect(),
            )
        };
        let curve: Vec<f64> = (0..10).map(|k| 2.5 * f64::from(k)).collect();
        for upper in [
            chain(310, &[0.0, 2.6], 5.0),
            chain(320, &[30.0, 32.6], 5.0),
            chain(330, &curve, 2.0),
        ] {
            let mut aligned = upper.clone();
            assert_eq!(with_below(&mut aligned, &far_below()), 0);
            assert_eq!(aligned, upper);
        }
    }

    #[test]
    fn a_wall_squared_from_a_corner_pinned_by_two_lines_squares_at_once() {
        // Below, an L corner at the origin and, elsewhere, a wall at 30°; upstairs, the corner 1 cm off, and from it
        // an 8 m wall at 31.9°: the corner is seated where the two walls lined up cross, and the wall at 31.9° turns
        // about it onto 30°, rather than about its middle, which the corner would turn again at each press.
        let below = level(vec![
            wall(340, [0.0, 0.0], [10.0, 0.0], 0.2),
            wall(341, [0.0, 0.0], [0.0, 10.0], 0.2),
            Wall {
                end: DVec2::new(0.0, -20.0) + towards(30.0) * 30.0,
                ..wall(342, [0.0, -20.0], [1.0, 0.0], 0.2)
            },
        ]);
        let corner = DVec2::new(0.0, 0.01);
        let mut upper = level(vec![
            Wall {
                start: corner + DVec2::new(10.0, 0.0),
                end: corner,
                ..wall(343, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
            Wall {
                start: corner,
                end: DVec2::new(0.01, 10.0),
                ..wall(344, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
            Wall {
                start: corner,
                end: corner + towards(31.9) * 8.0,
                ..wall(345, [0.0, 0.0], [1.0, 0.0], 0.2)
            },
        ]);
        assert_eq!(with_below(&mut upper, &below), 3);
        let diagonal = &upper.walls[2];
        assert!(near(diagonal.start, [0.0, 0.0]), "{:?}", diagonal.start);
        assert!(diagonal.direction().perp_dot(towards(30.0)).abs() < 1e-12);
        assert_eq!(with_below(&mut upper, &below), 0);
    }

    #[test]
    fn a_grid_a_few_centimetres_off_aligns_alike_whatever_the_walls_order() {
        // Over nothing below, four rooms by three, their nodes up to 6 cm off: a façade's pieces 1.4°, -1.6°, 0.1°
        // and 1° off, two of them more than the joins' 2.9° apart.
        let upper = level(grid(
            4,
            3,
            |k| DVec2::new(noise(k, 10), noise(k, 60)) * 0.12,
            350,
        ));
        aligns_alike_in_any_order(&upper, &far_below()).unwrap();
    }

    /// Five rooms by four, 4 m square, their nodes up to `amplitude` / 2 off by `salt`, as the reviews drew them.
    fn noisy_grid(salt: u64, amplitude: f64) -> Level {
        level(grid(
            5,
            4,
            |k| DVec2::new(noise(k, salt), noise(k, salt + 500)) * amplitude,
            100,
        ))
    }

    /// `upper` aligned twice with `below`: the second alignment moves nothing.
    fn aligns_once(mut upper: Level, below: &Level) {
        with_below(&mut upper, below);
        let first = upper.clone();
        assert_eq!(with_below(&mut upper, below), 0);
        assert_eq!(upper, first);
    }

    #[test]
    fn a_façade_that_walked_on_at_each_press_stays_put() {
        // Over nothing, rooms whose corners lie up to 10 cm off: the third review saw the east façade walk west by
        // 17 mm at each press, the rooms shrinking without end.
        aligns_once(noisy_grid(839, 0.2), &far_below());
        aligns_once(noisy_grid(839, 0.24), &far_below());
    }

    #[test]
    fn walls_that_went_round_a_cycle_of_presses_stay_put() {
        // Over the same grid square, rooms up to 10 cm off: a cycle of seven presses; 13 cm off: a second press
        // moving walls by 12 cm.
        let below = level(grid(5, 4, |_| DVec2::ZERO, 1));
        aligns_once(noisy_grid(203, 0.2), &below);
        aligns_once(noisy_grid(107, 0.26), &below);
    }

    /// The angle of `direction` from x, folded into (-45°, 45°].
    fn folded(direction: DVec2) -> f64 {
        let angle = direction.y.atan2(direction.x).to_degrees().rem_euclid(90.0);
        if angle > 45.0 { angle - 90.0 } else { angle }
    }

    #[test]
    fn a_room_turned_two_degrees_off_the_storey_below_squares_onto_one_frame() {
        // Below, a box along x elsewhere; upstairs, a room whose walls lie 1°, 1.8°, 2.3° and 0.3° off it: its
        // frame within 2° of the box's, all four square onto it, the one 2.3° off included.
        let below = level(boxed(470, [20.0, 0.0], [30.0, 8.0], 0.3));
        let a = DVec2::ZERO;
        let b = a + towards(1.0) * 4.0;
        let c = b + towards(91.8) * 4.0;
        let d = c + towards(182.3) * 3.9;
        let mut upper = level(
            [(a, b), (b, c), (c, d), (d, a)]
                .iter()
                .enumerate()
                .map(|(k, &(start, end))| Wall {
                    start,
                    end,
                    ..wall(480 + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
                })
                .collect(),
        );
        with_below(&mut upper, &below);
        for wall in &upper.walls {
            assert!(
                folded(wall.direction()).abs() < 1e-9,
                "{:?}",
                wall.direction()
            );
        }
        // Rooms turned 1.5° over the same rooms below, 2 m aside, corners up to 2.5 cm off: one frame.
        let below = level(grid(3, 2, |_| DVec2::ZERO, 1));
        let turn = |at: DVec2| {
            let centre = DVec2::new(5.0, 4.0);
            centre + towards(1.5).rotate(at - centre) + DVec2::splat(2.0)
        };
        let walls = grid(3, 2, |k| DVec2::new(noise(k, 0), noise(k, 99)) * 0.05, 100)
            .into_iter()
            .map(|wall| Wall {
                start: turn(wall.start),
                end: turn(wall.end),
                ..wall
            })
            .collect();
        let mut upper = level(walls);
        with_below(&mut upper, &below);
        for wall in &upper.walls {
            assert!(
                folded(wall.direction()).abs() < 1e-9,
                "{:?}",
                wall.direction()
            );
        }
    }

    #[test]
    fn a_curve_and_a_canted_bay_stay_as_drawn() {
        // Half a sixteen-sided room of radius 4 m, its 1.56 m pieces each up to 1.5° off their 22.5° steps, closed
        // by a wall over a straight wall below: pieces 90° apart nearly share a direction, but none meets another
        // at a corner, so none squares; the closing wall lines up, the pieces at its ends slide along themselves.
        let below = level(vec![wall(490, [-5.0, -0.02], [5.0, -0.02], 0.3)]);
        let mut points = vec![DVec2::new(4.0, 0.0)];
        for k in 0..8_u8 {
            let angle = 101.25 + 22.5 * f64::from(k) + 3.0 * noise(usize::from(k), 7);
            let last = points[points.len() - 1];
            points.push(last + towards(angle) * 1.5607);
        }
        let mut walls: Vec<Wall> = (0..8)
            .map(|k| Wall {
                start: points[k],
                end: points[k + 1],
                ..wall(500 + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
            })
            .collect();
        walls.push(Wall {
            start: points[8],
            end: points[0],
            ..wall(510, [0.0, 0.0], [1.0, 0.0], 0.2)
        });
        let mut upper = level(walls.clone());
        with_below(&mut upper, &below);
        for (drawn, aligned) in walls.iter().zip(&upper.walls).take(8) {
            let turn = drawn.direction().perp_dot(aligned.direction());
            assert!(turn.abs() < 1e-12, "{}: {turn}", drawn.id.as_u128());
        }
        // A canted bay, its sides at 44° and -46.5°, in a façade 1° off square over a corner below.
        let below = level(vec![
            wall(520, [-2.0, -0.3], [20.0, -0.3], 0.3),
            wall(521, [-2.0, -0.3], [-2.0, 8.0], 0.3),
        ]);
        let p0 = DVec2::ZERO;
        let p1 = p0 + towards(1.0) * 5.0;
        let p2 = p1 + towards(44.0) * 1.5;
        let p3 = p2 + towards(0.5) * 3.0;
        let p4 = p3 + towards(-46.5) * 1.5;
        let p5 = p4 + towards(-1.0) * 5.0;
        let ends = [
            (p0, p1),
            (p1, p2),
            (p2, p3),
            (p3, p4),
            (p4, p5),
            (p0, p0 + towards(91.0) * 6.0),
            (p5, p5 + towards(89.0) * 6.0),
        ];
        let walls: Vec<Wall> = ends
            .iter()
            .enumerate()
            .map(|(k, &(start, end))| Wall {
                start,
                end,
                ..wall(530 + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
            })
            .collect();
        let mut upper = level(walls.clone());
        with_below(&mut upper, &below);
        for k in [1, 3] {
            let turn = walls[k].direction().perp_dot(upper.walls[k].direction());
            assert!(turn.abs() < 1e-12, "{k}: {turn}");
        }
    }

    /// The walls round a box `width` by `height` about `centre`, turned `degrees`, counter-clockwise; identifiers from
    /// `first`.
    fn box_at(first: u128, centre: [f64; 2], size: [f64; 2], degrees: f64) -> Vec<Wall> {
        let at = |x: f64, y: f64| DVec2::from(centre) + towards(degrees).rotate(DVec2::new(x, y));
        let (w, h) = (size[0] / 2.0, size[1] / 2.0);
        let corners = [at(-w, -h), at(w, -h), at(w, h), at(-w, h)];
        (0..4)
            .map(|k| Wall {
                start: corners[k],
                end: corners[(k + 1) % 4],
                ..wall(first + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
            })
            .collect()
    }

    /// Walls end to end from `from`, each `length` long, at the angles `degrees`; identifiers from `first`.
    fn pieces(first: u128, from: DVec2, degrees: &[f64], length: f64) -> Vec<Wall> {
        let mut at = from;
        degrees
            .iter()
            .enumerate()
            .map(|(k, &angle)| {
                let start = at;
                at += towards(angle) * length;
                Wall {
                    start,
                    end: at,
                    ..wall(first + k as u128, [0.0, 0.0], [1.0, 0.0], 0.2)
                }
            })
            .collect()
    }

    #[test]
    fn a_long_wall_below_a_little_off_square_leaves_the_house_s_frame_to_the_house() {
        // Below, a 10 by 8 box along x and, aside, a 14 m garden wall 1.8° (or 1.2°) off it; upstairs, the box 10 cm
        // off and 0.4° turned, a room joined east of it at 0.6°: the box carries more length along x than the
        // garden wall along its own direction, so every wall upstairs squares to x.
        for garden in [1.8, 1.2] {
            let mut walls = boxed(540, [0.0, 0.0], [10.0, 8.0], 0.3);
            walls.push(Wall {
                end: DVec2::new(-2.0, -6.0) + towards(garden) * 14.0,
                ..wall(544, [-2.0, -6.0], [-1.0, -6.0], 0.2)
            });
            let below = level(walls);
            let mut walls = box_at(550, [5.1, 4.1], [10.0, 8.0], 0.4);
            let (corner, other) = (walls[1].start, walls[1].end);
            let east = towards(0.6) * 5.0;
            walls.push(Wall {
                start: corner,
                end: corner + east,
                ..wall(554, [0.0, 0.0], [1.0, 0.0], 0.2)
            });
            walls.push(Wall {
                start: corner + east,
                end: other + east,
                ..wall(555, [0.0, 0.0], [1.0, 0.0], 0.2)
            });
            walls.push(Wall {
                start: other + east,
                end: other,
                ..wall(556, [0.0, 0.0], [1.0, 0.0], 0.2)
            });
            let mut upper = level(walls);
            assert!(super::squared_with_below(&mut upper, &below).squared);
            for wall in &upper.walls {
                assert!(
                    folded(wall.direction()).abs() < 1e-9,
                    "{garden}: {:?}",
                    wall.direction()
                );
            }
        }
    }

    #[test]
    fn boxes_a_little_apart_in_angle_turn_by_less_than_squaring_s_tolerance() {
        // Over nothing, seven square boxes apart, turned 0°, 1.5°, … 9°: a wall within 2° of another does not
        // carry it on to a third, so none turns by more than 2°.
        let walls: Vec<Wall> = (0..7_u8)
            .flat_map(|k| {
                box_at(
                    560 + 10 * u128::from(k),
                    [6.0 * f64::from(k), 0.0],
                    [4.0, 4.0],
                    1.5 * f64::from(k),
                )
            })
            .collect();
        let mut upper = level(walls.clone());
        with_below(&mut upper, &Level::default());
        for (drawn, aligned) in walls.iter().zip(&upper.walls) {
            let turn = drawn.direction().perp_dot(aligned.direction()).abs();
            assert!(
                turn <= super::SQUARE + 1e-12,
                "{}: {turn}",
                drawn.id.as_u128()
            );
        }
    }

    #[test]
    fn curves_turning_two_degrees_or_less_a_piece_stay_as_drawn() {
        // Over nothing, open curves of twelve 1.5 m pieces, each turning 0.8°, 1.5° or 1.9° from the last.
        for step in [0.8, 1.5, 1.9] {
            let angles: Vec<f64> = (0..12).map(|k| step * f64::from(k)).collect();
            let upper = level(pieces(630, DVec2::ZERO, &angles, 1.5));
            let mut aligned = upper.clone();
            assert_eq!(with_below(&mut aligned, &Level::default()), 0, "{step}");
            assert_eq!(aligned, upper);
        }
        // A curve hung from the corner of rooms 2 cm off: the rooms square, the curve keeps its pieces' angles.
        for step in [0.8, 1.9] {
            let mut walls = grid(5, 4, |k| DVec2::new(noise(k, 0), noise(k, 500)) * 0.04, 100);
            let angles: Vec<f64> = (0..10).map(|k| -step * (f64::from(k) + 0.5)).collect();
            let curve = pieces(650, walls[4].end, &angles, 1.5);
            walls.extend(curve.iter().cloned());
            let mut upper = level(walls);
            assert!(
                super::squared_with_below(&mut upper, &far_below()).squared,
                "{step}"
            );
            for wall in &upper.walls[..49] {
                assert!(
                    folded(wall.direction()).abs() < 1e-9,
                    "{step}: {:?}",
                    wall.direction()
                );
            }
            for (drawn, aligned) in curve.iter().zip(&upper.walls[49..]) {
                let turn = drawn.direction().perp_dot(aligned.direction());
                assert!(turn.abs() < 1e-12, "{step}: {turn}");
            }
        }
    }

    #[test]
    fn a_storey_fallen_back_to_lining_up_is_settled() {
        // Over the same rooms square, rooms whose corners lie up to 20 cm off: the squaring does not settle and falls
        // back to lining up; the next press would have squared them; now the first does, and the next moves nothing.
        let below = level(grid(5, 4, |_| DVec2::ZERO, 1));
        for salt in [188, 607, 919] {
            aligns_once(noisy_grid(salt, 0.4), &below);
        }
    }

    /// Walls round the points `corners`, closed; identifiers from `first`.
    fn ring(first: u128, corners: &[DVec2], thickness: f64) -> Vec<Wall> {
        (0..corners.len())
            .map(|k| Wall {
                start: corners[k],
                end: corners[(k + 1) % corners.len()],
                ..wall(first + k as u128, [0.0, 0.0], [1.0, 0.0], thickness)
            })
            .collect()
    }

    #[test]
    fn a_façade_going_on_past_a_skewed_wall_below_stays_straight() {
        // Below, a box whose south wall lies 0.8° off square (a storey imported so); upstairs, the south façade drawn
        // over it, 2 cm off, going on 3 m past its end over nothing, straight or 0.3° either way: it lines up whole.
        let east = towards(0.8) * 10.0;
        let below = level(ring(
            700,
            &[
                DVec2::ZERO,
                east,
                DVec2::new(east.x, 8.0),
                DVec2::new(0.0, 8.0),
            ],
            0.3,
        ));
        for beyond in [0.0, 0.3, -0.3] {
            let p0 = DVec2::new(0.0, 0.02);
            let p1 = p0 + towards(0.8) * 10.0;
            let p2 = p1 + towards(0.8 + beyond) * 3.0;
            let mut upper = level(ring(
                710,
                &[p0, p1, p2, DVec2::new(p2.x, 8.0), DVec2::new(0.0, 8.0)],
                0.3,
            ));
            with_below(&mut upper, &below);
            for piece in &upper.walls[..2] {
                let turn = piece.direction().perp_dot(below.walls[0].direction());
                assert!(turn.abs() < 1e-9, "{beyond}: {turn}");
            }
        }
    }

    /// A house 8 m deep over `south`, the façade's corners, its east and west walls 0.4° and 0.3° off square.
    fn house(first: u128, south: &[DVec2]) -> Vec<Wall> {
        let last = south[south.len() - 1];
        let mut corners = south.to_vec();
        corners.push(last + towards(90.4) * 8.0);
        corners.push(south[0] + towards(89.7) * 8.0);
        ring(first, &corners, 0.2)
    }

    #[test]
    fn a_façade_drawn_a_little_unevenly_squares_as_a_straight_one() {
        // Over nothing but a wall along x far away, a house whose south façade is three 4 m pieces at -0.4°, 0.2° and
        // 0.8° (or 0°, 0.5° and 1°): turning one way, but within 5 cm of its chord, a façade drawn unevenly, not a
        // curve. It squares.
        for angles in [[-0.4, 0.2, 0.8], [0.0, 0.5, 1.0]] {
            let mut south = vec![DVec2::ZERO];
            for angle in angles {
                let last = south[south.len() - 1];
                south.push(last + towards(angle) * 4.0);
            }
            let mut upper = level(house(720, &south));
            assert!(super::squared_with_below(&mut upper, &far_below()).squared);
            for wall in &upper.walls {
                assert!(
                    folded(wall.direction()).abs() < 1e-9,
                    "{angles:?}: {:?}",
                    wall.direction()
                );
            }
        }
    }

    #[test]
    fn a_body_drawn_on_the_axes_stays_and_its_extension_turns() {
        // Over nothing, a 10 by 8 box along x, and an extension east of it sharing its east wall, 1.5° off: the box
        // carries the most length along its direction; it stays, the extension squares to it.
        let corners = [
            DVec2::ZERO,
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 8.0),
            DVec2::new(0.0, 8.0),
        ];
        let mut walls = ring(730, &corners, 0.2);
        let b1 = corners[1] + towards(1.5) * 6.0;
        let b2 = b1 + towards(91.5) * 8.0;
        walls.push(Wall {
            start: corners[1],
            end: b1,
            ..wall(740, [0.0, 0.0], [1.0, 0.0], 0.2)
        });
        walls.push(Wall {
            start: b1,
            end: b2,
            ..wall(741, [0.0, 0.0], [1.0, 0.0], 0.2)
        });
        walls.push(Wall {
            start: b2,
            end: corners[2],
            ..wall(742, [0.0, 0.0], [1.0, 0.0], 0.2)
        });
        let mut upper = level(walls.clone());
        with_below(&mut upper, &Level::default());
        assert_eq!(upper.walls[..4], walls[..4]);
        for wall in &upper.walls[4..] {
            assert!(
                folded(wall.direction()).abs() < 1e-9,
                "{:?}",
                wall.direction()
            );
        }
    }

    proptest! {
        /// A grid of rooms whose nodes lie up to 15 cm off, over the same grid square below or over nothing, with a
        /// wall a little off 45° from a corner: aligned alike whatever the walls' order, and aligned once.
        #[test]
        fn near_square_grids_align_alike_whatever_their_order_and_once(
            salt in 0u64..1_000_000, amplitude in 0.02f64..0.3, over_grid in proptest::bool::ANY,
            diagonal in -3.0f64..3.0,
        ) {
            let below = if over_grid {
                let mut walls = grid(3, 2, |_| DVec2::ZERO, 400);
                walls.push(Wall {
                    end: DVec2::new(30.0, 8.0) + towards(45.0) * 6.0,
                    ..wall(420, [30.0, 8.0], [31.0, 8.0], 0.2)
                });
                level(walls)
            } else {
                far_below()
            };
            let mut walls = grid(3, 2, |k| DVec2::new(noise(k, salt), noise(k, salt + 999)) * amplitude, 430);
            let corner = walls[6].start;
            walls.push(Wall {
                start: corner,
                end: corner + towards(45.0 + diagonal) * 6.0,
                ..wall(460, [0.0, 0.0], [1.0, 0.0], 0.2)
            });
            let result = aligns_alike_in_any_order(&level(walls), &below);
            prop_assert!(result.is_ok(), "{:?}", result);
        }

        /// A wall over a skewed wall below and a wall going on from it in line over nothing, each a little off:
        /// aligned, they stay joined, and a second alignment moves nothing.
        #[test]
        fn a_wall_in_line_with_one_over_a_skewed_wall_aligns_once(
            skew in 0.3f64..1.5, over in -1.5f64..1.5, off in -0.04f64..0.04, beyond in -1.5f64..1.5,
        ) {
            let below = skewed_below(skew);
            let mut upper = level(in_line_over(skew, skew + over, off, beyond).to_vec());
            with_below(&mut upper, &below);
            prop_assert!(upper.walls[0].end.distance(upper.walls[1].start) < 1e-9);
            prop_assert_eq!(with_below(&mut upper, &below), 0);
        }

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
