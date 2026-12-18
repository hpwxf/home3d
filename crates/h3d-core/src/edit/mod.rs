//! Editing the model (journal/D-009): an edit is a value saying what changes, in the model's terms; one
//! function applies it with its consequences, or refuses it and leaves the project as it was. A history undoes and
//! redoes edits by keeping the levels they changed, before and after, so that an undo is exact by construction.
//!
//! Here, the edits, their errors and [`apply`]; each family of edits in a module of its own (lot 9e): `elements`
//! (put, removed, moved; an underlay given to another level, lot 9j), `walls` (an end moved, a wall cut, walls
//! merged), `regions` (rooms cut and merged), `follow` (rooms, slab openings and floor slabs following the walls an
//! edit moved), `history` ([`History`]), `storeys` (storeys added, removed and set, lot 9i), `copy` (elements copied
//! to another level, lot 9p).

use std::collections::HashMap;

use glam::DVec2;

use crate::id::Id;
use crate::model::{
    FloorSlab, Issue, Level, MaterialSlot, Measurement, Object, Opening, Project, Roof, Room,
    SlabOpening, Stair, Storey, Text, Underlay, Wall,
};
use crate::units::Length;

mod copy;
mod elements;
mod follow;
mod gables;
mod history;
mod layers;
mod materials;
mod regions;
mod storeys;
mod walls;

use elements::{built, moved, put, put_several, remove, remove_several, underlay_to_level};
use regions::{merge_rooms, split_room};
use walls::{merge_walls, move_wall, split_wall};

