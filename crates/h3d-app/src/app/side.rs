//! The side panel (journal/D-010): the project's state in a header of a fixed height, the tool's settings, the
//! selection's fields and actions in places that do not depend on what the element says of itself, within a column
//! the edit mode's panel never covers; folded to a strip by its triangle, at the user's tap (lot 9f).

use eframe::egui::{self, Color32, Pos2, Sense, Stroke};
use h3d_core::Id;
use h3d_core::edit::LevelRef;
use h3d_core::model::{FillingKind, LeafKind};

use super::{App, Hidden};

/// The side panel's width, unfolded (points).
const SIDE_WIDTH: f32 = 240.0;

/// The side panel's width folded: its fold's triangle alone, with the panel's margins (points).
const SIDE_FOLDED: f32 = 34.0;

/// How far from the side panel's left edge its fields and actions reach (points): the edit mode's panel, moved over
/// the side panel beside a plan too narrow for it, stays right of them. A Wall tool's or a wall's field, its name
/// before it, ends there; rows of several choices go on to the next line rather than past it.
pub(super) const FIELD_COLUMN: f32 = 172.0;

/// The side panel shown whole, or folded to its triangle.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// Shown whole.
    #[default]
    Unfolded,
    /// Its triangle alone, its room left to the views.
    Folded,
}

impl App {
    /// The side panel's width as it is shown, folded or not (points).
    pub(super) fn side_width(&self) -> f32 {
        if self.side == Side::Folded {
            SIDE_FOLDED
        } else {
            SIDE_WIDTH
        }
    }

    /// How far from the window's left edge the side panel leaves the edit mode's panel free to go (points): past its
    /// field column unfolded, past its strip folded.
    pub(super) fn side_taken(&self) -> f32 {
        if self.side == Side::Folded {
            SIDE_FOLDED
        } else {
            FIELD_COLUMN
        }
    }

