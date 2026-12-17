//! The edit mode in the plan (journal/D-009): a panel over the plan, unfolded when the mode is on, holding its
//! tools (lot 4r): Select, with Split and Merge with… acting on the selection, and the tools that add; with Select, a
//! drag moves what it starts on (a handle of the selection, else a wall, an opening or an object), as one edit of the
//! history, snapped in the core; outside the mode, the plan is only viewed.
//!
//! Here, the mode's state and what its tools share: a tap, a hover or a drag sent to the tool chosen, the painting
//! over the plan. Each tool's own code is a module of its own (lot 9e): `panel` (the panel and its tools' buttons),
//! `select` (the Select tool's drags), `wall` (the Wall tool), `snap` (what the tools snap to); the Region, Split,
//! Merge with…, Opening, Object and Stair tools are `app/regions.rs`, `app/splits.rs`, `app/openings.rs`,
//! `app/objects.rs`, `app/stairs.rs`.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{AxisEnd, Edit, Element, LevelRef};
use h3d_core::geometry::Polygon;
use h3d_core::model::FillingKind;
use h3d_core::snap::{Snapped, Target, Targets};
use h3d_core::units::Length;

use super::App;
use super::annotations::Annotations;
use super::regions::{Region, Regions};
use super::splits::Splits;
use super::stairs::Stairs;
use super::underlays::{Method, Placing};
use crate::camera::PlanView;

use select::handles;

mod panel;
mod select;
mod snap;
mod wall;

use wall::DrawnBy;

pub(super) use panel::tools_band;

/// The edit mode's state.
#[derive(Debug)]
pub(super) struct Editing {
    /// Whether the plan is in the edit mode.
    pub(super) on: bool,
    /// The tool a tap or a drag in the plan uses.
    tool: Tool,
    /// What a tap with Select does to the selection: several, Select tapped again, for a finger (journal/D-009,
    /// R18).
    pub(super) picking: Picking,
    /// The kind chosen, named by the tool that adds it: the tool chosen after Add, or the kind Select is narrowed to
    /// (lot 9y); kept as Add and Select take turns, so that either goes on with it. `None`, every kind.
    narrowed: Option<Tool>,
    /// What the drag under way moves, if any.
    grab: Option<Grab>,
    /// Where the drag's point snapped last, for its guide.
    snapped: Option<Snapped>,
    /// The walls being drawn: their level and their last point; `None` until the first tap.
    chain: Option<Chain>,
    /// Where the next wall would end, snapped, as the pointer hovers or a finger aims.
    preview: Option<Snapped>,
    /// The thickness of the walls the Wall tool draws.
    wall_thickness: Length,
    /// The height of the walls the Wall tool draws.
    wall_height: Length,
    /// A length typed on the keyboard with the pointer over the plan, as it is being typed (metres).
    typed: String,
    /// The side panel's fields for the next wall, as their text stands while they are edited.
    length_field: String,
    angle_field: String,
    /// The side panel's fields for the next point's `x` and `y`.
    point_fields: PointFields,
    /// The Wall tool's line and right angle.
    wall_choices: WallChoices,
    /// Whether the change under way is a drawing tool's own: any other ends what it draws, its last point no longer
    /// sure.
    pub(super) drawing: bool,
    /// The Room, Slab opening and Slab tools' state (lot 4i).
    pub(super) regions: Regions,
    /// The Split tool's state (lot 4p).
    pub(super) splits: Splits,
    /// An underlay being placed (lot 9j).
    pub(super) underlays: Placing,
    /// The Door, Window and Opening tools' state: the next opening's sizes (lot 9o).
    pub(super) openings: super::openings::Openings,
    /// The Stair tool's state (lot 9m).
    pub(super) stairs: Stairs,
    /// The Roof and Roof window tools' settings, and the roof's side the side panel shows (lot 9l).
    pub(super) roofs: super::roofs::Roofs,
    /// The Measure and Text tools' state (lot 9q).
    pub(super) annotations: Annotations,
}

