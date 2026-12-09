//! The Storeys window (lot 9i, journal/D-010, R-new-storeys): the project's storeys listed from the top, one chosen to
//! show; the storey shown renamed, raised or lowered, made taller or shorter, a storey added above or under it, or it
//! removed. Each is an edit of the storeys themselves, the history keeping the whole project for it (journal/D-009,
//! R-new-whole).

use eframe::egui;
use h3d_core::edit::{Edit, LevelRef};
use h3d_core::model::{Level, Storey};
use h3d_core::units::Length;

use super::{App, Touched};
use h3d_core::Id;

/// What the window keeps between frames: the name being typed, for the storey it names.
#[derive(Debug, Default)]
pub(super) struct State {
    /// The storey whose name is typed, and the text so far: applied on Enter or when the field is left.
    name: Option<(Id, String)>,
}

/// Where a storey is added, beside the one shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beside {
    Above,
    Under,
}

impl App {
    /// The window's content: the storey shown set, a storey added beside it or it removed, then the storeys to
    /// choose from, under the fields and buttons so that a storey more or less in the list moves none of them (as the
    /// side panel's, lot 9f).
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
                if ui.button("Add a storey above").clicked() {
                    self.add_storey(&storey, Beside::Above, ui.ctx());
                }
                if ui.button("Add a storey under").clicked() {
                    self.add_storey(&storey, Beside::Under, ui.ctx());
                }
            });
            // The last storey stays: a project keeps one (lot 9i).
            if ui
                .add_enabled(count > 1, egui::Button::new("Remove this storey"))
                .on_hover_text(
                    "With all it holds; the storeys above come down. Undo brings it back.",
                )
                .clicked()
            {
                self.storey_edit(&Edit::RemoveStorey { storey: storey.id }, ui.ctx());
            }
        } else {
            ui.label("The site is shown: choose a storey to set it.");
        }
        ui.separator();
        let mut chosen = None;
        // From the top down, as the building reads.
        for index in (1..names.len()).rev() {
            if ui.selectable_label(index == shown, &names[index]).clicked() {
                chosen = Some(index);
            }
        }
        if let Some(index) = chosen {
            self.show_level(index);
        }
    }

    /// The storey's name, typed, applied as an edit on Enter or when the field is left.
    fn storey_name(&mut self, ui: &mut egui::Ui, storey: &Storey) {
        let mut text = match &self.storeys.name {
            Some((id, text)) if *id == storey.id => text.clone(),
            _ => storey.name.clone(),
        };
        let response = ui
            .horizontal(|ui| {
                let label = ui.label("Storey name");
                ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0))
                    .labelled_by(label.id)
            })
            .inner;
        if response.lost_focus() {
            self.storeys.name = None;
            if text.trim().is_empty() {
                // A storey without a name would be a blank line in the Level menu.
                self.error = Some("A storey needs a name: it keeps its own".to_owned());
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
                ("Storey elevation (m)", storey.elevation, -100.0),
                ("Storey height (m)", storey.height, 0.01),
            ];
            for (index, (name, shown, least)) in fields.into_iter().enumerate() {
                let label = ui.label(name);
                let shown = shown.in_metres();
                let mut value = shown;
                let response = ui
                    .push_id(("storey value", storey.id, index), |ui| {
                        ui.add(
                            egui::DragValue::new(&mut value)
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
        // A name no storey has: after a removal, `Storey 4` may be taken while there are three.
        let count = project.storeys.len();
        let name = (count + 1..=2 * count + 1)
            .map(|n| format!("Storey {n}"))
            .find(|name| project.storeys.iter().all(|other| &other.name != name))
            .expect("among more names than storeys, one is free");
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
            // Its floor slab is drawn with the Floor tool: until then, the storey below is open in 3D.
            self.saving.notice = Some(
                "Storey added, with no floor slab yet: draw one with the edit mode's Floor tool"
                    .to_owned(),
            );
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
