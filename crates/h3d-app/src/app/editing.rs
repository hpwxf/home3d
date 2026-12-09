//! The edit mode in the plan (journal/D-009): a panel over the plan, unfolded when the mode is on, holding its
//! tools (lot 4r): Select, with Split and Merge with… acting on the selection, and the tools that add; with Select, a
//! drag moves what it starts on (a handle of the selection, else a wall, an opening or an object), as one edit of the
//! history, snapped in the core; outside the mode, the plan is only viewed.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{AxisEnd, Edit, Element, LevelRef, carried};
use h3d_core::geometry::Polygon;
use h3d_core::model::{FillingKind, Level, Object};
use h3d_core::snap::{Snapped, Target, Targets};
use h3d_core::units::Length;

use super::App;
use super::regions::{Region, Regions};
use super::splits::{Cuttable, Splits};
use crate::camera::PlanView;

/// The edit mode's state.
#[derive(Debug)]
pub(super) struct Editing {
    /// Whether the plan is in the edit mode.
    pub(super) on: bool,
    /// Whether the storey below's walls are left out of the edit mode: neither drawn under the storey's nor snapped
    /// to (journal/D-009, R13); shown by default.
    pub(super) without_storey_below: bool,
    /// The tool a tap or a drag in the plan uses.
    tool: Tool,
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
    /// Whether the change under way is a drawing tool's own: any other ends what it draws, its last point no longer
    /// sure.
    pub(super) drawing: bool,
    /// The Room, Slab opening and Floor tools' state (lot 4i).
    pub(super) regions: Regions,
    /// The Split tool's state (lot 4p).
    pub(super) splits: Splits,
}

impl Editing {
    /// Whether the plan draws the storey below's walls, and snaps to them: in the edit mode, unless left out.
    pub(super) fn below_shown(&self) -> bool {
        self.on && !self.without_storey_below
    }
}

impl Default for Editing {
    fn default() -> Self {
        Self {
            on: false,
            without_storey_below: false,
            tool: Tool::Select,
            grab: None,
            snapped: None,
            chain: None,
            preview: None,
            wall_thickness: Length::metres(0.2),
            wall_height: Length::metres(2.5),
            typed: String::new(),
            length_field: String::new(),
            angle_field: String::new(),
            drawing: false,
            regions: Regions::default(),
            splits: Splits::default(),
        }
    }
}

/// The tools of the edit mode (journal/D-009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    /// A drag moves what it starts on; a tap selects.
    Select,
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
}

/// Walls being drawn one after another, each from the last point.
#[derive(Debug, Clone, Copy)]
struct Chain {
    level: LevelRef,
    first: DVec2,
    last: DVec2,
    /// How many walls were drawn: a tap on the first point closes the chain from two on.
    walls: usize,
    /// Which way the next wall goes when only its length is given: where the pointer or a finger last aimed in the
    /// plan, else on from the last wall; a unit vector.
    aim: Option<DVec2>,
}

impl Editing {
    /// Forgets the drag under way and the walls being drawn, which the history ended or another project replaced:
    /// later pointer moves pan, the next tap starts afresh.
    pub(super) fn forget_gesture(&mut self) {
        self.grab = self.grab.as_ref().map(|_| Grab::Pan);
        self.snapped = None;
        self.end_chain();
        self.regions.end();
        self.splits.end();
    }

    /// `tool` chosen, the gesture under way forgotten.
    pub(super) fn choose(&mut self, tool: Tool) {
        self.tool = tool;
        self.forget_gesture();
    }

    /// The tool chosen.
    pub(super) fn tool(&self) -> Tool {
        self.tool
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
    }

    /// Whether the keyboard's keys are a drawing tool's: the Wall tool's length being typed in the plan (Backspace its
    /// own, Escape clearing it) or chain under way (Escape ending it); a region being drawn (Backspace taking back a
    /// corner, Escape ending it). Delete and Backspace then delete no selection.
    pub(super) fn has_the_keys(&self) -> bool {
        self.on
            && (self.tool == Tool::Wall && self.chain.is_some()
                || self.regions.drawing()
                || self.splits.cutting())
    }

    /// After an edit: one not a drawing tool's own ends the chain of walls and the region being drawn, what they would
    /// join having moved maybe.
    pub(super) fn after_edit(&mut self) {
        if !self.drawing {
            self.end_chain();
            self.regions.end();
            self.splits.end();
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
    /// An opening along its wall: its first side `first` metres along the wall's `direction` when the drag started
    /// at `start`; snapped to its neighbours.
    Opening {
        level: LevelRef,
        id: Id,
        start: DVec2,
        first: f64,
        direction: DVec2,
    },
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

/// `add` laid out left to right in `ui`, as wide and high as what it adds, aligned to the top: the panel's tap-taking
/// background is as large as what it holds, and anything in it stretched across the view (a separator in a row runs
/// down the whole height, a centred row takes it to centre in) would take the plan's taps there.
fn row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(
        egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Min)),
        add,
    );
}

/// `add` laid out top down in `ui`, as wide and high as what it adds.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(
        egui::UiBuilder::new().layout(egui::Layout::top_down(egui::Align::Min)),
        add,
    );
}

/// The names of the tools acting on the selection, in their order.
const SELECTING: [&str; 3] = ["Select", "Split", "Merge with…"];