    /// The side panel: the project's state, the tool's settings, the selection (journal/D-010); folded, its triangle
    /// alone.
    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui) {
        if self.side == Side::Folded {
            if fold_button(ui, true).clicked() {
                self.side = Side::Unfolded;
            }
            return;
        }
        self.project_panel(ui);
        egui::ScrollArea::vertical().show(ui, |ui| {
            // An id of its own, explicit: a message added in the project panel above must not move its fields from
            // under the finger (a field's id otherwise follows the widgets before it, `push_id`'s too).
            ui.scope_builder(
                egui::UiBuilder::new().scope_id(egui::Id::unique("selection panel")),
                |ui| {
                    self.tool_panel(ui);
                    self.selection_panel(ui);
                },
            );
        });
    }

    /// The project's state at the top of the side panel, beside its fold: its name, whether it is kept or saved and
    /// when; without one, how to open one. With a project, three lines whatever they say, each cut short where long
    /// (read whole on a tap, [`cut_short`]), so that the fields under it stay where they are as the state changes. The news (a
    /// report, a refusal) is the status bar's.
    fn project_panel(&mut self, ui: &mut egui::Ui) {
        let Some(opened) = &self.opened else {
            if fold_button(ui, false).clicked() {
                self.side = Side::Folded;
            }
            ui.label(
                "No project yet: open a .h3d or a Live Home 3D .lhzd from File, or drop one here.",
            );
            return;
        };
        let name = opened.bundle.project.name.clone();
        let spacing = ui.spacing().item_spacing.y;
        let line = ui.spacing().interact_size.y;
        let heading = line.max(ui.text_style_height(&egui::TextStyle::Heading));
        let height = heading + 2.0 * (line + spacing);
        ui.scope(|ui| {
            ui.set_min_height(height);
            ui.set_max_height(height);
            ui.horizontal(|ui| {
                ui.set_min_height(heading);
                if fold_button(ui, false).clicked() {
                    self.side = Side::Folded;
                }
                cut_short(ui, egui::RichText::new(name).heading());
            });
            self.saving_status(ui);
        });
    }

    /// The selection: its kind and id, its actions on a row of their own, the same for every kind, then its fields,
    /// each kind's in the same places whatever the element (journal/D-010); what it says of itself last, its lines as
    /// many as it has to say. Rows within the field column ([`FIELD_COLUMN`]).
    fn selection_panel(&mut self, ui: &mut egui::Ui) {
        if self.several_selected() {
            self.several_panel(ui);
            return;
        }
        let (Some(opened), Some(id)) = (&mut self.opened, self.selected) else {
            return;
        };
        let Some((title, lines)) = opened.describe(id) else {
            return;
        };
        ui.separator();
        ui.heading(title);
        ui.add(egui::Label::new(format!("Id: {}", id.short())).selectable(true));
        // The actions, their places the same whatever the element: the one that changes with it last.
        in_column(ui, |ui| {
            if ui.button("Delete").clicked() {
                self.delete(ui.ctx());
            }
            // A browser lets a page write the clipboard only over HTTPS or on localhost.
            if ui.button("Copy id").clicked() {
                self.platform.copy_text(&id.short(), ui.ctx());
            }
            match self.hidden_state(id) {
                Hidden::Shown => {
                    if ui.button("Hide").clicked() {
                        self.set_hidden(id, true, ui.ctx());
                    }
                }
                Hidden::Marked => {
                    if ui.button("Show").clicked() {
                        self.set_hidden(id, false, ui.ctx());
                    }
                }
                Hidden::WithHost => {
                    ui.add_enabled(false, egui::Button::new("Hidden with its host"));
                }
                Hidden::Never => {
                    ui.add_enabled(false, egui::Button::new("Hide"))
                        .on_disabled_hover_text("The floor slab: no element to hide");
                }
            }
        });
        self.layer_row(ui, &[id]);
        self.wall_values(ui, id);
        self.opening_values(ui, id);
        self.object_values(ui, id);
        self.underlay_values(ui, id);
        self.annotation_values(ui, id);
        self.leaf_values(ui, id);
        self.room_values(ui, id);
        self.roof_values(ui, id);
        self.stair_values(ui, id);
        self.slab_values(ui, id);
        for line in lines {
            ui.label(line);
        }
    }

    /// Several elements selected (journal/D-009, R18): their count and their kinds, then the actions' row
    /// in its places, Delete removing them all as one edit; Copy id and Hide greyed, one element's.
    fn several_panel(&mut self, ui: &mut egui::Ui) {
        let Some(opened) = &self.opened else {
            return;
        };
        let selection = self.selection();
        // Over every level, in the selection's order: a site's object drawn under the storey, an element tapped in 3D
        // upstairs.
        let all = opened.all_elements();
        let mut kinds: Vec<(&str, usize)> = Vec::new();
        for id in &selection {
            let Some(element) = all.iter().find(|element| element.id == *id) else {
                continue;
            };
            let name = element.kind.name();
            match kinds.iter_mut().find(|(kind, _)| *kind == name) {
                Some((_, count)) => *count += 1,
                None => kinds.push((name, 1)),
            }
        }
        ui.separator();
        ui.heading(format!("{} elements", selection.len()));
        let kinds: Vec<String> = kinds
            .iter()
            .map(|(kind, count)| format!("{count} × {kind}"))
            .collect();
        ui.add(egui::Label::new(kinds.join(", ")).truncate());
        in_column(ui, |ui| {
            if ui.button("Delete").clicked() {
                self.delete(ui.ctx());
            }
            ui.add_enabled(false, egui::Button::new("Copy id"))
                .on_disabled_hover_text("One element's: select it alone");
            ui.add_enabled(false, egui::Button::new("Hide"))
                .on_disabled_hover_text("One element's: select it alone");
        });
        self.layer_row(ui, &selection);
    }

    /// A door's or window's leaves, set by hand: their hinges, the face they open to, their count, sliding or a
    /// door's sectional leaf, and which hanging its imported mesh shows; each an edit (journal/D-009). One row each,
    /// whatever the leaves: a flip or a count that does not apply greyed where it is, the count on rows of their own
    /// and sliding and sectional on one under them, within the field column.
    fn leaf_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        // A door's or window's leaves, read from LH3D's symbol where it shows them (journal/D-005, R2): corrected by
        // hand, as an edit (journal/D-009).
        if let Some(opening) = opened.door_or_window(id) {
            let mut opening = opening.clone();
            let filling = &mut opening.filling;
            let before = (
                filling.leaf,
                filling.leaves,
                filling.sliding,
                filling.mesh_hanging,
                filling.leaf_kind,
            );
            // A sectional leaf has no hinges, count nor sliding; it runs up to the face it opens to (journal/D-005,
            // R16).
            let sectional = filling.leaf_kind == LeafKind::Sectional;
            in_column(ui, |ui| {
                // Two leaves hang from both jambs, and sliding ones have no hinges: nothing to flip.
                let hinged = filling.leaves != 2 && !filling.sliding && !sectional;
                if ui
                    .add_enabled(hinged, egui::Button::new("Flip hinges"))
                    .on_disabled_hover_text(if sectional {
                        "A sectional leaf has no hinges"
                    } else if filling.sliding {
                        "Sliding leaves have no hinges"
                    } else {
                        "Two leaves hang from both jambs"
                    })
                    .clicked()
                {
                    filling.leaf.flip_hinges();
                }
                if ui
                    .add_enabled(
                        !filling.sliding || sectional,
                        egui::Button::new("Flip side"),
                    )
                    .on_disabled_hover_text("Sliding leaves open to neither face")
                    .clicked()
                {
                    filling.leaf.flip_side();
                }
            });
            in_column(ui, |ui| {
                ui.add_enabled_ui(!sectional, |ui| {
                    for count in 1..=h3d_core::model::MAX_LEAVES {
                        let label = if count == 1 {
                            "1 leaf".to_owned()
                        } else {
                            format!("{count} leaves")
                        };
                        ui.radio_value(&mut filling.leaves, count, label)
                            .on_disabled_hover_text("A sectional leaf is one");
                    }
                });
            });
            in_column(ui, |ui| sliding_or_sectional(ui, filling));
            // An imported mesh whose hanging the import could not read is drawn as it is; once told that it shows
            // the hanging set, flips mirror it (journal/D-005, R13). Last of the rows: it comes and goes.
            if filling.mesh_hanging.is_none()
                && !filling.sliding
                && !sectional
                && matches!(filling.asset, Some(h3d_core::model::AssetRef::Bundle(_)))
                && ui
                    .button("The 3D shows this hanging")
                    .on_hover_text(
                        "Say that the mesh in 3D hangs as set here, so that flips turn it too",
                    )
                    .clicked()
            {
                filling.mesh_hanging = Some(filling.leaf);
            }
            // A count of leaves, a sliding or a sectional leaf its mesh does not show: ours to build (journal/D-011).
            if (filling.leaves, filling.sliding, filling.leaf_kind)
                != (before.1, before.2, before.4)
                && matches!(filling.asset, Some(h3d_core::model::AssetRef::Bundle(_)))
            {
                filling.make_ours();
            }
            let after = (
                filling.leaf,
                filling.leaves,
                filling.sliding,
                filling.mesh_hanging,
                filling.leaf_kind,
            );
            if after != before {
                match opened.put_opening(opening) {
                    Ok(levels) => self.changed(ui.ctx(), &levels),
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
    }
}

/// A door's or window's leaves sliding, or a door's one sectional leaf (journal/D-005, R16), side by side:
/// Sliding greyed for a sectional leaf, Sectional for a window.
fn sliding_or_sectional(ui: &mut egui::Ui, filling: &mut h3d_core::model::Filling) {
    let sectional = filling.leaf_kind == LeafKind::Sectional;
    ui.add_enabled(
        !sectional,
        egui::Checkbox::new(&mut filling.sliding, "Sliding"),
    )
    .on_disabled_hover_text("A sectional leaf runs up, not along");
    let mut chosen = sectional;
    if ui
        .add_enabled(
            filling.kind == FillingKind::Door,
            egui::Checkbox::new(&mut chosen, "Sectional"),
        )
        .on_hover_text("A garage door of horizontal sections, running up under the ceiling")
        .on_disabled_hover_text("Only a door has a sectional leaf")
        .changed()
    {
        filling.leaf_kind = if chosen {
            LeafKind::Sectional
        } else {
            LeafKind::Rigid
        };
    }
}

/// Lays `add` out left to right within the side panel's field column ([`FIELD_COLUMN`]), going on to the next line
/// where it is full.
pub(super) fn in_column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let width = (ui.ctx().content_rect().left() + FIELD_COLUMN - ui.cursor().left()).max(0.0);
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
        add,
    );
}

