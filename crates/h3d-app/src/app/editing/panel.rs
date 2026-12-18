//! The edit mode's panel floating over the plan (lot 4r): its header, which turns the mode on or off, and its tools
//! in two groups, cut into lines as wide as the plan allows: Add and Select, then Split and Merge with…; under them the
//! kinds, each the tool adding it after Add, the kind Select narrows to after Select (lot 9y); over what lies beside a
//! plan too narrow or too short for them (lot 9f).

use eframe::egui::{self, Color32, Rect};
use h3d_core::model::FillingKind;
use h3d_l10n::t;

use super::{App, Picking, Tool};
use crate::app::regions::Region;
use crate::app::side::triangle;
use crate::app::splits::Cuttable;
use crate::project::ElementKind;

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

/// How many tools the first row holds: Add, Select, Split, Merge with….
const SELECTING: usize = 4;

/// The names of the first row's tools, in their order, in the thread's language: Add, then Select by the longer name it
/// takes, Select several (the lines laid out for it, they stay put when it changes), then the tools acting on the
/// selection; with `aligning`, Align with below after them, shown when the selection is a wall of a storey with one
/// below (journal/D-009, R13), the Edit menu's Align with the storey below for one wall.
fn selecting(aligning: bool) -> Vec<String> {
    let mut names = vec![
        t!("tool-add"),
        t!("tool-select-several"),
        t!("tool-split"),
        t!("tool-merge"),
    ];
    if aligning {
        names.push(t!("tool-align-with-below"));
    }
    names
}

/// `names` borrowed, as [`lines`] takes them.
fn borrowed(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// The kinds, in their order: each with the tool that adds it, chosen after Add (Object places what the catalogue
/// chooses, lot 5f), its key in the packs' messages (`tool-kind`, `kind-indefinite`), and the kinds of elements Select
/// takes when narrowed to it after Select (lot 9y).
const KINDS: &[(Tool, &str, &[ElementKind])] = &[
    (Tool::Wall, "wall", &[ElementKind::Wall]),
    (
        Tool::Opening(FillingKind::Door),
        "door",
        &[ElementKind::Door],
    ),
    // The Window tool places windows on a roof's slope too.
    (
        Tool::Opening(FillingKind::Window),
        "window",
        &[ElementKind::Window, ElementKind::RoofWindow],
    ),
    (
        Tool::Opening(FillingKind::None),
        "opening",
        &[ElementKind::Opening],
    ),
    (Tool::Region(Region::Room), "room", &[ElementKind::Room]),
    (
        Tool::Region(Region::SlabOpening),
        "slab-opening",
        &[ElementKind::SlabOpening],
    ),
    (
        Tool::Region(Region::Floor),
        "slab",
        &[ElementKind::FloorSlab],
    ),
    (
        Tool::Object,
        "object",
        &[ElementKind::Object, ElementKind::Panel],
    ),
    (Tool::Stair, "stair", &[ElementKind::Stair]),
    (
        Tool::Roof,
        "roof",
        &[ElementKind::Roof, ElementKind::RoofWindow],
    ),
    (Tool::Measure, "measure", &[ElementKind::Dimension]),
    (Tool::Text, "text", &[ElementKind::Text]),
];

/// The kinds of elements Select takes narrowed to the kind `tool` adds, and its key in the packs' messages; `None` for
/// a tool that adds none.
pub(in crate::app) fn narrowed_kinds(tool: Tool) -> Option<(&'static str, &'static [ElementKind])> {
    KINDS
        .iter()
        .find(|(kind, ..)| *kind == tool)
        .map(|&(_, name, kinds)| (name, kinds))
}

/// A kind's name, as its button shows it, in the thread's language; `key` is its key in [`KINDS`].
fn kind_name(key: &str) -> String {
    t!("tool-kind", kind = key)
}

/// The kinds' names, in [`KINDS`]'s order.
fn kind_names() -> Vec<String> {
    KINDS.iter().map(|&(_, key, _)| kind_name(key)).collect()
}

/// The gap between the edit mode's header and its tools beside it (points).
const HEADER_GAP: f32 = 12.0;

/// How far below the plan view's top the edit mode's panel floats, clear of the view's title (points).
const PANEL_TOP: f32 = 24.0;

/// The width of the edit mode's header, its triangle with it (points).
fn header_width(ui: &egui::Ui) -> f32 {
    text_width(ui, &t!("edit-mode"), &egui::TextStyle::Body) + 22.0
}

/// How the edit mode's panel lays its tools out over a plan view `width` points wide.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The panel's width inside its margins: what the plan leaves, and never less than the tools need on their
    /// narrowest lines (points).
    inner: f32,
    /// Whether the header goes over the tools rather than beside them.
    stacked: bool,
    /// The room for the tools' lines (points).
    room: f32,
}