impl Default for Editing {
    fn default() -> Self {
        Self {
            on: false,
            tool: Tool::Select,
            picking: Picking::One,
            narrowed: None,
            grab: None,
            snapped: None,
            chain: None,
            preview: None,
            wall_thickness: Length::metres(0.2),
            wall_height: Length::metres(2.5),
            typed: String::new(),
            length_field: String::new(),
            angle_field: String::new(),
            point_fields: PointFields::default(),
            wall_choices: WallChoices {
                by: DrawnBy::Axis,
                square: false,
                squared: false,
            },
            drawing: false,
            regions: Regions::default(),
            splits: Splits::default(),
            underlays: Placing::default(),
            openings: super::openings::Openings::default(),
            stairs: Stairs::default(),
            roofs: super::roofs::Roofs::default(),
            annotations: Annotations::default(),
        }
    }
}

/// The tools of the edit mode (journal/D-009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    /// A drag moves what it starts on; a tap selects, only the kind chosen when narrowed (lot 9y).
    Select,
    /// Add chosen, the kind to add not yet (lot 9y): a tap does nothing, a drag pans.
    Add,
    /// With a room selected, a tap on a room touching it merges that one in (lot 4r); with a wall, a tap on a wall in
    /// line with it, end to end (lot 4x).
    Merge,
    /// Each tap ends a wall and starts the next.
    Wall,
    /// A tap on a wall places a door, a window, or an empty opening there (lot 4h).
    Opening(FillingKind),
    /// A tap fills a room or a floor from the walls, or draws a corner of a room, a slab opening or a floor (lot 4i).
    Region(Region),
    /// With a wall selected, a tap cuts it; with a room, a line cuts it (lots 4p, 4r).
    Split,
    /// A tap places the asset chosen in the catalogue, as it says it goes (lot 5f).
    Object,
    /// Taps on an underlay's picture and on the plan place it, by a distance or by matched points (lot 9j).
    Underlay(Method),
    /// A tap where a stair starts, a second the way it climbs (lot 9m).
    Stair,
    /// A tap puts a roof over the walls or the room around it (lot 9l); windows on a slope are the Window tool's.
    Roof,
    /// Two taps give a free measurement's ends, a third its offset (lot 9q).
    Measure,
    /// A tap places a free text (lot 9q).
    Text,
}

/// What a tap with Select does to the selection (journal/D-009, R18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Picking {
    /// Selects the element tapped alone; shift or command adds it.
    One,
    /// Select several, Select tapped again once chosen (journal/D-009, R19): a tap adds to the selection or
    /// takes out, a drag draws a rectangle selecting what it holds, as shift does on a keyboard; for a finger, which
    /// has no shift.
    Several,
}

impl Picking {
    /// The other way.
    pub(super) fn toggled(self) -> Self {
        match self {
            Self::One => Self::Several,
            Self::Several => Self::One,
        }
    }
}

/// The side panel's fields for the Wall tool's next point (lot 9n).
#[derive(Debug, Default)]
struct PointFields {
    /// Its `x` and `y` (metres), as their text stands while edited.
    text: [String; 2],
    /// Whether a field was typed in and not yet entered: its text is kept rather than shown afresh, so that `x`
    /// typed, then `y`, give one point on Enter.
    typed: bool,
}

/// The Wall tool's choices beside its thickness and height (lot 9n).
#[derive(Debug, Clone, Copy)]
struct WallChoices {
    /// The line of a wall its points give: its left face, its axis or its right face.
    by: DrawnBy,
    /// Whether each wall drawn is squared to the one before, the first to the plan's axes, as shift does: Right
    /// angle, for a finger.
    square: bool,
    /// Whether the point shown where the next would land was squared (Right angle, or shift held then): its step is
    /// a right angle's, not 15°'s.
    squared: bool,
}

/// Walls being drawn one after another, each from the last point.
#[derive(Debug, Clone)]
pub(super) struct Chain {
    level: LevelRef,
    /// The line of its walls the points give, kept while it goes on.
    by: DrawnBy,
    /// The points tapped or typed, the first first: its walls' faces or axes run through them; never empty.
    points: Vec<DVec2>,
    /// The walls drawn, one from each point to the next: a tap on the first point closes the chain from two on.
    walls: Vec<Id>,
    /// The project's revision once its last wall was drawn: an undo while it holds takes that wall back, the chain
    /// going on from that wall's start (lot 9n).
    revision: u64,
    /// Which way the next wall goes when only its length is given: where the pointer or a finger last aimed in the
    /// plan, else on from the last wall; a unit vector.
    aim: Option<DVec2>,
}

