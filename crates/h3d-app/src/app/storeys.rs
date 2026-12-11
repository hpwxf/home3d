//! The Storeys window (lot 9i, journal/D-010, R8), opened from View (lot 9y): the storey shown renamed, raised or
//! lowered, made taller or shorter, a storey added above or under it, or it removed, each an edit of the storeys
//! themselves, the history keeping the whole project for it (journal/D-009, R22); then every level listed from the
//! top, the site last, one tapped shown, each with its eyes in plan and in 3D, following the level shown until one is
//! tapped, its underlays under it, each with its eye (its hidden mark) and selected by its name (lot 9z); Import
//! underlay… for the level shown. Under them, the project's layers (lot 9za, journal/D-013): each with its
//! eyes, one chosen for what is added, renamed, added and removed.

use crate::app::typing::TypedFields as _;
use eframe::egui;
use h3d_core::edit::{Edit, LevelRef};
use h3d_core::model::{Level, Storey};
use h3d_core::units::Length;
use h3d_l10n::t;

use super::eye::eye;
use super::shown::View;
use super::{App, Touched};
use h3d_core::Id;

/// What the window keeps between frames: the name being typed, for the storey it names.
#[derive(Debug, Default)]
pub(super) struct State {
    /// The storey whose name is typed, and the text so far: applied on Enter or when the field is left.
    name: Option<(Id, String)>,
    /// The layer whose name is typed, and the text so far, as the storey's (lot 9za).
    layer_name: Option<(Id, String)>,
}

/// What an underlay's row asks for (lot 9z).
#[derive(Debug, Clone, Copy)]
enum UnderlayAsk {
    /// Its hidden mark set, or taken off.
    Hide(Id, bool),
    /// Its level shown, it selected.
    Select(Id),
}

/// The underlays of `level`, under its row, in line with its name: each its eye, its hidden mark, and its name, tapped
/// to select it (`selection` highlighted). What a row asks, if anything.
fn underlay_rows(ui: &mut egui::Ui, level: &Level, selection: &[Id]) -> Option<UnderlayAsk> {
    let mut asked = None;
    for underlay in &level.underlays {
        // LH3D's underlays may come without a name: named by their identifier then, as the Elements list does.
        let name = if underlay.name.is_empty() {
            t!("storeys-underlay-unnamed", id = underlay.id.short())
        } else {
            underlay.name.clone()
        };
        ui.horizontal(|ui| {
            // Under the level's name, past its two eyes.
            ui.add_space(2.0 * (super::eye::EYE.x + ui.spacing().item_spacing.x));
            let shown = !level.hidden.contains(&underlay.id);
            if eye(
                ui,
                shown,
                true,
                &t!("storeys-underlay-shown", name = name.as_str()),
            )
            .on_hover_text(t!("storeys-underlay-hint"))
            .clicked()
            {
                asked = Some(UnderlayAsk::Hide(underlay.id, shown));
            }
            let selected = selection.contains(&underlay.id);
            if ui.selectable_label(selected, &name).clicked() {
                asked = Some(UnderlayAsk::Select(underlay.id));
            }
        });
    }
    asked
}

/// Where a storey is added, beside the one shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beside {
    Above,
    Under,
}

impl App {
    /// The window's content: the storey shown set, a storey added beside it or it removed, then the levels to choose
    /// from with their eyes: under the fields and buttons, so that a storey more or less in the list moves none of them
    /// (as the side panel's, lot 9f).
    pub(super) fn storeys_ui(&mut self, ui: &mut egui::Ui) {
        let Some(opened) = &self.opened else { return };
        let names = opened.level_names();
        let shown = opened.level;
        let count = opened.bundle.project.storeys.len();
        let storey = shown
            .checked_sub(1)
            .and_then(|index| opened.bundle.project.storeys.get(index))
            .cloned();
        if let Some(storey) = storey {
            self.storey_name(ui, &storey);
            self.storey_values(ui, &storey);
            ui.horizontal_wrapped(|ui| {
                if ui.button(t!("storeys-add-above")).clicked() {
                    self.add_storey(&storey, Beside::Above, ui.ctx());
                }
                if ui.button(t!("storeys-add-under")).clicked() {
                    self.add_storey(&storey, Beside::Under, ui.ctx());
                }
            });
            // The last storey stays: a project keeps one (lot 9i).
            if ui
                .add_enabled(count > 1, egui::Button::new(t!("storeys-remove")))
                .on_hover_text(t!("storeys-remove-hint"))
                .clicked()
            {
                self.storey_edit(&Edit::RemoveStorey { storey: storey.id }, ui.ctx());
            }
        } else {
            ui.label(t!("storeys-site-shown"));
        }
        ui.separator();
        self.levels_ui(ui, &names, shown);
        ui.separator();
        self.project_layers_ui(ui);
    }

