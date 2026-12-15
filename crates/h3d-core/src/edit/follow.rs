//! Rooms, slab openings and floor slabs following the walls an edit moved (journal/D-009, R20); measurements' ends
//! bound to a wall following it (R40).
//!
//! An edge of an outline that lay on a wall's face or axis before the edit lies on it after, moved and turned with
//! it; an edge along several walls in line is cut where one gives way to the next, when they no longer share a line.
//! A corner where such an edge meets its neighbour is found again where their lines cross; edges on no wall keep
//! their lines, their ends sliding along them. An outline that would cross itself or turn over stays as drawn.

use glam::DVec2;

use super::{Edit, Snapshot};
use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{Level, Project, Wall};
use crate::plan::joins::{self, Which};

/// How near a wall's face or axis both ends of an edge lie, and by how much at least the edge overlaps the wall
/// along it, for the edge to lie on that line, in metres: above the float noise and the millimetres a fill or an
/// import leaves, below half the thinnest wall's thickness, so that a face is not taken for the axis.
const ON: f64 = 0.01;

/// The sine under which two lines are parallel (1°): where they cross, if anywhere, is too far off to be a corner.
const PARALLEL: f64 = 0.017_452_406_437_283_51;

/// How far a corner may slide along an edge on no wall, as a multiple of how far the wall it meets moved there: the
/// edge meeting the wall's line at under about 6° is turned onto it rather than slid far along itself.
const SLIDE: f64 = 10.0;

/// A line moved by less than this, in metres or as a sine, has not moved: the float noise of a wall lengthened
/// along itself.
const SAME: f64 = 1e-12;

/// A line in plan: a point on it and its unit direction.
#[derive(Debug, Clone, Copy)]
struct Line {
    origin: DVec2,
    along: DVec2,
}

impl Line {
    /// The line through `from` and `to`; `None` when they are one point.
    fn through(from: DVec2, to: DVec2) -> Option<Self> {
        let along = (to - from).try_normalize()?;
        Some(Self {
            origin: from,
            along,
        })
    }

    /// The line of the face of `wall` on its left (`side` 1), its axis (0) or the face on its right (-1); `None`
    /// for a wall of no length.
    fn of(wall: &Wall, side: f64) -> Option<Self> {
        let along = (wall.end - wall.start).try_normalize()?;
        Some(Self {
            origin: wall.start + along.perp() * side * wall.thickness.in_metres() / 2.0,
            along,
        })
    }

    fn distance(&self, point: DVec2) -> f64 {
        self.along.perp_dot(point - self.origin).abs()
    }

    /// How far along the line `point` lies from its origin.
    fn at(&self, point: DVec2) -> f64 {
        self.along.dot(point - self.origin)
    }

    fn project(&self, point: DVec2) -> DVec2 {
        self.origin + self.along * self.at(point)
    }

    /// Where the two lines cross; `None` when they are parallel.
    fn crossing(&self, other: &Self) -> Option<DVec2> {
        let sine = self.along.perp_dot(other.along);
        (sine.abs() >= PARALLEL).then(|| {
            self.origin + self.along * ((other.origin - self.origin).perp_dot(other.along) / sine)
        })
    }

    fn same(&self, other: &Self) -> bool {
        self.along.perp_dot(other.along).abs() < SAME && self.distance(other.origin) < SAME
    }
}

/// A wall's face or axis an edge may lie on: where it was, and where it went when the edit moved it.
#[derive(Debug, Clone, Copy)]
struct Bound {
    wall: Id,
    /// Of two lines an edge lies on, the higher rank's holds it: the storey below's walls, on which a floor slab
    /// rests, before the storey's own, when they moved themselves.
    rank: u8,
    before: Line,
    /// The wall's axis along `before`, from 0 to its length.
    length: f64,
    /// How far past its axis's start and its end its faces reach: half its thickness at an end joined to another
    /// wall, where the faces meet the other's at a corner; none at a free end, where they stop square.
    reach: (f64, f64),
    /// Where it went; `None` when it stayed, or the wall went.
    after: Option<Line>,
}

impl Bound {
    /// The line where it is now.
    fn now(&self) -> Line {
        self.after.unwrap_or(self.before)
    }
}

/// The faces and axes of the walls `before`, each with where it went among the walls `after` (by identifier). A wall
/// merged into another (`merged`: it, then the one it went into) goes onto that one's lines, the same side facing the
/// same way.
fn bounds(before: &[Wall], after: &[Wall], rank: u8, merged: Option<(Id, Id)>) -> Vec<Bound> {
    // Which ends meet another wall: an end at a node with others, or standing on a wall.
    let mut joined = vec![(false, false); before.len()];
    for joint in joins::joints(before) {
        if joint.ends.len() > 1 || !joint.through.is_empty() {
            for &(index, which) in &joint.ends {
                match which {
                    Which::Start => joined[index].0 = true,
                    Which::End => joined[index].1 = true,
                }
            }
        }
    }
    let mut bounds = Vec::new();
    for (wall, (at_start, at_end)) in before.iter().zip(joined) {
        let into = merged
            .filter(|&(other, _)| other == wall.id)
            .map_or(wall.id, |(_, keep)| keep);
        let now = after.iter().find(|w| w.id == into);
        // Of a wall merged into one running the other way, the left face goes onto its right.
        let turned = now.is_some_and(|now| (now.end - now.start).dot(wall.end - wall.start) < 0.0);
        let half = wall.thickness.in_metres() / 2.0;
        for side in [-1.0, 0.0, 1.0] {
            let Some(line) = Line::of(wall, side) else {
                continue;
            };
            let moved = now
                .filter(|now| *now != wall)
                .and_then(|now| Line::of(now, if turned { -side } else { side }))
                .filter(|moved| !moved.same(&line));
            bounds.push(Bound {
                wall: wall.id,
                rank,
                before: line,
                length: wall.length().in_metres(),
                reach: (
                    if at_start { half } else { 0.0 },
                    if at_end { half } else { 0.0 },
                ),
                after: moved,
            });
        }
    }
    bounds
}

