//! Editing the model (journal/D-009): an edit is a value saying what changes, in the model's terms; one
//! function applies it with its consequences, or refuses it and leaves the project as it was. A history undoes and
//! redoes edits by keeping the levels they changed, before and after, so that an undo is exact by construction.

use std::collections::HashMap;

use glam::DVec2;

use crate::id::Id;
use crate::model::{
    FloorSlab, Issue, Level, Object, Opening, Project, Room, SlabOpening, Storey, Wall,
};
use crate::plan::joins::{self, Which};
use crate::units::{Angle, Length};

/// A level of a project, named so that the name stays right when storeys are added, removed or reordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelRef {
    /// The site.
    Site,
    /// The storey with this identifier.
    Storey(Id),
}

impl LevelRef {
    /// The level at `index` in [`Project::levels`]' order (0 the site, then the storeys upwards); `None` past the
    /// last.
    #[must_use]
    pub fn at(project: &Project, index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Site),
            _ => project
                .storeys
                .get(index - 1)
                .map(|storey| Self::Storey(storey.id)),
        }
    }

    /// The level holding the element `id` (a roof window among its roof's level), if any.
    #[must_use]
    pub fn holding(project: &Project, id: Id) -> Option<Self> {
        (0..=project.storeys.len())
            .filter_map(|index| Self::at(project, index))
            .find(|&level| level_of(project, level).is_some_and(|l| l.ids().any(|e| e == id)))
    }
}

/// An element an edit puts into a level: the kinds the user edits.
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    /// A wall.
    Wall(Wall),
    /// An opening, in one of the level's walls.
    Opening(Opening),
    /// A room.
    Room(Room),
    /// A hole in the storey's floor slab.
    SlabOpening(SlabOpening),
    /// A placed object.
    Object(Object),
}

impl Element {
    /// The element's identifier.
    #[must_use]
    pub fn id(&self) -> Id {
        match self {
            Self::Wall(e) => e.id,
            Self::Opening(e) => e.id,
            Self::Room(e) => e.id,
            Self::SlabOpening(e) => e.id,
            Self::Object(e) => e.id,
        }
    }

    /// The kind's name, for the history: "a wall".
    fn kind(&self) -> &'static str {
        match self {
            Self::Wall(_) => "a wall",
            Self::Opening(_) => "an opening",
            Self::Room(_) => "a room",
            Self::SlabOpening(_) => "a slab opening",
            Self::Object(_) => "an object",
        }
    }
}

/// An end of a wall's axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisEnd {
    /// The axis's start.
    Start,
    /// The axis's end.
    End,
}

/// A change of the model, in its own terms (journal/D-009).
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Adds `element` to `level`, or replaces the element there with its identifier, which must be of its kind. A
    /// wall replaced keeps its openings' distances from its start, and carries nothing joined to it.
    Put {
        /// The level.
        level: LevelRef,
        /// The element added or replacing.
        element: Element,
    },
    /// Removes the element `id` from `level`: a wall with its openings, a roof with its windows; a measurement, an
    /// underlay or a panel too. A measurement's end bound to an element removed is unbound, its point kept. A roof
    /// window alone is refused: it belongs to its roof's imported shape (journal/D-005).
    Remove {
        /// The level.
        level: LevelRef,
        /// The element.
        id: Id,
    },
    /// Moves one end of the wall `wall` to `to`, in plan. The other walls' ends at that end's node move by as much,
    /// and those standing on the wall (a T) as the point of its axis they stand at does; each wall's openings keep
    /// their distance from its end that does not move.
    MoveWallEnd {
        /// The level.
        level: LevelRef,
        /// The wall.
        wall: Id,
        /// Which end moves.
        end: AxisEnd,
        /// Where it goes, in plan.
        to: DVec2,
    },
    /// Moves the element `id` by `by`, in plan: a wall with its openings and the walls' ends joined to it, as
    /// [`Edit::MoveWallEnd`] carries them; a room's or a slab opening's outline; an object; an opening slides along
    /// its wall by the part of `by` along it.
    Move {
        /// The level.
        level: LevelRef,
        /// The element.
        id: Id,
        /// How far, in plan.
        by: DVec2,
    },
    /// Cuts the wall `wall` of `level` in two at `at` along its axis from its start (lot 4p): it keeps its identifier
    /// from its start to the cut, the new wall `new` runs from the cut to its end, each with its openings; a cut through
    /// an opening is refused.
    SplitWall {
        /// The level.
        level: LevelRef,
        /// The wall.
        wall: Id,
        /// Where it is cut, along its axis from its start.
        at: Length,
        /// The new wall's identifier.
        new: Id,
    },
    /// Cuts the room `room` of `level` in two along `cut`, a line from its outline to its outline through its inside
    /// (lot 4p): the larger part keeps its identifier and name, the other becomes the room `new`, with the same floor.
    SplitRoom {
        /// The level.
        level: LevelRef,
        /// The room.
        room: Id,
        /// The cut's points, the first and the last on the room's outline.
        cut: Vec<DVec2>,
        /// The new room's identifier.
        new: Id,
    },
    /// Merges the room `other` of `level` into `keep` (lot 4p): one room over both, which must touch or overlap,
    /// `keep`'s identifier, name and floor kept.
    MergeRooms {
        /// The level.
        level: LevelRef,
        /// The room that stays.
        keep: Id,
        /// The room merged into it.
        other: Id,
    },
    /// Merges the wall `other` of `level` into `keep` (lot 4x): two walls in line, end to end, of one thickness,
    /// made one from the far end of each, `keep`'s identifier kept, `other`'s openings moved onto it, a dimension's
    /// end bound to it unbound.
    /// Forced (lot 4y), walls out of line or of two thicknesses are merged too, straight from far end to far end,
    /// `keep`'s thickness kept, within [`FORCED_MERGE_REACH`] and [`FORCED_MERGE_TURN`], no third wall at the joint.
    MergeWalls {
        /// The level.
        level: LevelRef,
        /// The wall that stays.
        keep: Id,
        /// The wall merged into it.
        other: Id,
        /// Whether walls out of line, apart or of two thicknesses are merged anyway, the user having confirmed it.
        force: bool,
    },
    /// Marks the element `id` of `level` hidden, or shown again (journal/D-005, R11): an edit, undone as
    /// any other.
    SetHidden {
        /// The level.
        level: LevelRef,
        /// The element.
        id: Id,
        /// Whether it is hidden.
        hidden: bool,
    },
    /// Cleans up the walls of `levels` (journal/D-009, [`crate::cleanup`]): walls drawn twice merged, jogs
    /// shorter than their thickness removed, ends a hair apart joined, runs nearly straight put in line; openings kept
    /// where they are in plan, or slid back within a wall shortened past them.
    CleanUpWalls {
        /// The levels, every one the user asked for at once.
        levels: Vec<LevelRef>,
    },
    /// Lines the walls of the storey `storey` up on those of the storey below it (journal/D-009, [`crate::align`]):
    /// each wall within reach of one below put on it, the joints it holds seated again; refused on the lowest
    /// storey.
    AlignWithBelow {
        /// The storey whose walls line up, on the one under it.
        storey: Id,
    },
    /// Lines the wall `wall` of the storey `storey` up on the wall below it, the user having chosen it
    /// ([`crate::align::wall_with_below`]): within a wall's thickness or so, the joints it holds seated again.
    AlignWallWithBelow {
        /// The storey holding the wall, lined up on the one under it.
        storey: Id,
        /// The wall the user chose; walls in line with it over the same wall below line up with it.
        wall: Id,
    },
    /// Sets the floor slab of the storey `storey`, or removes it (`None`).
    SetFloor {
        /// The storey.
        storey: Id,
        /// Its new floor slab.
        floor: Option<FloorSlab>,
    },
}

impl EditError {
    /// Whether a merge of walls refused for this reason is made once forced ([`Edit::MergeWalls`]'s `force`).
    #[must_use]
    pub fn forceable(&self) -> bool {
        matches!(
            self,
            Self::WallsNotInLine | Self::ThicknessDiffers | Self::TopsDiffer
        )
    }
}

impl Edit {
    /// Whether `self` and `other` act on the same thing the same way (one element moved, one wall's end), so that a
    /// drag goes on from one to the other.
    fn same_gesture(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Put { element: a, .. }, Self::Put { element: b, .. }) => a.id() == b.id(),
            (Self::Remove { id: a, .. }, Self::Remove { id: b, .. })
            | (Self::Move { id: a, .. }, Self::Move { id: b, .. })
            | (Self::SetFloor { storey: a, .. }, Self::SetFloor { storey: b, .. }) => a == b,
            (
                Self::MoveWallEnd {
                    wall: a, end: x, ..
                },
                Self::MoveWallEnd {
                    wall: b, end: y, ..
                },
            ) => a == b && x == y,
            _ => false,
        }
    }

    /// The levels the edit changes.
    #[must_use]
    pub fn levels(&self) -> Vec<LevelRef> {
        match self {
            Self::Put { level, .. }
            | Self::Remove { level, .. }
            | Self::MoveWallEnd { level, .. }
            | Self::Move { level, .. }
            | Self::SetHidden { level, .. }
            | Self::SplitWall { level, .. }
            | Self::SplitRoom { level, .. }
            | Self::MergeRooms { level, .. }
            | Self::MergeWalls { level, .. } => vec![*level],
            Self::SetFloor { storey, .. }
            | Self::AlignWithBelow { storey }
            | Self::AlignWallWithBelow { storey, .. } => {
                vec![LevelRef::Storey(*storey)]
            }
            Self::CleanUpWalls { levels } => levels.clone(),
        }
    }
}

/// Why an edit was not applied; the project is left as it was.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EditError {
    /// A level the edit names is not in the project.
    #[error("no such level in the project")]
    NoLevel,
    /// The element the edit names is not in its level, or not of a kind it acts on.
    #[error("no element {0} the edit can act on in this level")]
    NoElement(Id),
    /// A wall's cut would go through one of its openings.
    #[error("the cut goes through an opening")]
    CutThroughOpening(Id),
    /// A wall's cut lies at one of its ends, or past it.
    #[error("a cut must be inside the wall, away from its ends")]
    CutAtEnd,
    /// A room's cut does not run from its outline to its outline through its inside.
    #[error("a cut must run from the room's edge to its edge, through its inside")]
    NotACut,
    /// Two rooms to merge neither share an edge nor face each other across a wall at most.
    #[error("the rooms must touch, or face each other across a wall at most, to be merged")]
    NotTouching,
    /// Merged, two rooms would enclose a hole between them.
    #[error("merged, the rooms would leave a hole between them")]
    MergeLeavesHole,
    /// Two walls to merge not in line, or not end to end.
    #[error("the walls must be in line and end to end to be merged")]
    WallsNotInLine,
    /// Two walls to merge of different thicknesses.
    #[error("the walls must be the same thickness to be merged")]
    ThicknessDiffers,
    /// Two walls to merge whose tops do not run on in one line at their joint.
    #[error("the walls' tops differ where they meet")]
    TopsDiffer,
    /// Two walls to merge running opposite ways, each with a door or a window drawn by a mesh, which would turn round.
    #[error(
        "each wall holds a door or a window drawn by a mesh, and they run opposite ways: one would turn round"
    )]
    MeshWouldTurn,
    /// Two walls out of line, a third standing where they join: merged, it would be left apart.
    #[error("another wall stands where they join: merged, it would be left apart")]
    JointHeld,
    /// Two walls to merge, even forced, too far apart or turned too far from each other.
    #[error("the walls are too far apart or too askew to be merged, even forced")]
    TooFarToMerge,
    /// Walls aligned with the storey below on the lowest storey.
    #[error("there is no storey below this one")]
    NoStoreyBelow,
    /// A wall chosen to line up on the storey below with no wall there within reach, parallel to it and under it.
    #[error("no wall of the storey below lies under this one, near enough to line it up on")]
    NoWallBelow,
    /// A wall chosen to line up on the storey below that would leave a joint open or overlap another wall.
    #[error(
        "lined up on the wall below, this wall would come apart from its neighbours or overlap one"
    )]
    CannotAlign,
    /// A wall merged with itself.
    #[error("a wall cannot be merged with itself")]
    SameWall,
    /// A room merged with itself.
    #[error("a room cannot be merged with itself")]
    SameRoom,
    /// Applied, the edit would add these issues to [`Project::validate`]'s.
    #[error("the edit would break the model: {}", describe(.0))]
    Refused(Vec<Issue>),
}