impl Layout {
    /// The panel's layout over a plan `width` points wide.
    fn over(ui: &egui::Ui, width: f32) -> Self {
        let inner = (width - 2.0 * 8.0 - 2.0 * PANEL_MARGIN).max(least_room(ui));
        let stacked = inner < BESIDE_HEADER;
        let room = if stacked {
            inner
        } else {
            inner - header_width(ui) - HEADER_GAP - ui.spacing().item_spacing.x
        };
        Self {
            inner,
            stacked,
            room,
        }
    }

    /// The panel's size unfolded, its margins with it, Align with below among the tools if `aligning` (points).
    fn size(self, ui: &egui::Ui, aligning: bool) -> egui::Vec2 {
        let (kinds, selecting) = (kind_names(), selecting(aligning));
        let rows = lines(ui, &borrowed(&selecting), self.room, 0.0).len()
            + lines(ui, &borrowed(&kinds), self.room, 0.0).len()
            + usize::from(self.stacked);
        #[expect(clippy::cast_precision_loss, reason = "a handful of rows")]
        let rows = rows as f32;
        let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        egui::vec2(self.inner, rows * row) + egui::Vec2::splat(2.0 * PANEL_MARGIN)
    }
}

/// The least room the tools' lines take: the widest name alone on its line, the header (points).
/// Narrower, a name would run past the panel.
fn least_room(ui: &egui::Ui) -> f32 {
    let padding = 2.0 * ui.spacing().button_padding.x;
    let widest = |names: Vec<String>| {
        names
            .iter()
            .map(|name| text_width(ui, name, &egui::TextStyle::Body) + padding)
            .fold(0.0, f32::max)
    };
    let mut first = selecting(true);
    first.push(t!("tool-force-merge"));
    let selecting = widest(first);
    let kinds = widest(kind_names());
    selecting.max(kinds).max(header_width(ui))
}