/// A stretch of an outline's edge, as it was, and the line it goes onto when the wall it lies on moved.
#[derive(Debug, Clone, Copy)]
struct Piece {
    from: DVec2,
    to: DVec2,
    line: Option<Line>,
}

/// The pieces of the edge from `from` to `to`, by the walls in `bounds` it lies on: one per run of walls whose lines
/// are one now, a piece lying on no wall going with its neighbour.
fn pieces(from: DVec2, to: DVec2, bounds: &[Bound], into: &mut Vec<Piece>) {
    let whole = Piece {
        from,
        to,
        line: None,
    };
    let Some(edge) = Line::through(from, to).filter(|_| from.distance(to) >= ON) else {
        into.push(whole);
        return;
    };
    let length = from.distance(to);
    // The walls it lies on, each with the stretch of the edge along its axis.
    let mut on: Vec<(&Bound, f64, f64)> = bounds
        .iter()
        .filter(|b| b.before.distance(from) <= ON && b.before.distance(to) <= ON)
        .filter_map(|b| {
            let (a, z) = (b.before.at(from), b.before.at(to));
            let overlap = a.max(z).min(b.length + b.reach.1) - a.min(z).max(-b.reach.0);
            (overlap >= ON).then(|| {
                let (start, end) = (b.before.origin, b.before.origin + b.before.along * b.length);
                let (u, v) = (edge.at(start), edge.at(end));
                (b, u.min(v).max(0.0), u.max(v).min(length))
            })
        })
        .collect();
    // A wall below holds an edge only when it moved itself; else the storey's own wall that moved carries it.
    on.retain(|(b, ..)| b.rank == 0 || b.after.is_some());
    let top = on.iter().map(|(b, ..)| b.rank).max();
    on.retain(|(b, ..)| Some(b.rank) == top);
    if on.iter().all(|(b, ..)| b.after.is_none()) {
        into.push(whole);
        return;
    }
    // The edge cut where the wall holding it changes: of the walls over a stretch, the one along the most of the
    // edge, then the first by identifier.
    let mut cuts: Vec<f64> = on
        .iter()
        .flat_map(|&(_, u, v)| [u, v])
        .filter(|&u| u > 0.0 && u < length)
        .chain([0.0, length])
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut held: Vec<(f64, f64, Option<&Bound>)> = cuts
        .windows(2)
        .map(|pair| {
            let middle = f64::midpoint(pair[0], pair[1]);
            let holder = on
                .iter()
                .filter(|&&(_, u, v)| u <= middle && middle <= v)
                .max_by(|x, y| {
                    (x.2 - x.1)
                        .total_cmp(&(y.2 - y.1))
                        .then(y.0.wall.cmp(&x.0.wall))
                })
                .map(|&(b, ..)| b);
            (pair[0], pair[1], holder)
        })
        .collect();
    // A stretch on no wall's axis (past a wall's end, along its face's reach) goes with the stretch before it, or the
    // one after; an edge along no axis at all, with the wall it overlaps most.
    let first = held.iter().find_map(|&(.., holder)| holder).or_else(|| {
        on.iter()
            .max_by(|x, y| (x.2 - x.1).total_cmp(&(y.2 - y.1)))
            .map(|&(b, ..)| b)
    });
    let mut last = first;
    for stretch in &mut held {
        match stretch.2 {
            Some(holder) => last = Some(holder),
            None => stretch.2 = last,
        }
    }
    // Stretches whose walls lie on one line now make one piece.
    let mut runs: Vec<(f64, f64, &Bound)> = Vec::new();
    for (u, v, holder) in held {
        let Some(holder) = holder else { continue };
        match runs.last_mut() {
            Some(run) if run.2.now().same(&holder.now()) => run.1 = v,
            _ => runs.push((u, v, holder)),
        }
    }
    let count = runs.len();
    for (index, (u, v, holder)) in runs.into_iter().enumerate() {
        into.push(Piece {
            from: if index == 0 {
                from
            } else {
                from + edge.along * u
            },
            to: if index + 1 == count {
                to
            } else {
                from + edge.along * v
            },
            line: holder.after,
        });
    }
}

/// What became of an outline.
#[derive(Debug)]
enum Followed {
    /// None of its edges lay on a wall that moved.
    Still,
    /// Its edges moved with their walls: its new outline.
    Moved(Polygon),
    /// Moved, it would cross itself or turn over: left as drawn.
    Kept,
}

/// The outline `outline` becomes, its edges on the lines `bounds` it lay on moved with them.
fn followed(outline: &Polygon, bounds: &[Bound]) -> Followed {
    let mut all = Vec::new();
    for (from, to) in outline.edges() {
        pieces(from, to, bounds, &mut all);
    }
    if all.iter().all(|piece| piece.line.is_none()) {
        return Followed::Still;
    }
    let count = all.len();
    let mut points = Vec::with_capacity(count);
    for index in 0..count {
        let (before, after) = (all[(index + count - 1) % count], all[index]);
        let corner = after.from;
        if before.line.is_none() && after.line.is_none() {
            points.push(corner);
            continue;
        }
        // A piece on no wall keeps its line, unless too short to tell its direction.
        let line = |piece: Piece| {
            piece.line.or_else(|| {
                Line::through(piece.from, piece.to).filter(|_| piece.from.distance(piece.to) >= ON)
            })
        };
        let (first, second) = (line(before), line(after));
        let moved = before.line.or(after.line).expect("one of them moved");
        let crossing = first.zip(second).and_then(|(first, second)| {
            first.crossing(&second).filter(|crossing| {
                // Met by an edge on no wall nearly in line, a corner would slide far along that edge: put on the
                // wall's line instead, the edge turning a little.
                (before.line.is_some() && after.line.is_some())
                    || crossing.distance(corner) <= SLIDE * moved.distance(corner) + SAME
            })
        });
        match (crossing, first, second) {
            (Some(crossing), ..) => points.push(crossing),
            (None, Some(first), Some(second))
                if first.along.perp_dot(second.along).abs() < PARALLEL =>
            {
                // Parallel: on both, a step between them when they lie apart.
                points.push(first.project(corner));
                points.push(second.project(corner));
            }
            _ => points.push(moved.project(corner)),
        }
    }
    let new = Polygon::new(points);
    if new.is_simple() && new.signed_area() * outline.signed_area() > 0.0 {
        Followed::Moved(new)
    } else {
        Followed::Kept
    }
}