pub use history::History;
pub use materials::material_of;
pub use walls::{FORCED_MERGE_REACH, FORCED_MERGE_TURN, carried};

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
    /// A wall, boxed: the largest element, and an edit holding one moves often.
    Wall(Box<Wall>),
    /// An opening, in one of the level's walls.
    Opening(Opening),
    /// A room.
    Room(Room),
    /// A hole in the storey's floor slab.
    SlabOpening(SlabOpening),
    /// A placed object.
    Object(Object),
    /// A roof, with its windows (lot 9g).
    Roof(Roof),
    /// A dimension line (lot 9g).
    Measurement(Measurement),
    /// An image under the plan (lot 9g).
    Underlay(Underlay),
    /// A stair, standing on the level (lot 9h; its tool, lot 9m).
    Stair(Stair),
    /// A free text on the level's plan (lot 9h; its tool, lot 9q).
    Text(Text),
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
            Self::Roof(e) => e.id,
            Self::Measurement(e) => e.id,
            Self::Underlay(e) => e.id,
            Self::Stair(e) => e.id,
            Self::Text(e) => e.id,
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
            Self::Roof(_) => "a roof",
            Self::Measurement(_) => "a measurement",
            Self::Underlay(_) => "an underlay",
            Self::Stair(_) => "a stair",
            Self::Text(_) => "a text",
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
    /// wall replaced keeps its openings' distances from its start, and carries nothing joined to it; the rooms, slab
    /// openings and floor slab on its faces follow them.
    Put {
        /// The level.
        level: LevelRef,
        /// The element added or replacing.
        element: Element,
    },
    /// Removes the element `id` from `level`: a wall with its openings, a roof with its windows; a measurement, an
    /// underlay or a panel too. A measurement's end bound to an element removed is unbound, its point kept. An
    /// imported roof window alone is refused: it belongs to its roof's imported shape (journal/D-005); a window
    /// placed on a slope goes alone (lot 9l).
    Remove {
        /// The level.
        level: LevelRef,
        /// The element.
        id: Id,
    },
    /// Removes several elements at once, each as [`Edit::Remove`] removes it, as one edit undone at once (lot 9g): the
    /// selection deleted. An element already taken by another of them (a wall's opening, a roof's window) is passed
    /// over; one its level does not hold refuses the whole edit. A storey's floor slab is given as its storey's
    /// identifier on that storey's level (journal/D-009, R27).
    RemoveSeveral {
        /// The elements, each with its level: a storey's and the site's objects drawn under it may go together.
        elements: Vec<(LevelRef, Id)>,
    },
    /// Moves one end of the wall `wall` to `to`, in plan. The other walls' ends at that end's node move by as much,
    /// and those standing on the wall (a T) as the point of its axis they stand at does; each wall's openings keep
    /// their distance from its end that does not move. The rooms, slab openings and floor slab on the faces of the
    /// walls moved follow them.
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
    /// [`Edit::MoveWallEnd`] carries them, and the rooms, slab openings and floor slab on their faces; a room's or a
    /// slab opening's outline; an object; an opening slides along its wall by the part of `by` along it; a free text;
    /// a measurement whole, its ends unbound (lot 9q).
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
    /// Marks several elements hidden, or shown again, as one edit undone at once (lot 9y): a heading of the Elements
    /// list. One its level does not hold refuses the whole edit; one marked already as asked is left as it is.
    SetHiddenSeveral {
        /// The elements, each with its level.
        elements: Vec<(LevelRef, Id)>,
        /// Whether they are hidden.
        hidden: bool,
    },
    /// Adds `layer` after the project's layers (journal/D-013); its name must not be empty.
    AddLayer {
        /// The layer, its identifier fresh.
        layer: crate::model::Layer,
    },
    /// Renames the layer `layer`; a name left empty is refused.
    RenameLayer {
        /// The layer.
        layer: Id,
        /// Its new name.
        name: String,
    },
    /// Removes the layer `layer`, its elements going to the first layer once it is gone; the last layer is refused.
    RemoveLayer {
        /// The layer.
        layer: Id,
    },
    /// Puts several elements, each with its level, on the layer `layer`, as one edit; one its level does not hold
    /// refuses the whole edit.
    SetLayer {
        /// The elements, each with its level.
        elements: Vec<(LevelRef, Id)>,
        /// The layer.
        layer: Id,
    },
    /// Applies `edit`, then puts on `layer` what it added that its level puts on no layer yet, as one edit: what the
    /// user draws lands on the layer chosen (journal/D-013). A cut's new half keeps its source's layer.
    OnLayer {
        /// The layer.
        layer: Id,
        /// The edit.
        edit: Box<Edit>,
    },
    /// Cleans up the walls of `levels` (journal/D-009, [`crate::cleanup`]): walls drawn twice merged, jogs
    /// shorter than their thickness removed, ends a hair apart joined, runs nearly straight put in line; openings kept
    /// where they are in plan, or slid back within a wall shortened past them.
    CleanUpWalls {
        /// The levels, every one the user asked for at once.
        levels: Vec<LevelRef>,
    },
    /// Lines the walls of the storey `storey` up on those of the storey below it (journal/D-009, [`crate::align`]):
    /// each wall within reach of one below put on it, the others nearly square squared, the joints they hold seated
    /// again; refused on the lowest storey.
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
    /// Adds `storey` among the project's storeys, in the order of its elevation (lot 9i): the storeys above it moved
    /// up by as much as it reaches into the next one, so that it is inserted rather than overlapping. A storey added
    /// above another (its elevation that one's top) moves the storeys above by its height; one added under the lowest
    /// moves nothing; one added inside the storey below ends that one at its floor. Every storey is snapshotted
    /// ([`Edit::whole`]).
    AddStorey {
        /// The storey, its identifier new to the project.
        storey: Box<Storey>,
    },
    /// Removes the storey `storey` with all it holds (lot 9i); over a storey, the storeys above it moved down by as
    /// much as lay from its floor to the next storey's, so that the next takes its place; the lowest removed, the
    /// others stay. The last storey is never removed. Stairs reaching it reach the next one up instead, derived
    /// (journal/D-005); the next storey keeps its floor slab.
    RemoveStorey {
        /// The storey.
        storey: Id,
    },
    /// Renames the storey `storey`, sets its elevation and height (lot 9i): the storeys above it move with its top,
    /// and the storey below it, when its top met this storey's floor or would pass it, ends at it, its height
    /// following. Its floor lowered to the storey below's floor or under it is refused.
    SetStorey {
        /// The storey.
        storey: Id,
        /// Its name.
        name: String,
        /// Its floor's elevation, absolute.
        elevation: Length,
        /// Its height, from its floor to the next storey's.
        height: Length,
    },
    /// Takes the underlay `underlay` from the level `from` to the level `to` (lot 9j), as it lies in plan: a level's
    /// plan given to another, its hidden mark with it.
    UnderlayToLevel {
        /// The underlay.
        underlay: Id,
        /// The level holding it.
        from: LevelRef,
        /// The level it goes to.
        to: LevelRef,
    },
    /// Puts several elements in `level`, each as [`Edit::Put`] puts it, in order, as one edit undone at once (lot
    /// 9n): a wall drawn by its face with the wall before it, whose end goes to the corner their axes make.
    PutSeveral {
        /// The level.
        level: LevelRef,
        /// The elements added or replacing, in order; the edit is named after the last.
        elements: Vec<Element>,
    },
    /// Sets the material of one surface of an element of `level`, a material of the project's, or takes it off
    /// (`None`: the front end's palette colours it) (lot 9k): undone alone, the element's other surfaces and its
    /// shape as they were.
    SetMaterial {
        /// The level.
        level: LevelRef,
        /// The surface.
        slot: MaterialSlot,
        /// Its new material.
        material: Option<Id>,
    },
    /// Copies the elements `ids` of `from` into `to`, as one edit (lot 9p): each copy at the same place in plan and the
    /// same height above its level's floor (journal/D-005), under an identifier of its own, `fresh` and those after
    /// it in order, which must be free ([`Project::fresh_id`] gives such a start): the edit says the identifiers it
    /// gives, a value the tests replay. A wall's openings go with it,
    /// re-pointed to its copy, a roof's windows with it; an opening or a roof window without its host is passed over.
    /// A measurement's end bound to an element copied is bound to its copy, to another unbound. A wall's end at its
    /// storey's top (under the floor slab above, or the top storey's height) goes to the top of the storey copied
    /// into; other heights are kept.
    /// Nothing is joined to the walls already there. Refused into `from` itself, or with nothing to copy.
    CopyToLevel {
        /// The level the elements are on.
        from: LevelRef,
        /// The elements, each on `from`; their order does not matter.
        ids: Vec<Id>,
        /// The level the copies go to.
        to: LevelRef,
        /// The first copy's identifier.
        fresh: Id,
    },
    /// Copies the outer walls of the storey under `storey` onto it, without their openings, as
    /// [`Edit::CopyToLevel`] copies walls (lot 9p): a storey drawn over the one below starts from its envelope. A
    /// wall is outer when one of its faces looks out of the storey and the other in, as
    /// [`crate::align::outer_side`] tells; one already drawn on `storey` (a wall there in line with it and overlapping
    /// it) is passed over, the edit's name saying how many. Refused on the lowest storey, or with no outer wall left
    /// to copy.
    WallsFromBelow {
        /// The storey the walls are copied onto.
        storey: Id,
        /// The first copy's identifier, as [`Edit::CopyToLevel`]'s.
        fresh: Id,
    },
    /// Closes the gables of a generated roof with walls rising to its underside (lot 10b): the walls standing along a
    /// gable raised, never lowered, others put where none stands, a wall's top turning at an apex under the ridge
    /// (journal/D-005, R24). Each rises to the roof since (journal/D-009, R-new-bind): a roof edited later carries it up
    /// or down.
    CloseGables {
        /// The level holding the roof, where the walls stand.
        level: LevelRef,
        /// The roof.
        roof: Id,
        /// The first new wall's identifier, the next ones after it.
        fresh: Id,
    },
    /// Turns a roof of four sides a quarter, a gable roof's ridge (lot 10d), any template's (lot 11h,
    /// [`crate::roofing::quarter_turned`]), the walls closing its gables following: those [`Edit::CloseGables`] raised
    /// brought back down, those it put removed, the new gables closed.
    TurnQuarter {
        /// The level holding the roof.
        level: LevelRef,
        /// The roof.
        roof: Id,
        /// The first new wall's identifier, the next ones after it.
        fresh: Id,
    },
    /// Makes the wall `wall` of `level` rise to the roof `roof`, of its level or of the level above, its top derived
    /// from the roof's underside where that lies over it; `None` lets it go, its stored top holding (journal/D-009,
    /// R-new-bind). Refused for a roof on neither level.
    RiseToRoof {
        /// The level holding the wall.
        level: LevelRef,
        /// The wall.
        wall: Id,
        /// The roof, or none.
        roof: Option<Id>,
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
    /// drag goes on from one to the other. An opening moved along its wall, then put on another, is one (journal/D-009,
    /// R26): the only drag that goes from one kind of edit to the other.
    fn same_gesture(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Put { element: a, .. }, Self::Put { element: b, .. }) => a.id() == b.id(),
            (
                Self::Move { id, .. },
                Self::Put {
                    element: Element::Opening(opening),
                    ..
                },
            )
            | (
                Self::Put {
                    element: Element::Opening(opening),
                    ..
                },
                Self::Move { id, .. },
            ) => *id == opening.id,
            (Self::Remove { id: a, .. }, Self::Remove { id: b, .. })
            | (Self::Move { id: a, .. }, Self::Move { id: b, .. })
            | (Self::SetFloor { storey: a, .. }, Self::SetFloor { storey: b, .. })
            | (Self::SetStorey { storey: a, .. }, Self::SetStorey { storey: b, .. }) => a == b,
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

    /// Whether the edit changes the project's storeys themselves (lot 9i): which there are, their order, their
    /// elevations, so that no level's snapshot holds what it changes, and the history keeps every storey before and
    /// after it, the site and the project's name and materials left out (journal/D-009, R22).
    #[must_use]
    pub fn whole(&self) -> bool {
        match self {
            Self::OnLayer { edit, .. } => edit.whole(),
            _ => matches!(
                self,
                Self::AddStorey { .. } | Self::RemoveStorey { .. } | Self::SetStorey { .. }
            ),
        }
    }

    /// The edit itself, or the one an [`Edit::OnLayer`] wraps: what its consequences follow.
    #[must_use]
    pub fn inner(&self) -> &Edit {
        match self {
            Self::OnLayer { edit, .. } => edit.inner(),
            _ => self,
        }
    }

    /// Whether it changes the project's layers themselves: their snapshot taken, every level's too for a removal.
    fn of_layers(&self) -> bool {
        matches!(
            self,
            Self::AddLayer { .. } | Self::RenameLayer { .. } | Self::RemoveLayer { .. }
        )
    }

    /// The levels the edit changes; for an edit of the storeys themselves ([`Edit::whole`]), the storey it names,
    /// the others it moves left out.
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
            | Self::MergeWalls { level, .. }
            | Self::PutSeveral { level, .. }
            | Self::SetMaterial { level, .. }
            | Self::CloseGables { level, .. }
            | Self::TurnQuarter { level, .. }
            | Self::RiseToRoof { level, .. } => vec![*level],
            Self::CopyToLevel { to, .. } => vec![*to],
            Self::SetFloor { storey, .. }
            | Self::AlignWithBelow { storey }
            | Self::AlignWallWithBelow { storey, .. }
            | Self::RemoveStorey { storey }
            | Self::SetStorey { storey, .. }
            | Self::WallsFromBelow { storey, .. } => {
                vec![LevelRef::Storey(*storey)]
            }
            Self::AddStorey { storey } => vec![LevelRef::Storey(storey.id)],
            Self::UnderlayToLevel { from, to, .. } => vec![*from, *to],
            Self::CleanUpWalls { levels } => levels.clone(),
            Self::OnLayer { edit, .. } => edit.levels(),
            Self::AddLayer { .. } | Self::RenameLayer { .. } | Self::RemoveLayer { .. } => {
                Vec::new()
            }
            Self::RemoveSeveral { elements }
            | Self::SetHiddenSeveral { elements, .. }
            | Self::SetLayer { elements, .. } => {
                let mut levels: Vec<LevelRef> = Vec::new();
                for (level, _) in elements {
                    if !levels.contains(level) {
                        levels.push(*level);
                    }
                }
                levels
            }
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
    /// Two walls to merge whose tops do not run on in one line at their joint, or one whose top turns at an apex.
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
    /// A roof window removed without its roof: it belongs to its roof's imported shape (journal/D-005).
    #[error("a roof window goes only with its roof")]
    RoofWindowAlone(Id),
    /// A wall merged with itself.
    #[error("a wall cannot be merged with itself")]
    SameWall,
    /// A room merged with itself.
    #[error("a room cannot be merged with itself")]
    SameRoom,
    /// A material set on a surface that the project's table does not hold.
    #[error("no material {0} in the project")]
    NoMaterial(Id),
    /// A floor slab's surface set on a level that has none: the site, or a storey without one.
    #[error("this level has no floor slab")]
    NoFloorSlab,
    /// Two rooms to merge whose floors lie at different heights (journal/D-005, a split level).
    #[error("the rooms' floors lie at different heights: set them level first")]
    FloorsDiffer,
    /// A roof put without LH3D's faces that the generator does not build (journal/D-009, R29): it would draw
    /// nothing.
    #[error("the roof cannot be built")]
    RoofNotBuilt(#[source] crate::solid::Refused),
    /// A copy given nothing it copies: an opening goes only with its wall, a roof window only with its roof.
    #[error(
        "nothing to copy: an opening goes only with its wall, a roof window only with its roof"
    )]
    NothingToCopy,
    /// The storey below's walls copied with none outer left: they do not close round the storey, or are drawn here
    /// already.
    #[error(
        "no outer wall of the storey below to copy: its walls do not close round it, or they are drawn here already"
    )]
    NoOuterWalls,
    /// Applied, the edit would add these issues to [`Project::validate`]'s.
    #[error("the edit would break the model: {}", describe(.0))]
    Refused(Vec<Issue>),
    /// A layer named with nothing (lot 9za).
    #[error("a layer needs a name")]
    EmptyName,
    /// The project's last layer removed: a project keeps one at least (lot 9za).
    #[error("a project keeps one layer at least")]
    LastLayer,
    /// A layer the project does not have.
    #[error("no such layer in the project")]
    NoLayer,
    /// The project's last storey removed: a project keeps one at least (lot 9i).
    #[error("a project keeps one storey at least")]
    LastStorey,
    /// A storey's floor set at or under the floor of the storey below it: the storeys stay ordered upwards (lot 9i).
    #[error("a storey's floor must lie above the floor of the storey below it")]
    StoreysOutOfOrder,
    /// An underlay given (lot 9j), or elements copied (lot 9p), to the level they are on already.
    #[error("they are on that level already")]
    SameLevel,
    /// Gables closed on a roof keeping LH3D's faces, or one the generator does not build (lot 10b).
    #[error("the roof keeps Live Home 3D's faces or is not built: edit one of its sides first")]
    RoofNotGenerated,
    /// Gables closed on a roof without a gable side (lot 10b).
    #[error("the roof has no gable")]
    NoGable,
    /// Gables closed whose walls rise to the roof already (lot 10b).
    #[error("its gables are closed already")]
    GablesClosed,
    /// Gables closed where the roof's underside nowhere rises a centimetre above the floor along them (lot 10b): a roof
    /// set far below its level's floor.
    #[error("the roof's underside does not rise above the floor along its gables")]
    GablesUnderFloor,
    /// Gables closed where every wall to put would stand off the storey's floor slab (the user's check of 11e): a roof's
    /// gables pulled out past the walls, or a roof over a terrace.
    #[error("its gables lie off the storey's floor slab: no wall stands there")]
    GablesOffFloor,
    /// A quarter turn of a roof whose outline is not of four sides (lot 10d, any template's since 11h).
    #[error("only a roof of four sides turns a quarter")]
    NoQuarterTurn,
    /// Gables closed whose walls close another roof's gables already (lot 10d): left to that roof.
    #[error("the walls along its gables close another roof's: they are that roof's")]
    GablesOfAnother,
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
    let before = snapshots_of(project, edit)?;
    let mut known = count(project.validate());
    let changed = dispatch(project, edit);
    let refused = match changed {
        Ok(name) => {
            let name = follow::follow(project, &before, edit.inner(), name);
            // A mark names an element: gone with it (a wall removed takes its openings', a merge the walls'); so does
            // its layer's entry (journal/D-013).
            for level in edit.levels() {
                if let Some(level) = level_of_mut(project, level) {
                    let held: std::collections::BTreeSet<Id> = level.ids().collect();
                    level.hidden.retain(|id| held.contains(id));
                    level.layer_of.retain(|id, _| held.contains(id));
                }
            }
            let new: Vec<Issue> = project
                .validate()
                .into_iter()
                .filter(|issue| {
                    let seen = known
                        .get_mut(&(issue.element, issue.problem))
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

/// Changes the project as `edit` says, its consequences but the follow and the marks left to [`apply`].
fn dispatch(project: &mut Project, edit: &Edit) -> Result<String, EditError> {
    // Several removed at once span levels: theirs, apart from the edits of one; so do copies, read from another.
    match edit {
        Edit::OnLayer { layer, edit } => layers::on_layer(project, *layer, edit),
        Edit::AddLayer { .. }
        | Edit::RenameLayer { .. }
        | Edit::RemoveLayer { .. }
        | Edit::SetLayer { .. } => layers::change(project, edit),
        Edit::RemoveSeveral { elements } => remove_several(project, elements),
        Edit::SetHiddenSeveral { elements, hidden } => {
            set_hidden_several(project, elements, *hidden)
        }
        // Two levels: apart from the edits of one.
        Edit::UnderlayToLevel { underlay, from, to } => {
            underlay_to_level(project, *underlay, *from, *to)
        }
        _ if edit.whole() => storeys::change(project, edit),
        // A floor slab's surface is its storey's, not its level's: apart from the edits of one level's elements.
        Edit::SetMaterial {
            level,
            slot,
            material,
        } => materials::set_material(project, *level, *slot, *material),
        Edit::CopyToLevel {
            from,
            ids,
            to,
            fresh,
        } => copy::copy_to(project, *from, ids, *to, *fresh),
        Edit::WallsFromBelow { storey, fresh } => copy::walls_from_below(project, *storey, *fresh),
        // The roof may be the level above's: apart from the edits of one level.
        Edit::RiseToRoof { level, wall, roof } => rise_to_roof(project, *level, *wall, *roof),
        // A roof put may close its gables again: the walls it puts numbered after the project's (lot 11e).
        Edit::Put {
            level,
            element: element @ Element::Roof(roof),
        } => {
            built(element)?;
            let fresh = project.fresh_id();
            let floor = floor_of(project, *level);
            let level = level_of_mut(project, *level).ok_or(EditError::NoLevel)?;
            gables::put_roof(level, floor.as_ref(), roof.clone(), fresh)
        }
        // The walls the closing puts stand on the storey's floor slab (the user's check of 11e).
        Edit::CloseGables { level, roof, fresh } | Edit::TurnQuarter { level, roof, fresh } => {
            let floor = floor_of(project, *level);
            let at = level_of_mut(project, *level).ok_or(EditError::NoLevel)?;
            if matches!(edit, Edit::CloseGables { .. }) {
                gables::close_gables(at, floor.as_ref(), *roof, *fresh)
            } else {
                gables::turn_quarter(at, floor.as_ref(), *roof, *fresh)
            }
        }
        _ => change(project, edit),
    }
}

/// The identifiers of the roofs a wall of the level at `index` in [`Project::levels`]' order may rise to: its own
/// level's and the level above's.
fn roofs_over(project: &Project, index: usize) -> Vec<Id> {
    project
        .levels()
        .skip(index)
        .take(2)
        .flat_map(|level| level.roofs.iter().map(|roof| roof.id))
        .collect()
}

/// Makes the wall `wall` of `level` rise to `roof`, or lets it go ([`Edit::RiseToRoof`]).
fn rise_to_roof(
    project: &mut Project,
    level: LevelRef,
    wall: Id,
    roof: Option<Id>,
) -> Result<String, EditError> {
    let index = match level {
        LevelRef::Site => 0,
        LevelRef::Storey(id) => {
            1 + project
                .storeys
                .iter()
                .position(|storey| storey.id == id)
                .ok_or(EditError::NoLevel)?
        }
    };
    if let Some(roof) = roof
        && !roofs_over(project, index).contains(&roof)
    {
        return Err(EditError::NoElement(roof));
    }
    let held = level_of_mut(project, level).ok_or(EditError::NoLevel)?;
    let wall = held
        .walls
        .iter_mut()
        .find(|w| w.id == wall)
        .ok_or(EditError::NoElement(wall))?;
    wall.roof = roof;
    Ok(if roof.is_some() {
        "raise a wall to its roof"
    } else {
        "let a wall go from its roof"
    }
    .to_owned())
}

/// The issues counted by element and problem.
fn count(issues: Vec<Issue>) -> HashMap<(Id, crate::model::Problem), usize> {
    let mut counts = HashMap::new();
    for issue in issues {
        *counts.entry((issue.element, issue.problem)).or_insert(0) += 1;
    }
    counts
}

/// Lines the walls of the storey `storey` up on those below, or the wall `edit` names (journal/D-009, R13); names
/// what it did.
fn aligned(project: &mut Project, storey: Id, edit: &Edit) -> Result<String, EditError> {
    let index = project
        .storeys
        .iter()
        .position(|s| s.id == storey)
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
    match crate::align::wall_with_below(&mut upper.level, &below.level, *wall) {
        crate::align::WallAligned::Moved(_) => Ok("align a wall with the storey below".to_owned()),
        crate::align::WallAligned::NothingBelow => Err(EditError::NoWallBelow),
        crate::align::WallAligned::Refused => Err(EditError::CannotAlign),
    }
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
        return aligned(project, *storey, edit);
    }
    let [level] = edit.levels()[..] else {
        unreachable!(
            "every edit but the floor's, the cleanup's, the storeys' and a removal of several names one level"
        )
    };
    let level = level_of_mut(project, level).ok_or(EditError::NoLevel)?;
    match edit {
        Edit::Put { element, .. } => built(element).map(|()| put(level, element.clone())),
        Edit::PutSeveral { elements, .. } => Ok(put_several(level, elements)),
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
        Edit::SetHidden { id, hidden, .. } => set_hidden(level, *id, *hidden),
        Edit::RiseToRoof { .. } | Edit::CloseGables { .. } | Edit::TurnQuarter { .. } => {
            unreachable!("dispatched apart, with the project's other parts they read")
        }
        Edit::SetFloor { .. }
        | Edit::CleanUpWalls { .. }
        | Edit::RemoveSeveral { .. }
        | Edit::SetHiddenSeveral { .. }
        | Edit::AlignWithBelow { .. }
        | Edit::AlignWallWithBelow { .. }
        | Edit::AddStorey { .. }
        | Edit::RemoveStorey { .. }
        | Edit::SetStorey { .. }
        | Edit::UnderlayToLevel { .. }
        | Edit::SetMaterial { .. }
        | Edit::CopyToLevel { .. }
        | Edit::WallsFromBelow { .. }
        | Edit::AddLayer { .. }
        | Edit::RenameLayer { .. }
        | Edit::RemoveLayer { .. }
        | Edit::SetLayer { .. }
        | Edit::OnLayer { .. } => {
            unreachable!(
                "handled above, a removal of several, the storeys' edits, an underlay's level, a material, a copy and \
                 the layers' edits by `dispatch`"
            )
        }
    }
}

/// Marks the element `id` of `level` hidden, or shown again; names what it did.
fn set_hidden(level: &mut Level, id: Id, hidden: bool) -> Result<String, EditError> {
    if !level.ids().any(|held| held == id) {
        return Err(EditError::NoElement(id));
    }
    if hidden {
        level.hidden.insert(id);
        Ok("hide an element".to_owned())
    } else {
        level.hidden.remove(&id);
        Ok("show an element".to_owned())
    }
}

/// Marks the `elements` hidden, or shown again, each on its level, as one edit; names what it did. Refused, the
/// project left as it was, when a level does not hold its element.
fn set_hidden_several(
    project: &mut Project,
    elements: &[(LevelRef, Id)],
    hidden: bool,
) -> Result<String, EditError> {
    for &(level, id) in elements {
        let level = level_of(project, level).ok_or(EditError::NoLevel)?;
        if !level.ids().any(|held| held == id) {
            return Err(EditError::NoElement(id));
        }
    }
    for &(level, id) in elements {
        let level = level_of_mut(project, level).expect("every level was found above");
        if hidden {
            level.hidden.insert(id);
        } else {
            level.hidden.remove(&id);
        }
    }
    let verb = if hidden { "hide" } else { "show" };
    Ok(match elements.len() {
        1 => format!("{verb} an element"),
        count => format!("{verb} {count} elements"),
    })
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

/// The outline of the floor slab the walls Close the gables puts on the storey `level` stand on, if they need one: a
/// storey above the ground ([`Project::rank_at`]), holding a slab. None for the site and the storeys at or under the
/// ground, whose walls off the slab stand on it (the user's project: an entrance's lean-to beside the house; a cellar
/// under it changes nothing).
fn floor_of(project: &Project, level: LevelRef) -> Option<crate::geometry::Polygon> {
    let LevelRef::Storey(id) = level else {
        return None;
    };
    let storey = project.storeys.iter().find(|s| s.id == id)?;
    (project.rank_at(storey.elevation) > 0).then_some(storey.floor.as_ref()?.outline.clone())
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

/// What a level holds at one moment: the site's elements, or a whole storey, its floor slab with its elements; or,
/// for an edit of the storeys themselves, every storey (journal/D-009, R22). Never the project's name, north
/// or materials, which change outside the history (a project kept under a new name, a material imported).
#[derive(Debug, Clone, PartialEq)]
enum Snapshot {
    Site(Level),
    Storey(Storey),
    Storeys(Vec<Storey>),
    /// The project's layers (journal/D-013), with no level.
    Layers(Vec<crate::model::Layer>),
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

    /// The levels it holds, as they stand in `project`: every level for the storeys' snapshot, whose list changed.
    fn levels(&self, project: &Project) -> Vec<LevelRef> {
        match self {
            Self::Site(_) => vec![LevelRef::Site],
            Self::Storey(storey) => vec![LevelRef::Storey(storey.id)],
            Self::Storeys(_) => every_level(project),
            Self::Layers(_) => Vec::new(),
        }
    }

    /// The same snapshot of `project` now: the same level, or every storey again.
    fn again(&self, project: &Project) -> Option<Self> {
        match self {
            Self::Site(_) => Snapshot::take(project, LevelRef::Site),
            Self::Storey(storey) => Snapshot::take(project, LevelRef::Storey(storey.id)),
            Self::Storeys(_) => Some(Self::Storeys(project.storeys.clone())),
            Self::Layers(_) => Some(Self::Layers(project.layers.clone())),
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
            Self::Storeys(storeys) => project.storeys = storeys,
            Self::Layers(layers) => project.layers = layers,
        }
    }
}

/// Every level of `project`, the site first, then the storeys upwards.
fn every_level(project: &Project) -> Vec<LevelRef> {
    (0..=project.storeys.len())
        .filter_map(|index| LevelRef::at(project, index))
        .collect()
}

/// The snapshots of `levels`.
fn snapshots(project: &Project, levels: &[LevelRef]) -> Result<Vec<Snapshot>, EditError> {
    levels
        .iter()
        .map(|&level| Snapshot::take(project, level).ok_or(EditError::NoLevel))
        .collect()
}

/// What `edit` changes, as it stands before it: the levels it names, or every storey for an edit of the storeys
/// themselves.
fn snapshots_of(project: &Project, edit: &Edit) -> Result<Vec<Snapshot>, EditError> {
    if let Edit::OnLayer { edit, .. } = edit {
        return snapshots_of(project, edit);
    }
    if edit.of_layers() {
        let mut snapshots = vec![Snapshot::Layers(project.layers.clone())];
        // A removal takes its entries out of every level.
        if matches!(edit, Edit::RemoveLayer { .. }) {
            snapshots.push(Snapshot::Site(project.site.clone()));
            snapshots.push(Snapshot::Storeys(project.storeys.clone()));
        }
        return Ok(snapshots);
    }
    if edit.whole() {
        Ok(vec![Snapshot::Storeys(project.storeys.clone())])
    } else {
        snapshots(project, &edit.levels())
    }
}

/// The same snapshots as `before`, of `project` now.
fn snapshots_again(project: &Project, before: &[Snapshot]) -> Result<Vec<Snapshot>, EditError> {
    before
        .iter()
        .map(|snapshot| snapshot.again(project).ok_or(EditError::NoLevel))
        .collect()
}

/// The levels `snapshots` hold, as they stand in `project`, each once.
fn levels_of(project: &Project, snapshots: &[Snapshot]) -> Vec<LevelRef> {
    let mut levels: Vec<LevelRef> = Vec::new();
    for level in snapshots.iter().flat_map(|s| s.levels(project)) {
        if !levels.contains(&level) {
            levels.push(level);
        }
    }
    levels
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

    pub(super) fn ground(project: &Project) -> LevelRef {
        LevelRef::Storey(project.storeys[0].id)
    }

    #[test]
    fn a_wall_rising_to_its_roof_keeps_it_cut_copied_and_undone() {
        // The sample's ground-floor wall risen to the first floor's roof (journal/D-005, R-new-bind): cut, both parts
        // rise to it; copied to the site with the roof, it rises to the roof's copy, without it to none; the roof
        // removed, the wall keeps its binding at its stored top, and the removal undone, it rises to it again.
        let mut house = sample::house();
        let (ground, first) = (ground(&house), LevelRef::Storey(house.storeys[1].id));
        let wall = house.storeys[0].level.walls[0].clone();
        let roof = house.storeys[1].level.roofs[0].id;
        let mut history = History::default();
        let rise = Edit::RiseToRoof {
            level: ground,
            wall: wall.id,
            roof: Some(roof),
        };
        history.apply(&mut house, &rise).expect("risen");
        // A roof on neither its level nor the level above: refused.
        let far = Edit::RiseToRoof {
            level: LevelRef::Site,
            wall: house.site.walls.first().map_or(wall.id, |w| w.id),
            roof: Some(roof),
        };
        assert!(super::apply(&mut house.clone(), &far).is_err());
        let mut cut = house.clone();
        super::apply(
            &mut cut,
            &Edit::SplitWall {
                level: ground,
                wall: wall.id,
                at: wall.length() / 2.0,
                new: Id::from_u128(0xb1_0000),
            },
        )
        .expect("cut");
        for id in [wall.id, Id::from_u128(0xb1_0000)] {
            assert_eq!(
                cut.storeys[0].level.wall(id).unwrap().roof,
                Some(roof),
                "{id:?}"
            );
        }
        // Copied alone, to the site, it rises to none: the roof stays over the ground floor.
        let mut copied = house.clone();
        super::apply(
            &mut copied,
            &Edit::CopyToLevel {
                from: ground,
                ids: vec![wall.id],
                to: LevelRef::Site,
                fresh: Id::from_u128(0xb2_0000),
            },
        )
        .expect("the wall copied");
        assert_eq!(copied.site.walls.last().unwrap().roof, None);
        let removed = Edit::Remove {
            level: first,
            id: roof,
        };
        history.apply(&mut house, &removed).expect("removed");
        assert_eq!(
            house.storeys[0].level.wall(wall.id).unwrap().roof,
            Some(roof)
        );
        history.undo(&mut house).expect("undone");
        assert!(house.storeys[1].level.roofs.iter().any(|r| r.id == roof));
        assert_eq!(
            house.storeys[0].level.wall(wall.id).unwrap().roof,
            Some(roof)
        );
    }

    #[test]
    fn a_wall_copied_with_its_roof_rises_to_the_roof_s_copy() {
        // A wall and the roof it rises to on one level, copied together to another: the copy rises to the roof's copy.
        let mut house = sample::house();
        let first = LevelRef::Storey(house.storeys[1].id);
        let wall = house.storeys[1].level.walls[0].id;
        let roof = house.storeys[1].level.roofs[0].id;
        super::apply(
            &mut house,
            &Edit::RiseToRoof {
                level: first,
                wall,
                roof: Some(roof),
            },
        )
        .expect("risen");
        let to = ground(&house);
        super::apply(
            &mut house,
            &Edit::CopyToLevel {
                from: first,
                ids: vec![wall, roof],
                to,
                fresh: Id::from_u128(0xb3_0000),
            },
        )
        .expect("copied");
        let level = &house.storeys[0].level;
        let copy = level.walls.last().unwrap();
        let roof_copy = level.roofs.last().unwrap().id;
        assert_ne!(roof_copy, roof);
        assert_eq!(copy.roof, Some(roof_copy));
    }

    #[test]
    fn a_wall_put_with_the_one_before_it_is_undone_at_once() {
        // A wall drawn by its face moves the end of the wall drawn before it to their corner: one edit.
        let mut house = sample::house();
        let level = ground(&house);
        let mut first = house.storeys[0].level.walls[0].clone();
        (first.id, first.start, first.end) = (
            Id::from_u128(999_998),
            DVec2::new(1.0, 1.9),
            DVec2::new(3.0, 1.9),
        );
        let mut history = History::default();
        let put = Edit::Put {
            level,
            element: Element::Wall(Box::new(first.clone())),
        };
        history.apply(&mut house, &put).unwrap();
        let drawn = house.clone();
        let mut cornered = first.clone();
        cornered.end = DVec2::new(3.1, 1.9);
        let mut next = first.clone();
        (next.id, next.start, next.end) =
            (Id::from_u128(999_999), cornered.end, DVec2::new(3.1, 4.0));
        let several = Edit::PutSeveral {
            level,
            elements: vec![
                Element::Wall(Box::new(cornered.clone())),
                Element::Wall(Box::new(next.clone())),
            ],
        };
        history.apply(&mut house, &several).unwrap();
        let walls = &house.storeys[0].level.walls;
        assert_eq!(&walls[walls.len() - 2..], [cornered, next]);
        assert_eq!(history.undo_name(), Some("add a wall"));
        history.undo(&mut house);
        assert_eq!(house, drawn);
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
    fn several_elements_hidden_as_one_edit_undone_at_once() {
        // The Elements list's heading tapped (lot 9y): the ground floor's walls and the site's car, over two levels.
        let mut house = sample::house();
        let original = house.clone();
        let (level, site) = (ground(&house), LevelRef::Site);
        let walls: Vec<Id> = house.storeys[0].level.walls.iter().map(|w| w.id).collect();
        let car = house.site.objects[0].id;
        let mut elements: Vec<(LevelRef, Id)> = walls.iter().map(|&id| (level, id)).collect();
        elements.push((site, car));
        let count = elements.len();
        let hide = |elements: &[(LevelRef, Id)], hidden| Edit::SetHiddenSeveral {
            elements: elements.to_vec(),
            hidden,
        };
        let mut history = History::default();
        let changed = history.apply(&mut house, &hide(&elements, true)).unwrap();
        assert_eq!(changed, vec![level, site]);
        assert!(
            walls
                .iter()
                .all(|id| house.storeys[0].level.hidden.contains(id))
        );
        assert!(house.site.hidden.contains(&car));
        assert_eq!(
            history.undo_name(),
            Some(format!("hide {count} elements").as_str())
        );
        // One undo shows them all again; one redo hides them all.
        history.undo(&mut house);
        assert_eq!(house, original);
        history.redo(&mut house);
        assert_eq!(house.storeys[0].level.hidden.len(), walls.len());
        // Shown again at once, one of them shown already: the rest shown, none refused.
        history
            .apply(&mut house, &hide(&elements[1..2], false))
            .unwrap();
        history.apply(&mut house, &hide(&elements, false)).unwrap();
        assert_eq!(
            history.undo_name(),
            Some(format!("show {count} elements").as_str())
        );
        assert_eq!(house, original);
        // An element its level does not hold refuses the whole edit.
        let nothing = Id::from_u128(999_999);
        let mut wrong = elements.clone();
        wrong.push((level, nothing));
        assert_eq!(
            history.apply(&mut house, &hide(&wrong, true)),
            Err(EditError::NoElement(nothing))
        );
        assert_eq!(house, original);
    }

    /// The sample with a layer Electricity added after Main, by an edit of `history`: its identifier.
    fn electricity(house: &mut Project, history: &mut History) -> Id {
        let layer = crate::model::Layer {
            id: house.fresh_id(),
            name: "Electricity".to_owned(),
        };
        let id = layer.id;
        history.apply(house, &Edit::AddLayer { layer }).unwrap();
        id
    }

    #[test]
    fn a_layer_removed_gives_its_elements_to_the_first() {
        // Lot 9za: two walls of the ground floor and the site's car put on Electricity, as one edit; the layer
        // removed, they are on Main again; each edit undone at once; the last layer refused.
        let mut house = sample::house();
        let mut history = History::default();
        let main = house.layers[0].id;
        let electricity = electricity(&mut house, &mut history);
        assert_eq!(history.undo_name(), Some("add a layer"));
        let level = ground(&house);
        let (walls, car) = (
            [
                house.storeys[0].level.walls[0].id,
                house.storeys[0].level.walls[1].id,
            ],
            house.site.objects[0].id,
        );
        let elements = vec![(level, walls[0]), (level, walls[1]), (LevelRef::Site, car)];
        history
            .apply(
                &mut house,
                &Edit::SetLayer {
                    elements,
                    layer: electricity,
                },
            )
            .unwrap();
        let on = |house: &Project, level: &crate::model::Level, id| house.layer_of(level, id);
        assert_eq!(
            on(&house, &house.storeys[0].level, walls[0]),
            Some(electricity)
        );
        assert_eq!(on(&house, &house.site, car), Some(electricity));
        assert_eq!(
            on(
                &house,
                &house.storeys[0].level,
                house.storeys[0].level.walls[2].id
            ),
            Some(main)
        );
        let named = house.clone();
        history
            .apply(
                &mut house,
                &Edit::RenameLayer {
                    layer: electricity,
                    name: "Power".to_owned(),
                },
            )
            .unwrap();
        assert_eq!(house.layers[1].name, "Power");
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::RenameLayer {
                    layer: electricity,
                    name: " ".to_owned()
                }
            ),
            Err(EditError::EmptyName)
        );
        history.undo(&mut house);
        assert_eq!(house, named);
        history
            .apply(&mut house, &Edit::RemoveLayer { layer: electricity })
            .unwrap();
        assert_eq!(house.layers.len(), 1);
        assert_eq!(on(&house, &house.storeys[0].level, walls[1]), Some(main));
        assert_eq!(on(&house, &house.site, car), Some(main));
        assert_eq!(house.validate(), Vec::new());
        // One undo: the layer back, its elements on it.
        history.undo(&mut house);
        assert_eq!(house, named);
        // The last layer stays.
        history
            .apply(&mut house, &Edit::RemoveLayer { layer: electricity })
            .unwrap();
        assert_eq!(
            history.apply(&mut house, &Edit::RemoveLayer { layer: main }),
            Err(EditError::LastLayer)
        );
    }

    #[test]
    fn an_element_s_layer_goes_with_it() {
        // The review of 9za: a wall on Electricity copied upstairs, its copy on Electricity; removed, its entry with
        // it; the site's underlay on Electricity given to the ground floor, its entry with it.
        let mut house = sample::house();
        let mut history = History::default();
        let electricity = electricity(&mut house, &mut history);
        let (ground, upper) = (ground(&house), LevelRef::Storey(house.storeys[1].id));
        let (wall, underlay) = (
            house.storeys[0].level.walls[3].id,
            house.site.underlays[0].id,
        );
        history
            .apply(
                &mut house,
                &Edit::SetLayer {
                    elements: vec![(ground, wall), (LevelRef::Site, underlay)],
                    layer: electricity,
                },
            )
            .unwrap();
        let fresh = house.fresh_id();
        history
            .apply(
                &mut house,
                &Edit::CopyToLevel {
                    from: ground,
                    ids: vec![wall],
                    to: upper,
                    fresh,
                },
            )
            .unwrap();
        assert_eq!(
            house.layer_of(&house.storeys[1].level, fresh),
            Some(electricity)
        );
        history
            .apply(
                &mut house,
                &Edit::Remove {
                    level: ground,
                    id: wall,
                },
            )
            .unwrap();
        assert!(!house.storeys[0].level.layer_of.contains_key(&wall));
        history
            .apply(
                &mut house,
                &Edit::UnderlayToLevel {
                    underlay,
                    from: LevelRef::Site,
                    to: ground,
                },
            )
            .unwrap();
        assert!(house.site.layer_of.is_empty());
        assert_eq!(
            house.layer_of(&house.storeys[0].level, underlay),
            Some(electricity)
        );
        assert_eq!(house.validate(), Vec::new());
    }

    #[test]
    fn what_an_edit_adds_goes_on_the_layer_chosen() {
        // Lot 9za: a wall put wrapped in `OnLayer` lands on Electricity, one edit; a wall cut, its new half on its
        // source's layer, whatever the layer chosen.
        let mut house = sample::house();
        let mut history = History::default();
        let main = house.layers[0].id;
        let electricity = electricity(&mut house, &mut history);
        let level = ground(&house);
        let mut wall = house.storeys[0].level.walls[0].clone();
        wall.id = house.fresh_id();
        wall.start += DVec2::new(0.0, 1.0);
        wall.end += DVec2::new(0.0, 1.0);
        let id = wall.id;
        history
            .apply(
                &mut house,
                &Edit::OnLayer {
                    layer: electricity,
                    edit: Box::new(Edit::Put {
                        level,
                        element: Element::Wall(Box::new(wall)),
                    }),
                },
            )
            .unwrap();
        assert_eq!(history.undo_name(), Some("add a wall"));
        assert_eq!(
            house.layer_of(&house.storeys[0].level, id),
            Some(electricity)
        );
        let south = house.storeys[0].level.walls[0].id;
        let new = house.fresh_id();
        history
            .apply(
                &mut house,
                &Edit::OnLayer {
                    layer: electricity,
                    edit: Box::new(Edit::SplitWall {
                        level,
                        wall: south,
                        at: Length::metres(0.5),
                        new,
                    }),
                },
            )
            .unwrap();
        assert_eq!(house.layer_of(&house.storeys[0].level, new), Some(main));
        assert_eq!(house.validate(), Vec::new());
        history.undo(&mut house);
        history.undo(&mut house);
        assert!(house.storeys[0].level.layer_of.is_empty());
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
        Some(match what % 22 {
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
                let ids = movable(level);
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
                put(Element::Wall(Box::new(wall)))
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
            8 => removing_several(level_ref, level, element)?,
            9 => Edit::CleanUpWalls {
                levels: vec![level_ref],
            },
            10 => aligning(level_ref, None)?,
            11 => aligning(level_ref, Some(level.walls[pick(level.walls.len())?].id))?,
            12 => putting_several(level_ref, level, pick(level.walls.len())?, by, fresh),
            _ => later_edit(project, (level_ref, level), choice, fresh)?,
        })
    }

    /// A wall's end moved by `by` and a new wall `fresh` going on from it, as one edit: as the Wall tool puts a corner
    /// drawn by a face.
    fn putting_several(
        level_ref: LevelRef,
        level: &crate::model::Level,
        index: usize,
        by: DVec2,
        fresh: Id,
    ) -> Edit {
        let mut wall = level.walls[index].clone();
        wall.end += by;
        let mut next = wall.clone();
        (next.id, next.start, next.end) = (fresh, wall.end, wall.end + by.perp());
        Edit::PutSeveral {
            level: level_ref,
            elements: vec![Element::Wall(Box::new(wall)), Element::Wall(Box::new(next))],
        }
    }

    /// A stair put on the level at `index` (lot 9m): its first stair moved `by` and turned unless `flag`, else a new
    /// one `by` from the middle of the house, straight, an L or a U as `by` says; its risers as many as the level's
    /// rise asks of 18 cm risers, which the site's, nothing, refuses. `None` where there is no rise.
    fn stair_of(
        project: &Project,
        index: usize,
        flag: bool,
        by: DVec2,
        fresh: Id,
    ) -> Option<crate::model::Stair> {
        use crate::model::{Flight, Stair, StairMaterials, StairShape, Turn};
        use crate::units::Angle;
        let level = project.levels().nth(index)?;
        if let (false, Some(stair)) = (flag, level.stairs.first()) {
            return Some(Stair {
                start: stair.start + by,
                direction: stair.direction + Angle::radians(by.x),
                ..stair.clone()
            });
        }
        let rise = project.stair_rise(index)?.in_metres();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few metres over 18 cm"
        )]
        let risers = (rise / 0.18).ceil().max(2.0) as u32;
        let shape = if by.x < -0.7 {
            StairShape::Straight
        } else if by.x < 0.7 {
            StairShape::L { turn: Turn::Left }
        } else {
            StairShape::U {
                turn: Turn::Right,
                gap: Length::metres(by.y.abs() / 4.0),
            }
        };
        let flights = if shape.flights() == 1 {
            vec![Flight { risers }]
        } else {
            vec![
                Flight { risers: risers / 2 },
                Flight {
                    risers: risers - risers / 2,
                },
            ]
        };
        Some(Stair {
            id: fresh,
            name: String::new(),
            start: DVec2::new(3.0, 3.0) + by,
            direction: Angle::radians(by.y),
            shape,
            flights,
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: StairMaterials::default(),
        })
    }

    /// The elements of `level` that [`Edit::Move`] moves whole, walls aside (they have arms of their own).
    fn movable(level: &crate::model::Level) -> Vec<Id> {
        level
            .openings
            .iter()
            .map(|e| e.id)
            .chain(level.rooms.iter().map(|e| e.id))
            .chain(level.slab_openings.iter().map(|e| e.id))
            .chain(level.objects.iter().map(|e| e.id))
            .chain(level.measurements.iter().map(|e| e.id))
            .chain(level.texts.iter().map(|e| e.id))
            .collect()
    }

    /// Several at once (lot 9g): every other element of `level` from the one `from` picks, a wall's openings among
    /// them maybe; `None` for a level holding nothing.
    fn removing_several(
        level_ref: LevelRef,
        level: &crate::model::Level,
        from: Index,
    ) -> Option<Edit> {
        let ids: Vec<Id> = level.ids().collect();
        let first = (!ids.is_empty()).then(|| from.index(ids.len()))?;
        Some(Edit::RemoveSeveral {
            elements: ids[first..]
                .iter()
                .step_by(2)
                .map(|&id| (level_ref, id))
                .collect(),
        })
    }

    /// The floor slab's edit, the edits of the storeys themselves (lot 9i), an underlay given to another level (lot
    /// 9j), a surface's material (lot 9k), a stair put (lot 9m), a free text put (lot 9q) and a copy to another level
    /// (lot 9p), from `choice`.
    fn later_edit(
        project: &Project,
        (level_ref, level): (LevelRef, &crate::model::Level),
        choice: Choice,
        fresh: Id,
    ) -> Option<Edit> {
        let (what, _, element, dx, dy, flag, _) = choice;
        match what % 22 {
            13 => floor_edit(project, level_ref, flag, DVec2::new(dx, dy)),
            17 => underlay_edit(project, level_ref, level, element),
            18 => setting_material(project, level_ref, level, element, flag),
            20 => Some(texting(
                level_ref,
                level,
                element,
                DVec2::new(dx, dy),
                flag,
                fresh,
            )),
            21 => copying(project, level_ref, level, element, flag, fresh),
            19 => {
                let index = project.levels().position(|l| std::ptr::eq(l, level))?;
                let stair = stair_of(project, index, flag, DVec2::new(dx, dy), fresh)?;
                Some(Edit::Put {
                    level: level_ref,
                    element: Element::Stair(stair),
                })
            }
            _ => storey_edit(project, level_ref, what, fresh, (dx, dy)),
        }
    }

    /// An underlay of `level` given to the next level up, the highest's to the site (lot 9j); `None` for a level
    /// without one.
    fn underlay_edit(
        project: &Project,
        level_ref: LevelRef,
        level: &crate::model::Level,
        pick: Index,
    ) -> Option<Edit> {
        let underlay = (!level.underlays.is_empty())
            .then(|| level.underlays[pick.index(level.underlays.len())].id)?;
        let index = project.levels().position(|l| std::ptr::eq(l, level))?;
        let to = LevelRef::at(project, (index + 1) % (project.storeys.len() + 1))?;
        Some(Edit::UnderlayToLevel {
            underlay,
            from: level_ref,
            to,
        })
    }

    /// A surface's material (lot 9k): of the surfaces of `level` (its walls' faces and tops, its rooms' floors, its roofs'
    /// sides', its storey's slab's), the one `which` picks set to a material of the project's when `flag`, else to none
    /// (the palette's).
    fn setting_material(
        project: &Project,
        level_ref: LevelRef,
        level: &crate::model::Level,
        which: Index,
        flag: bool,
    ) -> Option<Edit> {
        use crate::model::{MaterialSlot, SheetFace, StairFace, WallFace};
        let mut slots: Vec<MaterialSlot> = Vec::new();
        for wall in &level.walls {
            for face in [WallFace::Left, WallFace::Right] {
                slots.push(MaterialSlot::WallFace {
                    wall: wall.id,
                    face,
                });
            }
            slots.push(MaterialSlot::WallTop { wall: wall.id });
        }
        slots.extend(
            level
                .rooms
                .iter()
                .map(|room| MaterialSlot::Floor { room: room.id }),
        );
        for roof in &level.roofs {
            for side in 0..roof.sides.len() {
                slots.extend(SheetFace::ALL.map(|face| MaterialSlot::RoofSide {
                    roof: roof.id,
                    side,
                    face,
                }));
            }
        }
        for stair in &level.stairs {
            slots.extend(StairFace::ALL.map(|face| MaterialSlot::Stair {
                stair: stair.id,
                face,
            }));
        }
        if level_ref != LevelRef::Site {
            slots.extend(SheetFace::ALL.map(MaterialSlot::Slab));
        }
        let slot = *slots.get(which.index(slots.len().max(1)))?;
        let material = flag
            .then(|| {
                project
                    .materials
                    .get(which.index(project.materials.len().max(1)))
            })
            .flatten()
            .map(|material| material.id);
        Some(Edit::SetMaterial {
            level: level_ref,
            slot,
            material,
        })
    }

    /// A free text put on `level` (lot 9q, from 9h's review): a new one `fresh` at `by` when `flag` or when the level
    /// has none, else the one `which` picks moved by `by`, turned and resized, its words changed.
    fn texting(
        level_ref: LevelRef,
        level: &crate::model::Level,
        which: Index,
        by: DVec2,
        flag: bool,
        fresh: Id,
    ) -> Edit {
        let text = match level.texts.len() {
            0 => None,
            count => Some(&level.texts[which.index(count)]),
        };
        let text = match text {
            Some(text) if !flag => crate::model::Text {
                content: format!("{}+", text.content),
                position: text.position + by,
                size: text.size * (1.0 + by.x.abs() / 4.0),
                rotation: text.rotation + crate::units::Angle::radians(by.y),
                ..text.clone()
            },
            _ => crate::model::Text {
                id: fresh,
                content: "Text".to_owned(),
                position: by,
                size: Length::metres(0.25),
                rotation: crate::units::Angle::radians(by.x),
            },
        };
        Edit::Put {
            level: level_ref,
            element: Element::Text(text),
        }
    }

    /// Every other element of `level` from the one `from` picks copied to the next level (lot 9p), or, with `below`, the
    /// outer walls of the storey under it; their identifiers from `fresh` spread far apart, so that the copies of one
    /// step never take those of the next.
    fn copying(
        project: &Project,
        level_ref: LevelRef,
        level: &crate::model::Level,
        from: Index,
        below: bool,
        fresh: Id,
    ) -> Option<Edit> {
        let fresh = Id::from_u128(fresh.as_u128() << 20);
        if let (true, LevelRef::Storey(storey)) = (below, level_ref) {
            return Some(Edit::WallsFromBelow { storey, fresh });
        }
        let ids: Vec<Id> = level.ids().collect();
        let first = (!ids.is_empty()).then(|| from.index(ids.len()))?;
        let index = project
            .storeys
            .iter()
            .position(|s| LevelRef::Storey(s.id) == level_ref);
        let to = LevelRef::at(
            project,
            index.map_or(1, |i| i + 2) % (project.storeys.len() + 1),
        )?;
        Some(Edit::CopyToLevel {
            from: level_ref,
            ids: ids[first..].iter().step_by(2).copied().collect(),
            to,
            fresh,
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

    /// An edit of the storeys themselves (lot 9i), from the storey `level`: one added above it or under it, it removed,
    /// or its elevation and height moved by `dx` and `dy`; `None` for the site.
    fn storey_edit(
        project: &Project,
        level: LevelRef,
        what: u8,
        fresh: Id,
        (dx, dy): (f64, f64),
    ) -> Option<Edit> {
        let LevelRef::Storey(id) = level else {
            return None;
        };
        let storey = project.storeys.iter().find(|s| s.id == id)?;
        Some(match what % 22 {
            14 => {
                let above = dx > 0.0;
                let elevation = if above {
                    storey.elevation + storey.height
                } else {
                    storey.elevation - storey.height
                };
                Edit::AddStorey {
                    storey: Box::new(crate::model::Storey {
                        id: fresh,
                        name: String::new(),
                        elevation,
                        height: storey.height,
                        floor: None,
                        level: crate::model::Level::default(),
                    }),
                }
            }
            15 => Edit::RemoveStorey { storey: id },
            _ => Edit::SetStorey {
                storey: id,
                name: storey.name.clone(),
                elevation: storey.elevation + Length::metres(dx),
                height: storey.height + Length::metres(dy),
            },
        })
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