impl Chain {
    /// Its first point.
    fn first(&self) -> DVec2 {
        self.points[0]
    }

    /// Its last point, where the next wall starts.
    fn last(&self) -> DVec2 {
        *self
            .points
            .last()
            .expect("a chain starts with its first point")
    }

    /// The direction of the wall `index`, from its point to the next, as a unit vector; `None` past the last.
    fn direction(&self, index: usize) -> Option<DVec2> {
        let (from, to) = (self.points.get(index)?, self.points.get(index + 1)?);
        (*to - *from).try_normalize()
    }

    /// The direction of the last wall drawn, `None` before the first.
    fn last_direction(&self) -> Option<DVec2> {
        self.direction(self.walls.len().checked_sub(1)?)
    }
}

impl Editing {
    /// Forgets the drag under way and the walls being drawn, which the history ended or another project replaced:
    /// later pointer moves pan, the next tap starts afresh.
    pub(super) fn forget_gesture(&mut self) {
        self.grab = self.grab.as_ref().map(|_| Grab::Pan);
        self.snapped = None;
        self.end_chain();
        self.regions.end();
        self.roofs.end();
        // A roof's corner chosen may no longer be where it was (an undo): chosen again by a tap.
        self.roofs.corner = None;
        self.roofs.refused = None;
        self.splits.end();
        self.underlays.end();
        self.stairs.end();
        self.annotations.end();
    }

    /// `tool` chosen, the gesture under way forgotten: a kind's tool is the kind chosen, Add alone none; Select and
    /// the other tools keep it.
    pub(super) fn choose(&mut self, tool: Tool) {
        self.tool = tool;
        if panel::narrowed_kinds(tool).is_some() {
            self.narrowed = Some(tool);
        } else if tool == Tool::Add {
            self.narrowed = None;
        }
        self.forget_gesture();
    }

    /// The kind chosen, whatever the tool: Add goes on with it.
    pub(super) fn kind(&self) -> Option<Tool> {
        self.narrowed
    }

    /// Select narrowed to the kind `kind` adds, or to every kind again (`None`), Select chosen (lot 9y).
    pub(super) fn narrow(&mut self, kind: Option<Tool>) {
        self.choose(Tool::Select);
        self.narrowed = kind;
    }

    /// The kind Select is narrowed to, by the tool that adds it, while the mode is on and Select chosen.
    pub(super) fn narrowed(&self) -> Option<Tool> {
        self.narrowed
            .filter(|_| self.on && self.tool == Tool::Select)
    }

    /// Whether the tools that add are chosen: Add, then a kind or not. Placing an underlay is neither Add nor Select.
    pub(super) fn adding(&self) -> bool {
        matches!(
            self.tool,
            Tool::Add
                | Tool::Wall
                | Tool::Opening(_)
                | Tool::Region(_)
                | Tool::Object
                | Tool::Stair
                | Tool::Roof
                | Tool::Measure
                | Tool::Text
        )
    }

    /// Select takes every kind again: the edit mode left, as selecting several does (journal/D-009, R19).
    pub(super) fn widen(&mut self) {
        self.narrowed = None;
    }

    /// The tool chosen.
    pub(super) fn tool(&self) -> Tool {
        self.tool
    }

    /// Whether a tap in the plan adds to the selection, the mode on, Select chosen to select several.
    pub(super) fn several(&self) -> bool {
        self.on && self.tool == Tool::Select && self.picking == Picking::Several
    }

    /// Whether the Wall tool's chain is under way.
    pub(super) fn chaining(&self) -> bool {
        self.chain.is_some()
    }

    /// Back to the Select tool: Split or Merge with… done, stopped, or no longer fitting the selection.
    pub(super) fn back_to_select(&mut self) {
        self.tool = Tool::Select;
        self.splits.end();
    }

    /// Ends the walls being drawn.
    pub(super) fn end_chain(&mut self) {
        self.chain = None;
        self.preview = None;
        self.typed.clear();
        self.point_fields.typed = false;
    }