/// The outlines left as drawn, by kind, for the edit's name.
#[derive(Debug, Default)]
struct Left {
    rooms: usize,
    holes: usize,
    floor: bool,
}

impl Left {
    /// Puts `outline` where `bounds` take it, unless it would cross itself or turn over: counted then.
    fn follow(outline: &mut Polygon, bounds: &[Bound]) -> bool {
        match followed(outline, bounds) {
            Followed::Still => false,
            Followed::Moved(moved) => {
                *outline = moved;
                false
            }
            Followed::Kept => true,
        }
    }

    /// What `name` says when outlines were left as drawn: "move a wall; 1 room left as drawn".
    fn named(&self, name: String) -> String {
        let plural =
            |count: usize, one: &str| format!("{count} {one}{}", if count == 1 { "" } else { "s" });
        let mut left = Vec::new();
        if self.rooms > 0 {
            left.push(plural(self.rooms, "room"));
        }
        if self.holes > 0 {
            left.push(plural(self.holes, "slab opening"));
        }
        if self.floor {
            left.push("the floor slab".to_owned());
        }
        if left.is_empty() {
            name
        } else {
            format!("{name}; {} left as drawn", left.join(", "))
        }
    }
}

/// How near a wall's face a measurement's end lies, metres, to stay on that face when the wall's thickness changes.
const ON_ITS_FACE: f64 = 0.01;

/// Moves the ends of `level`'s measurements bound to a wall with that wall, `walls` the level's walls before the edit
/// (journal/D-005's bindings, D-009): each end anchored to the end of the wall's axis nearer it, kept where it stood
/// from that end, metres along the wall and across it (on the wall's face, on that face whatever its thickness now);
/// a wall turned end for end anchoring it to the same end and side; its height as it was. So an end at a corner of the
/// wall's footprint (where LH3D binds one) stays when the other end moves, and goes with its own. An end bound to a
/// wall the edit did not move, or that is no more, or new (a split's half), stays; so do free ends and those bound to
/// other kinds. Nothing follows a cut, a merge or the cleanup (`edit`), which cut and join walls where they lie, moving
/// none as a gesture; LH3D's index of the wall's point is not read (`docs/lh3d-format.md`).
fn measurements(walls: &[Wall], level: &mut Level, edit: &Edit) {
    if matches!(
        edit,
        Edit::SplitWall { .. } | Edit::MergeWalls { .. } | Edit::CleanUpWalls { .. }
    ) {
        return;
    }
    let now: Vec<Wall> = level.walls.clone();
    for measurement in &mut level.measurements {
        let ends = [&mut measurement.start, &mut measurement.end];
        for (end, binding) in ends.into_iter().zip(measurement.bindings) {
            let Some(binding) = binding else {
                continue;
            };
            let (Some(was), Some(is)) = (
                walls.iter().find(|wall| wall.id == binding.element),
                now.iter().find(|wall| wall.id == binding.element),
            ) else {
                continue;
            };
            if was == is || was.length().in_metres() <= 0.0 || is.length().in_metres() <= 0.0 {
                continue;
            }
            *end = end_followed(end.truncate(), was, is).extend(end.z);
        }
    }
}

/// Where `point`, placed by `was`, goes with the wall now `is` (see [`measurements`]).
fn end_followed(point: DVec2, was: &Wall, is: &Wall) -> DVec2 {
    let (along, across) = (was.direction(), was.direction().perp());
    // The nearer end of its axis, and where the point stood from it, along and across.
    let at_start = (point - was.start).dot(along) <= was.length().in_metres() / 2.0;
    let from = point - if at_start { was.start } else { was.end };
    let ahead = from.dot(along);
    let mut aside = from.dot(across);
    if (aside.abs() - was.thickness.in_metres() / 2.0).abs() <= ON_ITS_FACE {
        aside = aside.signum() * is.thickness.in_metres() / 2.0;
    }
    // A wall turned end for end: its start where its end was, its left its right.
    let reversed = is.direction().dot(along) < 0.0;
    let (start, end, sign) = if reversed {
        (is.end, is.start, -1.0)
    } else {
        (is.start, is.end, 1.0)
    };
    let base = if at_start { start } else { end };
    base + is.direction() * (ahead * sign) + is.direction().perp() * (aside * sign)
}