/// The band along the top of a plan view `width` points wide that the edit mode's panel takes unfolded, its offset
/// from the view's top and a gap under it with it (points): the plan is fitted clear of it, folded or not, so that it
/// never moves for the panel.
pub(in crate::app) fn tools_band(ui: &egui::Ui, width: f32) -> f32 {
    // Align with below left out: a row more for it would push the house under a narrow panel; it comes only with a
    // wall selected, over the plan's top when it wraps.
    PANEL_TOP + Layout::over(ui, width).size(ui, false).y + 8.0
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

/// `names`, as tool buttons, cut into lines `room` points wide at most, the first starting `first` points in, the next
/// ones at the start: the ranges of each line. A name wider than the room has a line of its own.
fn lines(ui: &egui::Ui, names: &[&str], room: f32, first: f32) -> Vec<std::ops::Range<usize>> {
    let spacing = ui.spacing().item_spacing.x;
    let padding = 2.0 * ui.spacing().button_padding.x;
    let mut lines = Vec::new();
    let (mut start, mut used) = (0, first);
    for (index, name) in names.iter().enumerate() {
        let width = text_width(ui, name, &egui::TextStyle::Body) + padding;
        if index > start && used + width > room {
            lines.push(start..index);
            (start, used) = (index, 0.0);
        }
        used += width + spacing;
    }
    lines.push(start..names.len());
    lines
}

impl App {
    /// The edit mode's panel, floating over the plan's top-left corner: its header turns the mode on, unfolding its
    /// tools sideways, or off, folding them (journal/D-010). Where the plan is too narrow or too short for the tools
    /// on their narrowest lines, the panel goes over what lies beside the plan (the side panel past its field column,
    /// the 3D view), within the window, its header where it stays when the tools fold; taller than the views, its tools scroll.
    pub(in crate::app) fn edit_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if self.opened.is_none() {
            return;
        }
        let layout = Layout::over(ui, rect.width());
        let cuttable = self.cuttable();
        let size = layout.size(ui, self.aligning(cuttable));
        // The views and the side panel's room beside them, under the menu bar and over the status bar.
        let views = self
            .view_rects()
            .into_iter()
            .flatten()
            .fold(rect, Rect::union);
        let bounds = Rect::from_min_max(
            egui::pos2(
                // Less the margin taken off below: the panel's edge at the side panel's field column.
                ui.ctx().content_rect().left() + self.side_taken() - 8.0,
                views.top(),
            ),
            views.max,
        )
        .shrink(8.0);
        let mut corner = rect.min + egui::vec2(8.0, PANEL_TOP);
        corner.x = corner.x.min(bounds.right() - size.x).max(bounds.left());
        corner.y = corner.y.min(bounds.bottom() - size.y).max(bounds.top());
        let area = Rect::from_min_max(corner, bounds.max.max(corner));
        // An area of its own over the views, registered as one: where it lies over the 3D view (a short plan), the
        // 3D view's own sense, given after the plan's, must not take the taps on its tools, and the wheel scrolls
        // it; the windows over it paint and take taps alike (lot 9l).
        let scrolled = size.y > bounds.height();
        egui::Area::new(ui.scope_id().with("edit mode's panel"))
            .order(egui::Order::Middle)
            .fixed_pos(corner)
            .constrain(false)
            .show(ui.ctx(), |ui| {
                ui.set_max_size(area.size());
                ui.set_clip_rect(bounds.expand(8.0));
                // The panel takes the taps between its tools: none reaches the plan under it.
                ui.scope_builder(
                    egui::UiBuilder::new().sense(egui::Sense::click_and_drag()),
                    |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            if !scrolled {
                                self.panel_contents(ui, layout, cuttable);
                                return;
                            }
                            egui::ScrollArea::vertical()
                                .max_height(bounds.height() - 2.0 * PANEL_MARGIN)
                                .show(ui, |ui| self.panel_contents(ui, layout, cuttable));
                        });
                    },
                );
            });
    }

    /// The panel's header and, the mode on, its tools: under the header in a narrow plan, beside it otherwise.
    fn panel_contents(&mut self, ui: &mut egui::Ui, layout: Layout, cuttable: Option<Cuttable>) {
        if layout.stacked {
            // Narrow, the header over the tools, their lines as wide as the panel.
            column(ui, |ui| {
                self.edit_header(ui);
                if self.editing.on {
                    self.tool_rows(ui, cuttable, layout.room);
                }
            });
            return;
        }
        row(ui, |ui| {
            self.edit_header(ui);
            if self.editing.on {
                // A separator in a row would run down the whole view, and the panel with it.
                ui.add_space(HEADER_GAP);
                column(ui, |ui| self.tool_rows(ui, cuttable, layout.room));
            }
        });
    }

    /// The panel's header, "Edit mode", its triangle pointing the way the tools open: right while folded, back left
    /// while unfolded. A tap turns the mode on or off.
    fn edit_header(&mut self, ui: &mut egui::Ui) {
        let on = self.editing.on;
        let header = t!("edit-mode");
        let galley = ui.painter().layout_no_wrap(
            header.clone(),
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
                &header,
            )
        });
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(on));
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact(&response);
            let centre = rect.left_center() + egui::vec2(8.0, 0.0);
            triangle(ui.painter(), centre, !on, visuals.fg_stroke.color);
            let text = rect.left_center() + egui::vec2(18.0, -galley.size().y / 2.0);
            ui.painter().galley(text, galley, visuals.text_color());
        }
        if response.clicked() {
            self.set_edit_mode(!on, ui.ctx());
        }
    }

    /// Turns the edit mode on or off: from its header, or off as the roof plan shows (lot 11k).
    pub(in crate::app) fn set_edit_mode(&mut self, on: bool, ctx: &egui::Context) {
        self.editing.on = on;
        // Selecting several and a kind are the edit mode's: left, it goes back to one at a time, of any kind.
        self.editing.picking = Picking::One;
        self.editing.widen();
        self.end_gesture(ctx);
        self.editing.forget_gesture();
    }

    /// The edit mode's tools: Add and Select, then Split and Merge with…, greyed until the selection is one they act
    /// on; under them, the kinds. Each group fills lines `room` points wide at most, a name never cut.
    fn tool_rows(&mut self, ui: &mut egui::Ui, cuttable: Option<Cuttable>, room: f32) {
        // Select's name says when it selects several.
        let select = if self.editing.several() {
            t!("tool-select-several")
        } else {
            t!("tool-select")
        };
        let selecting_tools = [
            (Tool::Add, t!("tool-add"), true),
            (Tool::Select, select, true),
            (Tool::Split, t!("tool-split"), cuttable.is_some()),
            (Tool::Merge, t!("tool-merge"), cuttable.is_some()),
        ];
        // Shown only when it applies (`tools_band` leaves it out).
        let names = selecting(self.aligning(cuttable));
        for line in lines(ui, &borrowed(&names), room, 0.0) {
            row(ui, |ui| {
                for (tool, name, enabled) in &selecting_tools[line.start..line.end.min(SELECTING)] {
                    let (tool, enabled) = (*tool, *enabled);
                    // A merge of walls waiting to be confirmed: Merge with… asks to be tapped again, in the warning's
                    // colour.
                    if tool == Tool::Merge && self.editing.splits.forcing.is_some() {
                        // Dark on the warning's colour: readable, whatever the theme's selection.
                        let text =
                            egui::RichText::new(t!("tool-force-merge")).color(Color32::BLACK);
                        let button = egui::Button::new(text)
                            .fill(ui.visuals().warn_fg_color)
                            .wrap_mode(egui::TextWrapMode::Extend);
                        if ui.add(button).clicked() {
                            self.force_merge(ui.ctx());
                        }
                        continue;
                    }
                    if tool == Tool::Add {
                        self.add_button(ui);
                        continue;
                    }
                    let response = self.tool_button(ui, tool, name, enabled);
                    if tool == Tool::Select {
                        response.on_hover_text(t!("tool-select-hint"));
                    } else {
                        response.on_disabled_hover_text(t!("tool-split-merge-disabled"));
                    }
                }
                if line.contains(&SELECTING) {
                    let button = egui::Button::new(t!("tool-align-with-below"))
                        .wrap_mode(egui::TextWrapMode::Extend);
                    let response = ui
                        .add(button)
                        .on_hover_text(t!("tool-align-with-below-hint"));
                    if response.clicked() {
                        self.align_wall_with_below(ui.ctx());
                    }
                }
            });
        }
        let names = kind_names();
        for line in lines(ui, &borrowed(&names), room, 0.0) {
            row(ui, |ui| {
                for (index, &(tool, ..)) in KINDS.iter().enumerate().take(line.end).skip(line.start)
                {
                    self.kind_button(ui, tool, &names[index]);
                }
            });
        }
    }

    /// Add: chosen, it is the tool of the kind Select was narrowed to, else waits for a kind, whose tool it then is;
    /// chosen while a kind's tool is, so that the kinds say what a tap on them does (lot 9y).
    fn add_button(&mut self, ui: &mut egui::Ui) {
        let response = ui
            .add(
                egui::Button::selectable(self.editing.adding(), t!("tool-add"))
                    .wrap_mode(egui::TextWrapMode::Extend),
            )
            .on_hover_text(t!("tool-add-hint"));
        if response.clicked() && !self.editing.adding() {
            self.editing.picking = Picking::One;
            let tool = self.editing.kind().unwrap_or(Tool::Add);
            self.editing.choose(tool);
            // The Object tool places what the catalogue chooses.
            if tool == Tool::Object {
                self.catalogue.open = true;
            }
            self.error = None;
        }
    }

    /// A kind's button: after Add, chosen when its tool is, which a tap chooses; after Select, Split or Merge with…,
    /// chosen when Select is narrowed to it, which a tap does, or undoes (lot 9y).
    fn kind_button(&mut self, ui: &mut egui::Ui, tool: Tool, name: &str) {
        let adding = self.editing.adding();
        let chosen = if adding {
            self.editing.tool == tool
        } else {
            self.editing.narrowed() == Some(tool)
        };
        let response = ui.add(
            // A name kept whole: wrapped, a narrow panel would spell it letter by letter.
            egui::Button::selectable(chosen, name).wrap_mode(egui::TextWrapMode::Extend),
        );
        if !response.clicked() {
            return;
        }
        if adding {
            self.editing.picking = Picking::One;
            self.editing.choose(tool);
            // The Object tool places what the catalogue chooses.
            if tool == Tool::Object {
                self.catalogue.open = true;
            }
        } else {
            self.editing.narrow((!chosen).then_some(tool));
            // What the selection holds of other kinds stays: the narrowing is for the next taps.
        }
        // A refusal was the last tool's: the news is stale.
        self.error = None;
    }

    /// Whether Align with below shows: a wall selected on a storey with one below.
    fn aligning(&self, cuttable: Option<Cuttable>) -> bool {
        cuttable == Some(Cuttable::Wall) && self.storey_under().is_some()
    }

    /// A tool's button: chosen when tapped, if `enabled`.
    fn tool_button(
        &mut self,
        ui: &mut egui::Ui,
        tool: Tool,
        name: &str,
        enabled: bool,
    ) -> egui::Response {
        // Select as wide as Select several: its name growing moves no tool beside it.
        let least = if tool == Tool::Select {
            text_width(ui, &t!("tool-select-several"), &egui::TextStyle::Body)
                + 2.0 * ui.spacing().button_padding.x
        } else {
            0.0
        };
        let response = ui.add_enabled(
            enabled,
            // A name kept whole: wrapped, a narrow panel would spell it letter by letter.
            egui::Button::selectable(self.editing.tool == tool, name)
                .wrap_mode(egui::TextWrapMode::Extend)
                .min_size(egui::vec2(least, 0.0)),
        );
        if response.clicked() {
            // Select tapped again, chosen already, selects several, or one again; any tool chosen, one.
            self.editing.picking = if tool == Tool::Select && self.editing.tool == Tool::Select {
                self.editing.picking.toggled()
            } else {
                Picking::One
            };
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
    pub(in crate::app) fn keep_tool_fitting(&mut self) {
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
}