    /// The project's layers (journal/D-013), each with its eyes in plan and in 3D, under the levels' and in
    /// line with them; its name tapped choosing it, what is added going on it. Then the layer chosen's name, typed;
    /// Add a layer, and Remove this layer, greyed for the last one.
    fn project_layers_ui(&mut self, ui: &mut egui::Ui) {
        let Some(opened) = &self.opened else { return };
        let layers = opened.bundle.project.layers.clone();
        let chosen = opened.layer_chosen();
        let (mut toggled, mut picked) = (None, None);
        ui.label(t!("storeys-layers"));
        for layer in &layers {
            ui.horizontal(|ui| {
                for view in [View::Plan, View::ThreeD] {
                    let on = !self.shown.layers_hidden(view).contains(&layer.id);
                    let name = t!(
                        "storeys-layer-in",
                        layer = layer.name.as_str(),
                        view = view.key()
                    );
                    if eye(ui, on, true, &name)
                        .on_hover_text(t!("storeys-show-or-hide", name = name.as_str()))
                        .clicked()
                    {
                        toggled = Some((view, layer.id));
                    }
                }
                if ui
                    .selectable_label(chosen == Some(layer.id), &layer.name)
                    .on_hover_text(t!("storeys-layer-chosen-hint"))
                    .clicked()
                {
                    picked = Some(layer.id);
                }
            });
        }
        if let Some(layer) = layers.iter().find(|layer| Some(layer.id) == chosen) {
            self.layer_name(ui, layer);
        }
        let add = ui.button(t!("storeys-add-layer")).clicked();
        let remove = ui
            .add_enabled(
                layers.len() > 1,
                egui::Button::new(t!("storeys-remove-layer")),
            )
            .on_hover_text(t!("storeys-remove-layer-hint"))
            .on_disabled_hover_text(t!("storeys-one-layer"))
            .clicked();
        if let Some((view, layer)) = toggled {
            self.shown.toggle_layer(view, layer);
            self.forget_hidden_selection();
            self.forget_unseen();
        }
        if let (Some(layer), Some(opened)) = (picked, &mut self.opened) {
            opened.layer = Some(layer);
        }
        if add {
            self.add_layer(ui.ctx());
        }
        if remove && let Some(layer) = chosen {
            if self.storey_edit(&Edit::RemoveLayer { layer }, ui.ctx()) {
                self.shown.forget_layer(layer);
            }
            if let Some(opened) = &mut self.opened {
                opened.layer = None;
            }
        }
    }