/// Moves the rooms, slab openings and floor slabs of the levels `before` holds (as they were before `edit`) with the
/// walls the edit moved there, and returns `name`, the edit's, saying which it left as drawn, as they would have
/// crossed themselves or turned over. Rooms follow their storey's walls; a storey's floor slab and its openings
/// follow them too, and the storey below's walls, on which they rest, when those moved (the cleanup). The ends of the
/// measurements bound to a wall go with it first ([`measurements`]).
pub(super) fn follow(
    project: &mut Project,
    before: &[Snapshot],
    edit: &Edit,
    name: String,
) -> String {
    let merged = match edit {
        Edit::MergeWalls { keep, other, .. } => Some((*other, *keep)),
        _ => None,
    };
    let mut left = Left::default();
    for snapshot in before {
        match snapshot {
            Snapshot::Site(level) => {
                measurements(&level.walls, &mut project.site, edit);
                let own = bounds(&level.walls, &project.site.walls, 0, merged);
                if own.iter().all(|b| b.after.is_none()) {
                    continue;
                }
                for room in &mut project.site.rooms {
                    left.rooms += usize::from(Left::follow(&mut room.outline, &own));
                }
                for hole in &mut project.site.slab_openings {
                    left.holes += usize::from(Left::follow(&mut hole.outline, &own));
                }
            }
            Snapshot::Storey(storey) => {
                let Some(index) = project.storeys.iter().position(|s| s.id == storey.id) else {
                    continue;
                };
                measurements(&storey.level.walls, &mut project.storeys[index].level, edit);
                let own = bounds(
                    &storey.level.walls,
                    &project.storeys[index].level.walls,
                    0,
                    merged,
                );
                let mut slab = own.clone();
                if let Some(below) = index.checked_sub(1).map(|i| &project.storeys[i]) {
                    // The storey below as it was too, when the edit changed it as well (the cleanup).
                    let was = before
                        .iter()
                        .find_map(|s| match s {
                            Snapshot::Storey(s) if s.id == below.id => Some(&s.level.walls),
                            _ => None,
                        })
                        .unwrap_or(&below.level.walls);
                    slab.extend(bounds(was, &below.level.walls, 1, merged));
                }
                if slab.iter().all(|b| b.after.is_none()) {
                    continue;
                }
                let storey = &mut project.storeys[index];
                for room in &mut storey.level.rooms {
                    left.rooms += usize::from(Left::follow(&mut room.outline, &own));
                }
                for hole in &mut storey.level.slab_openings {
                    left.holes += usize::from(Left::follow(&mut hole.outline, &slab));
                }
                if let Some(floor) = &mut storey.floor {
                    left.floor |= Left::follow(&mut floor.outline, &slab);
                }
            }
            // An edit of the storeys themselves (lot 9i) moves no wall in the plan: nothing has to follow.
            Snapshot::Storeys(_) | Snapshot::Layers(_) => {}
        }
    }
    left.named(name)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use proptest::prelude::*;

    use crate::edit::tests::ground;
    use crate::edit::{AxisEnd, Edit, Element, History, LevelRef};
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{Level, Project, Room, Storey, Wall};
    use crate::sample;
    use crate::units::Length;

    /// The line of the face of `wall` on its left (`side` 1), its axis (0) or its right (-1): a point and the
    /// direction.
    fn face(wall: &Wall, side: f64) -> (DVec2, DVec2) {
        let along = wall.direction();
        (
            wall.start + along.perp() * side * wall.thickness.in_metres() / 2.0,
            along,
        )
    }

    fn distance(point: DVec2, (origin, along): (DVec2, DVec2)) -> f64 {
        along.perp_dot(point - origin).abs()
    }

    fn crossing((a, u): (DVec2, DVec2), (b, v): (DVec2, DVec2)) -> DVec2 {
        a + u * ((b - a).perp_dot(v) / u.perp_dot(v))
    }

    /// The outline the faces of `walls` on one side enclose, `walls` running round it end to end: each corner where
    /// a wall's face meets the face of the wall before it.
    fn enclosed(walls: &[Wall], side: f64) -> Polygon {
        let n = walls.len();
        Polygon::new(
            (0..n)
                .map(|i| crossing(face(&walls[(i + n - 1) % n], side), face(&walls[i], side)))
                .collect(),
        )
    }

    /// Whether every edge of `outline`, the `i`-th from its `i`-th corner, lies on the face of `walls[i]` on `side`.
    fn on_faces(outline: &Polygon, walls: &[Wall], side: f64) -> bool {
        outline.points().len() == walls.len()
            && outline.edges().zip(walls).all(|((a, b), wall)| {
                distance(a, face(wall, side)) < 1e-7 && distance(b, face(wall, side)) < 1e-7
            })
    }

    fn near(outline: &Polygon, points: &[[f64; 2]]) -> bool {
        outline.points().len() == points.len()
            && outline
                .points()
                .iter()
                .zip(points)
                .all(|(a, b)| a.distance(DVec2::from(*b)) < 1e-9)
    }

    #[test]
    fn a_room_follows_the_wall_that_bounds_it() {
        let mut house = sample::house();
        let level = ground(&house);
        let storey = &house.storeys[0].level;
        // The kitchen lies on the east wall's inner face (x 8.875) and the partition's east face (5.75); the living
        // room 2.5 cm off the partition's west face, beyond what lies on it.
        let (east, partition) = (storey.walls[1].id, storey.walls[4].id);
        let living = storey.rooms[0].clone();
        let before = house.clone();
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: east,
                    by: DVec2::new(0.5, 0.0),
                },
            )
            .unwrap();
        let storey = &house.storeys[0];
        assert!(
            near(
                &storey.level.rooms[1].outline,
                &[[5.75, 0.2], [9.375, 0.2], [9.375, 6.8], [5.75, 6.8]]
            ),
            "{:?}",
            storey.level.rooms[1].outline
        );
        assert_eq!(storey.level.rooms[0], living);
        // The floor slab, on the walls' axes, with the east wall's axis.
        let floor = &storey.floor.as_ref().unwrap().outline;
        assert!(
            near(floor, &[[0.0, 0.0], [9.5, 0.0], [9.5, 7.0], [0.0, 7.0]]),
            "{floor:?}"
        );
        // One edit: undone with the walls.
        history.undo(&mut house);
        assert_eq!(house, before);

        // The partition's north end moved turns it: the kitchen's west edge turns with its face, its corners met
        // again by its edges along y 0.2 and 6.8, which lie on no wall.
        history
            .apply(
                &mut house,
                &Edit::MoveWallEnd {
                    level,
                    wall: partition,
                    end: AxisEnd::End,
                    to: DVec2::new(6.0, 7.0),
                },
            )
            .unwrap();
        let storey = &house.storeys[0].level;
        let wall = storey.wall(partition).unwrap();
        let kitchen = storey.rooms[1].outline.points();
        let west = face(wall, -1.0);
        assert!(distance(kitchen[0], west) < 1e-9 && distance(kitchen[3], west) < 1e-9);
        assert!((kitchen[0].y - 0.2).abs() < 1e-9 && (kitchen[3].y - 6.8).abs() < 1e-9);
        assert!(kitchen[0].x > 5.75 && kitchen[3].x > kitchen[0].x);
        assert_eq!(storey.rooms[0], living);
        history.undo(&mut house);
        assert_eq!(house, before);
    }

    #[test]
    fn a_room_along_a_split_wall_follows_each_part() {
        let mut house = sample::house();
        let level = ground(&house);
        // The east wall cut at 3.5 m: the kitchen's east edge lies along both parts.
        let east = house.storeys[0].level.walls[1].id;
        let new = house.fresh_id();
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: east,
                    at: Length::metres(3.5),
                    new,
                },
            )
            .unwrap();
        let split = house.clone();
        assert_eq!(
            house.storeys[0].level.rooms,
            sample::house().storeys[0].level.rooms
        );
        // The second part moved out turns the first: the edge cut where their faces now cross.
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: new,
                    by: DVec2::new(0.5, 0.0),
                },
            )
            .unwrap();
        let storey = &house.storeys[0].level;
        let first = face(storey.wall(east).unwrap(), 1.0);
        let second = face(storey.wall(new).unwrap(), 1.0);
        assert!(
            near(
                &storey.rooms[1].outline,
                &[
                    [5.75, 0.2],
                    [crossing(first, (DVec2::new(0.0, 0.2), DVec2::X)).x, 0.2],
                    crossing(first, second).into(),
                    [9.375, 6.8],
                    [5.75, 6.8]
                ]
            ),
            "{:?}",
            storey.rooms[1].outline
        );
        history.undo(&mut house);
        assert_eq!(house, split);
        // The first part thickened: its face moves in, parallel to the second's, a step between them.
        let mut thick = house.storeys[0].level.wall(east).unwrap().clone();
        thick.thickness = Length::metres(0.45);
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Box::new(thick)),
                },
            )
            .unwrap();
        assert!(
            near(
                &house.storeys[0].level.rooms[1].outline,
                &[
                    [5.75, 0.2],
                    [8.775, 0.2],
                    [8.775, 3.5],
                    [8.875, 3.5],
                    [8.875, 6.8],
                    [5.75, 6.8]
                ]
            ),
            "{:?}",
            house.storeys[0].level.rooms[1].outline
        );
    }

    #[test]
    fn aligning_a_storey_keeps_its_rooms_on_their_walls() {
        // The first floor's east wall 2 cm out and its north end 4 cm farther, a third of a degree off, as walls drawn
        // over the storey below come; or 5 mm out only, its outer face within a centimetre of the face below. Then a
        // room filling the storey, on the walls' inner faces, and the floor slab on their outer faces, as the Room
        // and Slab tools fill them.
        for (out, north) in [(0.02, Some(9.06)), (0.005, None)] {
            let mut house = sample::house();
            let upper = LevelRef::Storey(house.storeys[1].id);
            let east = house.storeys[1].level.walls[1].id;
            let shift = Edit::Move {
                level: upper,
                id: east,
                by: DVec2::new(out, 0.0),
            };
            crate::edit::apply(&mut house, &shift).unwrap();
            if let Some(x) = north {
                let turn = Edit::MoveWallEnd {
                    level: upper,
                    wall: east,
                    end: AxisEnd::End,
                    to: DVec2::new(x, 7.0),
                };
                crate::edit::apply(&mut house, &turn).unwrap();
            }
            filled_upper(&mut house);
            let off = house.clone();
            let align = Edit::AlignWithBelow {
                storey: house.storeys[1].id,
            };
            let mut history = History::default();
            history.apply(&mut house, &align).unwrap();
            let storey = &house.storeys[1];
            let wall = storey.level.wall(east).unwrap();
            assert!((wall.start.x - 9.0).abs() < 1e-9 && (wall.end.x - 9.0).abs() < 1e-9);
            let room = &storey.level.rooms[0].outline;
            assert!(on_faces(room, &storey.level.walls, 1.0), "{room:?}");
            assert!(
                near(
                    room,
                    &[
                        [0.125, 0.125],
                        [8.875, 0.125],
                        [8.875, 6.875],
                        [0.125, 6.875]
                    ]
                ),
                "{out}: {room:?}"
            );
            let floor = &storey.floor.as_ref().unwrap().outline;
            assert!(
                near(
                    floor,
                    &[
                        [-0.125, -0.125],
                        [9.125, -0.125],
                        [9.125, 7.125],
                        [-0.125, 7.125]
                    ]
                ),
                "{out}: {floor:?}"
            );
            history.undo(&mut house);
            assert_eq!(house, off);
        }
    }

    /// A storey of four walls round a box `size` wide, `thickness` thick, joined at its corners, counter-clockwise,
    /// and a room on their inner faces.
    fn boxed(size: DVec2, thickness: f64) -> Project {
        let corners = [
            DVec2::ZERO,
            DVec2::new(size.x, 0.0),
            size,
            DVec2::new(0.0, size.y),
        ];
        let walls: Vec<Wall> = (0..4)
            .map(|i| Wall {
                id: Id::from_u128(i as u128 + 1),
                start: corners[i],
                end: corners[(i + 1) % 4],
                thickness: Length::metres(thickness),
                height_start: Length::metres(2.5),
                height_end: Length::metres(2.5),
                materials: crate::model::WallMaterials::default(),
                apex: None,
                closes: None,
                roof: None,
            })
            .collect();
        let room = Room {
            id: Id::from_u128(10),
            name: String::new(),
            outline: enclosed(&walls, 1.0),
            floor: None,
            floor_offset: Length::ZERO,
        };
        Project {
            storeys: vec![Storey {
                id: Id::from_u128(20),
                name: String::new(),
                elevation: Length::ZERO,
                height: Length::metres(2.7),
                floor: None,
                level: Level {
                    walls,
                    rooms: vec![room],
                    ..Level::default()
                },
            }],
            ..Project::default()
        }
    }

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

    fn room(id: u128, points: &[[f64; 2]]) -> Room {
        Room {
            id: Id::from_u128(id),
            name: String::new(),
            outline: Polygon::new(points.iter().map(|&p| DVec2::from(p)).collect()),
            floor: None,
            floor_offset: Length::ZERO,
        }
    }

    #[test]
    fn a_wall_put_again_with_the_next_one_takes_its_rooms() {
        // The Wall tool's corner by a face (lot 9n) puts the wall before again, its end moved, with the next wall, in
        // one `Edit::PutSeveral`: a room on the wall put again follows it as it would a wall's end moved.
        let mut project = boxed(DVec2::new(9.0, 7.0), 0.25);
        let level = ground(&project);
        let before = project.clone();
        let mut east = project.storeys[0].level.walls[1].clone();
        east.end = DVec2::new(9.5, 7.0);
        let next = wall(30, [9.5, 7.0], [11.0, 7.0], 0.25);
        let mut history = History::default();
        history
            .apply(
                &mut project,
                &Edit::PutSeveral {
                    level,
                    elements: vec![
                        crate::edit::Element::Wall(Box::new(east)),
                        crate::edit::Element::Wall(Box::new(next)),
                    ],
                },
            )
            .unwrap();
        let storey = &project.storeys[0].level;
        let room = &storey.rooms[0].outline;
        assert_ne!(*room, before.storeys[0].level.rooms[0].outline);
        assert!(on_faces(room, &storey.walls[0..4], 1.0), "{room:?}");
        history.undo(&mut project);
        assert_eq!(project, before);
    }

    #[test]
    fn a_room_touching_a_free_wall_end_only_at_its_corner_stays() {
        // A stub from (5, 1) to (5, 4), free at both ends, in a 9 by 7 box: the room above it meets its face's
        // corner only, where the face stops square.
        let mut project = boxed(DVec2::new(9.0, 7.0), 0.25);
        let level = ground(&project);
        let storey = &mut project.storeys[0].level;
        storey.walls.push(wall(5, [5.0, 1.0], [5.0, 4.0], 0.25));
        storey.rooms = vec![room(
            11,
            &[[5.125, 4.0], [8.875, 4.0], [8.875, 6.875], [5.125, 6.875]],
        )];
        let drawn = storey.rooms.clone();
        crate::edit::apply(
            &mut project,
            &Edit::Move {
                level,
                id: Id::from_u128(5),
                by: DVec2::new(0.3, 0.0),
            },
        )
        .unwrap();
        assert_eq!(project.storeys[0].level.rooms, drawn);
    }

    #[test]
    fn a_room_that_would_turn_over_is_left_as_drawn_and_the_edit_says_so() {
        // A partition at x 5 with a room on each face, moved to 8.9: the east room would turn over.
        let mut project = boxed(DVec2::new(9.0, 7.0), 0.25);
        let level = ground(&project);
        let storey = &mut project.storeys[0].level;
        storey.walls.push(wall(5, [5.0, 0.0], [5.0, 7.0], 0.1));
        storey.rooms = vec![
            room(
                11,
                &[[0.125, 0.125], [4.95, 0.125], [4.95, 6.875], [0.125, 6.875]],
            ),
            room(
                12,
                &[[5.05, 0.125], [8.875, 0.125], [8.875, 6.875], [5.05, 6.875]],
            ),
        ];
        let east = storey.rooms[1].clone();
        let move_by = |dx| Edit::Move {
            level,
            id: Id::from_u128(5),
            by: DVec2::new(dx, 0.0),
        };
        let mut moved = project.clone();
        assert_eq!(
            crate::edit::apply(&mut moved, &move_by(0.3)),
            Ok("move a wall".to_owned())
        );
        assert_eq!(
            crate::edit::apply(&mut project, &move_by(3.9)),
            Ok("move a wall; 1 room left as drawn".to_owned())
        );
        let rooms = &project.storeys[0].level.rooms;
        assert!((rooms[0].outline.points()[1].x - 8.85).abs() < 1e-9);
        assert_eq!(rooms[1], east);
    }

    /// The sample house's first floor with a room on its walls' inner faces and its floor slab on their outer faces,
    /// over the ground floor's.
    fn filled_upper(house: &mut Project) {
        let walls = house.storeys[1].level.walls.clone();
        house.storeys[1].level.rooms[0].outline = enclosed(&walls, 1.0);
        house.storeys[1].floor.as_mut().unwrap().outline = enclosed(&walls, -1.0);
    }

    #[test]
    fn a_floor_slab_follows_its_storey_s_wall_dragged_out_past_the_walls_below() {
        let mut house = sample::house();
        filled_upper(&mut house);
        let upper = LevelRef::Storey(house.storeys[1].id);
        let east = house.storeys[1].level.walls[1].id;
        crate::edit::apply(
            &mut house,
            &Edit::Move {
                level: upper,
                id: east,
                by: DVec2::new(0.5, 0.0),
            },
        )
        .unwrap();
        let storey = &house.storeys[1];
        assert!((storey.level.rooms[0].outline.points()[1].x - 9.375).abs() < 1e-9);
        let floor = &storey.floor.as_ref().unwrap().outline;
        assert!(
            near(
                floor,
                &[
                    [-0.125, -0.125],
                    [9.625, -0.125],
                    [9.625, 7.125],
                    [-0.125, 7.125]
                ]
            ),
            "{floor:?}"
        );
    }

    #[test]
    fn a_floor_slab_follows_the_walls_below_when_they_moved_with_its_storey_s() {
        // An edit of both storeys (as the cleanup) moving the ground floor's east wall only: the first floor's slab,
        // on its outer face, follows it.
        let mut house = sample::house();
        filled_upper(&mut house);
        let levels = vec![
            LevelRef::Storey(house.storeys[0].id),
            LevelRef::Storey(house.storeys[1].id),
        ];
        let before = crate::edit::snapshots(&house, &levels).unwrap();
        let mut moved = house.clone();
        crate::edit::apply(
            &mut moved,
            &Edit::Move {
                level: levels[0],
                id: house.storeys[0].level.walls[1].id,
                by: DVec2::new(0.5, 0.0),
            },
        )
        .unwrap();
        house.storeys[0].level.walls = moved.storeys[0].level.walls.clone();
        let name = super::follow(
            &mut house,
            &before,
            &Edit::CleanUpWalls { levels },
            "clean up the walls".to_owned(),
        );
        assert_eq!(name, "clean up the walls");
        let floor = &house.storeys[1].floor.as_ref().unwrap().outline;
        assert!(
            near(
                floor,
                &[
                    [-0.125, -0.125],
                    [9.625, -0.125],
                    [9.625, 7.125],
                    [-0.125, 7.125]
                ]
            ),
            "{floor:?}"
        );
    }

    #[test]
    fn a_room_on_a_wall_merged_away_follows_the_wall_it_went_into() {
        // The south wall in two, 3 cm apart in y, the room on both faces with a step between; merged by force.
        let mut project = boxed(DVec2::new(9.0, 7.0), 0.25);
        let level = ground(&project);
        let storey = &mut project.storeys[0].level;
        storey.walls[0] = wall(1, [0.0, 0.0], [4.5, 0.0], 0.25);
        storey.walls.push(wall(5, [4.5, 0.03], [9.0, 0.03], 0.25));
        storey.walls[1].start = DVec2::new(9.0, 0.03);
        storey.rooms = vec![room(
            11,
            &[
                [0.125, 0.125],
                [4.5, 0.125],
                [4.5, 0.155],
                [8.875, 0.155],
                [8.875, 6.875],
                [0.125, 6.875],
            ],
        )];
        crate::edit::apply(
            &mut project,
            &Edit::MergeWalls {
                level,
                keep: Id::from_u128(1),
                other: Id::from_u128(5),
                force: true,
            },
        )
        .unwrap();
        let storey = &project.storeys[0].level;
        let south = face(storey.wall(Id::from_u128(1)).unwrap(), 1.0);
        let outline = storey.rooms[0].outline.points();
        let on = outline
            .iter()
            .filter(|&&p| distance(p, south) < 1e-9)
            .count();
        // Its corners at the walls' joint and at both ends of the south edge, the step gone.
        assert!(on == 3 && outline.len() == 5, "{outline:?}");
    }

    proptest! {
        /// Whatever a wall's move, whole or by one end, the room's edges on the faces of the walls stay on them.
        #[test]
        fn an_edge_on_a_face_stays_on_it_whatever_the_wall_s_move(
            width in 3.0..9.0f64, depth in 3.0..9.0f64, thickness in 0.05..0.4f64,
            wall in 0usize..4, end in proptest::option::of(proptest::bool::ANY),
            dx in -1.0..1.0f64, dy in -1.0..1.0f64,
        ) {
            let mut project = boxed(DVec2::new(width, depth), thickness);
            let level = ground(&project);
            let by = DVec2::new(dx, dy);
            let id = project.storeys[0].level.walls[wall].id;
            let edit = match end {
                None => Edit::Move { level, id, by },
                Some(start) => {
                    let moved = &project.storeys[0].level.walls[wall];
                    let (end, at) = if start {
                        (AxisEnd::Start, moved.start)
                    } else {
                        (AxisEnd::End, moved.end)
                    };
                    Edit::MoveWallEnd { level, wall: id, end, to: at + by }
                }
            };
            prop_assume!(crate::edit::apply(&mut project, &edit).is_ok());
            let storey = &project.storeys[0].level;
            prop_assert!(
                on_faces(&storey.rooms[0].outline, &storey.walls, 1.0),
                "{:?} after {:?}", storey.rooms[0].outline, edit
            );
        }
    }

    #[test]
    fn a_measurement_bound_to_a_wall_follows_it_when_moved() {
        let mut house = sample::house();
        let level = ground(&house);
        // The sample's measurement runs from the south wall's start to its end, bound to both (its points 0 and 1);
        // a free one beside it stays where it is.
        let south = house.storeys[0].level.walls[0].id;
        let mut free = house.storeys[0].level.measurements[0].clone();
        free.id = Id::from_u128(0xf4ee);
        free.bindings = [None, None];
        house.storeys[0].level.measurements.push(free.clone());
        crate::edit::apply(
            &mut house,
            &Edit::Move {
                level,
                id: south,
                by: DVec2::new(0.0, -0.5),
            },
        )
        .unwrap();
        let measurements = &house.storeys[0].level.measurements;
        let (start, end) = (
            measurements[0].start.truncate(),
            measurements[0].end.truncate(),
        );
        assert!(start.distance(DVec2::new(0.0, -0.5)) < 1e-9, "{start}");
        assert!(end.distance(DVec2::new(9.0, -0.5)) < 1e-9, "{end}");
        assert_eq!(measurements[1], free, "a free measurement keeps its points");
        // Its end stretched: the end bound there goes with it, the start stays.
        crate::edit::apply(
            &mut house,
            &Edit::MoveWallEnd {
                level,
                wall: south,
                end: AxisEnd::End,
                to: DVec2::new(9.5, -0.5),
            },
        )
        .unwrap();
        let measurement = &house.storeys[0].level.measurements[0];
        assert!(measurement.start.truncate().distance(DVec2::new(0.0, -0.5)) < 1e-9);
        assert!(
            measurement.end.truncate().distance(DVec2::new(9.5, -0.5)) < 1e-9,
            "{}",
            measurement.end
        );
    }

    /// The sample's measurement put on the south wall's faces near its ends (as LH3D binds an end to a corner of a
    /// wall's footprint): from `start` to `end`, both bound to the wall.
    fn on_corners(house: &mut Project, start: [f64; 2], end: [f64; 2]) -> Id {
        let level = &mut house.storeys[0].level;
        let south = level.walls[0].id;
        let measurement = &mut level.measurements[0];
        measurement.start = DVec2::from(start).extend(0.0);
        measurement.end = DVec2::from(end).extend(0.0);
        measurement.bindings = [
            Some(crate::model::Binding {
                element: south,
                point: 1,
            }),
            Some(crate::model::Binding {
                element: south,
                point: 3,
            }),
        ];
        south
    }

    fn ends(house: &Project) -> (DVec2, DVec2) {
        let measurement = &house.storeys[0].level.measurements[0];
        (measurement.start.truncate(), measurement.end.truncate())
    }

    #[test]
    fn a_bound_corner_stays_when_the_other_end_of_its_wall_moves() {
        let mut house = sample::house();
        let level = ground(&house);
        // On the south wall's faces (0.25 m thick), 10 cm in from each end.
        let south = on_corners(&mut house, [0.1, 0.125], [8.9, -0.125]);
        crate::edit::apply(
            &mut house,
            &Edit::MoveWallEnd {
                level,
                wall: south,
                end: AxisEnd::End,
                to: DVec2::new(10.0, 0.0),
            },
        )
        .unwrap();
        let (start, end) = ends(&house);
        assert!(
            start.distance(DVec2::new(0.1, 0.125)) < 1e-9,
            "the start's corner stays: {start}"
        );
        assert!(
            end.distance(DVec2::new(9.9, -0.125)) < 1e-9,
            "the end's goes with the end: {end}"
        );
    }

    #[test]
    fn a_split_or_a_merge_moves_no_bound_end() {
        let mut house = sample::house();
        let level = ground(&house);
        let south = on_corners(&mut house, [0.1, 0.125], [8.9, -0.125]);
        let before = ends(&house);
        let new = Id::from_u128(0x5_9117);
        crate::edit::apply(
            &mut house,
            &Edit::SplitWall {
                level,
                wall: south,
                at: Length::metres(3.0),
                new,
            },
        )
        .unwrap();
        assert_eq!(ends(&house), before, "cut, the wall moved nowhere");
        crate::edit::apply(
            &mut house,
            &Edit::MergeWalls {
                level,
                keep: south,
                other: new,
                force: false,
            },
        )
        .unwrap();
        assert_eq!(ends(&house), before, "merged again, nor did it");
    }

    #[test]
    fn a_wall_put_reversed_and_thicker_keeps_the_ends_on_its_faces() {
        let mut house = sample::house();
        let level = ground(&house);
        let south = on_corners(&mut house, [0.1, 0.125], [8.9, -0.125]);
        let mut wall = house.storeys[0].level.walls[0].clone();
        std::mem::swap(&mut wall.start, &mut wall.end);
        wall.thickness = Length::metres(0.4);
        assert_eq!(wall.id, south);
        crate::edit::apply(
            &mut house,
            &Edit::Put {
                level,
                element: crate::edit::Element::Wall(Box::new(wall)),
            },
        )
        .unwrap();
        let (start, end) = ends(&house);
        // Each end on the face it was on, 20 cm off the axis now; along the wall where it was.
        assert!(start.distance(DVec2::new(0.1, 0.2)) < 1e-9, "{start}");
        assert!(end.distance(DVec2::new(8.9, -0.2)) < 1e-9, "{end}");
    }

    #[test]
    fn a_measurement_on_the_site_follows_its_wall() {
        let mut house = sample::house();
        // The site's fence runs from (-2, -3) to (14, -3).
        let fence = house.site.walls[0].id;
        let mut measurement = house.storeys[0].level.measurements[0].clone();
        measurement.start = DVec2::new(-2.0, -3.0).extend(0.0);
        measurement.end = DVec2::new(14.0, -3.0).extend(0.0);
        measurement.bindings = [
            Some(crate::model::Binding {
                element: fence,
                point: 0,
            }),
            Some(crate::model::Binding {
                element: fence,
                point: 1,
            }),
        ];
        house.site.measurements.push(measurement);
        crate::edit::apply(
            &mut house,
            &Edit::Move {
                level: LevelRef::Site,
                id: fence,
                by: DVec2::new(0.0, -1.0),
            },
        )
        .unwrap();
        let measurement = house.site.measurements.last().unwrap();
        assert!(
            measurement
                .start
                .truncate()
                .distance(DVec2::new(-2.0, -4.0))
                < 1e-9
        );
        assert!(measurement.end.truncate().distance(DVec2::new(14.0, -4.0)) < 1e-9);
    }
}