/// `text` on one line, cut short where long: read whole on hover, and on a tap, which a finger can give where it
/// cannot hover (the iPad), in a popup under it until the next tap.
pub(super) fn cut_short(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    let text = text.into();
    let response = ui.add(
        egui::Label::new(text.clone())
            .truncate()
            .sense(Sense::click()),
    );
    egui::Popup::from_toggle_button_response(&response).show(|ui| {
        ui.set_max_width(response.rect.width().max(200.0));
        ui.add(egui::Label::new(text).wrap());
    });
}

/// The side panel's fold, a triangle pointing the way it goes: left to fold the panel, right to unfold it. Named
/// "Side panel" for accessibility, a disclosure triangle with its expanded state, as the edit mode's header is.
fn fold_button(ui: &mut egui::Ui, folded: bool) -> egui::Response {
    let size = egui::Vec2::splat(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::DisclosureTriangle,
            ui.is_enabled(),
            "Side panel",
        )
    });
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(!folded));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() {
            ui.painter()
                .rect_filled(rect.expand(1.0), 2.0, visuals.weak_bg_fill);
        }
        triangle(ui.painter(), rect.center(), folded, visuals.fg_stroke.color);
    }
    response.on_hover_text(if folded {
        "Show the side panel"
    } else {
        "Fold the side panel, leaving its room to the views"
    })
}