fn describe(issues: &[Issue]) -> String {
    issues
        .iter()
        .map(|issue| format!("{}: {}", issue.element.short(), issue.problem))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Applies `edit` to `project` with its consequences, and names what it did ("move a wall's end"), for the history.
///
/// # Errors
///
/// A level or the element it names is missing, or it would add an issue to [`Project::validate`]'s (an opening
/// outside its wall, a wall too short to join, an identifier twice…): the project is then left as it was. Issues
/// the project already had (an import's) do not refuse it: they are counted before and after, by element and
/// problem.
pub fn apply(project: &mut Project, edit: &Edit) -> Result<String, EditError> {
    let before = snapshots(project, &edit.levels())?;
    let mut known = count(project.validate());
    let refused = match change(project, edit) {
        Ok(name) => {
            // A mark names an element: gone with it (a wall removed takes its openings', a merge the walls').
            for level in edit.levels() {
                if let Some(level) = level_of_mut(project, level) {
                    let held: std::collections::BTreeSet<Id> = level.ids().collect();
                    level.hidden.retain(|id| held.contains(id));
                }
            }
            let new: Vec<Issue> = project
                .validate()
                .into_iter()
                .filter(|issue| {
                    let seen = known
                        .get_mut(&(issue.element, issue.problem.clone()))
                        .filter(|seen| **seen > 0);
                    seen.map(|seen| *seen -= 1).is_none()
                })
                .collect();
            if new.is_empty() {
                return Ok(name);
            }
            EditError::Refused(new)
        }
        Err(error) => error,
    };
    for snapshot in before {
        snapshot.put_back(project);
    }
    Err(refused)
}

/// The issues counted by element and problem.
fn count(issues: Vec<Issue>) -> HashMap<(Id, String), usize> {
    let mut counts = HashMap::new();
    for issue in issues {
        *counts.entry((issue.element, issue.problem)).or_insert(0) += 1;
    }
    counts
}

/// Changes the project as `edit` says, without checking what it leaves.
fn change(project: &mut Project, edit: &Edit) -> Result<String, EditError> {
    if let Edit::SetFloor { storey, floor } = edit {
        let storey = project
            .storeys
            .iter_mut()
            .find(|s| s.id == *storey)
            .ok_or(EditError::NoLevel)?;
        storey.floor.clone_from(floor);
        let name = if floor.is_some() {
            "set the floor slab"
        } else {
            "remove the floor slab"
        };
        return Ok(name.to_owned());
    }
    if let Edit::CleanUpWalls { levels } = edit {
        for &level in levels {
            let level = level_of_mut(project, level).ok_or(EditError::NoLevel)?;
            crate::cleanup::clean_up(level);
        }
        return Ok("clean up the walls".to_owned());
    }
    if let Edit::AlignWithBelow { storey } | Edit::AlignWallWithBelow { storey, .. } = edit {
        let index = project
            .storeys
            .iter()
            .position(|s| s.id == *storey)
            .ok_or(EditError::NoLevel)?;
        let [.., below, upper] = &mut project.storeys[..=index] else {
            return Err(EditError::NoStoreyBelow);
        };
        let Edit::AlignWallWithBelow { wall, .. } = edit else {
            crate::align::with_below(&mut upper.level, &below.level);
            return Ok("align the walls with the storey below".to_owned());
        };
        if upper.level.wall(*wall).is_none() {
            return Err(EditError::NoElement(*wall));
        }
        return match crate::align::wall_with_below(&mut upper.level, &below.level, *wall) {
            crate::align::WallAligned::Moved(_) => {
                Ok("align a wall with the storey below".to_owned())
            }
            crate::align::WallAligned::NothingBelow => Err(EditError::NoWallBelow),
            crate::align::WallAligned::Refused => Err(EditError::CannotAlign),
        };
    }
    let [level] = edit.levels()[..] else {
        unreachable!("every edit but the floor's and the cleanup's names one level")
    };
    let level = level_of_mut(project, level).ok_or(EditError::NoLevel)?;
    match edit {
        Edit::Put { element, .. } => Ok(put(level, element.clone())),
        Edit::Remove { id, .. } => remove(level, *id),
        Edit::MoveWallEnd { wall, end, to, .. } => {
            let index = level
                .walls
                .iter()
                .position(|w| w.id == *wall)
                .ok_or(EditError::NoElement(*wall))?;
            let at = match end {
                AxisEnd::Start => level.walls[index].start,
                AxisEnd::End => level.walls[index].end,
            };
            let by = *to - at;
            let (start, end_by) = match end {
                AxisEnd::Start => (by, DVec2::ZERO),
                AxisEnd::End => (DVec2::ZERO, by),
            };
            move_wall(level, index, start, end_by);
            Ok("move a wall's end".to_owned())
        }
        Edit::Move { id, by, .. } => moved(level, *id, *by),
        Edit::SplitWall { wall, at, new, .. } => split_wall(level, *wall, *at, *new),
        Edit::SplitRoom { room, cut, new, .. } => split_room(level, *room, cut, *new),
        Edit::MergeRooms { keep, other, .. } => merge_rooms(level, *keep, *other),
        Edit::MergeWalls {
            keep, other, force, ..
        } => merge_walls(level, *keep, *other, *force),
        Edit::SetHidden { id, hidden, .. } => {
            if !level.ids().any(|held| held == *id) {
                return Err(EditError::NoElement(*id));
            }
            if *hidden {
                level.hidden.insert(*id);
                Ok("hide an element".to_owned())
            } else {
                level.hidden.remove(id);
                Ok("show an element".to_owned())
            }
        }
        Edit::SetFloor { .. }
        | Edit::CleanUpWalls { .. }
        | Edit::AlignWithBelow { .. }
        | Edit::AlignWallWithBelow { .. } => {
            unreachable!("handled above")
        }
    }
}

/// The walls an edit moving the wall `wall` of `level` moves: itself, and what is joined to the end `end` that moves,
/// or to both when it moves whole (`None`): the walls' ends at those nodes, and those standing on it. Snapping leaves
/// them all out, as they move with it (journal/D-009).
#[must_use]
pub fn carried(level: &Level, wall: Id, end: Option<AxisEnd>) -> Vec<Id> {
    let Some(index) = level.walls.iter().position(|w| w.id == wall) else {
        return Vec::new();
    };
    let joined = joins::joined(&level.walls, index);
    let at = |which: Option<AxisEnd>| match which {
        None => [&joined.at_start[..], &joined.at_end[..]].concat(),
        Some(AxisEnd::Start) => joined.at_start.clone(),
        Some(AxisEnd::End) => joined.at_end.clone(),
    };
    let mut ids: Vec<Id> = std::iter::once(index)
        .chain(at(end).into_iter().map(|(other, _)| other))
        .chain(joined.standing.iter().map(|&(other, _)| other))
        .map(|index| level.walls[index].id)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Moves the wall `level.walls[index]`'s start by `start` and its end by `end`, carrying what is joined to it: the
/// other walls' ends at each of its ends' nodes by as much as that end, those standing on it as the point of its
/// axis they stand at. Every wall moved keeps its openings' distances from the end that does not move.
fn move_wall(level: &mut Level, index: usize, start: DVec2, end: DVec2) {
    let joined = joins::joined(&level.walls, index);
    let wall = level.walls[index].clone();
    let length = wall.length().in_metres();
    let mut moves: Vec<(usize, Which, DVec2)> =
        vec![(index, Which::Start, start), (index, Which::End, end)];
    moves.extend(
        joined
            .at_start
            .iter()
            .map(|&(other, which)| (other, which, start)),
    );
    moves.extend(
        joined
            .at_end
            .iter()
            .map(|&(other, which)| (other, which, end)),
    );
    for &(other, which) in &joined.standing {
        let point = end_point(&level.walls[other], which);
        let along = if length > 0.0 {
            ((point - wall.start).dot(wall.direction()) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        moves.push((other, which, start * (1.0 - along) + end * along));
    }
    // Each wall's two moves first, then its openings: an end's move alone tells which end stays.
    let mut walls: Vec<(usize, DVec2, DVec2)> = Vec::new();
    for (wall, which, by) in moves {
        let slot = if let Some(slot) = walls.iter_mut().find(|(w, _, _)| *w == wall) {
            slot
        } else {
            walls.push((wall, DVec2::ZERO, DVec2::ZERO));
            walls.last_mut().expect("just pushed")
        };
        match which {
            Which::Start => slot.1 = by,
            Which::End => slot.2 = by,
        }
    }
    for (wall, start, end) in walls {
        move_ends(level, wall, start, end);
    }
}

fn end_point(wall: &Wall, which: Which) -> DVec2 {
    match which {
        Which::Start => wall.start,
        Which::End => wall.end,
    }
}

/// Moves the start of `level.walls[index]` by `start` and its end by `end`. Its openings keep their distance from its
/// end when its start alone moves; from its start otherwise: when its end alone moves, and when both do, as a wall
/// moved whole carries them.
fn move_ends(level: &mut Level, index: usize, start: DVec2, end: DVec2) {
    let wall = &mut level.walls[index];
    let before = wall.length();
    wall.start += start;
    wall.end += end;
    if start != DVec2::ZERO && end == DVec2::ZERO {
        let grown = wall.length() - before;
        let id = wall.id;
        for opening in level.openings.iter_mut().filter(|o| o.wall == id) {
            opening.position = opening.position + grown;
        }
    }
}

/// Adds `element` to `level`, or replaces the one with its identifier; names what it did.
fn put(level: &mut Level, element: Element) -> String {
    /// Puts `item` in place of the one with its identifier, or at the end; whether it replaced one.
    fn place<T>(items: &mut Vec<T>, item: T, id: impl Fn(&T) -> Id) -> bool {
        if let Some(existing) = items.iter_mut().find(|existing| id(existing) == id(&item)) {
            *existing = item;
            true
        } else {
            items.push(item);
            false
        }
    }
    let kind = element.kind();
    let replaced = match element {
        Element::Wall(e) => place(&mut level.walls, e, |e| e.id),
        Element::Opening(e) => place(&mut level.openings, e, |e| e.id),
        Element::Room(e) => place(&mut level.rooms, e, |e| e.id),
        Element::SlabOpening(e) => place(&mut level.slab_openings, e, |e| e.id),
        Element::Object(e) => place(&mut level.objects, e, |e| e.id),
    };
    format!("{} {kind}", if replaced { "change" } else { "add" })
}

/// Removes the element `id` from `level`, with what goes with it; names what it did.
fn remove(level: &mut Level, id: Id) -> Result<String, EditError> {
    /// Removes the item with identifier `id` from `items`; whether it was there.
    fn take<T>(items: &mut Vec<T>, id: Id, of: impl Fn(&T) -> Id) -> bool {
        let count = items.len();
        items.retain(|item| of(item) != id);
        items.len() != count
    }
    let mut gone = vec![id];
    let kind = if take(&mut level.walls, id, |e| e.id) {
        // A wall's openings go with it.
        gone.extend(level.openings.iter().filter(|o| o.wall == id).map(|o| o.id));
        level.openings.retain(|o| o.wall != id);
        "a wall"
    } else if take(&mut level.openings, id, |e| e.id) {
        "an opening"
    } else if take(&mut level.rooms, id, |e| e.id) {
        "a room"
    } else if take(&mut level.slab_openings, id, |e| e.id) {
        "a slab opening"
    } else if take(&mut level.objects, id, |e| e.id) {
        "an object"
    } else if let Some(index) = level.roofs.iter().position(|roof| roof.id == id) {
        gone.extend(level.roofs[index].windows.iter().map(|w| w.id));
        level.roofs.remove(index);
        "a roof"
    } else if take(&mut level.measurements, id, |e| e.id) {
        "a measurement"
    } else if take(&mut level.underlays, id, |e| e.id) {
        "an underlay"
    } else if take(&mut level.panels, id, |e| e.id) {
        "a panel"
    } else {
        return Err(EditError::NoElement(id));
    };
    for binding in level.measurements.iter_mut().flat_map(|m| &mut m.bindings) {
        if binding.is_some_and(|b| gone.contains(&b.element)) {
            *binding = None;
        }
    }
    Ok(format!("remove {kind}"))
}

/// How far `opening` slides along `wall` when moved `along` metres: as far as keeps it within the wall's ends, or
/// within where it already lay past them (an import's slack).
fn slid(opening: &Opening, wall: &Wall, along: f64) -> Length {
    let Some(extent) = opening.extent() else {
        return Length::metres(along);
    };
    let start = extent.start.in_metres();
    let last = (wall.length() - extent.width).in_metres();
    let wanted = (start + along).min(last.max(start)).max(start.min(0.0));
    Length::metres(wanted - start)
}

/// Cuts the wall `wall` of `level` at `at` along its axis: it runs from its start to the cut, the new wall `new` from
/// the cut to its end, with the same thickness and materials, their heights taken along the top between its ends;
/// each opening goes with the part it lies in, a dimension bound to the end with the second, a hidden mark to both.
fn split_wall(level: &mut Level, wall: Id, at: Length, new: Id) -> Result<String, EditError> {
    const SLACK: f64 = 1e-9;
    let index = level
        .walls
        .iter()
        .position(|w| w.id == wall)
        .ok_or(EditError::NoElement(wall))?;
    let first = level.walls[index].clone();
    let length = first.length().in_metres();
    // A cut within a millimetre of an opening's side is taken onto it: a joint a hair from a side would leave the
    // wall's solid open (the bands' booleans), or refuse a tap meant at the side.
    let sides: Vec<f64> = level
        .openings
        .iter()
        .filter(|o| o.wall == wall)
        .filter_map(Opening::extent)
        .flat_map(|extent| {
            [
                extent.start.in_metres(),
                (extent.start + extent.width).in_metres(),
            ]
        })
        .collect();
    let cut = sides
        .iter()
        .copied()
        .filter(|side| (side - at.in_metres()).abs() < 1e-3)
        .min_by(|a, b| {
            (a - at.in_metres())
                .abs()
                .total_cmp(&(b - at.in_metres()).abs())
        })
        .unwrap_or(at.in_metres());
    let at = Length::metres(cut);
    let tolerance = crate::plan::joins::NODE_TOLERANCE;
    if !(tolerance..=length - tolerance).contains(&cut) {
        return Err(EditError::CutAtEnd);
    }
    for opening in level.openings.iter().filter(|o| o.wall == wall) {
        let Some(extent) = opening.extent() else {
            continue;
        };
        let (start, end) = (
            extent.start.in_metres(),
            (extent.start + extent.width).in_metres(),
        );
        if start < cut - SLACK && end > cut + SLACK {
            return Err(EditError::CutThroughOpening(opening.id));
        }
    }
    let point = first.start + first.direction() * cut;
    let t = if length > 0.0 { cut / length } else { 0.0 };
    let height = Length::metres(
        first.height_start.in_metres()
            + (first.height_end.in_metres() - first.height_start.in_metres()) * t,
    );
    let second = Wall {
        id: new,
        start: point,
        end: first.end,
        height_start: height,
        ..first.clone()
    };
    level.walls[index].end = point;
    level.walls[index].height_end = height;
    level.walls.insert(index + 1, second);
    for opening in level.openings.iter_mut().filter(|o| o.wall == wall) {
        let after = opening
            .extent()
            .is_some_and(|extent| extent.start.in_metres() >= cut - SLACK);
        if after {
            opening.wall = new;
            opening.position = opening.position - at;
        }
    }
    // A dimension's end bound to the wall goes with the part it lies on: LH3D's point index says nothing sure of where.
    for measurement in &mut level.measurements {
        let ends = [measurement.start, measurement.end];
        for (end, binding) in ends.iter().zip(measurement.bindings.iter_mut()) {
            if let Some(binding) = binding
                && binding.element == wall
                && (end.truncate() - first.start).dot(first.direction()) > cut
            {
                binding.element = new;
            }
        }
    }
    if level.hidden.contains(&wall) {
        level.hidden.insert(new);
    }
    Ok("cut a wall".to_owned())
}

/// Cuts the room `room` of `level` along `cut`: the larger part keeps it, the other becomes the room `new`, nameless,
/// with the same floor.
fn split_room(level: &mut Level, room: Id, cut: &[DVec2], new: Id) -> Result<String, EditError> {
    let index = level
        .rooms
        .iter()
        .position(|r| r.id == room)
        .ok_or(EditError::NoElement(room))?;
    let (one, other) = level.rooms[index]
        .outline
        .split(cut)
        .ok_or(EditError::NotACut)?;
    let (larger, smaller) = if one.area() >= other.area() {
        (one, other)
    } else {
        (other, one)
    };
    if level.hidden.contains(&room) {
        level.hidden.insert(new);
    }
    let kept = &mut level.rooms[index];
    kept.outline = larger.counter_clockwise();
    let part = Room {
        id: new,
        name: String::new(),
        outline: smaller.counter_clockwise(),
        floor: kept.floor,
    };
    level.rooms.insert(index + 1, part);
    Ok("cut a room".to_owned())
}

/// Merges the room `other` of `level` into `keep`: one outline over both and the strips between their edges that face
/// across a wall at most ([`bridges`]), a hole narrower than that filled too (where a wall turns between them); its
/// corners theirs again where the union rounded them, none left in line along the seam.
fn merge_rooms(level: &mut Level, keep: Id, other: Id) -> Result<String, EditError> {
    const SAME: f64 = 1e-5;
    let find = |id: Id| {
        level
            .rooms
            .iter()
            .position(|r| r.id == id)
            .ok_or(EditError::NoElement(id))
    };
    let (kept, merged) = (find(keep)?, find(other)?);
    if kept == merged {
        return Err(EditError::SameRoom);
    }
    let first = level.rooms[kept].outline.clone().counter_clockwise();
    let second = level.rooms[merged].outline.clone().counter_clockwise();
    // Rooms facing each other across a wall, or a hair apart where they were drawn askew: the strip between their
    // facing edges joins them, as wide as the level's thickest wall at most.
    let reach = level
        .walls
        .iter()
        .map(|wall| wall.thickness.in_metres())
        .fold(0.0, f64::max)
        + MERGE_SLACK;
    let mut pieces = vec![first.points().to_vec(), second.points().to_vec()];
    pieces.extend(bridges(first.points(), second.points(), reach));
    // A room cut again from its seam has a corner on the seam its neighbour lacks, a hair off the line: each piece
    // takes the others' corners lying on its edges, and a seam is the same points on both sides.
    let all: Vec<DVec2> = pieces.iter().flatten().copied().collect();
    let outlines: Vec<Vec<DVec2>> = pieces
        .iter()
        .map(|piece| with_corners_on(piece, &all))
        .collect();
    let corners: Vec<DVec2> = outlines.iter().flatten().copied().collect();
    let shapes = crate::plan::shapes::union(&outlines);
    let [shape] = &shapes[..] else {
        return Err(EditError::NotTouching);
    };
    // Where the wall between them turns, its corner is left out of the strips, enclosed: a hole no wider than a wall
    // is filled; a wider one is the rooms'.
    if shape.holes.iter().any(|hole| narrowness(hole) > reach) {
        return Err(EditError::MergeLeavesHole);
    }
    let outline: Vec<DVec2> = shape
        .outline
        .iter()
        .map(|point| {
            corners
                .iter()
                .copied()
                .find(|corner| corner.distance(*point) < SAME)
                .unwrap_or(*point)
        })
        .collect();
    level.rooms[kept].outline = crate::geometry::Polygon::new(outline)
        .simplified()
        .counter_clockwise();
    level.rooms.remove(merged);
    Ok("merge rooms".to_owned())
}

/// How much wider than the level's thickest wall a gap between two rooms merged may be: rooms drawn a little apart
/// (metres).
const MERGE_SLACK: f64 = 0.02;

/// How wide a closed contour is: twice its area over its perimeter, its width for a long strip, its side for a square
/// (metres).
fn narrowness(contour: &[DVec2]) -> f64 {
    let perimeter: f64 = (0..contour.len())
        .map(|i| contour[i].distance(contour[(i + 1) % contour.len()]))
        .sum();
    if perimeter <= 0.0 {
        return 0.0;
    }
    2.0 * crate::plan::shapes::signed_area(contour).abs() / perimeter
}

/// The strips between the edges of `first` and `second` (both counter-clockwise) that face each other: parallel
/// within a degree, `second`'s outside `first` within `reach`, each strip where their lengths overlap, along `reach`
/// at least, `second`'s edge crossing into `first` by `reach` at most (rooms drawn askew, overlapping a hair). A strip
/// is four points: two on `first`'s edge, two on `second`'s.
fn bridges(first: &[DVec2], second: &[DVec2], reach: f64) -> Vec<Vec<DVec2>> {
    const SEAM: f64 = 1e-6;
    let parallel = 1f64.to_radians().cos();
    let edges = |points: &[DVec2]| -> Vec<(DVec2, DVec2)> {
        (0..points.len())
            .map(|i| (points[i], points[(i + 1) % points.len()]))
            .filter(|(a, b)| a.distance(*b) > SEAM)
            .collect()
    };
    let mut strips = Vec::new();
    for (a0, a1) in edges(first) {
        let length = a0.distance(a1);
        let along = (a1 - a0) / length;
        // Outward, the outline turning counter-clockwise.
        let out = DVec2::new(along.y, -along.x);
        for (b0, b1) in edges(second) {
            if (b1 - b0).normalize().dot(along) > -parallel {
                continue;
            }
            let (off0, off1) = ((b0 - a0).dot(out), (b1 - a0).dot(out));
            let (nearest, furthest) = (off0.min(off1), off0.max(off1));
            if furthest > reach || nearest < -reach || furthest <= SEAM {
                continue;
            }
            let (t0, t1) = ((b0 - a0).dot(along), (b1 - a0).dot(along));
            let (low, high) = (t0.min(t1).max(0.0), t0.max(t1).min(length));
            // Facing along less than a wall's thickness: rooms meeting by a corner, no strip.
            if high - low < reach {
                continue;
            }
            // The point of `first`'s edge, then of `second`'s, `t` along `first`'s; their own ends where they are.
            let on_first = |t: f64| match t {
                t if t <= 0.0 => a0,
                t if t >= length => a1,
                t => a0 + along * t,
            };
            let on_second = |t: f64| {
                if (t - t0).abs() <= SEAM {
                    b0
                } else if (t - t1).abs() <= SEAM {
                    b1
                } else {
                    b0 + (b1 - b0) * ((t - t0) / (t1 - t0))
                }
            };
            // Where `second`'s edge crosses `first`'s, the strip crosses itself: its two triangles, each filled under the
            // union's non-zero rule, the one inside `first` adding nothing.
            strips.push(vec![
                on_first(low),
                on_first(high),
                on_second(high),
                on_second(low),
            ]);
        }
    }
    strips
}

/// `outline` with those of `others` lying on its edges, within a micrometre and away from its own corners, put in
/// as corners of its own, in order along each edge.
fn with_corners_on(outline: &[DVec2], others: &[DVec2]) -> Vec<DVec2> {
    const SEAM: f64 = 1e-6;
    let mut points = Vec::with_capacity(outline.len() + others.len());
    for (index, &start) in outline.iter().enumerate() {
        let end = outline[(index + 1) % outline.len()];
        points.push(start);
        let edge = end - start;
        let length = edge.length();
        if length <= SEAM {
            continue;
        }
        let direction = edge / length;
        let mut on: Vec<(f64, DVec2)> = others
            .iter()
            .filter_map(|&point| {
                let along = (point - start).dot(direction);
                let off = (point - start).perp_dot(direction).abs();
                (along > SEAM && along < length - SEAM && off <= SEAM).then_some((along, point))
            })
            .collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.extend(on.into_iter().map(|(_, point)| point));
    }
    points
}

/// The openings of the walls `were`, as they were, moved onto `merged`, where they are in plan, turned where their
/// wall changed way.
fn rehome(level: &mut Level, were: &[Wall], merged: &Wall) {
    let along = merged.direction();
    for opening in &mut level.openings {
        let Some(was) = were.iter().find(|wall| wall.id == opening.wall) else {
            continue;
        };
        opening.wall = merged.id;
        // Unmoved where its wall's start and way did not change: no rounding of what stays.
        if was.start == merged.start && was.direction() == along {
            continue;
        }
        let at = was.start + was.direction() * opening.position.in_metres();
        opening.position = Length::metres((at - merged.start).dot(along));
        if was.direction().dot(along) < 0.0 {
            crate::cleanup::turn(opening);
        }
    }
}

/// How far apart the nearest ends of two walls may be for a forced merge to join them.
pub const FORCED_MERGE_REACH: Length = Length::metres(1.0);

/// How far the second wall of a forced merge may turn from the first's way, going on from their joint: a quarter
/// turn's half.
pub const FORCED_MERGE_TURN: Angle = Angle::radians(std::f64::consts::FRAC_PI_4);

/// Whether `second` goes on from `first` in line, end to end, within `slack` (metres) across and along, and a degree.
fn runs_on(first: &Wall, second: &Wall, slack: f64) -> bool {
    let direction = first.direction();
    let across = |point: DVec2| (point - first.start).perp_dot(direction).abs();
    let along = |point: DVec2| (point - first.start).dot(direction);
    let (low, high) = (
        along(second.start).min(along(second.end)),
        along(second.start).max(along(second.end)),
    );
    direction.perp_dot(second.direction()).abs() <= 1f64.to_radians().sin()
        && across(second.start) <= slack
        && across(second.end) <= slack
        && ((low - first.length().in_metres()).abs() <= slack || high.abs() <= slack)
}

/// Merges the wall `other` of `level` into `keep` ([`Edit::MergeWalls`]): checked unless `force`d. The merged wall
/// runs from the outer end of one to the outer end of the other, `keep`'s way unless only `other` holds doors or
/// windows drawn by meshes (turned round with a wall, they would turn round in 3D); each opening of both where it was
/// in plan, turned when its wall changed way; a dimension's end bound to `other` unbound, as when a wall is removed;
/// `keep`'s thickness and materials.
fn merge_walls(level: &mut Level, keep: Id, other: Id, force: bool) -> Result<String, EditError> {
    // In line and end to end, within a centimetre; one thickness, within a millimetre; tops meeting within a
    // centimetre.
    const IN_LINE: f64 = 0.01;
    const SAME_THICKNESS: f64 = 1e-3;
    let find = |id: Id| {
        level
            .walls
            .iter()
            .position(|w| w.id == id)
            .ok_or(EditError::NoElement(id))
    };
    let (kept, merged) = (find(keep)?, find(other)?);
    if kept == merged {
        return Err(EditError::SameWall);
    }
    let (first, second) = (level.walls[kept].clone(), level.walls[merged].clone());
    let direction = first.direction();
    // In line whichever is measured from: a short wall's own line, slightly turned, says little.
    let in_line = runs_on(&first, &second, IN_LINE) || runs_on(&second, &first, IN_LINE);
    // The joint: the nearest of their ends.
    let ends = |wall: &Wall| [(wall.start, wall.height_start), (wall.end, wall.height_end)];
    let (near_first, near_second) = [(0, 0), (0, 1), (1, 0), (1, 1)]
        .into_iter()
        .min_by(|&(a, i), &(b, j)| {
            let gap = |k: usize, l: usize| ends(&first)[k].0.distance(ends(&second)[l].0);
            gap(a, i).total_cmp(&gap(b, j))
        })
        .expect("four pairs of ends");
    let (joint_first, joint_second) = (ends(&first)[near_first], ends(&second)[near_second]);
    if force {
        // Going on from the joint: the second's way out of it within the turn of the first's way into it, so that
        // neither a wall folding back nor a piece within the first is merged.
        let into = joint_first.0 - ends(&first)[1 - near_first].0;
        let out = ends(&second)[1 - near_second].0 - joint_second.0;
        let turn = into.normalize_or_zero().dot(out.normalize_or_zero());
        if joint_first.0.distance(joint_second.0) > FORCED_MERGE_REACH.in_metres()
            || turn < FORCED_MERGE_TURN.in_radians().cos()
        {
            return Err(EditError::TooFarToMerge);
        }
        // Out of line, a wall standing at their joint would be left apart from the merged wall.
        let joint = [joint_first.0, joint_second.0];
        let held = level.walls.iter().any(|wall| {
            wall.id != keep
                && wall.id != other
                && [wall.start, wall.end].iter().any(|end| {
                    joint
                        .iter()
                        .any(|at| end.distance(*at) <= crate::plan::joins::NODE_TOLERANCE * 10.0)
                })
        });
        if !in_line && held {
            return Err(EditError::JointHeld);
        }
    } else {
        if !in_line {
            return Err(EditError::WallsNotInLine);
        }
        if (first.thickness - second.thickness).in_metres().abs() > SAME_THICKNESS {
            return Err(EditError::ThicknessDiffers);
        }
        if (joint_first.1 - joint_second.1).in_metres().abs() > IN_LINE {
            return Err(EditError::TopsDiffer);
        }
    }
    let meshed = |wall: Id| {
        level
            .openings
            .iter()
            .any(|o| o.wall == wall && o.filling.asset.is_some())
    };
    let reversed = second.direction().dot(direction) < 0.0;
    if reversed && meshed(keep) && meshed(other) {
        return Err(EditError::MeshWouldTurn);
    }
    // The outer ends: in line, the extremes along the kept wall (a wall within the other lengthens nothing); forced,
    // the other's far end for the kept wall's end at the joint.
    let (mut start, mut end) = (ends(&first)[0], ends(&first)[1]);
    let along = |point: DVec2| (point - first.start).dot(direction);
    if in_line {
        for end_of_second in ends(&second) {
            let at = along(end_of_second.0);
            if at > along(end.0) {
                end = end_of_second;
            } else if at < along(start.0) {
                start = end_of_second;
            }
        }
    } else {
        let far = ends(&second)[1 - near_second];
        if near_first == 1 {
            end = far;
        } else {
            start = far;
        }
    }
    // `keep`'s way, unless only the other wall has meshes and runs the other way.
    if reversed && meshed(other) {
        (start, end) = (end, start);
    }
    let wall = &mut level.walls[kept];
    (wall.start, wall.height_start) = start;
    (wall.end, wall.height_end) = end;
    let merged_wall = wall.clone();
    rehome(level, &[first, second], &merged_wall);
    crate::cleanup::unbind(level, other);
    level.walls.remove(merged);
    Ok("merge walls".to_owned())
}

/// Moves the element `id` of `level` by `by`, in plan; names what it did.
fn moved(level: &mut Level, id: Id, by: DVec2) -> Result<String, EditError> {
    if let Some(index) = level.walls.iter().position(|w| w.id == id) {
        move_wall(level, index, by, by);
        return Ok("move a wall".to_owned());
    }
    if let Some(index) = level.openings.iter().position(|o| o.id == id) {
        let along = level
            .wall(level.openings[index].wall)
            .map_or(Length::ZERO, |wall| {
                slid(&level.openings[index], wall, wall.direction().dot(by))
            });
        let opening = &mut level.openings[index];
        opening.position = opening.position + along;
        return Ok("move an opening".to_owned());
    }
    if let Some(room) = level.rooms.iter_mut().find(|r| r.id == id) {
        room.outline = room.outline.translated(by);
        return Ok("move a room".to_owned());
    }
    if let Some(hole) = level.slab_openings.iter_mut().find(|h| h.id == id) {
        hole.outline = hole.outline.translated(by);
        return Ok("move a slab opening".to_owned());
    }
    if let Some(object) = level.objects.iter_mut().find(|o| o.id == id) {
        object.position += by.extend(0.0);
        return Ok("move an object".to_owned());
    }
    Err(EditError::NoElement(id))
}

fn level_of(project: &Project, level: LevelRef) -> Option<&Level> {
    match level {
        LevelRef::Site => Some(&project.site),
        LevelRef::Storey(id) => project
            .storeys
            .iter()
            .find(|s| s.id == id)
            .map(|s| &s.level),
    }
}

fn level_of_mut(project: &mut Project, level: LevelRef) -> Option<&mut Level> {
    match level {
        LevelRef::Site => Some(&mut project.site),
        LevelRef::Storey(id) => project
            .storeys
            .iter_mut()
            .find(|s| s.id == id)
            .map(|s| &mut s.level),
    }
}

/// What a level holds at one moment: the site's elements, or a whole storey, its floor slab with its elements.
#[derive(Debug, Clone, PartialEq)]
enum Snapshot {
    Site(Level),
    Storey(Storey),
}

impl Snapshot {
    fn take(project: &Project, level: LevelRef) -> Option<Self> {
        match level {
            LevelRef::Site => Some(Self::Site(project.site.clone())),
            LevelRef::Storey(id) => project
                .storeys
                .iter()
                .find(|s| s.id == id)
                .cloned()
                .map(Self::Storey),
        }
    }

    fn level(&self) -> LevelRef {
        match self {
            Self::Site(_) => LevelRef::Site,
            Self::Storey(storey) => LevelRef::Storey(storey.id),
        }
    }

    /// Puts the snapshot back in `project`, in place of what its level holds now; nothing if the storey is gone.
    fn put_back(self, project: &mut Project) {
        match self {
            Self::Site(level) => project.site = level,
            Self::Storey(storey) => {
                if let Some(slot) = project.storeys.iter_mut().find(|s| s.id == storey.id) {
                    *slot = storey;
                }
            }
        }
    }
}

/// The snapshots of `levels`.
fn snapshots(project: &Project, levels: &[LevelRef]) -> Result<Vec<Snapshot>, EditError> {
    levels
        .iter()
        .map(|&level| Snapshot::take(project, level).ok_or(EditError::NoLevel))
        .collect()
}

/// An edit recorded: its name and the levels it changed, before and after.
#[derive(Debug, Clone)]
struct Entry {
    name: String,
    before: Vec<Snapshot>,
    after: Vec<Snapshot>,
}

impl Entry {
    fn levels(&self) -> Vec<LevelRef> {
        self.before.iter().map(Snapshot::level).collect()
    }
}

/// A drag under way: its last edit, its levels before it began, and after the last of its edits that applied.
#[derive(Debug, Clone)]
struct Drag {
    edit: Edit,
    name: String,
    before: Vec<Snapshot>,
    last: Vec<Snapshot>,
}

/// The edits applied to a project, to undo and redo them (journal/D-009).
#[derive(Debug, Clone, Default)]
pub struct History {
    done: Vec<Entry>,
    undone: Vec<Entry>,
    drag: Option<Drag>,
}

impl History {
    /// The most edits kept: the oldest is forgotten beyond.
    pub const DEPTH: usize = 200;

    /// Applies `edit` to `project` and records it; a new edit drops what could be redone. A drag under way is
    /// recorded first. The levels it changed, for the views to derive again.
    ///
    /// # Errors
    ///
    /// As [`apply`]: nothing is recorded and the project is left as it was.
    pub fn apply(
        &mut self,
        project: &mut Project,
        edit: &Edit,
    ) -> Result<Vec<LevelRef>, EditError> {
        self.end_drag(project);
        let before = snapshots(project, &edit.levels())?;
        let name = apply(project, edit)?;
        self.record(project, name, before);
        Ok(edit.levels())
    }

    /// Records an entry from `before` to the project as it is, unless nothing changed; whether it did.
    fn record(&mut self, project: &Project, name: String, before: Vec<Snapshot>) -> bool {
        let Ok(after) = snapshots(
            project,
            &before.iter().map(Snapshot::level).collect::<Vec<_>>(),
        ) else {
            return false;
        };
        if after == before {
            return false;
        }
        self.done.push(Entry {
            name,
            before,
            after,
        });
        if self.done.len() > Self::DEPTH {
            self.done.remove(0);
        }
        self.undone.clear();
        true
    }

    /// Takes back the last edit; the levels it changed, or `None` when there is nothing to undo. A drag under way is
    /// recorded first, and so taken back.
    pub fn undo(&mut self, project: &mut Project) -> Option<Vec<LevelRef>> {
        self.end_drag(project);
        let entry = self.done.pop()?;
        for snapshot in entry.before.clone() {
            snapshot.put_back(project);
        }
        let levels = entry.levels();
        self.undone.push(entry);
        Some(levels)
    }

    /// Applies again the last edit undone; the levels it changed, or `None` when there is nothing to redo.
    pub fn redo(&mut self, project: &mut Project) -> Option<Vec<LevelRef>> {
        self.end_drag(project);
        let entry = self.undone.pop()?;
        for snapshot in entry.after.clone() {
            snapshot.put_back(project);
        }
        let levels = entry.levels();
        self.done.push(entry);
        Some(levels)
    }

    /// What an undo would take back ("move a wall's end"), if anything.
    #[must_use]
    pub fn undo_name(&self) -> Option<&str> {
        self.done.last().map(|entry| entry.name.as_str())
    }

    /// What a redo would apply again, if anything.
    #[must_use]
    pub fn redo_name(&self) -> Option<&str> {
        self.undone.last().map(|entry| entry.name.as_str())
    }

    /// Shows `edit` as a drag's current state: applied from its levels as they were when the drag began, not recorded
    /// until [`History::end_drag`]. An edit of another element, another wall's end or other levels ends the drag under
    /// way first, and begins its own.
    ///
    /// # Errors
    ///
    /// As [`apply`]: the drag's last state that applied stays shown.
    pub fn drag(&mut self, project: &mut Project, edit: &Edit) -> Result<Vec<LevelRef>, EditError> {
        let levels = edit.levels();
        let same = |drag: &Drag| {
            drag.edit.same_gesture(edit)
                && drag
                    .before
                    .iter()
                    .map(Snapshot::level)
                    .eq(levels.iter().copied())
        };
        if self.drag.as_ref().is_some_and(|drag| !same(drag)) {
            self.end_drag(project);
        }
        let drag = if let Some(drag) = self.drag.take() {
            drag
        } else {
            let before = snapshots(project, &levels)?;
            Drag {
                edit: edit.clone(),
                name: String::new(),
                last: before.clone(),
                before,
            }
        };
        for snapshot in drag.before.clone() {
            snapshot.put_back(project);
        }
        match apply(project, edit) {
            Ok(name) => {
                let last = snapshots(project, &levels)?;
                self.drag = Some(Drag {
                    edit: edit.clone(),
                    name,
                    last,
                    ..drag
                });
                Ok(levels)
            }
            Err(error) => {
                for snapshot in drag.last.clone() {
                    snapshot.put_back(project);
                }
                self.drag = Some(drag);
                Err(error)
            }
        }
    }

    /// Records the drag under way as one edit; the levels it changed, or `None` when it changed nothing (no drag, or
    /// every step refused).
    pub fn end_drag(&mut self, project: &Project) -> Option<Vec<LevelRef>> {
        let drag = self.drag.take()?;
        let levels = drag.before.iter().map(Snapshot::level).collect();
        self.record(project, drag.name, drag.before)
            .then_some(levels)
    }

    /// Drops the drag under way, its levels put back as they were before it; the levels it changed.
    pub fn cancel_drag(&mut self, project: &mut Project) -> Option<Vec<LevelRef>> {
        let drag = self.drag.take()?;
        let levels = drag.before.iter().map(Snapshot::level).collect();
        for snapshot in drag.before {
            snapshot.put_back(project);
        }
        Some(levels)
    }

    /// Whether a drag is under way.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use proptest::prelude::*;
    use proptest::sample::Index;

    use super::{AxisEnd, Edit, EditError, Element, History, LevelRef};
    use crate::id::Id;
    use crate::model::Project;
    use crate::sample;
    use crate::units::Length;

    fn ground(project: &Project) -> LevelRef {
        LevelRef::Storey(project.storeys[0].id)
    }

    /// The sample's ground floor's longest wall without an opening.
    fn bare_wall(project: &Project) -> crate::model::Wall {
        let level = &project.storeys[0].level;
        level
            .walls
            .iter()
            .filter(|wall| !level.openings.iter().any(|opening| opening.wall == wall.id))
            .max_by(|a, b| a.length().in_metres().total_cmp(&b.length().in_metres()))
            .expect("the sample has a wall without opening")
            .clone()
    }

    #[test]
    fn the_first_floor_s_walls_line_up_on_the_ground_floor_s_in_one_undoable_edit() {
        let mut house = sample::house();
        // The first floor's east wall 2 cm off the ground floor's, as LH3D leaves walls.
        let east = house.storeys[1].level.walls[1].id;
        let upper = LevelRef::Storey(house.storeys[1].id);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level: upper,
                    id: east,
                    by: DVec2::new(0.02, 0.0),
                },
            )
            .unwrap();
        let moved = house.clone();
        let align = Edit::AlignWithBelow {
            storey: house.storeys[1].id,
        };
        assert_eq!(align.levels(), vec![upper]);
        history.apply(&mut house, &align).unwrap();
        let wall = house.storeys[1].level.wall(east).unwrap();
        assert!((wall.start.x - 9.0).abs() < 1e-9 && (wall.end.x - 9.0).abs() < 1e-9);
        history.undo(&mut house);
        assert_eq!(house, moved);
        // The ground floor has none below it.
        let ground = Edit::AlignWithBelow {
            storey: house.storeys[0].id,
        };
        assert_eq!(
            history.apply(&mut house, &ground),
            Err(EditError::NoStoreyBelow)
        );
    }

    #[test]
    fn a_wall_chosen_lines_up_on_the_storey_below_in_one_undoable_edit() {
        let mut house = sample::house();
        let storey = house.storeys[1].id;
        // The first floor's east wall moved 20 cm inside the ground floor's, its neighbours with it: beyond the
        // storey's reach.
        let east = house.storeys[1].level.walls[1].id;
        let mut history = History::default();
        let level = LevelRef::Storey(storey);
        let by = DVec2::new(-0.2, 0.0);
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: east,
                    by,
                },
            )
            .unwrap();
        let off = house.clone();
        let align = Edit::AlignWallWithBelow { storey, wall: east };
        assert_eq!(align.levels(), vec![LevelRef::Storey(storey)]);
        history.apply(&mut house, &align).unwrap();
        let wall = house.storeys[1].level.wall(east).unwrap();
        assert!((wall.start.x - 9.0).abs() < 1e-9 && (wall.end.x - 9.0).abs() < 1e-9);
        history.undo(&mut house);
        assert_eq!(house, off);
        // Farther than a chosen wall's reach, nothing below to line up on.
        let wall = house.storeys[1].level.walls[1].clone();
        house.storeys[1].level.walls[1] = crate::model::Wall {
            start: wall.start - DVec2::new(0.3, 0.0),
            end: wall.end - DVec2::new(0.3, 0.0),
            ..wall
        };
        assert_eq!(
            history.apply(&mut house, &align),
            Err(EditError::NoWallBelow)
        );
        let ground = Edit::AlignWallWithBelow {
            storey: house.storeys[0].id,
            wall: house.storeys[0].level.walls[0].id,
        };
        assert_eq!(
            history.apply(&mut house, &ground),
            Err(EditError::NoStoreyBelow)
        );
    }

    #[test]
    fn a_wall_chosen_that_would_overlap_another_or_is_missing_is_refused() {
        let mut house = sample::house();
        let storey = house.storeys[1].id;
        // A 6 cm lining against the first floor's south wall's inner face (y = 0.125): over the ground floor's south
        // wall's axis, within reach, it would lie inside the wall it lines.
        let mut lining = house.storeys[1].level.walls[0].clone();
        (lining.id, lining.start, lining.end) = (
            house.fresh_id(),
            DVec2::new(2.0, 0.155),
            DVec2::new(6.0, 0.155),
        );
        lining.thickness = Length::metres(0.06);
        let wall = lining.id;
        house.storeys[1].level.walls.push(lining);
        let before = house.clone();
        let mut history = History::default();
        assert_eq!(
            history.apply(&mut house, &Edit::AlignWallWithBelow { storey, wall }),
            Err(EditError::CannotAlign)
        );
        assert_eq!(house, before);
        let missing = Id::from_u128(u128::MAX);
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::AlignWallWithBelow {
                    storey,
                    wall: missing
                }
            ),
            Err(EditError::NoElement(missing))
        );
    }

    #[test]
    fn a_door_placed_on_a_wall_cuts_it() {
        use crate::model::{FillingKind, Opening};
        use crate::plan::{Layer, Symbols, drawing};
        let mut house = sample::house();
        let level = ground(&house);
        let wall = bare_wall(&house);
        let middle = wall.length().in_metres() / 2.0;
        // Across the wall at its middle, from face to face.
        let across: Vec<DVec2> = [-0.45, -0.2, 0.0, 0.2, 0.45]
            .iter()
            .map(|t| {
                wall.start
                    + wall.direction() * middle
                    + wall.direction().perp() * (t * wall.thickness.in_metres())
            })
            .collect();
        let walls_at = |house: &Project, point: DVec2| {
            drawing(&house.storeys[0].level, Symbols::default())
                .hit(point, 0.0, |layer| layer == Layer::Walls)
        };
        assert!(
            across
                .iter()
                .all(|point| walls_at(&house, *point) == Some(wall.id))
        );
        let door = Opening::new(
            house.fresh_id(),
            &wall,
            FillingKind::Door,
            Length::metres(middle),
        );
        History::default()
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(door),
                },
            )
            .unwrap();
        for point in &across {
            assert_eq!(walls_at(&house, *point), None, "{point:?}");
        }
        // In 3D, a hole through the wall: its volume less by the door's, 0.9 by 2.1 m by the wall's thickness.
        let volume = |house: &Project| -> f64 {
            crate::solid::project(
                house,
                &std::collections::BTreeMap::new(),
                &crate::library::Library::default(),
            )[1]
            .of(wall.id)
            .map(|part| part.mesh.volume())
            .sum()
        };
        let hole = 0.9 * 2.1 * wall.thickness.in_metres();
        let lost = volume(&sample::house()) - volume(&house);
        assert!((lost - hole).abs() < 1e-6, "{lost} for {hole}");
    }

    /// The volume of the floor slab of `house`'s storey `index`, as the 3D view builds it.
    fn slab_volume(house: &Project, index: usize) -> f64 {
        crate::solid::project(
            house,
            &std::collections::BTreeMap::new(),
            &crate::library::Library::default(),
        )[index + 1]
            .parts
            .iter()
            .filter(|part| part.surface == crate::solid::Surface::Slab)
            .map(|part| part.mesh.volume())
            .sum()
    }

    #[test]
    fn a_slab_opening_drawn_opens_the_slab() {
        use crate::geometry::Polygon;
        use crate::model::SlabOpening;
        let mut house = sample::house();
        let level = ground(&house);
        let before = slab_volume(&house, 0);
        let hole = SlabOpening {
            id: house.fresh_id(),
            outline: Polygon::rectangle(DVec2::new(2.0, 2.0), DVec2::new(1.0, 1.5)),
        };
        History::default()
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::SlabOpening(hole),
                },
            )
            .unwrap();
        let thickness = house.storeys[0]
            .floor
            .as_ref()
            .unwrap()
            .thickness
            .in_metres();
        let lost = before - slab_volume(&house, 0);
        assert!((lost - 1.5 * thickness).abs() < 1e-9, "{lost}");
    }

    #[test]
    fn a_storey_s_floor_follows_its_edited_outline() {
        let mut house = sample::house();
        let storey = house.storeys[0].id;
        // Along the walls' outer faces, as the Floor tool fills it.
        let outline =
            crate::plan::regions::around(&[&house.storeys[0].level], DVec2::new(2.0, 2.0)).unwrap();
        let mut floor = house.storeys[0].floor.clone().unwrap();
        floor.outline = outline.clone();
        History::default()
            .apply(
                &mut house,
                &Edit::SetFloor {
                    storey,
                    floor: Some(floor.clone()),
                },
            )
            .unwrap();
        let expected = outline.area() * floor.thickness.in_metres();
        assert!((slab_volume(&house, 0) - expected).abs() < 1e-9);
        assert!((outline.area() - 9.25 * 7.25).abs() < 1e-9);
    }

    #[test]
    fn hiding_is_an_edit_undone_and_gone_with_its_element() {
        let mut house = sample::house();
        let level = ground(&house);
        let (wall, door) = (
            house.storeys[0].level.walls[0].id,
            house.storeys[0].level.openings[0].id,
        );
        let hide = |id, hidden| Edit::SetHidden { level, id, hidden };
        let mut history = History::default();
        history.apply(&mut house, &hide(wall, true)).unwrap();
        assert!(house.storeys[0].level.hidden.contains(&wall));
        // With what goes with it: the door in the south wall.
        assert!(house.storeys[0].level.hidden_ids().contains(&door));
        history.undo(&mut house);
        assert!(house.storeys[0].level.hidden.is_empty(), "undone");
        // Shown again by an edit too.
        history.apply(&mut house, &hide(wall, true)).unwrap();
        history.apply(&mut house, &hide(wall, false)).unwrap();
        assert!(house.storeys[0].level.hidden.is_empty());
        // An element the level does not hold: refused.
        let nothing = Id::from_u128(999_999);
        assert_eq!(
            history.apply(&mut house, &hide(nothing, true)),
            Err(EditError::NoElement(nothing))
        );
        // Removed, its mark goes with it.
        history.apply(&mut house, &hide(wall, true)).unwrap();
        history
            .apply(&mut house, &Edit::Remove { level, id: wall })
            .unwrap();
        assert!(house.storeys[0].level.hidden.is_empty());
        assert_eq!(house.validate(), Vec::new());
    }

    #[test]
    fn a_wall_split_keeps_its_openings_on_their_sides() {
        // The south wall, 9 m, its door from 1.0 to 1.93; cut at 4 m.
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].clone();
        let door = house.storeys[0].level.openings[0].id;
        let new = Id::from_u128(0xc0_0001);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let ground_level = &house.storeys[0].level;
        let first = ground_level.wall(south.id).unwrap();
        let second = ground_level.wall(new).unwrap();
        assert_eq!(
            (first.start, first.end),
            (south.start, DVec2::new(4.0, 0.0))
        );
        assert_eq!(
            (second.start, second.end),
            (DVec2::new(4.0, 0.0), south.end)
        );
        assert_eq!(
            (second.thickness, second.materials),
            (south.thickness, south.materials)
        );
        // The door on the first, where it was; a window after the cut goes to the second, from its start.
        let held = ground_level.openings.iter().find(|o| o.id == door).unwrap();
        assert_eq!(held.wall, south.id);
        let mut house = sample::house();
        let mut window = house.storeys[0].level.openings[1].clone();
        window.id = Id::from_u128(0xc0_0002);
        window.wall = south.id;
        window.position = Length::metres(6.0);
        house.storeys[0].level.openings.push(window.clone());
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let moved = house.storeys[0]
            .level
            .openings
            .iter()
            .find(|o| o.id == window.id)
            .unwrap();
        assert_eq!((moved.wall, moved.position), (new, Length::metres(2.0)));
        // Its end's dimension binding follows the end, onto the second wall.
        let bound = &house.storeys[0].level.measurements[0].bindings;
        assert_eq!(bound[1].map(|b| (b.element, b.point)), Some((new, 1)));
        assert_eq!(house.validate(), Vec::new());
        // Undone whole.
        let mut house = sample::house();
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        history.undo(&mut house);
        assert_eq!(house, sample::house());
    }

    #[test]
    fn a_wall_split_takes_its_heights_along_a_slope_and_keeps_its_marks() {
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let new = Id::from_u128(0xc0_0001);
        // A top sloping from 2.0 m to 2.9 m over its 9 m; hidden.
        let wall = &mut house.storeys[0].level.walls[0];
        (wall.height_start, wall.height_end) = (Length::metres(2.0), Length::metres(2.9));
        house.storeys[0].level.hidden.insert(south);
        // An opening ending exactly at the cut stays on the first part.
        let door = house.storeys[0].level.openings[0].extent().unwrap();
        let at = door.start + door.width;
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at,
                    new,
                },
            )
            .unwrap();
        let ground_level = &house.storeys[0].level;
        let (first, second) = (
            ground_level.wall(south).unwrap(),
            ground_level.wall(new).unwrap(),
        );
        let height = 2.0 + 0.9 * at.in_metres() / 9.0;
        assert!((first.height_end.in_metres() - height).abs() < 1e-12);
        assert!((second.height_start.in_metres() - height).abs() < 1e-12);
        assert_eq!(second.height_end, Length::metres(2.9));
        assert!(ground_level.hidden.contains(&new), "hidden as the wall was");
        assert_eq!(ground_level.openings[0].wall, south);
        // An opening beginning exactly at the cut goes to the second part, from its start.
        let mut house = sample::house();
        let door = house.storeys[0].level.openings[0].extent().unwrap();
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: door.start,
                    new,
                },
            )
            .unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert_eq!(moved.wall, new);
        assert!(moved.extent().unwrap().start.in_metres().abs() < 1e-12);
        // A cut at an end, or past it: refused.
        for at in [0.0, 9.0, -0.1, 9.1] {
            let mut house = sample::house();
            let edit = Edit::SplitWall {
                level,
                wall: south,
                at: Length::metres(at),
                new,
            };
            assert_eq!(
                History::default().apply(&mut house, &edit),
                Err(EditError::CutAtEnd),
                "at {at}"
            );
        }
    }

    #[test]
    fn a_cut_through_an_opening_is_refused() {
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let door = house.storeys[0].level.openings[0].id;
        let new = Id::from_u128(0xc0_0001);
        assert_eq!(
            History::default().apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: Length::metres(1.5),
                    new
                }
            ),
            Err(EditError::CutThroughOpening(door))
        );
        assert_eq!(house, sample::house());
    }

    #[test]
    fn a_room_cut_edge_to_edge_makes_two() {
        let mut house = sample::house();
        let level = ground(&house);
        let living = house.storeys[0].level.rooms[0].clone();
        let new = Id::from_u128(0xc0_0003);
        // Across the living room (0.125..5.625 by 0.2..6.8), at y = 4, from edge to edge.
        let cut = vec![DVec2::new(0.125, 4.0), DVec2::new(5.625, 4.0)];
        History::default()
            .apply(
                &mut house,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut,
                    new,
                },
            )
            .unwrap();
        let rooms = &house.storeys[0].level.rooms;
        let kept = rooms.iter().find(|r| r.id == living.id).unwrap();
        let other = rooms.iter().find(|r| r.id == new).unwrap();
        assert_eq!(
            (kept.name.as_str(), other.floor),
            (living.name.as_str(), living.floor)
        );
        // The larger part keeps the name: 5.5 by 3.8 against 5.5 by 2.8.
        assert!(
            (kept.outline.area() - 5.5 * 3.8).abs() < 1e-9,
            "{:?}",
            kept.outline
        );
        assert!(
            (other.outline.area() - 5.5 * 2.8).abs() < 1e-9,
            "{:?}",
            other.outline
        );
        // Hidden, its other part hidden too.
        let mut hidden = sample::house();
        hidden.storeys[0].level.hidden.insert(living.id);
        let cut = vec![DVec2::new(0.125, 4.0), DVec2::new(5.625, 4.0)];
        History::default()
            .apply(
                &mut hidden,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut,
                    new,
                },
            )
            .unwrap();
        assert!(hidden.storeys[0].level.hidden.contains(&new));
        // A cut that does not reach the edge: refused.
        let short = vec![DVec2::new(0.125, 2.0), DVec2::new(3.0, 2.0)];
        assert_eq!(
            History::default().apply(
                &mut house,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut: short,
                    new: Id::from_u128(9)
                }
            ),
            Err(EditError::NotACut)
        );
    }

    #[test]
    fn two_walls_in_line_merge_into_one() {
        // The north wall, from (9, 7) to (0, 7), cut at x = 4, then merged back: the level as it was.
        let mut house = sample::house();
        let level = ground(&house);
        let before = house.storeys[0].level.clone();
        let north = before.walls[2].id;
        let new = Id::from_u128(0xd1_0001);
        let mut history = History::default();
        let cut = Edit::SplitWall {
            level,
            wall: north,
            at: Length::metres(5.0),
            new,
        };
        history.apply(&mut house, &cut).unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: north,
                    other: new,
                    force: false,
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level, before);
        // Merged the other way round: one wall over both, the second part's identifier kept, the openings where they
        // were in plan.
        let mut house = sample::house();
        history.apply(&mut house, &cut).unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: new,
                    other: north,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        assert_eq!(after.walls.len(), before.walls.len());
        let merged = after.wall(new).unwrap();
        let original = before.wall(north).unwrap();
        assert!(
            merged.start.distance(original.start) < 1e-9
                && merged.end.distance(original.end) < 1e-9,
            "{merged:?}"
        );
        let place = |level: &crate::model::Level, opening: &crate::model::Opening| {
            let wall = level.wall(opening.wall).unwrap();
            wall.start + wall.direction() * opening.position.in_metres()
        };
        for opening in before.openings.iter().filter(|o| o.wall == north) {
            let moved = after.openings.iter().find(|o| o.id == opening.id).unwrap();
            assert_eq!(moved.wall, new);
            assert!(place(after, moved).distance(place(&before, opening)) < 1e-9);
        }
    }

    #[test]
    fn a_wall_running_the_other_way_merges_with_its_doors_turned() {
        use crate::model::{FillingKind, Opening};
        // The south wall, from (0, 0) to (9, 0), cut at 4 m; its eastern part drawn again from (9, 0) back to (4, 0),
        // a door on it 1.5 m from (9, 0).
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let (new, door) = (Id::from_u128(0xd1_0003), Id::from_u128(0xd1_0004));
        let mut history = History::default();
        let cut = Edit::SplitWall {
            level,
            wall: south,
            at: Length::metres(4.0),
            new,
        };
        history.apply(&mut house, &cut).unwrap();
        let level_now = &house.storeys[0].level;
        assert!(
            level_now.openings.iter().all(|o| o.wall != new),
            "no opening east of x = 4"
        );
        let mut back = level_now.wall(new).unwrap().clone();
        (back.start, back.end) = (back.end, back.start);
        (back.height_start, back.height_end) = (back.height_end, back.height_start);
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(back.clone()),
                },
            )
            .unwrap();
        let placed = Opening::new(door, &back, FillingKind::Door, Length::metres(1.5));
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(placed.clone()),
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south,
                    other: new,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        let merged = after.wall(south).unwrap();
        assert!(
            merged.end.distance(glam::DVec2::new(9.0, 0.0)) < 1e-9,
            "{merged:?}"
        );
        let moved = after.openings.iter().find(|o| o.id == door).unwrap();
        let middle = |wall: &crate::model::Wall, opening: &Opening| {
            let extent = opening.extent().unwrap();
            wall.start + wall.direction() * (extent.start + extent.width / 2.0).in_metres()
        };
        assert!(middle(merged, moved).distance(glam::DVec2::new(7.5, 0.0)) < 1e-9);
        assert_ne!(
            moved.filling.leaf.hinges, placed.filling.leaf.hinges,
            "turned with its wall"
        );
    }

    #[test]
    fn a_merge_keeps_every_opening_where_it_is_in_plan() {
        use crate::model::Opening;
        // The south wall, from (0, 0) to (9, 0), with its door, cut at 4 m; the eastern part kept, the western one
        // merged into it: the kept wall's start goes back 4 m, the door stays where it was in plan.
        let mut house = sample::house();
        let level = ground(&house);
        let before = house.storeys[0].level.clone();
        let south = before.walls[0].id;
        let new = Id::from_u128(0xd1_0005);
        let mut history = History::default();
        let cut = Edit::SplitWall {
            level,
            wall: south,
            at: Length::metres(4.0),
            new,
        };
        history.apply(&mut house, &cut).unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: new,
                    other: south,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        let place = |level: &crate::model::Level, opening: &Opening| {
            let wall = level.wall(opening.wall).unwrap();
            wall.start + wall.direction() * opening.position.in_metres()
        };
        let doors: Vec<&Opening> = before.openings.iter().filter(|o| o.wall == south).collect();
        assert!(!doors.is_empty(), "the south wall holds the door");
        for opening in doors {
            let moved = after.openings.iter().find(|o| o.id == opening.id).unwrap();
            assert_eq!(moved.wall, new);
            assert!(place(after, moved).distance(place(&before, opening)) < 1e-9);
            assert_eq!(moved.filling, opening.filling, "not turned");
        }
    }

    #[test]
    fn a_door_with_a_mesh_keeps_its_way_when_its_wall_is_merged() {
        use crate::model::{AssetRef, FillingKind, Opening};
        // As `a_wall_running_the_other_way_merges_with_its_doors_turned`, the door drawn by a mesh: the merged wall
        // runs the door's wall's way, the door not turned; the kept wall's door, meshless, turned instead.
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let (new, door) = (Id::from_u128(0xd1_0006), Id::from_u128(0xd1_0007));
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut back = house.storeys[0].level.wall(new).unwrap().clone();
        (back.start, back.end) = (back.end, back.start);
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(back.clone()),
                },
            )
            .unwrap();
        let mut placed = Opening::new(door, &back, FillingKind::Door, Length::metres(1.5));
        placed.filling.asset = Some(AssetRef::Library("door".to_owned()));
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(placed.clone()),
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south,
                    other: new,
                    force: false,
                },
            )
            .unwrap();
        let after = &house.storeys[0].level;
        let merged = after.wall(south).unwrap();
        assert!(
            merged.start.distance(glam::DVec2::new(9.0, 0.0)) < 1e-9,
            "{merged:?}"
        );
        let moved = after.openings.iter().find(|o| o.id == door).unwrap();
        assert_eq!(moved.filling, placed.filling, "the meshed door not turned");
    }

    #[test]
    fn walls_with_meshes_running_opposite_ways_are_not_merged() {
        use crate::model::{AssetRef, FillingKind, Opening};
        // The south wall cut at 4 m, its eastern part drawn back, a door with a mesh on each part.
        let mut house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].id;
        let (new, door) = (Id::from_u128(0xd1_0006), Id::from_u128(0xd1_0007));
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut back = house.storeys[0].level.wall(new).unwrap().clone();
        (back.start, back.end) = (back.end, back.start);
        let mut placed = Opening::new(door, &back, FillingKind::Door, Length::metres(1.5));
        placed.filling.asset = Some(AssetRef::Library("door".to_owned()));
        for opening in &mut house.storeys[0].level.openings {
            if opening.wall == south {
                opening.filling.asset = Some(AssetRef::Library("door".to_owned()));
            }
        }
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(back.clone()),
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(placed.clone()),
                },
            )
            .unwrap();
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south,
                    other: new,
                    force: true
                }
            ),
            Err(EditError::MeshWouldTurn)
        );
    }

    #[test]
    fn a_forced_merge_neither_folds_nor_shortens_nor_leaves_a_wall_apart() {
        use crate::model::Wall;
        let house = sample::house();
        let level = ground(&house);
        let south = house.storeys[0].level.walls[0].clone();
        let piece = |start: [f64; 2], end: [f64; 2]| Wall {
            id: Id::from_u128(0xd4_0001),
            start: DVec2::from(start),
            end: DVec2::from(end),
            ..south.clone()
        };
        let forced = |other: Wall| {
            let mut house = sample::house();
            house.storeys[0].level.walls.push(other);
            History::default().apply(
                &mut house,
                &Edit::MergeWalls {
                    level,
                    keep: south.id,
                    other: Id::from_u128(0xd4_0001),
                    force: true,
                },
            )
        };
        // The south wall runs from (0, 0) to (9, 0): a piece within it, a wall folding back, a V of 40°.
        for other in [
            piece([7.0, 0.05], [8.5, 0.05]),
            piece([9.0, 0.0], [5.0, 0.5]),
            piece([9.0, 0.0], [6.70, -1.93]),
        ] {
            assert_eq!(
                forced(other.clone()),
                Err(EditError::TooFarToMerge),
                "{other:?}"
            );
        }
        // Cut at 4 m, its eastern part 5 cm off: merged, forced; with a partition standing at the joint, refused.
        let mut house = sample::house();
        let mut history = History::default();
        let new = Id::from_u128(0xd4_0002);
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: south.id,
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut part = house.storeys[0].level.wall(new).unwrap().clone();
        part.start.y += 0.05;
        part.end.y += 0.05;
        part.thickness = Length::metres(0.3);
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(part),
                },
            )
            .unwrap();
        let merge = Edit::MergeWalls {
            level,
            keep: south.id,
            other: new,
            force: true,
        };
        let mut free = house.clone();
        History::default().apply(&mut free, &merge).unwrap();
        let merged = free.storeys[0].level.wall(south.id).unwrap();
        assert_eq!(
            merged.thickness, south.thickness,
            "the kept wall's thickness"
        );
        assert!(
            merged.end.distance(DVec2::new(9.0, 0.05)) < 1e-9,
            "{merged:?}"
        );
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(Wall {
                        id: Id::from_u128(0xd4_0003),
                        start: DVec2::new(4.0, 0.0),
                        end: DVec2::new(4.0, 3.0),
                        ..south.clone()
                    }),
                },
            )
            .unwrap();
        assert_eq!(
            History::default().apply(&mut house, &merge),
            Err(EditError::JointHeld)
        );
    }

    #[test]
    fn walls_out_of_line_merge_only_when_forced() {
        use crate::model::Wall;
        let mut house = sample::house();
        let level = ground(&house);
        let north = house.storeys[0].level.walls[2].id;
        let new = Id::from_u128(0xd1_0008);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: north,
                    at: Length::metres(5.0),
                    new,
                },
            )
            .unwrap();
        // The western part's far end 5 cm off the line.
        let part = house.storeys[0].level.wall(new).unwrap().clone();
        let skewed = Wall {
            end: part.end + glam::DVec2::new(0.0, 0.05),
            ..part.clone()
        };
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(skewed.clone()),
                },
            )
            .unwrap();
        let merge = |house: &mut Project, keep: Id, other: Id, force: bool| {
            History::default().apply(
                house,
                &Edit::MergeWalls {
                    level,
                    keep,
                    other,
                    force,
                },
            )
        };
        assert_eq!(
            merge(&mut house.clone(), north, new, false),
            Err(EditError::WallsNotInLine)
        );
        let mut forced = house.clone();
        merge(&mut forced, north, new, true).unwrap();
        let merged = forced.storeys[0].level.wall(north).unwrap();
        assert!(merged.end.distance(skewed.end) < 1e-9, "{merged:?}");
        // In line, but its top lower where they meet: refused, unless forced.
        let low = Wall {
            height_start: Length::metres(2.0),
            ..part
        };
        let mut stepped = house.clone();
        History::default()
            .apply(
                &mut stepped,
                &Edit::Put {
                    level,
                    element: Element::Wall(low),
                },
            )
            .unwrap();
        assert_eq!(
            merge(&mut stepped.clone(), north, new, false),
            Err(EditError::TopsDiffer)
        );
        merge(&mut stepped, north, new, true).unwrap();
        // Forced or not, the south wall with the north one (7 m apart), or with the east one (a quarter turn): no.
        let walls: Vec<Id> = house.storeys[0].level.walls.iter().map(|w| w.id).collect();
        assert_eq!(
            merge(&mut house.clone(), walls[0], north, true),
            Err(EditError::TooFarToMerge)
        );
        assert_eq!(
            merge(&mut house.clone(), walls[0], walls[1], true),
            Err(EditError::TooFarToMerge)
        );
    }

    #[test]
    fn walls_in_line_merge_whichever_is_kept() {
        use crate::model::{Wall, WallMaterials};
        // A short wall turned half a degree, then a long one on from it along its end's line: in line measured from
        // the long one, though not from the short one's.
        let wall = |n: u128, start: [f64; 2], end: [f64; 2]| Wall {
            id: Id::from_u128(n),
            start: DVec2::from(start),
            end: DVec2::from(end),
            thickness: Length::metres(0.1),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: WallMaterials::default(),
        };
        let tilt = 0.5 * 0.5f64.to_radians().tan();
        let (short, long) = (0xd2_0001, 0xd2_0002);
        for (keep, other) in [(short, long), (long, short)] {
            let mut house = sample::house();
            let level = ground(&house);
            let walls = &mut house.storeys[0].level.walls;
            walls.push(wall(short, [2.0, -2.0], [2.5, -2.0 + tilt]));
            walls.push(wall(long, [2.5, -2.0 + tilt], [12.5, -2.0 + tilt]));
            let edit = Edit::MergeWalls {
                level,
                keep: Id::from_u128(keep),
                other: Id::from_u128(other),
                force: false,
            };
            History::default().apply(&mut house, &edit).unwrap();
            let merged = house.storeys[0]
                .level
                .wall(Id::from_u128(keep))
                .unwrap()
                .clone();
            let ends = [merged.start, merged.end];
            let expected = [DVec2::new(2.0, -2.0), DVec2::new(12.5, -2.0 + tilt)];
            assert!(
                expected
                    .iter()
                    .all(|e| ends.iter().any(|end| end.distance(*e) < 1e-9)),
                "{merged:?}"
            );
        }
    }

    #[test]
    fn walls_not_in_line_end_to_end_or_alike_are_not_merged() {
        let mut house = sample::house();
        let level = ground(&house);
        let walls: Vec<Id> = house.storeys[0].level.walls.iter().map(|w| w.id).collect();
        let merge = |house: &mut Project, keep: Id, other: Id| {
            History::default().apply(
                house,
                &Edit::MergeWalls {
                    level,
                    keep,
                    other,
                    force: false,
                },
            )
        };
        // The south and east walls meet at a corner; the south and north ones are parallel, 7 m apart.
        assert_eq!(
            merge(&mut house, walls[0], walls[1]),
            Err(EditError::WallsNotInLine)
        );
        assert_eq!(
            merge(&mut house, walls[0], walls[2]),
            Err(EditError::WallsNotInLine)
        );
        assert_eq!(
            merge(&mut house, walls[0], walls[0]),
            Err(EditError::SameWall)
        );
        // Cut, then one part thickened: refused.
        let new = Id::from_u128(0xd1_0002);
        History::default()
            .apply(
                &mut house,
                &Edit::SplitWall {
                    level,
                    wall: walls[0],
                    at: Length::metres(4.0),
                    new,
                },
            )
            .unwrap();
        let mut thick = house.storeys[0].level.wall(new).unwrap().clone();
        thick.thickness = Length::metres(0.3);
        History::default()
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Wall(thick),
                },
            )
            .unwrap();
        assert_eq!(
            merge(&mut house, walls[0], new),
            Err(EditError::ThicknessDiffers)
        );
    }

    #[test]
    fn two_rooms_touching_merge_into_one() {
        // The living room split at y = 4, then merged back: one room, its outline as before.
        let mut house = sample::house();
        let level = ground(&house);
        let living = house.storeys[0].level.rooms[0].clone();
        let new = Id::from_u128(0xc0_0003);
        let cut = vec![DVec2::new(0.125, 4.0), DVec2::new(5.625, 4.0)];
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut,
                    new,
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeRooms {
                    level,
                    keep: living.id,
                    other: new,
                },
            )
            .unwrap();
        let rooms = &house.storeys[0].level.rooms;
        assert_eq!(rooms.len(), 2, "the kitchen and the living room");
        let merged = rooms.iter().find(|r| r.id == living.id).unwrap();
        assert!((merged.outline.area() - living.outline.area()).abs() < 1e-9);
        assert_eq!(
            merged.outline.points().len(),
            4,
            "no point left on the seam: {:?}",
            merged.outline
        );
        assert_eq!(
            (merged.name.as_str(), merged.floor),
            (living.name.as_str(), living.floor)
        );
        let kitchen = rooms.iter().find(|r| r.id != living.id).unwrap().id;
        // With itself: refused.
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::MergeRooms {
                    level,
                    keep: living.id,
                    other: living.id
                }
            ),
            Err(EditError::SameRoom)
        );
        // The kitchen, across the partition (0.1 m thick, 0.125 m between the rooms' edges): merged, the floor under
        // the partition, the partition kept.
        let walls = house.storeys[0].level.walls.len();
        let area = |house: &Project, id: Id| {
            house.storeys[0]
                .level
                .rooms
                .iter()
                .find(|r| r.id == id)
                .unwrap()
                .outline
                .area()
        };
        let both = area(&house, living.id) + area(&house, kitchen);
        history
            .apply(
                &mut house,
                &Edit::MergeRooms {
                    level,
                    keep: living.id,
                    other: kitchen,
                },
            )
            .unwrap();
        let level_after = &house.storeys[0].level;
        assert_eq!(level_after.rooms.len(), 1);
        assert_eq!(level_after.walls.len(), walls);
        let merged = &level_after.rooms[0].outline;
        assert_eq!(merged.points().len(), 4, "{merged:?}");
        assert!(
            (merged.area() - (both + 0.125 * 6.6)).abs() < 1e-9,
            "{merged:?}"
        );
    }

    #[test]
    fn rooms_merge_across_a_wall_or_a_slight_misalignment_and_no_further() {
        use crate::geometry::Polygon;
        use crate::model::Room;
        let room = |n: u128, points: &[(f64, f64)]| Room {
            id: Id::from_u128(n),
            name: String::new(),
            outline: Polygon::new(points.iter().map(|&(x, y)| DVec2::new(x, y)).collect()),
            floor: None,
        };
        let merge = |east: Room| {
            let mut house = sample::house();
            let level = ground(&house);
            let rooms = &mut house.storeys[0].level.rooms;
            rooms.truncate(1);
            let west = rooms[0].id;
            rooms.push(east);
            History::default()
                .apply(
                    &mut house,
                    &Edit::MergeRooms {
                        level,
                        keep: west,
                        other: Id::from_u128(7),
                    },
                )
                .map(|_| house.storeys[0].level.rooms[0].outline.clone())
        };
        // The living room's east edge at x = 5.625, from y = 0.2 to 6.8; the level's thickest wall 0.25 m.
        // Turned by a fraction of a degree, 3 to 5 mm off: merged, the sliver between filled, eight corners.
        let slight = merge(room(
            7,
            &[(5.628, 1.0), (7.0, 1.0), (7.0, 5.0), (5.630, 5.0)],
        ))
        .unwrap();
        let sliver = f64::midpoint(0.003, 0.005) * 4.0;
        assert!(
            (slight.area() - (5.5 * 6.6 + 5.484 + sliver)).abs() < 1e-9,
            "{slight:?}"
        );
        assert_eq!(slight.points().len(), 8, "{slight:?}");
        // Askew and overlapping it by 2 mm at one end: no notch left.
        let askew = merge(room(
            7,
            &[(5.623, 1.0), (7.0, 1.0), (7.0, 5.0), (5.627, 5.0)],
        ))
        .unwrap();
        assert_eq!(askew.points().len(), 8, "{askew:?}");
        // Turned by 2 degrees, within reach all along: not facing, refused.
        let turned = 5.635 + 4.0 * 2f64.to_radians().tan();
        assert_eq!(
            merge(room(
                7,
                &[(5.635, 1.0), (7.0, 1.0), (7.0, 5.0), (turned, 5.0)]
            )),
            Err(EditError::NotTouching)
        );
        // Across 0.26 m, within the thickest wall and its slack: merged, the strip between filled where they face.
        let across = merge(room(
            7,
            &[(5.885, 1.0), (7.0, 1.0), (7.0, 5.0), (5.885, 5.0)],
        ))
        .unwrap();
        assert!(
            (across.area() - (5.5 * 6.6 + 1.375 * 4.0)).abs() < 1e-9,
            "{across:?}"
        );
        // Across 0.4 m: no wall that thick, refused.
        assert_eq!(
            merge(room(
                7,
                &[(6.025, 1.0), (7.0, 1.0), (7.0, 5.0), (6.025, 5.0)]
            )),
            Err(EditError::NotTouching)
        );
        // Beside it, facing none of its edges (past its north-east corner): refused.
        assert_eq!(
            merge(room(7, &[(5.7, 6.9), (7.0, 6.9), (7.0, 8.0), (5.7, 8.0)])),
            Err(EditError::NotTouching)
        );
        // Facing it along a centimetre only, across a wall's junction: no neck between them, refused.
        assert_eq!(
            merge(room(
                7,
                &[(5.875, 6.79), (7.0, 6.79), (7.0, 8.0), (5.875, 8.0)]
            )),
            Err(EditError::NotTouching)
        );
    }

    #[test]
    fn rooms_merge_round_the_corner_of_a_wall_between_them() {
        use crate::geometry::Polygon;
        use crate::model::Room;
        let room = |n: u128, points: &[(f64, f64)]| Room {
            id: Id::from_u128(n),
            name: String::new(),
            outline: Polygon::new(points.iter().map(|&(x, y)| DVec2::new(x, y)).collect()),
            floor: None,
        };
        let merge = |first: Room, second: Room| {
            let mut house = sample::house();
            let level = ground(&house);
            house.storeys[0].level.rooms = vec![first, second];
            History::default()
                .apply(
                    &mut house,
                    &Edit::MergeRooms {
                        level,
                        keep: Id::from_u128(1),
                        other: Id::from_u128(2),
                    },
                )
                .map(|_| house.storeys[0].level.rooms[0].outline.clone())
        };
        // A room in the corner of an L, the L's wall (0.25 m) turning between them: the corner's square filled.
        let l = room(
            1,
            &[
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 5.0),
                (5.0, 5.0),
                (5.0, 10.0),
                (0.0, 10.0),
            ],
        );
        let corner = room(2, &[(5.25, 5.25), (10.0, 5.25), (10.0, 10.0), (5.25, 10.0)]);
        let merged = merge(l, corner).unwrap();
        assert!((merged.area() - 100.0).abs() < 1e-9, "{merged:?}");
        // In a U, walls on three sides.
        let u = room(
            1,
            &[
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 10.0),
                (7.0, 10.0),
                (7.0, 3.0),
                (3.0, 3.0),
                (3.0, 10.0),
                (0.0, 10.0),
            ],
        );
        let inside = room(2, &[(3.25, 3.25), (6.75, 3.25), (6.75, 10.0), (3.25, 10.0)]);
        let merged = merge(u, inside).unwrap();
        assert!((merged.area() - 100.0).abs() < 1e-9, "{merged:?}");
    }

    #[test]
    fn rooms_merged_round_a_hole_are_refused_and_so_is_a_shared_corner() {
        use crate::geometry::Polygon;
        use crate::model::Room;
        let room = |n: u128, points: &[(f64, f64)]| Room {
            id: Id::from_u128(n),
            name: String::new(),
            outline: Polygon::new(points.iter().map(|&(x, y)| DVec2::new(x, y)).collect()),
            floor: None,
        };
        let mut house = sample::house();
        let level = ground(&house);
        // A U and the bar across its mouth: a hole between them.
        let u = room(
            1,
            &[
                (0.0, 0.0),
                (3.0, 0.0),
                (3.0, 3.0),
                (2.0, 3.0),
                (2.0, 1.0),
                (1.0, 1.0),
                (1.0, 3.0),
                (0.0, 3.0),
            ],
        );
        let bar = room(2, &[(0.0, 3.0), (3.0, 3.0), (3.0, 4.0), (0.0, 4.0)]);
        // A square sharing only the bar's corner.
        let corner = room(3, &[(3.0, 4.0), (4.0, 4.0), (4.0, 5.0), (3.0, 5.0)]);
        house.storeys[0].level.rooms = vec![u, bar, corner];
        let merge = |keep: u128, other: u128| Edit::MergeRooms {
            level,
            keep: Id::from_u128(keep),
            other: Id::from_u128(other),
        };
        assert_eq!(
            History::default().apply(&mut house, &merge(1, 2)),
            Err(EditError::MergeLeavesHole)
        );
        assert_eq!(
            History::default().apply(&mut house, &merge(2, 3)),
            Err(EditError::NotTouching)
        );
    }

    #[test]
    fn an_opening_dragged_stays_within_its_wall() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let width = door.extent().unwrap().width;
        let mut history = History::default();
        for (by, start) in [(100.0, wall.length() - width), (-100.0, Length::ZERO)] {
            history
                .drag(
                    &mut house,
                    &Edit::Move {
                        level,
                        id: door.id,
                        by: wall.direction() * by,
                    },
                )
                .unwrap();
            let extent = house.storeys[0].level.openings[0].extent().unwrap();
            assert!(
                (extent.start - start).in_metres().abs() < 1e-9,
                "{extent:?}"
            );
        }
    }

    #[test]
    fn a_wall_moved_carries_its_openings() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let by = DVec2::new(0.3, -0.2);
        History::default()
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: door.wall,
                    by,
                },
            )
            .unwrap();
        // Along its wall where it was, the wall having moved: in plan, moved with it.
        let moved = &house.storeys[0].level.openings[0];
        assert_eq!((moved.wall, moved.position), (door.wall, door.position));
        let wall = house.storeys[0].level.wall(door.wall).unwrap();
        let before = sample::house().storeys[0]
            .level
            .wall(door.wall)
            .unwrap()
            .start;
        assert!((wall.start - before - by).length() < 1e-12);
    }

    #[test]
    fn removing_a_wall_takes_its_openings_and_undo_gives_them_back() {
        let mut house = sample::house();
        let original = house.clone();
        let wall = house.storeys[0].level.openings[0].wall;
        let mut history = History::default();
        let level = ground(&house);
        history
            .apply(&mut house, &Edit::Remove { level, id: wall })
            .unwrap();
        let after = &house.storeys[0].level;
        assert!(after.wall(wall).is_none());
        assert!(after.openings.iter().all(|o| o.wall != wall));
        assert_eq!(
            after.openings.len(),
            original.storeys[0].level.openings.len() - 1
        );
        // The dimension bound to the wall keeps its points, unbound.
        assert_eq!(after.measurements[0].bindings, [None, None]);
        assert_eq!(
            after.measurements[0].start,
            original.storeys[0].level.measurements[0].start
        );
        assert_eq!(history.undo_name(), Some("remove a wall"));
        assert_eq!(history.undo(&mut house), Some(vec![level]));
        assert_eq!(house, original);
    }

    #[test]
    fn a_moved_end_carries_the_walls_joined_to_it() {
        // The sample's ground floor: four outer walls in a ring, south first, and a partition standing on the south
        // and north walls (a T at each end).
        let mut house = sample::house();
        let level = ground(&house);
        let walls = house.storeys[0].level.walls.clone();
        let (south, east, partition) = (&walls[0], &walls[1], &walls[4]);
        let window = house.storeys[0].level.openings[1].clone();
        assert_eq!(window.wall, east.id);
        let by = DVec2::new(0.5, 0.2);
        let edit = Edit::MoveWallEnd {
            level,
            wall: south.id,
            end: AxisEnd::End,
            to: south.end + by,
        };
        History::default().apply(&mut house, &edit).unwrap();
        let after = &house.storeys[0].level.walls;
        // The east wall's start, at the moved end's node, moves with it: the corner holds.
        assert_eq!(after[1].start, east.start + by);
        assert_eq!(after[1].end, east.end);
        // The partition's start, standing on the south wall at 5.7 m of its 9, moves as that point of its axis does.
        let along =
            (partition.start - south.start).dot(south.direction()) / south.length().in_metres();
        assert!((after[4].start - (partition.start + by * along)).length() < 1e-12);
        assert_eq!(after[4].end, partition.end);
        // The west and north walls are not joined to the end moved.
        assert_eq!(after[2], walls[2]);
        assert_eq!(after[3], walls[3]);
        // The east wall's window keeps its distance from the east wall's end, which stayed.
        let grown = after[1].length() - east.length();
        let moved = &house.storeys[0].level.openings[1];
        assert!((moved.position - window.position - grown).in_metres().abs() < 1e-12);
        // Every wall still joined: each has its footprint, the ring closed.
        assert_eq!(crate::plan::footprints(after).len(), after.len());
        // A wall moved whole carries both of its nodes and what stands on it.
        let mut house = sample::house();
        let by = DVec2::new(0.0, -0.4);
        let edit = Edit::Move {
            level,
            id: south.id,
            by,
        };
        History::default().apply(&mut house, &edit).unwrap();
        let after = &house.storeys[0].level.walls;
        assert_eq!(after[0].start, south.start + by);
        assert_eq!(after[1].start, east.start + by);
        assert_eq!(after[3].end, walls[3].end + by);
        assert_eq!(after[4].start, partition.start + by);
        assert_eq!(after[2], walls[2]);
        // The south wall's door moves with it, where it was along it; the east wall's window keeps its distance
        // from the east wall's end, which stayed.
        let door = &house.storeys[0].level.openings[0];
        assert_eq!(door.wall, south.id);
        assert_eq!(
            door.position,
            sample::house().storeys[0].level.openings[0].position
        );
        let grown = house.storeys[0].level.walls[1].length() - east.length();
        let moved = &house.storeys[0].level.openings[1];
        assert!((moved.position - window.position - grown).in_metres().abs() < 1e-12);
    }

    #[test]
    fn redo_gives_back_what_undo_took() {
        let mut house = sample::house();
        let mut history = History::default();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let edit = Edit::Move {
            level,
            id: wall,
            by: DVec2::new(0.0, 0.5),
        };
        history.apply(&mut house, &edit).unwrap();
        let moved = house.clone();
        history.undo(&mut house);
        assert_eq!(history.redo_name(), Some("move a wall"));
        assert_eq!(history.redo(&mut house), Some(vec![level]));
        assert_eq!(house, moved);
        assert_eq!(history.redo(&mut house), None);
    }

    #[test]
    fn an_edit_after_an_undo_drops_the_redo() {
        let mut house = sample::house();
        let mut history = History::default();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let by = DVec2::new(0.0, 0.5);
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: wall,
                    by,
                },
            )
            .unwrap();
        history.undo(&mut house);
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: wall,
                    by: -by,
                },
            )
            .unwrap();
        assert_eq!(history.redo_name(), None);
        assert_eq!(history.redo(&mut house), None);
    }

    #[test]
    fn an_edit_that_adds_an_issue_is_refused_and_changes_nothing() {
        let mut house = sample::house();
        let original = house.clone();
        let mut history = History::default();
        let level = ground(&house);
        // The door's wall shortened from its start to less than where the door stands.
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let to = wall.end - wall.direction() * 0.5;
        let edit = Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::Start,
            to,
        };
        assert!(matches!(
            history.apply(&mut house, &edit),
            Err(EditError::Refused(_))
        ));
        assert_eq!(house, original);
        assert_eq!(history.undo_name(), None);
        // An element of no level, or a level gone.
        let gone = Edit::Remove {
            level,
            id: crate::id::Id::from_u128(0xdead),
        };
        assert!(matches!(
            history.apply(&mut house, &gone),
            Err(EditError::NoElement(_))
        ));
        let nowhere = LevelRef::Storey(crate::id::Id::from_u128(0xdead));
        let edit = Edit::Remove {
            level: nowhere,
            id: wall.id,
        };
        assert_eq!(history.apply(&mut house, &edit), Err(EditError::NoLevel));
        assert_eq!(house, original);
    }

    #[test]
    fn issues_the_project_had_do_not_refuse_an_edit() {
        let mut house = sample::house();
        // An import's flaw: a room's outline crossing itself.
        let room = &mut house.storeys[0].level.rooms[0];
        let mut points = room.outline.points().to_vec();
        points.swap(0, 1);
        room.outline = crate::geometry::Polygon::new(points);
        assert_eq!(house.validate().len(), 1);
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let edit = Edit::Move {
            level,
            id: wall,
            by: DVec2::new(0.0, 0.1),
        };
        assert!(History::default().apply(&mut house, &edit).is_ok());
    }

    #[test]
    fn a_wall_s_openings_keep_their_distance_from_the_end_that_stays() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let mut history = History::default();
        // The start pulled back by a metre: the door stays where it was in plan.
        let to = wall.start - wall.direction();
        let edit = Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::Start,
            to,
        };
        history.apply(&mut house, &edit).unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert!(
            (moved.position - door.position - Length::metres(1.0))
                .in_metres()
                .abs()
                < 1e-12
        );
        // The end pushed on: nothing moves.
        let to = wall.end + wall.direction();
        let edit = Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::End,
            to,
        };
        let before = house.storeys[0].level.openings[0].position;
        history.apply(&mut house, &edit).unwrap();
        assert_eq!(house.storeys[0].level.openings[0].position, before);
    }

    #[test]
    fn an_opening_moves_along_its_wall_only() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let along = house.storeys[0].level.wall(door.wall).unwrap().direction();
        let by = along * 0.3 + along.perp() * 2.0;
        History::default()
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: door.id,
                    by,
                },
            )
            .unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert!(
            (moved.position - door.position - Length::metres(0.3))
                .in_metres()
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn a_drag_is_recorded_as_one_edit() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let mut history = History::default();
        for step in 1..=3 {
            let by = DVec2::new(0.0, 0.1 * f64::from(step));
            history
                .drag(
                    &mut house,
                    &Edit::Move {
                        level,
                        id: wall,
                        by,
                    },
                )
                .unwrap();
            assert!(history.dragging());
        }
        // Each step is applied from where the drag began, not on top of the last.
        let y =
            house.storeys[0].level.walls[0].start.y - original.storeys[0].level.walls[0].start.y;
        assert!((y - 0.3).abs() < 1e-12);
        assert_eq!(history.end_drag(&house), Some(vec![level]));
        assert_eq!(history.undo_name(), Some("move a wall"));
        history.undo(&mut house);
        assert_eq!(house, original);
        assert_eq!(history.undo_name(), None);
    }

    #[test]
    fn a_drag_refused_keeps_its_last_step_that_applied_and_a_cancel_drops_it() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let mut history = History::default();
        let end_to = |to| Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::End,
            to,
        };
        history
            .drag(&mut house, &end_to(wall.end + wall.direction() * 0.2))
            .unwrap();
        let shown = house.clone();
        // The wall shortened past its door: refused, the last step stays.
        let far = end_to(wall.start + wall.direction() * 0.05);
        assert!(history.drag(&mut house, &far).is_err());
        assert_eq!(house, shown);
        assert_eq!(history.cancel_drag(&mut house), Some(vec![level]));
        assert_eq!(house, original);
        assert_eq!(history.undo_name(), None);
    }

    #[test]
    fn a_drag_of_another_element_ends_the_one_under_way() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let along = house.storeys[0].level.wall(door.wall).unwrap().direction();
        let partition = house.storeys[0].level.walls[4].id;
        let mut history = History::default();
        history
            .drag(
                &mut house,
                &Edit::Move {
                    level,
                    id: door.id,
                    by: along * 0.2,
                },
            )
            .unwrap();
        // The partition dragged next, on the same level, without the first drag ended: the door stays moved.
        let by = DVec2::new(0.3, 0.0);
        history
            .drag(
                &mut house,
                &Edit::Move {
                    level,
                    id: partition,
                    by,
                },
            )
            .unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert!(
            (moved.position - door.position - Length::metres(0.2))
                .in_metres()
                .abs()
                < 1e-12
        );
        assert_eq!(history.end_drag(&house), Some(vec![level]));
        assert_eq!(history.undo_name(), Some("move a wall"));
        history.undo(&mut house);
        assert_eq!(history.undo_name(), Some("move an opening"));
    }

    #[test]
    fn a_drag_whose_every_step_was_refused_records_nothing() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let mut history = History::default();
        // The wall shortened past its door.
        let far = Edit::MoveWallEnd {
            level,
            wall: wall.id,
            end: AxisEnd::End,
            to: wall.start + wall.direction() * 0.05,
        };
        assert!(history.drag(&mut house, &far).is_err());
        assert_eq!(house, original);
        assert_eq!(history.end_drag(&house), None);
        assert_eq!(history.undo_name(), None);
    }

    #[test]
    fn an_undo_during_a_drag_takes_it_back() {
        let mut house = sample::house();
        let original = house.clone();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let mut history = History::default();
        history
            .drag(
                &mut house,
                &Edit::Move {
                    level,
                    id: wall,
                    by: DVec2::new(0.0, 0.2),
                },
            )
            .unwrap();
        let dragged = house.clone();
        assert_eq!(history.undo(&mut house), Some(vec![level]));
        assert!(!history.dragging());
        assert_eq!(house, original);
        history.redo(&mut house);
        assert_eq!(house, dragged);
    }

    #[test]
    fn a_roof_window_alone_is_not_removed() {
        let mut house = sample::house();
        let (index, storey) = house
            .storeys
            .iter_mut()
            .enumerate()
            .find(|(_, storey)| !storey.level.roofs.is_empty())
            .expect("the sample's roof");
        let window = crate::model::RoofWindow {
            id: Id::from_u128(0x5c1),
            name: String::new(),
            outline: vec![glam::DVec3::ZERO, glam::DVec3::X, glam::DVec3::Y],
            asset: None,
        };
        storey.level.roofs[0].windows.push(window);
        let level = LevelRef::at(&house, index + 1).unwrap();
        let before = house.clone();
        let edit = Edit::Remove {
            level,
            id: Id::from_u128(0x5c1),
        };
        assert_eq!(
            History::default().apply(&mut house, &edit),
            Err(EditError::NoElement(Id::from_u128(0x5c1)))
        );
        assert_eq!(house, before);
        // The roof removed takes it with it.
        let roof = house.storeys[index].level.roofs[0].id;
        History::default()
            .apply(&mut house, &Edit::Remove { level, id: roof })
            .unwrap();
        assert!(
            !house.storeys[index]
                .level
                .ids()
                .any(|id| id == Id::from_u128(0x5c1))
        );
    }

    #[test]
    fn a_level_is_named_by_its_storey_not_its_place() {
        let mut house = sample::house();
        let level = LevelRef::at(&house, 1).unwrap();
        assert_eq!(level, ground(&house));
        assert_eq!(LevelRef::at(&house, 0), Some(LevelRef::Site));
        assert_eq!(LevelRef::at(&house, house.storeys.len() + 1), None);
        let door = house.storeys[0].level.openings[0].id;
        assert_eq!(LevelRef::holding(&house, door), Some(level));
        // A storey put first: the edit still finds the ground floor.
        let extra = crate::model::Storey {
            id: crate::id::Id::from_u128(0x5707),
            ..house.storeys[1].clone()
        };
        let mut extra = extra;
        extra.level = crate::model::Level::default();
        extra.floor = None;
        house.storeys.insert(0, extra);
        History::default()
            .apply(&mut house, &Edit::Remove { level, id: door })
            .unwrap();
        assert!(house.storeys[1].level.openings.iter().all(|o| o.id != door));
    }

    #[test]
    fn a_put_adds_or_replaces_by_identifier() {
        let mut house = sample::house();
        let level = ground(&house);
        let mut history = History::default();
        let mut door = house.storeys[0].level.openings[0].clone();
        door.filling.leaf.flip_hinges();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(door.clone()),
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level.openings[0], door);
        assert_eq!(history.undo_name(), Some("change an opening"));
        door.id = crate::id::Id::from_u128(0xd002);
        door.position = door.position + Length::metres(2.0);
        let count = house.storeys[0].level.openings.len();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(door),
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level.openings.len(), count + 1);
        assert_eq!(history.undo_name(), Some("add an opening"));
        // An element put with another kind's identifier is refused: an identifier is used once.
        let mut room = house.storeys[0].level.rooms[0].clone();
        room.id = house.storeys[0].level.walls[0].id;
        let edit = Edit::Put {
            level,
            element: Element::Room(room),
        };
        assert!(matches!(
            history.apply(&mut house, &edit),
            Err(EditError::Refused(_))
        ));
    }

    #[test]
    fn the_history_keeps_its_last_edits() {
        let mut house = sample::house();
        let level = ground(&house);
        let wall = house.storeys[0].level.walls[0].id;
        let mut history = History::default();
        for _ in 0..=History::DEPTH {
            let edit = Edit::Move {
                level,
                id: wall,
                by: DVec2::new(0.0, 0.001),
            };
            history.apply(&mut house, &edit).unwrap();
        }
        let mut undone = 0;
        while history.undo(&mut house).is_some() {
            undone += 1;
        }
        assert_eq!(undone, History::DEPTH);
    }

    /// A generated choice: what to do, on which level and element, how far, one way or the other, and how (applied,
    /// dragged, or an undo instead).
    type Choice = (u8, Index, Index, f64, f64, bool, u8);

    /// An edit of the project as it stands, from a generated choice; `fresh` names an element it adds.
    fn edit_of(project: &Project, choice: Choice, fresh: Id) -> Option<Edit> {
        let (what, level, element, dx, dy, flag, _) = choice;
        let index = level.index(project.storeys.len() + 1);
        let level_ref = LevelRef::at(project, index)?;
        let level = super::level_of(project, level_ref)?;
        let by = DVec2::new(dx, dy);
        let pick = |count: usize| (count > 0).then(|| element.index(count));
        let put = |element| Edit::Put {
            level: level_ref,
            element,
        };
        Some(match what % 12 {
            0 => Edit::Move {
                level: level_ref,
                id: level.walls[pick(level.walls.len())?].id,
                by,
            },
            1 => {
                let wall = &level.walls[pick(level.walls.len())?];
                let (end, at) = if flag {
                    (AxisEnd::Start, wall.start)
                } else {
                    (AxisEnd::End, wall.end)
                };
                Edit::MoveWallEnd {
                    level: level_ref,
                    wall: wall.id,
                    end,
                    to: at + by,
                }
            }
            2 => {
                let ids: Vec<_> = level.ids().collect();
                Edit::Remove {
                    level: level_ref,
                    id: ids[pick(ids.len())?],
                }
            }
            3 => {
                let mut opening = level.openings[pick(level.openings.len())?].clone();
                if flag {
                    opening.filling.leaf.flip_side();
                } else {
                    // A copy along its wall, or the same moved: refused where it leaves its wall.
                    opening.id = fresh;
                    opening.position = opening.position + Length::metres(dx);
                }
                put(Element::Opening(opening))
            }
            4 => {
                let ids: Vec<_> = level
                    .openings
                    .iter()
                    .map(|e| e.id)
                    .chain(level.rooms.iter().map(|e| e.id))
                    .chain(level.slab_openings.iter().map(|e| e.id))
                    .chain(level.objects.iter().map(|e| e.id))
                    .collect();
                Edit::Move {
                    level: level_ref,
                    id: ids[pick(ids.len())?],
                    by,
                }
            }
            5 => {
                let mut wall = level.walls[pick(level.walls.len())?].clone();
                wall.thickness = wall.thickness * (1.0 + dx.abs() / 4.0);
                wall.height_end = wall.height_end + Length::metres(dy / 4.0);
                if flag {
                    // A new wall beside it, by its own axis.
                    wall.id = fresh;
                    wall.start += by;
                    wall.end += by;
                }
                put(Element::Wall(wall))
            }
            6 => {
                let mut room = level.rooms[pick(level.rooms.len())?].clone();
                room.name.push('+');
                if flag {
                    room.id = fresh;
                    room.outline = room.outline.translated(by);
                }
                put(Element::Room(room))
            }
            7 => {
                let mut object = level.objects[pick(level.objects.len())?].clone();
                object.rotation = object.rotation + crate::units::Angle::radians(dx);
                if flag {
                    object.id = fresh;
                    object.position += by.extend(dy);
                }
                put(Element::Object(object))
            }
            9 => Edit::CleanUpWalls {
                levels: vec![level_ref],
            },
            10 => aligning(level_ref, None)?,
            11 => aligning(level_ref, Some(level.walls[pick(level.walls.len())?].id))?,
            _ => floor_edit(project, level_ref, flag, by)?,
        })
    }

    /// The storey `level`'s walls aligned with the storey below, or its wall `wall` alone; `None` for the site.
    fn aligning(level: LevelRef, wall: Option<Id>) -> Option<Edit> {
        let LevelRef::Storey(storey) = level else {
            return None;
        };
        Some(match wall {
            None => Edit::AlignWithBelow { storey },
            Some(wall) => Edit::AlignWallWithBelow { storey, wall },
        })
    }

    /// The floor slab of the storey `level`, moved by `by` when `flag`, else removed; `None` for the site.
    fn floor_edit(project: &Project, level: LevelRef, flag: bool, by: DVec2) -> Option<Edit> {
        let LevelRef::Storey(storey) = level else {
            return None;
        };
        let floor = project
            .storeys
            .iter()
            .find(|s| s.id == storey)?
            .floor
            .clone();
        let floor = floor.filter(|_| flag).map(|mut floor| {
            floor.outline = floor.outline.translated(by);
            floor
        });
        Some(Edit::SetFloor { storey, floor })
    }

    fn choices() -> impl Strategy<Value = Vec<Choice>> {
        prop::collection::vec(
            (
                any::<u8>(),
                any::<Index>(),
                any::<Index>(),
                -2.0..2.0,
                -2.0..2.0,
                any::<bool>(),
                any::<u8>(),
            ),
            1..24,
        )
    }

    /// Plays `choices` on `house` through `history`: each an edit applied, a drag step, or an undo; after each, `check`
    /// is given the project before and after, and whether the step was refused.
    fn play(
        house: &mut Project,
        history: &mut History,
        choices: Vec<Choice>,
        mut check: impl FnMut(&Project, &Project, bool) -> Result<(), TestCaseError>,
    ) -> Result<(), TestCaseError> {
        for (n, choice) in choices.into_iter().enumerate() {
            let fresh = Id::from_u128(0xf000_0000 + n as u128);
            let before = house.clone();
            let refused = match choice.6 % 5 {
                0 => history.undo(house).is_none(),
                1 | 2 => match edit_of(house, choice, fresh) {
                    Some(edit) => history.drag(house, &edit).is_err(),
                    None => continue,
                },
                _ => match edit_of(house, choice, fresh) {
                    Some(edit) => history.apply(house, &edit).is_err(),
                    None => continue,
                },
            };
            check(&before, house, refused)?;
        }
        history.end_drag(house);
        Ok(())
    }

    proptest! {
        #[test]
        fn a_room_cut_twice_merges_back_across_its_seam(
            west in 1.0..6.0, east in 1.0..6.0, along in 0.05..0.95, slant in -1.0..1.0,
        ) {
            // The living room (x from 0.125 to 5.625, y from 0.2 to 6.8) cut from its west edge to its east, its points
            // as the app gives them, through `f32`; then its part above cut again from a point of the seam up to its
            // top edge. The part below merges with each of the two above: they share a stretch of the seam.
            let through_f32 = |point: DVec2| point.as_vec2().as_dvec2();
            let mut house = sample::house();
            let level = ground(&house);
            let living = house.storeys[0].level.rooms[0].clone();
            let (start, end) = (
                through_f32(DVec2::new(0.125, west)),
                through_f32(DVec2::new(5.625, east)),
            );
            let first = Id::from_u128(0xd0_0001);
            let mut history = History::default();
            history
                .apply(&mut house, &Edit::SplitRoom { level, room: living.id, cut: vec![start, end], new: first })
                .unwrap();
            let rooms = &house.storeys[0].level.rooms;
            let outline = |id: Id| rooms.iter().find(|room| room.id == id).unwrap().outline.clone();
            let (above, below) = if outline(first).points().iter().any(|p| p.y > 6.7) {
                (first, living.id)
            } else {
                (living.id, first)
            };
            let above_outline = outline(above);
            let on = above_outline.closest(through_f32(start + (end - start) * along)).unwrap();
            let top = above_outline.closest(DVec2::new(on.x + slant, 6.8)).unwrap();
            prop_assume!(top.y > 6.79 && (top.x - 0.125).abs() > 0.05 && (top.x - 5.625).abs() > 0.05);
            let second = Id::from_u128(0xd0_0002);
            history
                .apply(&mut house, &Edit::SplitRoom { level, room: above, cut: vec![on, top], new: second })
                .unwrap();
            for other in [above, second] {
                let mut merged = house.clone();
                let area = |house: &Project, id: Id| {
                    house.storeys[0].level.rooms.iter().find(|room| room.id == id).unwrap().outline.area()
                };
                let both = area(&merged, below) + area(&merged, other);
                History::default()
                    .apply(&mut merged, &Edit::MergeRooms { level, keep: below, other })
                    .map_err(|error| TestCaseError::fail(format!("{other:?}: {error}")))?;
                prop_assert!((area(&merged, below) - both).abs() < 1e-6);
            }
        }

        #[test]
        fn a_wall_moved_whole_keeps_its_openings_where_they_are_along_it(
            level in any::<Index>(), wall in any::<Index>(), dx in -2.0..2.0, dy in -2.0..2.0,
        ) {
            let mut house = sample::house();
            let index = level.index(house.storeys.len() + 1);
            let level = LevelRef::at(&house, index).unwrap();
            let walls = &super::level_of(&house, level).unwrap().walls;
            prop_assume!(!walls.is_empty());
            let id = walls[wall.index(walls.len())].id;
            let before = super::level_of(&house, level).unwrap().openings.clone();
            let edit = Edit::Move { level, id, by: DVec2::new(dx, dy) };
            if History::default().apply(&mut house, &edit).is_ok() {
                let after = &super::level_of(&house, level).unwrap().openings;
                for (before, after) in before.iter().zip(after).filter(|(o, _)| o.wall == id) {
                    prop_assert_eq!(before.position, after.position);
                }
            }
        }

        #[test]
        fn every_edit_undone_gives_the_project_back(choices in choices()) {
            let original = sample::house();
            let mut house = original.clone();
            let mut history = History::default();
            play(&mut house, &mut history, choices, |_, _, _| Ok(()))?;
            let edited = house.clone();
            let mut undone = 0;
            while history.undo(&mut house).is_some() {
                undone += 1;
            }
            prop_assert_eq!(&house, &original);
            // As many redone as undone here: edits undone during the play may lie beyond.
            for _ in 0..undone {
                prop_assert!(history.redo(&mut house).is_some());
            }
            prop_assert_eq!(&house, &edited);
        }

        #[test]
        fn every_edit_keeps_the_project_valid(choices in choices()) {
            let mut house = sample::house();
            let mut history = History::default();
            play(&mut house, &mut history, choices, |_, after, _| {
                prop_assert_eq!(after.validate(), Vec::new());
                Ok(())
            })?;
        }
    }

    #[test]
    fn adding_an_object_is_undone() {
        // An object of our library placed from the catalogue (lot 5f): one edit, undone as any.
        let mut house = crate::sample::house();
        let before = house.clone();
        let level = LevelRef::Storey(house.storeys[0].id);
        let tree = crate::model::Object {
            id: house.fresh_id(),
            name: "Broadleaf tree".to_owned(),
            asset: Some(crate::model::AssetRef::Library("broadleaf-tree".to_owned())),
            position: glam::DVec3::new(3.0, 3.0, 0.0),
            rotation: crate::units::Angle::ZERO,
            size: glam::DVec3::new(6.2, 6.2, 7.7),
        };
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Object(tree.clone()),
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level.objects.last(), Some(&tree));
        history.undo(&mut house);
        assert_eq!(house, before);
    }
}