    /// Before an undo of the project at `revision`: the chain under way without its last wall, going on from that
    /// wall's start, if that wall is what the undo takes back (nothing changed the project since it was drawn); else
    /// `None`, the undo ending the chain.
    pub(super) fn chain_undone(&self, revision: Option<u64>) -> Option<Chain> {
        let mut chain = self
            .chain
            .clone()
            .filter(|chain| Some(chain.revision) == revision && !chain.walls.is_empty())?;
        chain.aim = chain.last_direction();
        chain.walls.pop();
        chain.points.pop();
        Some(chain)
    }

    /// After the undo [`Editing::chain_undone`] prepared: `chain` goes on, the project now at `revision`.
    pub(super) fn go_on(&mut self, mut chain: Chain, revision: u64) {
        chain.revision = revision;
        self.chain = Some(chain);
    }

    /// Whether the keyboard's keys are a drawing tool's: the Wall tool's length being typed in the plan (Backspace its
    /// own, Escape clearing it) or chain under way (Escape ending it); a region or a roof's outline being drawn
    /// (Backspace taking back a corner, Escape ending it); a measurement or a stair begun (Escape dropping it). Delete
    /// and Backspace then delete no selection.
    pub(super) fn has_the_keys(&self) -> bool {
        self.on
            && (self.tool == Tool::Wall && self.chain.is_some()
                || self.regions.drawing()
                || self.tool == Tool::Roof && self.roofs.drawing()
                || self.splits.cutting()
                || matches!(self.tool, Tool::Underlay(_))
                || self.tool == Tool::Measure && self.annotations.measuring()
                || self.tool == Tool::Stair && self.stairs.started())
    }

    /// After an edit: one not a drawing tool's own ends the chain of walls and the region being drawn, what they would
    /// join having moved maybe.
    pub(super) fn after_edit(&mut self) {
        if !self.drawing {
            self.end_chain();
            self.regions.end();
            self.roofs.end();
            self.splits.end();
            self.annotations.end();
        }
    }
}

/// What a drag moves, as it was when the drag started.
#[derive(Debug, Clone)]
enum Grab {
    /// A wall's end, from its other end.
    WallEnd {
        level: LevelRef,
        wall: Id,
        end: AxisEnd,
        other: DVec2,
        targets: Targets,
    },
    /// A wall whole, by its end `at` nearest where the drag started.
    Wall {
        level: LevelRef,
        wall: Id,
        at: DVec2,
        start: DVec2,
        targets: Targets,
    },
    /// An opening, along its wall, snapped to its neighbours; onto another wall where the pointer goes over one (lot
    /// 9o).
    Opening(super::openings::Dragged),
    /// An object, as it was: by the drag, a side standing on a wall's face within reach.
    Element {
        level: LevelRef,
        object: h3d_core::model::Object,
        start: DVec2,
    },
    /// An object, as it was, turned about its middle by its handle (lot 4j).
    Turn {
        level: LevelRef,
        object: h3d_core::model::Object,
    },
    /// A corner of a room, a slab opening or a storey's floor slab, by its index, from the corner before it.
    Corner {
        level: LevelRef,
        polygon: Movable,
        index: usize,
        targets: Targets,
    },
    /// A corner of a roof's outline, by its index, from the corner before it; the roof as it was when the drag began,
    /// a side split at its middle when the drag started there (lot 11d).
    RoofCorner {
        level: LevelRef,
        roof: h3d_core::model::Roof,
        index: usize,
        /// How many of an imported roof's sides were made gables as it became ours, to say once the drag is recorded.
        made: usize,
        /// How many openings its level held when the drag began: those the closing following it removed are said
        /// (lot 11e).
        openings: usize,
        targets: Targets,
    },
    /// A stair whole, its start `at` as it was, from where the drag started (the user's check of 2b).
    Stair {
        level: LevelRef,
        stair: Id,
        at: DVec2,
        start: DVec2,
        targets: Targets,
    },
    /// A window on a roof's slope, its roof as it was, its middle in plan `middle`, from where the drag started (the
    /// user's check of 9t).
    RoofWindow {
        level: LevelRef,
        roof: h3d_core::model::Roof,
        window: Id,
        middle: DVec2,
        start: DVec2,
    },
    /// A free text, as it was when the drag started at `start` (lot 9q).
    Text {
        level: LevelRef,
        text: h3d_core::model::Text,
        start: DVec2,
    },
    /// A measurement, as it was when the drag started at `start` on its line, the line moving by as much as the
    /// pointer across it: its offset (lot 9q).
    Offset {
        level: LevelRef,
        measurement: h3d_core::model::Measurement,
        start: DVec2,
    },
    /// A measurement's end, `end` 0 its start, 1 its end, as it was when the drag started (the user's check of 2b).
    MeasureEnd {
        level: LevelRef,
        measurement: h3d_core::model::Measurement,
        end: usize,
        targets: Targets,
    },
    /// A rectangle drawn from `from` to `to`, selecting what it holds when the drag ends (lot 9g).
    Rectangle { from: DVec2, to: DVec2 },
    /// Nothing: the drag pans.
    Pan,
}