/// A disclosure triangle about `centre`, 6 points across and 10 high, pointing right if `right`, else left.
pub(super) fn triangle(painter: &egui::Painter, centre: Pos2, right: bool, colour: Color32) {
    let (tip, back) = if right { (3.0, -3.0) } else { (-3.0, 3.0) };
    painter.add(egui::Shape::convex_polygon(
        vec![
            centre + egui::vec2(back, -5.0),
            centre + egui::vec2(tip, 0.0),
            centre + egui::vec2(back, 5.0),
        ],
        colour,
        Stroke::NONE,
    ));
}

impl App {
    /// The selection's layer (journal/D-new-layers), the same row for every kind: chosen in a list, the elements
    /// `ids` put on it as one edit; "Several" when they are on different ones; greyed for what is on no layer (a
    /// storey's floor slab).
    fn layer_row(&mut self, ui: &mut egui::Ui, ids: &[Id]) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let elements: Vec<(LevelRef, Id)> = ids
            .iter()
            .filter_map(|&id| Some((LevelRef::holding(project, id)?, id)))
            .collect();
        let on: Vec<Option<Id>> = elements
            .iter()
            .map(|&(level, id)| {
                let level = project.levels().nth(opened.index_of(level)?)?;
                project.layer_of(level, id)
            })
            .collect();
        let current = match on.first() {
            Some(first) if on.iter().all(|layer| layer == first) => *first,
            _ => None,
        };
        let shown = match (current, elements.is_empty()) {
            (_, true) => String::new(),
            (Some(layer), false) => project
                .layers
                .iter()
                .find(|l| l.id == layer)
                .map_or_else(String::new, |l| l.name.clone()),
            (None, false) => "Several".to_owned(),
        };
        let layers = project.layers.clone();
        let mut chosen = current;
        in_column(ui, |ui| {
            ui.add_enabled_ui(!elements.is_empty(), |ui| {
                egui::Grid::new("selection's layer").show(ui, |ui| {
                    let label = ui.label("Layer");
                    egui::ComboBox::from_id_salt("selection's layer")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for layer in &layers {
                                ui.selectable_value(&mut chosen, Some(layer.id), &layer.name);
                            }
                        })
                        .response
                        .labelled_by(label.id);
                    ui.end_row();
                });
            });
        });
        if let Some(layer) = chosen.filter(|&layer| Some(layer) != current) {
            let Some(opened) = &mut self.opened else {
                return;
            };
            match opened.apply(&h3d_core::edit::Edit::SetLayer { elements, layer }) {
                Ok(levels) => {
                    self.changed(ui.ctx(), &levels);
                    self.forget_hidden_selection();
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
    }
}
