//! Editing the model (journal/D-new-editing): an edit is a value saying what changes, in the model's terms; one
//! function applies it with its consequences, or refuses it and leaves the project as it was. A history undoes and
//! redoes edits by keeping the levels they changed, before and after, so that an undo is exact by construction.

use std::collections::HashMap;

use glam::DVec2;

use crate::id::Id;
use crate::model::{
    FloorSlab, Issue, Level, Object, Opening, Project, Room, SlabOpening, Storey, Wall,
};
use crate::plan::joins::{self, Which};
use crate::units::Length;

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

/// A change of the model, in its own terms (journal/D-new-editing).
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
    /// Marks the element `id` of `level` hidden, or shown again (journal/D-005, R-new-hidden): an edit, undone as
    /// any other.
    SetHidden {
        /// The level.
        level: LevelRef,
        /// The element.
        id: Id,
        /// Whether it is hidden.
        hidden: bool,
    },
    /// Cleans up the walls of `levels` (journal/D-new-editing, [`crate::cleanup`]): walls drawn twice merged, jogs
    /// shorter than their thickness removed, ends a hair apart joined, runs nearly straight put in line; openings kept
    /// where they are in plan, or slid back within a wall shortened past them.
    CleanUpWalls {
        /// The levels, every one the user asked for at once.
        levels: Vec<LevelRef>,
    },
    /// Sets the floor slab of the storey `storey`, or removes it (`None`).
    SetFloor {
        /// The storey.
        storey: Id,
        /// Its new floor slab.
        floor: Option<FloorSlab>,
    },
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
            | Self::SetHidden { level, .. } => vec![*level],
            Self::SetFloor { storey, .. } => vec![LevelRef::Storey(*storey)],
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
        Edit::SetFloor { .. } | Edit::CleanUpWalls { .. } => unreachable!("handled above"),
    }
}

/// The walls an edit moving the wall `wall` of `level` moves: itself, and what is joined to the end `end` that moves,
/// or to both when it moves whole (`None`): the walls' ends at those nodes, and those standing on it. Snapping leaves
/// them all out, as they move with it (journal/D-new-editing).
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

/// The edits applied to a project, to undo and redo them (journal/D-new-editing).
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
            crate::solid::project(house, &std::collections::BTreeMap::new())[1]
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
        crate::solid::project(house, &std::collections::BTreeMap::new())[index + 1]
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
        Some(match what % 10 {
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
            _ => floor_edit(project, level_ref, flag, by)?,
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
}