/// A polygon a corner of which moves: the element it outlines, as it was.
#[derive(Debug, Clone)]
enum Movable {
    Room(h3d_core::model::Room),
    SlabOpening(h3d_core::model::SlabOpening),
    /// A storey's floor slab, by the storey's identifier.
    Floor(Id, h3d_core::model::FloorSlab),
}

impl Movable {
    fn outline(&self) -> &Polygon {
        match self {
            Self::Room(room) => &room.outline,
            Self::SlabOpening(hole) => &hole.outline,
            Self::Floor(_, floor) => &floor.outline,
        }
    }

    fn id(&self) -> Id {
        match self {
            Self::Room(room) => room.id,
            Self::SlabOpening(hole) => hole.id,
            Self::Floor(storey, _) => *storey,
        }
    }

    /// The edit that puts its corner `index` at `at`, in `level`.
    fn with_corner(&self, level: LevelRef, index: usize, at: DVec2) -> Edit {
        let mut points = self.outline().points().to_vec();
        points[index] = at;
        let element = match self {
            Self::Room(room) => Element::Room(h3d_core::model::Room {
                outline: Polygon::new(points),
                ..room.clone()
            }),
            Self::SlabOpening(hole) => Element::SlabOpening(h3d_core::model::SlabOpening {
                outline: Polygon::new(points),
                ..hole.clone()
            }),
            Self::Floor(storey, floor) => {
                return Edit::SetFloor {
                    storey: *storey,
                    floor: Some(h3d_core::model::FloorSlab {
                        outline: Polygon::new(points),
                        ..floor.clone()
                    }),
                };
            }
        };
        Edit::Put { level, element }
    }
}