/// The action after them, shown when the selection is a wall of a storey with one below (journal/D-009, R13):
/// it lines that wall up on the storey below, the Edit menu's Align with the storey below for one wall.
const ALIGN_WALL: &str = "Align with below";

/// [`SELECTING`] and [`ALIGN_WALL`], as the first group shows them with a wall selected upstairs.
const SELECTING_ALL: [&str; 4] = ["Select", "Split", "Merge with…", ALIGN_WALL];

/// The tools that add, in their order: Object places what the catalogue chooses (lot 5f).
const ADDING: [(Tool, &str); 8] = [
    (Tool::Wall, "Wall"),
    (Tool::Opening(FillingKind::Door), "Door"),
    (Tool::Opening(FillingKind::Window), "Window"),
    (Tool::Opening(FillingKind::None), "Opening"),
    (Tool::Region(Region::Room), "Room"),
    (Tool::Region(Region::SlabOpening), "Slab opening"),
    (Tool::Region(Region::Floor), "Floor"),
    (Tool::Object, "Object"),
];

/// The gap between the edit mode's header and its tools beside it (points).
const HEADER_GAP: f32 = 12.0;

/// How far below the plan view's top the edit mode's panel floats, clear of the view's title (points).
const PANEL_TOP: f32 = 24.0;

/// The width "Add" takes before Add's tools, its spacing with it (points).
fn add_label(ui: &egui::Ui) -> f32 {
    text_width(ui, "Add", &egui::TextStyle::Body) + ui.spacing().item_spacing.x
}

/// The width of the edit mode's header, its triangle with it (points).
fn header_width(ui: &egui::Ui) -> f32 {
    text_width(ui, "Edit mode", &egui::TextStyle::Body) + 22.0
}

/// The band along the top of a plan view `width` points wide that the edit mode's panel takes unfolded, its offset
/// from the view's top and a gap under it with it (points): the plan is fitted clear of it, folded or not, so that it
/// never moves for the panel.
pub(super) fn tools_band(ui: &egui::Ui, width: f32) -> f32 {
    let inner = width - 2.0 * 8.0 - 2.0 * PANEL_MARGIN;
    let stacked = inner < BESIDE_HEADER;
    let room = if stacked {
        inner
    } else {
        inner - header_width(ui) - HEADER_GAP - ui.spacing().item_spacing.x
    };
    let adding = ADDING.map(|(_, name)| name);
    // Without Align with below: a row more for it would push the house under a narrow panel; it comes only with a wall
    // selected, over the plan's top when it wraps.
    let rows = lines(ui, &SELECTING, room, 0.0).len()
        + lines(ui, &adding, room, add_label(ui)).len()
        + usize::from(stacked);
    #[expect(clippy::cast_precision_loss, reason = "a handful of rows")]
    let rows = rows as f32;
    let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
    PANEL_TOP + 2.0 * PANEL_MARGIN + rows * row + 8.0
}

/// The edit mode's panel's margin, its frame's, either side (points).
const PANEL_MARGIN: f32 = 8.0;

/// The room under which the edit mode's header goes over its tools rather than beside them (points).
const BESIDE_HEADER: f32 = 360.0;

/// The width of `text` in `style`, unwrapped (points).
fn text_width(ui: &egui::Ui, text: &str, style: &egui::TextStyle) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            style.resolve(ui.style()),
            Color32::PLACEHOLDER,
        )
        .size()
        .x
}

/// `names`, as tool buttons, cut into lines `room` points wide at most, the first starting `first` points in: the
/// ranges of each line. A name wider than the room has a line of its own.
fn lines(ui: &egui::Ui, names: &[&str], room: f32, first: f32) -> Vec<std::ops::Range<usize>> {
    let spacing = ui.spacing().item_spacing.x;
    let padding = 2.0 * ui.spacing().button_padding.x;
    let mut lines = Vec::new();
    let (mut start, mut used) = (0, first);
    for (index, name) in names.iter().enumerate() {
        let width = text_width(ui, name, &egui::TextStyle::Body) + padding;
        if index > start && used + width > room {
            lines.push(start..index);
            (start, used) = (index, first);
        }
        used += width + spacing;
    }
    lines.push(start..names.len());
    lines
}

/// The handles of an element of `level`, as the edit mode draws them: a wall's ends, a polygon's corners, an object's
/// turning handle.
fn handles(level: &Level, id: Id) -> Vec<DVec2> {
    if let Some(wall) = level.wall(id) {
        return vec![wall.start, wall.end];
    }
    if let Some(object) = level.objects.iter().find(|object| object.id == id) {
        return vec![super::objects::turn_handle(object)];
    }
    level
        .rooms
        .iter()
        .find(|room| room.id == id)
        .map(|room| &room.outline)
        .or_else(|| {
            level
                .slab_openings
                .iter()
                .find(|hole| hole.id == id)
                .map(|hole| &hole.outline)
        })
        .map_or_else(Vec::new, |outline| outline.points().to_vec())
}