    /// The layer's name, typed, applied as an edit on Enter or when the field is left, as a storey's.
    fn layer_name(&mut self, ui: &mut egui::Ui, layer: &h3d_core::model::Layer) {
        let mut text = match &self.storeys.layer_name {
            Some((id, text)) if *id == layer.id => text.clone(),
            _ => layer.name.clone(),
        };
        let response = ui
            .horizontal(|ui| {
                let label = ui.label(t!("storeys-layer-name"));
                ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0))
                    .labelled_by(label.id)
            })
            .inner;
        if response.lost_focus() {
            self.storeys.layer_name = None;
            if text.trim().is_empty() {
                self.error = Some(t!("storeys-layer-needs-name"));
            } else if text != layer.name {
                let edit = Edit::RenameLayer {
                    layer: layer.id,
                    name: text,
                };
                self.storey_edit(&edit, ui.ctx());
            }
        } else if response.has_focus() {
            self.storeys.layer_name = Some((layer.id, text));
        }
    }

    /// Adds a layer after the others, named `Layer N` as no layer is, and chooses it.
    fn add_layer(&mut self, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let count = project.layers.len();
        let name = (count + 1..=2 * count + 1)
            .map(|n| t!("storeys-new-layer", number = n))
            .find(|name| project.layers.iter().all(|other| &other.name != name))
            .expect("among more names than layers, one is free");
        let layer = h3d_core::model::Layer {
            id: project.fresh_id(),
            name,
        };
        let id = layer.id;
        if self.storey_edit(&Edit::AddLayer { layer }, ctx)
            && let Some(opened) = &mut self.opened
        {
            opened.layer = Some(id);
        }
    }

    /// The levels from the top down, as the building reads, the site last, under a row naming the eyes' columns (2D,
    /// 3D): each with its eye in plan and in 3D (the level shown's on and greyed), its name tapped to show it; then
    /// Follow the level shown, greyed while both views follow it.
    fn levels_ui(&mut self, ui: &mut egui::Ui, names: &[String], shown: usize) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let (mut chosen, mut toggled, mut underlay) = (None, None, None);
        let selection = self.selection();
        // Each column of eyes named over it, as the user asked: the plan, 2D, then the 3D view.
        ui.horizontal(|ui| {
            // l10n: as is, the views' short names.
            for column in ["2D", "3D"] {
                ui.add_sized(
                    super::eye::EYE,
                    egui::Label::new(egui::RichText::new(column).small().weak()),
                );
            }
        });
        for index in (0..names.len()).rev() {
            ui.horizontal(|ui| {
                for view in [View::Plan, View::ThreeD] {
                    let on = self.shown.draws(view, project, shown, index);
                    let name = t!(
                        "storeys-level-in",
                        level = names[index].as_str(),
                        view = view.key()
                    );
                    if eye(ui, on, index != shown, &name)
                        .on_hover_text(t!("storeys-show-or-hide", name = name.as_str()))
                        .clicked()
                    {
                        toggled = Some((view, index));
                    }
                }
                if ui.selectable_label(index == shown, &names[index]).clicked() {
                    chosen = Some(index);
                }
            });
            if let Some(level) = project.levels().nth(index)
                && let Some(asked) = underlay_rows(ui, level, &selection)
            {
                underlay = Some((index, asked));
            }
        }
        let follow = ui
            .add_enabled(
                !self.shown.following(),
                egui::Button::new(t!("storeys-follow")),
            )
            .on_hover_text(t!("storeys-follow-hint"))
            .clicked();
        // An underlay of the level shown, imported here as from the Level menu (lot 9z).
        if ui.button(t!("level-import-underlay")).clicked() {
            self.import_underlay(ui.ctx());
        }
        if let Some((view, index)) = toggled
            && let Some(opened) = &self.opened
        {
            self.shown
                .toggle(view, &opened.bundle.project, opened.level, index);
            self.forget_hidden_selection();
            self.forget_unseen();
        }
        if follow {
            self.shown.follow();
            self.forget_hidden_selection();
            self.forget_unseen();
        }
        if let Some(index) = chosen {
            self.show_level(index);
        }
        match underlay {
            Some((_, UnderlayAsk::Hide(id, hide))) => self.set_hidden(id, hide, ui.ctx()),
            Some((index, UnderlayAsk::Select(id))) => {
                self.show_level(index);
                self.select(Some(id));
            }
            None => {}
        }
    }

    /// Forgets what was picked in 3D on a level neither the level shown nor drawn in 3D any more, or on a layer hidden
    /// in 3D: Delete would remove what no view shows (the reviews of 9y and 9za).
    fn forget_unseen(&mut self) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let drawn = self.shown_levels();
        let layers = self.shown.layers_hidden(View::ThreeD);
        let gone: Vec<Id> = self
            .picked_in_3d
            .iter()
            .copied()
            .filter(|&id| {
                let Some(index) = LevelRef::holding(project, id)
                    .or_else(|| opened.floor_slab(id).map(|_| LevelRef::Storey(id)))
                    .and_then(|level| opened.index_of(level))
                else {
                    return false;
                };
                // Its level no longer drawn, or its layer hidden in 3D (journal/D-013).
                let level_gone = index != opened.level && !drawn.contains(&index);
                level_gone
                    || project.levels().nth(index).is_some_and(|level| {
                        super::shown::on_hidden_layers(project, level, layers).contains(&id)
                    })
            })
            .collect();
        self.keep_selected(|id| !gone.contains(&id));
    }

    /// The storey's name, typed, applied as an edit on Enter or when the field is left.
    fn storey_name(&mut self, ui: &mut egui::Ui, storey: &Storey) {
        let mut text = match &self.storeys.name {
            Some((id, text)) if *id == storey.id => text.clone(),
            _ => storey.name.clone(),
        };
        let response = ui
            .horizontal(|ui| {
                let label = ui.label(t!("storeys-storey-name"));
                ui.add_typed(egui::TextEdit::singleline(&mut text).desired_width(140.0))
                    .labelled_by(label.id)
            })
            .inner;
        if response.lost_focus() {
            self.storeys.name = None;
            if text.trim().is_empty() {
                // A storey without a name would be a blank line in the Level menu.
                self.error = Some(t!("storeys-storey-needs-name"));
            } else if text != storey.name {
                let edit = Edit::SetStorey {
                    storey: storey.id,
                    name: text,
                    elevation: storey.elevation,
                    height: storey.height,
                };
                self.storey_edit(&edit, ui.ctx());
            }
        } else if response.has_focus() {
            self.storeys.name = Some((storey.id, text));
        }
    }

    /// The storey's elevation and height, typed or dragged (metres): each an edit, a drag one edit; the storeys above
    /// follow.
    fn storey_values(&mut self, ui: &mut egui::Ui, storey: &Storey) {
        let mut touched = None;
        egui::Grid::new(("storey values", storey.id)).show(ui, |ui| {
            let fields = [
                (t!("storeys-elevation"), storey.elevation, -100.0),
                (t!("storeys-height"), storey.height, 0.01),
            ];
            for (index, (name, shown, least)) in fields.into_iter().enumerate() {
                let label = ui.label(name);
                let shown = shown.in_metres();
                let mut value = shown;
                let response = ui
                    .push_id(("storey value", storey.id, index), |ui| {
                        ui.add_typed(
                            crate::app::typing::number(&mut value)
                                .speed(0.005)
                                .range(least..=100.0)
                                .clamp_existing_to_range(false)
                                .update_while_editing(false)
                                .max_decimals(3),
                        )
                    })
                    .inner
                    .labelled_by(label.id);
                if (value - shown).abs() > 1e-9 || response.drag_stopped() {
                    touched = Some(Touched {
                        index,
                        value,
                        dragging: response.dragged(),
                        stopped: response.drag_stopped(),
                    });
                }
                ui.end_row();
            }
        });
        let Some(touched) = touched else { return };
        let metres = Length::metres(touched.value);
        let (elevation, height) = if touched.index == 0 {
            (metres, storey.height)
        } else {
            (storey.elevation, metres)
        };
        let edit = Edit::SetStorey {
            storey: storey.id,
            name: storey.name.clone(),
            elevation,
            height,
        };
        self.field_edit(ui.ctx(), &edit, touched);
    }

    /// Adds an empty storey above `storey`, or under it, as high as it, and shows it: above, its floor on `storey`'s
    /// top, the storeys above moved up; under, on the top of the storey below it, `storey` and those above moved up, or
    /// under the lowest, nothing moved.
    fn add_storey(&mut self, storey: &Storey, beside: Beside, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let below = project
            .storeys
            .iter()
            .take_while(|other| other.id != storey.id)
            .last();
        let elevation = match (beside, below) {
            (Beside::Above, _) => storey.elevation + storey.height,
            (Beside::Under, Some(below)) => below.elevation + below.height,
            (Beside::Under, None) => storey.elevation - storey.height,
        };
        // Its technical name by its rank from the ground (R+2), numbered where a storey is called so already, by its
        // name or, without one, by its rank.
        let base = crate::project::rank_name(project, elevation);
        let called = opened.level_names();
        let name = std::iter::once(base.clone())
            .chain((2..=called.len() + 2).map(|n| format!("{base} ({n})")))
            .find(|name| !called.contains(name))
            .expect("among more names than levels, one is free");
        let new = Storey {
            id: project.fresh_id(),
            name,
            elevation,
            height: storey.height,
            floor: None,
            level: Level::default(),
        };
        let id = new.id;
        let edit = Edit::AddStorey {
            storey: Box::new(new),
        };
        if self.storey_edit(&edit, ctx)
            && let Some(index) = self
                .opened
                .as_ref()
                .and_then(|opened| opened.index_of(LevelRef::Storey(id)))
        {
            self.show_level(index);
            // Its floor slab is drawn with the Slab tool: until then, the storey below is open in 3D.
            self.saving.notice = Some(t!("storeys-added"));
        }
    }

    /// Applies an edit of the storeys; whether it applied, else why not is the news.
    fn storey_edit(&mut self, edit: &Edit, ctx: &egui::Context) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        match opened.apply(edit) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }
}