impl App {
    /// The tool's own settings in the side panel: a region tool's; the Wall tool's ([`App::wall_panel`]).
    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui) {
        if !self.editing.on {
            return;
        }
        if let Tool::Region(region) = self.editing.tool {
            self.region_panel(ui, region);
        }
        if let Tool::Underlay(method) = self.editing.tool {
            self.placing_panel(ui, method);
        }
        if let Tool::Opening(kind) = self.editing.tool {
            self.opening_panel(ui, kind);
        }
        if self.editing.tool == Tool::Stair {
            self.stair_panel(ui);
        }
        if self.editing.tool == Tool::Roof {
            self.roof_panel(ui);
        }
        match self.editing.tool {
            Tool::Measure => self.measure_panel(ui),
            Tool::Text => self.text_panel(ui),
            _ => {}
        }
        if self.editing.tool != Tool::Wall {
            return;
        }
        self.wall_panel(ui);
    }

    /// With the Wall tool, a tap at `point`: the first starts a chain; each next ends a wall there, snapped, and starts
    /// the next; a tap on the last point ends the chain, on its first point closes it. Whether the tap was the tool's.
    pub(super) fn edit_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) -> bool {
        if !self.editing.on {
            return false;
        }
        match self.editing.tool {
            // A roof's corner chosen, else a selection (lot 11d).
            Tool::Select => return self.roof_corner_tap(point, reach),
            // A kind to choose first.
            Tool::Add => return true,
            Tool::Opening(kind) => {
                self.place_opening(kind, point, reach, None, ctx);
                return true;
            }
            Tool::Region(region) => {
                self.region_tap(region, point, reach, ctx);
                return true;
            }
            Tool::Split => {
                self.split_tap(point, reach, ctx);
                return true;
            }
            Tool::Merge => {
                self.merge_tap(point, reach, ctx);
                return true;
            }
            Tool::Object => {
                self.place_object(point, reach, None, ctx);
                return true;
            }
            Tool::Underlay(method) => {
                self.underlay_tap(method, point, reach, ctx);
                return true;
            }
            Tool::Stair => {
                self.stair_tap(point, reach, ctx);
                return true;
            }
            Tool::Roof => {
                self.roof_tap(point, reach, ctx);
                return true;
            }
            Tool::Measure => {
                self.measure_tap(point, reach, ctx);
                return true;
            }
            Tool::Text => {
                self.text_tap(point, ctx);
                return true;
            }
            Tool::Wall => {}
        }
        self.wall_tap(point, reach, ctx)
    }

    /// With a region tool, its hover ([`App::region_hover`]). With the Wall tool: where the next point would land as
    /// the pointer hovers or a finger aims at `point`, snapped, the first too; while a chain is under way, which way
    /// the next wall goes, a length typed on the keyboard with the pointer over the plan, drawn on Enter, Escape
    /// clearing what is typed, else ending the chain. Keys a text field has are its own.
    pub(super) fn edit_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        match self.editing.tool {
            Tool::Region(_) => {
                self.region_hover(ui, point, reach);
                return;
            }
            Tool::Stair => {
                if self.editing.on {
                    self.stair_hover(ui, point, reach);
                }
                return;
            }
            // Folded, the tools take no key.
            Tool::Split | Tool::Merge => {
                if self.editing.on {
                    self.split_hover(ui, point, reach);
                }
                return;
            }
            Tool::Underlay(method) => {
                self.underlay_hover(ui, method, point, reach);
                return;
            }
            Tool::Measure => {
                if self.editing.on {
                    self.measure_hover(ui, point, reach);
                }
                return;
            }
            Tool::Roof => {
                if self.editing.on {
                    self.roof_hover(ui, point, reach);
                }
                return;
            }
            Tool::Text | Tool::Add => return,
            _ => {}
        }
        self.wall_hover(ui, point, reach);
    }

    /// In the edit mode, a drag of the plan: what it starts on is grabbed, moved as the pointer goes, recorded when
    /// it ends; Escape or a second finger cancels it. Whether the drag pans the plan instead.
    pub(super) fn edit_drag(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: Rect,
        plan: &PlanView,
    ) -> bool {
        if !self.editing.on {
            return true;
        }
        match self.editing.tool {
            // Drawing walls, a drag aims the next one (a finger has no hover); without a chain under way, it pans.
            Tool::Wall => return self.editing.chain.is_none(),
            // Placing openings or merging, nothing is drawn: a drag pans, a tap that slips moving no wall.
            Tool::Opening(_)
            | Tool::Add
            | Tool::Merge
            | Tool::Object
            | Tool::Underlay(_)
            | Tool::Stair
            | Tool::Measure
            | Tool::Text => {
                return true;
            }
            // Drawing a roof's outline, a drag aims its next corner; else, regions being chosen too, it pans.
            Tool::Roof => return !self.editing.roofs.aiming(),
            // The Slab tool drags the floor's corners; drawing a region, a drag aims its next corner.
            Tool::Region(Region::Floor) if !self.editing.regions.drawing() => {}
            Tool::Region(_) => return !self.editing.regions.drawing(),
            // A cut being drawn, a drag aims its next point; else it pans.
            Tool::Split => return !self.editing.splits.cutting(),
            Tool::Select => {}
        }
        self.select_drag(ui, response, rect, plan)
    }

    /// The selection's handles, as [`handles`] gives them, and an object's turning line: a roof's sides' middles, after
    /// its corners, round, a drag there adding a corner (lot 11d), its corner chosen filled. Selecting several, a drag
    /// draws a rectangle: no handle to show.
    fn paint_handles(
        &self,
        painter: &egui::Painter,
        to_pos: &impl Fn(DVec2) -> Pos2,
        orange: Color32,
    ) {
        if !self.editing.several()
            && let Some(id) = self.shown_selection()
            && let Some((level, _)) = self.holding_level(id)
        {
            if let Some(object) = level.objects.iter().find(|o| o.id == id) {
                painter.line_segment(
                    [
                        to_pos(object.position.truncate()),
                        to_pos(super::objects::turn_handle(object)),
                    ],
                    Stroke::new(1.5, orange),
                );
            }
            let roof = level.roofs.iter().find(|roof| roof.id == id);
            let corners = roof.map(|roof| roof.outline.points().len());
            let chosen = self
                .editing
                .roofs
                .corner
                .filter(|&(roof, _)| roof == id)
                .map(|(_, corner)| corner);
            for (index, handle) in handles(level, id).into_iter().enumerate() {
                if corners.is_some_and(|corners| index >= corners) {
                    painter.circle_filled(to_pos(handle), 4.5, Color32::WHITE);
                    painter.circle_stroke(to_pos(handle), 4.5, Stroke::new(1.5, orange));
                    continue;
                }
                let fill = if chosen == Some(index) {
                    orange
                } else {
                    Color32::WHITE
                };
                let square = Rect::from_center_size(to_pos(handle), egui::vec2(9.0, 9.0));
                painter.rect_filled(square, 1.0, fill);
                painter.rect_stroke(
                    square,
                    1.0,
                    Stroke::new(1.5, orange),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }

    /// In the edit mode, the selection's handles and the snap's guide, over the plan.
    pub(super) fn paint_edit(&self, painter: &egui::Painter, rect: Rect, plan: &PlanView) {
        if !self.editing.on {
            return;
        }
        let to_pos = |point: DVec2| {
            let offset = plan.to_screen(point.as_vec2());
            rect.center() + egui::vec2(offset.x, offset.y)
        };
        let orange = Color32::from_rgb(230, 120, 20);
        // The wall a merge waits to be forced with, outlined as the selection is: the tap took it.
        if let (Some(opened), Some((_, other))) = (&self.opened, self.editing.splits.forcing)
            && let Some(wall) = opened.shown().wall(other)
        {
            let across = wall.direction().perp() * (wall.thickness.in_metres() / 2.0);
            let corners: Vec<Pos2> = [
                wall.start + across,
                wall.end + across,
                wall.end - across,
                wall.start - across,
            ]
            .into_iter()
            .map(to_pos)
            .collect();
            painter.add(egui::Shape::convex_polygon(
                corners,
                Color32::from_rgba_unmultiplied(255, 140, 0, 90),
                Stroke::new(2.0, orange),
            ));
        }
        if let Some(Grab::Rectangle { from, to }) = self.editing.grab {
            paint_rectangle(painter, Rect::from_two_pos(to_pos(from), to_pos(to)));
        }
        self.paint_handles(painter, &to_pos, orange);
        let guide = Stroke::new(1.0, Color32::from_rgb(40, 150, 220));
        self.paint_wall_preview(painter, &to_pos);
        self.paint_regions(
            painter,
            &to_pos,
            self.editing.tool == Tool::Region(Region::Floor),
        );
        self.paint_splits(painter, &to_pos);
        self.paint_placing(painter, &to_pos);
        self.paint_stair(painter, &to_pos);
        self.paint_roof_side(painter, &to_pos);
        self.paint_roof_outline(painter, &to_pos);
        self.paint_measuring(painter, &to_pos);
        let Some(snapped) = self
            .editing
            .snapped
            .or(self.editing.preview)
            .or(self.editing.regions.preview)
            .or(self.editing.roofs.preview)
            .or(self.editing.splits.preview)
        else {
            return;
        };
        match snapped.target {
            // Where the point snapped to is, and the foot on it a forced direction took (journal/D-009, R16).
            Target::Point { at, .. } => {
                painter.circle_stroke(to_pos(at), 7.0, guide);
                if at.distance(snapped.point) > 1e-9 {
                    painter.line_segment([to_pos(at), to_pos(snapped.point)], guide);
                    painter.circle_stroke(to_pos(snapped.point), 4.0, guide);
                }
            }
            Target::Line { start, end, .. } => {
                painter.line_segment([to_pos(start), to_pos(end)], guide);
                painter.circle_stroke(to_pos(snapped.point), 4.0, guide);
            }
            Target::Step { from } => {
                painter.line_segment([to_pos(from), to_pos(snapped.point)], guide);
            }
            Target::Free => {}
        }
        self.paint_target_name(painter, to_pos(snapped.point), &snapped.target);
    }
}

/// The rectangle being drawn, selecting what it holds, at `rect` on screen.
fn paint_rectangle(painter: &egui::Painter, rect: Rect) {
    let blue = Color32::from_rgb(40, 150, 220);
    painter.rect_filled(rect, 0.0, blue.gamma_multiply(0.12));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, blue), egui::StrokeKind::Inside);
}