impl App {
    /// The edit mode's panel, floating over the plan's top-left corner: its header turns the mode on, unfolding its
    /// tools sideways, or off, folding them (journal/D-010).
    pub(super) fn edit_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if self.opened.is_none() {
            return;
        }
        let area = Rect::from_min_max(
            rect.min + egui::vec2(8.0, PANEL_TOP),
            rect.max - egui::vec2(8.0, 8.0),
        );
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let cuttable = self.cuttable();
        // The panel takes the taps between its tools: none reaches the plan under it.
        ui.scope_builder(
            egui::UiBuilder::new().sense(egui::Sense::click_and_drag()),
            |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let inner = area.width() - 2.0 * PANEL_MARGIN;
                    if inner < BESIDE_HEADER {
                        // Narrow, the header over the tools, their lines as wide as the plan.
                        column(ui, |ui| {
                            self.edit_header(ui);
                            if self.editing.on {
                                self.tool_rows(ui, cuttable, inner);
                            }
                        });
                        return;
                    }
                    row(ui, |ui| {
                        let header = self.edit_header(ui);
                        if self.editing.on {
                            // A separator in a row would run down the whole view, and the panel with it.
                            ui.add_space(HEADER_GAP);
                            let room =
                                inner - header.width() - HEADER_GAP - ui.spacing().item_spacing.x;
                            column(ui, |ui| self.tool_rows(ui, cuttable, room));
                        }
                    });
                });
            },
        );
    }

    /// The panel's header, "Edit mode", its triangle pointing the way the tools open: right while folded, back left
    /// while unfolded. A tap turns the mode on or off.
    fn edit_header(&mut self, ui: &mut egui::Ui) -> Rect {
        let on = self.editing.on;
        let galley = ui.painter().layout_no_wrap(
            "Edit mode".to_owned(),
            egui::TextStyle::Body.resolve(ui.style()),
            // Coloured as the header is hovered, pressed or focused, when painted.
            Color32::PLACEHOLDER,
        );
        let size = egui::vec2(
            galley.size().x + 22.0,
            ui.spacing().interact_size.y.max(galley.size().y),
        );
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::DisclosureTriangle,
                ui.is_enabled(),
                "Edit mode",
            )
        });
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(on));
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact(&response);
            let centre = rect.left_center() + egui::vec2(8.0, 0.0);
            let (tip, back) = if on { (-3.0, 3.0) } else { (3.0, -3.0) };
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    centre + egui::vec2(back, -5.0),
                    centre + egui::vec2(tip, 0.0),
                    centre + egui::vec2(back, 5.0),
                ],
                visuals.fg_stroke.color,
                Stroke::NONE,
            ));
            let text = rect.left_center() + egui::vec2(18.0, -galley.size().y / 2.0);
            ui.painter().galley(text, galley, visuals.text_color());
        }
        if response.clicked() {
            self.editing.on = !on;
            self.end_gesture(ui.ctx());
            self.editing.forget_gesture();
        }
        rect
    }

    /// The edit mode's tools: Select, then Split and Merge with…, greyed until the selection is one they act on; under
    /// them, Add's. Each group fills lines `room` points wide at most, a name never cut.
    fn tool_rows(&mut self, ui: &mut egui::Ui, cuttable: Option<Cuttable>, room: f32) {
        let selecting = [
            (Tool::Select, "Select", true),
            (Tool::Split, "Split", cuttable.is_some()),
            (Tool::Merge, "Merge with…", cuttable.is_some()),
        ];
        // Shown only when it applies (`tools_band` leaves it out).
        let aligning = cuttable == Some(Cuttable::Wall) && self.storey_under().is_some();
        let names = if aligning {
            &SELECTING_ALL[..]
        } else {
            &SELECTING[..]
        };
        for line in lines(ui, names, room, 0.0) {
            row(ui, |ui| {
                for &(tool, name, enabled) in &selecting[line.start..line.end.min(SELECTING.len())]
                {
                    // A merge of walls waiting to be confirmed: Merge with… asks to be tapped again, in the warning's
                    // colour.
                    if tool == Tool::Merge && self.editing.splits.forcing.is_some() {
                        // Dark on the warning's colour: readable, whatever the theme's selection.
                        let text = egui::RichText::new("Force merge").color(Color32::BLACK);
                        let button = egui::Button::new(text)
                            .fill(ui.visuals().warn_fg_color)
                            .wrap_mode(egui::TextWrapMode::Extend);
                        if ui.add(button).clicked() {
                            self.force_merge(ui.ctx());
                        }
                        continue;
                    }
                    let response = self.tool_button(ui, tool, name, enabled);
                    if tool != Tool::Select {
                        response.on_disabled_hover_text("Select a wall or a room first");
                    }
                }
                if line.contains(&SELECTING.len()) {
                    let button =
                        egui::Button::new(ALIGN_WALL).wrap_mode(egui::TextWrapMode::Extend);
                    let response = ui.add(button).on_hover_text(
                        "Line the selected wall up on the wall of the storey below under it",
                    );
                    if response.clicked() {
                        self.align_wall_with_below(ui.ctx());
                    }
                }
            });
        }
        let label = add_label(ui);
        for (index, line) in lines(ui, &ADDING.map(|(_, name)| name), room, label)
            .into_iter()
            .enumerate()
        {
            row(ui, |ui| {
                // Add's name before the first line; the next ones under the first's tools.
                if index == 0 {
                    ui.add(egui::Label::new("Add").extend());
                } else {
                    ui.add_space(label);
                }
                for &(tool, name) in &ADDING[line] {
                    self.tool_button(ui, tool, name, true);
                }
            });
        }
    }

    /// A tool's button: chosen when tapped, if `enabled`.
    fn tool_button(
        &mut self,
        ui: &mut egui::Ui,
        tool: Tool,
        name: &str,
        enabled: bool,
    ) -> egui::Response {
        let response = ui.add_enabled(
            enabled,
            // A name kept whole: wrapped, a narrow panel would spell it letter by letter.
            egui::Button::selectable(self.editing.tool == tool, name)
                .wrap_mode(egui::TextWrapMode::Extend),
        );
        if response.clicked() {
            self.editing.choose(tool);
            // The Object tool places what the catalogue chooses.
            if tool == Tool::Object {
                self.catalogue.open = true;
            }
            // A refusal was the last tool's: the news is stale.
            self.error = None;
        }
        response
    }

    /// Split and Merge with… go back to Select when the selection is no longer one they act on, and a cut being
    /// drawn ends when its room is no longer the selection.
    pub(super) fn keep_tool_fitting(&mut self) {
        let fits = match self.editing.tool {
            Tool::Split | Tool::Merge => self.cuttable().is_some(),
            _ => true,
        };
        if self
            .editing
            .splits
            .forcing
            .is_some_and(|(keep, _)| Some(keep) != self.selected)
        {
            self.editing.splits.forcing = None;
        }
        if !fits {
            self.editing.back_to_select();
        } else if self
            .editing
            .splits
            .cut_room()
            .is_some_and(|room| Some(room) != self.selected)
        {
            self.editing.splits.end();
        }
    }

    /// The tool's own settings in the side panel: the Wall tool's thickness and height; and, while a chain is under
    /// way, the next wall's length and angle (degrees, counter-clockwise from the plan's `x` axis), typed: Enter on a
    /// length draws the wall that way, on an angle aims it.
    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui) {
        if !self.editing.on {
            return;
        }
        if let Tool::Region(region) = self.editing.tool {
            self.region_panel(ui, region);
        }
        if self.editing.tool != Tool::Wall {
            return;
        }
        ui.separator();
        ui.heading("Wall tool");
        let mut drawn = None;
        egui::Grid::new("wall tool").show(ui, |ui| {
            for (name, value) in [
                ("Wall thickness (m)", &mut self.editing.wall_thickness),
                ("Wall height (m)", &mut self.editing.wall_height),
            ] {
                let label = ui.label(name);
                let mut metres = value.in_metres();
                ui.add(
                    egui::DragValue::new(&mut metres)
                        .speed(0.005)
                        .range(0.01..=5.0)
                        .clamp_existing_to_range(false)
                        .max_decimals(3),
                )
                .labelled_by(label.id);
                *value = Length::metres(metres);
                ui.end_row();
            }
            let Some(chain) = self.editing.chain else {
                return;
            };
            let aimed = self
                .editing
                .preview
                .map(|p| p.point)
                .filter(|p| p.distance(chain.last) > 1e-9);
            let length = aimed.map_or(0.0, |point| point.distance(chain.last));
            let angle = chain.aim.map_or(0.0, |aim| aim.y.atan2(aim.x).to_degrees());
            for (name, field, shown) in [
                (
                    "Length (m)",
                    &mut self.editing.length_field,
                    format!("{length:.3}"),
                ),
                (
                    "Angle (°)",
                    &mut self.editing.angle_field,
                    format!("{angle:.1}"),
                ),
            ] {
                let label = ui.label(name);
                let id = egui::Id::unique(name);
                if !ui.memory(|memory| memory.has_focus(id)) {
                    *field = shown;
                }
                let response = ui
                    .add(egui::TextEdit::singleline(field).id(id).desired_width(80.0))
                    .labelled_by(label.id);
                let entered =
                    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if let (true, Ok(value)) = (entered, field.trim().replace(',', ".").parse::<f64>())
                {
                    drawn = Some((name, value));
                }
                ui.end_row();
            }
        });
        match drawn {
            Some(("Length (m)", length)) => self.draw_length(length, ui.ctx()),
            Some((_, degrees)) => {
                if let Some(chain) = &mut self.editing.chain {
                    chain.aim = Some(DVec2::from_angle(degrees.to_radians()));
                }
            }
            None => {}
        }
    }

    /// Draws the next wall `length` metres long along the chain's aim, if it has one.
    fn draw_length(&mut self, length: f64, ctx: &egui::Context) {
        let Some(chain) = self.editing.chain else {
            return;
        };
        match chain.aim {
            Some(aim) if length > 0.0 => self.draw_to(chain.last + aim * length, ctx),
            _ => self.error = Some("aim the wall first: point or drag where it goes".to_owned()),
        }
    }

    /// With the Wall tool, a tap at `point`: the first starts a chain; each next ends a wall there, snapped, and starts
    /// the next; a tap on the last point ends the chain, on its first point closes it. Whether the tap was the tool's.
    pub(super) fn edit_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) -> bool {
        if !self.editing.on {
            return false;
        }
        match self.editing.tool {
            Tool::Select => return false,
            Tool::Opening(kind) => {
                self.place_opening(kind, point, reach, ctx);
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
                self.place_object(point, reach, ctx);
                return true;
            }
            Tool::Wall => {}
        }
        let snapped = self.snap_for_walls(point, reach);
        match self.editing.chain {
            None => {
                let Some(opened) = &self.opened else {
                    return true;
                };
                if let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) {
                    self.editing.chain = Some(Chain {
                        level,
                        first: snapped.point,
                        last: snapped.point,
                        walls: 0,
                        aim: None,
                    });
                }
            }
            Some(chain) if snapped.point.distance(chain.last) <= reach => self.editing.end_chain(),
            // On the first point: closing from two walls on; after one, going back over it would only double it.
            Some(chain) if snapped.point.distance(chain.first) <= reach => {
                if chain.walls >= 2 {
                    self.draw_to(chain.first, ctx);
                }
                self.editing.end_chain();
            }
            Some(_) => self.draw_to(snapped.point, ctx),
        }
        true
    }

    /// The pointer's point snapped as the Wall tool snaps it: to the level's points and lines (the storey's floor's
    /// corners included), steps from the chain's last point.
    fn snap_for_walls(&self, point: DVec2, reach: f64) -> Snapped {
        self.snap_from(point, reach, self.editing.chain.map(|chain| chain.last))
    }

    /// The pointer's point snapped to the level's points and lines (the storey's floor's corners included), else by
    /// steps from `from`, the point drawn last.
    pub(super) fn snap_from(&self, point: DVec2, reach: f64, from: Option<DVec2>) -> Snapped {
        let Some(opened) = &self.opened else {
            return Snapped {
                point,
                target: Target::Free,
            };
        };
        let polygons = floor_polygons(opened);
        self.targets(opened, &polygons, &self.hidden_out())
            .snap(point, reach, from)
    }

    /// Draws a wall from the chain's last point to `to`, with the tool's thickness and height, as an edit; the chain
    /// goes on from `to`.
    fn draw_to(&mut self, to: DVec2, ctx: &egui::Context) {
        let (Some(chain), Some(opened)) = (self.editing.chain, &mut self.opened) else {
            return;
        };
        let wall = h3d_core::model::Wall {
            id: opened.bundle.project.fresh_id(),
            start: chain.last,
            end: to,
            thickness: self.editing.wall_thickness,
            height_start: self.editing.wall_height,
            height_end: self.editing.wall_height,
            materials: h3d_core::model::WallMaterials::default(),
        };
        match opened.apply(&Edit::Put {
            level: chain.level,
            element: Element::Wall(wall),
        }) {
            Ok(levels) => {
                self.editing.chain = Some(Chain {
                    last: to,
                    walls: chain.walls + 1,
                    aim: Some((to - chain.last).normalize_or_zero())
                        .filter(|aim| *aim != DVec2::ZERO),
                    ..chain
                });
                self.editing.preview = None;
                self.editing.typed.clear();
                self.editing.drawing = true;
                self.changed(ctx, &levels);
                self.editing.drawing = false;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// With a region tool, its hover ([`App::region_hover`]). With the Wall tool, while a chain is under way: where the
    /// next wall would end as the pointer hovers or a finger aims at `point`, which way it goes; a length typed on the
    /// keyboard with the pointer over the plan, drawn on Enter; Escape clearing what is typed, else ending the chain.
    /// Keys a text field has are its own.
    pub(super) fn edit_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        match self.editing.tool {
            Tool::Region(_) => {
                self.region_hover(ui, point, reach);
                return;
            }
            // Folded, the tools take no key.
            Tool::Split | Tool::Merge => {
                if self.editing.on {
                    self.split_hover(ui, point, reach);
                }
                return;
            }
            _ => {}
        }
        if !self.editing.has_the_keys() {
            return;
        }
        if let Some(point) = point {
            let snapped = self.snap_for_walls(point, reach);
            if let Some(chain) = &mut self.editing.chain
                && snapped.point.distance(chain.last) > 1e-9
            {
                chain.aim = Some((snapped.point - chain.last).normalize());
            }
            self.editing.preview = Some(snapped);
        }
        if ui.ctx().text_edit_focused() || self.taken.keys {
            return;
        }
        let (escape, enter, backspace, text) = ui.input(|input| {
            let text: String = input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            (
                input.key_pressed(egui::Key::Escape),
                input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Backspace),
                text,
            )
        });
        if escape {
            if self.editing.typed.is_empty() {
                self.editing.end_chain();
            } else {
                self.editing.typed.clear();
            }
            return;
        }
        if point.is_some() {
            self.editing.typed.extend(
                text.chars()
                    .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',')),
            );
        }
        if backspace {
            self.editing.typed.pop();
        }
        if enter && !self.editing.typed.is_empty() {
            let typed = std::mem::take(&mut self.editing.typed).replace(',', ".");
            match typed.parse::<f64>() {
                Ok(length) => self.draw_length(length, ui.ctx()),
                Err(_) => self.error = Some(format!("not a length: {typed}")),
            }
        }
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
            Tool::Opening(_) | Tool::Merge | Tool::Object => return true,
            // The Floor tool drags the floor's corners; drawing a region, a drag aims its next corner.
            Tool::Region(Region::Floor) if !self.editing.regions.drawing() => {}
            Tool::Region(_) => return !self.editing.regions.drawing(),
            // A cut being drawn, a drag aims its next point; else it pans.
            Tool::Split => return !self.editing.splits.cutting(),
            Tool::Select => {}
        }
        let model = |pos: Pos2| {
            plan.to_model(super::to_glam(pos - rect.center()))
                .as_dvec2()
        };
        let touch = ui.input(egui::InputState::any_touches);
        let reach = f64::from(super::tap_tolerance(touch) / plan.scale);
        if response.drag_started() && self.taken.press {
            // A press that closed a menu moves nothing: it pans.
            self.editing.grab = Some(Grab::Pan);
        } else if response.drag_started()
            && let Some(origin) = ui.input(|input| input.pointer.press_origin())
        {
            // The Floor tool grabs the floor's corners alone.
            let grab = if self.editing.tool == Tool::Region(Region::Floor) {
                self.floor_corner(model(origin), reach)
            } else {
                self.grab_at(model(origin), reach)
            };
            if let Some(id) = grab_element(&grab) {
                self.select(Some(id));
            }
            self.editing.grab = Some(grab);
        }
        let cancelled = ui.input(|input| {
            !self.taken.keys && input.key_pressed(egui::Key::Escape)
                || input.multi_touch().is_some()
        });
        if cancelled {
            self.cancel_gesture();
            return true;
        }
        let Some(grab) = self.editing.grab.clone() else {
            return true;
        };
        if matches!(grab, Grab::Pan) {
            if response.drag_stopped() {
                self.editing.grab = None;
            }
            return true;
        }
        if response.dragged()
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.follow(&grab, model(pos), reach);
        }
        if response.drag_stopped() {
            self.end_gesture(ui.ctx());
        }
        false
    }

    /// The selection, if the plan shows it on a visible layer: only then has it handles. A site's object drawn under
    /// the storey shown counts, its handles being the storey's plan's to drag.
    pub(super) fn shown_selection(&self) -> Option<Id> {
        let (id, plans) = (self.selected?, self.plans.as_ref()?);
        let drawn = |drawing: &h3d_core::plan::Drawing| {
            drawing
                .items
                .iter()
                .any(|item| item.element == Some(id) && self.layers.contains(&item.layer))
        };
        let under = self.site_under_storey().is_some_and(|site| {
            site.objects.iter().any(|object| object.id == id)
                && plans.site.as_ref().is_some_and(drawn)
        });
        (drawn(&plans.level) || under).then_some(id)
    }

    /// The site, when the plan shows a storey with the site drawn under it: its objects are the storey's plan's to
    /// select, move and delete too, a tree or the car going on the site whatever the storey shown.
    fn site_under_storey(&self) -> Option<&Level> {
        let opened = self.opened.as_ref()?;
        (self.site_under && opened.level > 0).then_some(&opened.bundle.project.site)
    }

    /// The site's object under `point`, within `reach`, where the plan draws the site under the storey shown, its
    /// objects' layer visible.
    pub(super) fn site_object_at(&self, point: DVec2, reach: f64) -> Option<&Object> {
        let site = self.site_under_storey()?;
        let layers = &self.layers;
        let id = self
            .plans
            .as_ref()?
            .site
            .as_ref()?
            .hit(point, reach, |layer| {
                layer == h3d_core::plan::Layer::Objects && layers.contains(&layer)
            })?;
        site.objects.iter().find(|object| object.id == id)
    }

    /// What a drag starting at `point` grabs among the site's objects drawn under the storey shown: the one under it,
    /// else nothing, and the drag pans.
    fn site_grab(&self, point: DVec2, reach: f64) -> Grab {
        self.site_object_at(point, reach)
            .map_or(Grab::Pan, |object| Grab::Element {
                level: LevelRef::Site,
                object: object.clone(),
                start: point,
            })
    }

    /// The level among those the plan draws that holds `id`, and its reference: the site under the storey shown for
    /// one of the site's objects, else the level shown; `None` when neither holds it.
    pub(super) fn holding_level(&self, id: Id) -> Option<(&Level, LevelRef)> {
        let opened = self.opened.as_ref()?;
        if let Some(site) = self.site_under_storey()
            && site.objects.iter().any(|object| object.id == id)
        {
            return Some((site, LevelRef::Site));
        }
        let shown = opened.shown();
        LevelRef::holding(&opened.bundle.project, id)
            .filter(|_| shown.ids().any(|held| held == id))
            .map(|level| (shown, level))
    }

    /// What a drag starting at `point` grabs: a handle of the selection, else a wall, an opening or an object under
    /// it (on a visible layer); a room's or a slab opening's inside is no handle, and pans.
    fn grab_at(&self, point: DVec2, reach: f64) -> Grab {
        let (Some(opened), Some(plans)) = (&self.opened, &self.plans) else {
            return Grab::Pan;
        };
        let Some(level_ref) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return Grab::Pan;
        };
        let level = opened.shown();
        // The storey's floor slab: its corners are targets too.
        let polygons = floor_polygons(opened);
        // What the grab moves, and what the plan does not draw, are no targets.
        let hidden = self.hidden_out();
        let targets =
            |moving: Vec<Id>| self.targets(opened, &polygons, &[moving, hidden.clone()].concat());
        if let Some(id) = self.shown_selection()
            && let Some((level, level_ref)) = self.holding_level(id)
        {
            let nearest = handles(level, id)
                .into_iter()
                .enumerate()
                .map(|(index, at)| (at.distance(point), index, at))
                .filter(|(distance, ..)| *distance <= reach)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, index, _)) = nearest {
                if let Some(wall) = level.wall(id) {
                    let (end, other) = if index == 0 {
                        (AxisEnd::Start, wall.end)
                    } else {
                        (AxisEnd::End, wall.start)
                    };
                    let moving = carried(level, id, Some(end));
                    return Grab::WallEnd {
                        level: level_ref,
                        wall: id,
                        end,
                        other,
                        targets: targets(moving),
                    };
                }
                if let Some(grab) = turn_grab(level, level_ref, id, point) {
                    return grab;
                }
                let targets = targets(vec![id]);
                if let Some(polygon) = outlined(level, id) {
                    return Grab::Corner {
                        level: level_ref,
                        polygon,
                        index,
                        targets,
                    };
                }
            }
        }
        let layers = &self.layers;
        let Some(id) = plans
            .level
            .hit(point, reach, |layer| layers.contains(&layer))
        else {
            return self.site_grab(point, reach);
        };
        if let Some(wall) = level.wall(id) {
            let at = if wall.start.distance(point) <= wall.end.distance(point) {
                wall.start
            } else {
                wall.end
            };
            return Grab::Wall {
                level: level_ref,
                wall: id,
                at,
                start: point,
                targets: targets(carried(level, id, None)),
            };
        }
        if let Some(opening) = level.openings.iter().find(|o| o.id == id)
            && let (Some(extent), Some(wall)) = (opening.extent(), level.wall(opening.wall))
        {
            return Grab::Opening {
                level: level_ref,
                id,
                start: point,
                first: extent.start.in_metres(),
                direction: wall.direction(),
            };
        }
        if let Some(object) = level.objects.iter().find(|o| o.id == id) {
            return Grab::Element {
                level: level_ref,
                object: object.clone(),
                start: point,
            };
        }
        // A storey's element no drag moves (a room's inside, a roof): a site's object under it, else a pan.
        self.site_grab(point, reach)
    }

    /// The targets of the level shown ([`Targets::of`]), and the walls of the storey below while the plan draws them
    /// (journal/D-009, R13): what a wall drawn or dragged lines up on.
    fn targets(
        &self,
        opened: &crate::project::Opened,
        polygons: &[(Id, &[DVec2])],
        except: &[Id],
    ) -> Targets {
        let targets = Targets::of(opened.shown(), polygons, except);
        match self.storey_under() {
            // The storey below's hidden elements gone from the plan, as set, are no targets either.
            Some(below) if self.editing.below_shown() => {
                let gone = self.settings.hidden_in_plan == crate::settings::HiddenInPlan::Gone;
                let hidden = below.level.hidden_ids().into_iter().filter(|_| gone);
                let except: Vec<Id> = except.iter().copied().chain(hidden).collect();
                targets.and_walls_of(&below.level, &except)
            }
            _ => targets,
        }
    }

    /// The elements the plan does not draw, being hidden and set to be gone from it: nothing to snap to.
    pub(super) fn hidden_out(&self) -> Vec<Id> {
        let gone = self.settings.hidden_in_plan == crate::settings::HiddenInPlan::Gone;
        match &self.opened {
            Some(opened) if gone => opened.shown().hidden_ids().into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// With the Floor tool, what a drag starting at `point` grabs: the storey's floor slab's corner within `reach`,
    /// else nothing, and the drag pans.
    fn floor_corner(&self, point: DVec2, reach: f64) -> Grab {
        let Some(opened) = &self.opened else {
            return Grab::Pan;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return Grab::Pan;
        };
        let storey = opened
            .level
            .checked_sub(1)
            .and_then(|index| opened.bundle.project.storeys.get(index));
        let Some((storey, floor)) =
            storey.and_then(|storey| Some((storey.id, storey.floor.clone()?)))
        else {
            return Grab::Pan;
        };
        let nearest = floor
            .outline
            .points()
            .iter()
            .enumerate()
            .map(|(index, at)| (at.distance(point), index))
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.map_or(Grab::Pan, |(_, index)| Grab::Corner {
            level,
            targets: self.targets(opened, &[], &self.hidden_out()),
            polygon: Movable::Floor(storey, floor),
            index,
        })
    }

    /// Moves what `grab` holds to follow the pointer at `point`, snapped: one step of the drag's edit.
    fn follow(&mut self, grab: &Grab, point: DVec2, reach: f64) {
        let (edit, snapped) = match grab {
            Grab::WallEnd {
                level,
                wall,
                end,
                other,
                targets,
            } => {
                let snapped = targets.snap(point, reach, Some(*other));
                let edit = Edit::MoveWallEnd {
                    level: *level,
                    wall: *wall,
                    end: *end,
                    to: snapped.point,
                };
                (edit, Some(snapped))
            }
            Grab::Wall {
                level,
                wall,
                at,
                start,
                targets,
            } => {
                let snapped = targets.snap(*at + (point - *start), reach, Some(*at));
                let edit = Edit::Move {
                    level: *level,
                    id: *wall,
                    by: snapped.point - *at,
                };
                (edit, Some(snapped))
            }
            Grab::Opening {
                level,
                id,
                start,
                first,
                direction,
            } => {
                let wanted = Length::metres(first + direction.dot(point - *start));
                let slide = self.opened.as_ref().and_then(|opened| {
                    h3d_core::snap::along_wall(opened.shown(), *id, wanted, reach)
                });
                let at = slide.map_or(wanted, |slide| slide.start);
                let edit = Edit::Move {
                    level: *level,
                    id: *id,
                    by: *direction * (at.in_metres() - first),
                };
                (edit, slide.map(|slide| slide.snapped))
            }
            Grab::Element {
                level,
                object,
                start,
            } => (
                self.object_moved(*level, object, point - *start, reach),
                None,
            ),
            Grab::Turn { level, object } => (super::objects::turned(*level, object, point), None),
            Grab::Corner {
                level,
                polygon,
                index,
                targets,
            } => {
                let points = polygon.outline().points();
                let before = points[(index + points.len() - 1) % points.len()];
                let snapped = targets.snap(point, reach, Some(before));
                let edit = polygon.with_corner(*level, *index, snapped.point);
                (edit, Some(snapped))
            }
            Grab::Pan => return,
        };
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Ok(levels) = opened.history.drag(&mut opened.bundle.project, &edit) {
            self.editing.snapped = snapped;
            self.redraw(&levels);
        }
    }

    /// Records the drag under way, if any, as one edit.
    pub(super) fn end_gesture(&mut self, ctx: &egui::Context) {
        self.editing.grab = None;
        self.editing.snapped = None;
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Some(levels) = opened.history.end_drag(&opened.bundle.project) {
            self.changed(ctx, &levels);
        }
    }

    /// Drops the drag under way, if any, the project put back as it was before it.
    fn cancel_gesture(&mut self) {
        self.editing.grab = None;
        self.editing.snapped = None;
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Some(levels) = opened.history.cancel_drag(&mut opened.bundle.project) {
            self.redraw(&levels);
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
        if let Some(id) = self.shown_selection()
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
            for handle in handles(level, id) {
                let square = Rect::from_center_size(to_pos(handle), egui::vec2(9.0, 9.0));
                painter.rect_filled(square, 1.0, Color32::WHITE);
                painter.rect_stroke(
                    square,
                    1.0,
                    Stroke::new(1.5, orange),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let guide = Stroke::new(1.0, Color32::from_rgb(40, 150, 220));
        // The wall being drawn: from the chain's last point to where it would end, its length beside it.
        if let (Some(chain), Some(preview)) = (self.editing.chain, self.editing.preview) {
            let (from, to) = (to_pos(chain.last), to_pos(preview.point));
            painter.line_segment([from, to], Stroke::new(2.0, orange));
            let label = if self.editing.typed.is_empty() {
                format!("{:.2} m", chain.last.distance(preview.point))
            } else {
                format!("{}_ m", self.editing.typed)
            };
            painter.text(
                to + egui::vec2(8.0, -8.0),
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                orange,
            );
        }
        self.paint_regions(
            painter,
            &to_pos,
            self.editing.tool == Tool::Region(Region::Floor),
        );
        self.paint_splits(painter, &to_pos);
        let Some(snapped) = self
            .editing
            .snapped
            .or(self.editing.preview)
            .or(self.editing.regions.preview)
            .or(self.editing.splits.preview)
        else {
            return;
        };
        match snapped.target {
            Target::Point { .. } => {
                painter.circle_stroke(to_pos(snapped.point), 7.0, guide);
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
    }
}

/// The storey shown's floor slab's outline, by the storey's identifier, for snapping to its corners; none on the
/// site or without a slab.
fn floor_polygons(opened: &crate::project::Opened) -> Vec<(Id, &[DVec2])> {
    opened
        .level
        .checked_sub(1)
        .and_then(|index| opened.bundle.project.storeys.get(index))
        .and_then(|storey| Some((storey.id, storey.floor.as_ref()?.outline.points())))
        .into_iter()
        .collect()
}

/// Grabbing the turning handle of the object `id` of `level`, if it is one, unless `point` is on the object itself:
/// zoomed out, the handle's reach covers part of the object, which a drag there moves.
fn turn_grab(level: &Level, level_ref: LevelRef, id: Id, point: DVec2) -> Option<Grab> {
    let object = level.objects.iter().find(|object| object.id == id)?;
    let local =
        DVec2::from_angle(-object.rotation.in_radians()).rotate(point - object.position.truncate());
    let half = object.size.truncate() / 2.0;
    if local.x.abs() <= half.x && local.y.abs() <= half.y {
        return None;
    }
    Some(Grab::Turn {
        level: level_ref,
        object: object.clone(),
    })
}

/// The room or slab opening `id` of `level`, whose corners a drag moves.
fn outlined(level: &Level, id: Id) -> Option<Movable> {
    level
        .rooms
        .iter()
        .find(|room| room.id == id)
        .map(|room| Movable::Room(room.clone()))
        .or_else(|| {
            level
                .slab_openings
                .iter()
                .find(|hole| hole.id == id)
                .map(|hole| Movable::SlabOpening(hole.clone()))
        })
}

/// The element a grab holds, to select it.
fn grab_element(grab: &Grab) -> Option<Id> {
    match grab {
        Grab::WallEnd { wall, .. } | Grab::Wall { wall, .. } => Some(*wall),
        Grab::Opening { id, .. } => Some(*id),
        Grab::Element { object, .. } | Grab::Turn { object, .. } => Some(object.id),
        Grab::Corner { polygon, .. } if !matches!(polygon, Movable::Floor(..)) => {
            Some(polygon.id())
        }
        // A floor's corner selects nothing: its storey is no element of the plan.
        Grab::Corner { .. } | Grab::Pan => None,
    }
}
