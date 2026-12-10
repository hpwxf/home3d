//! Elements copied across levels (lot 9p, journal/D-009): the selection copied to the storey above, below, or any
//! other level, from the Edit menu; a storey's walls drawn from the outer walls of the one below. Each is one edit,
//! after which the level copied into is shown with its copies selected, to be moved or deleted at once.

use std::collections::BTreeSet;

use eframe::egui;
use h3d_core::Id;
use h3d_core::edit::{Edit, LevelRef};

use super::App;

impl App {
    /// The Edit menu's copies across levels: to the storey above or below, to any level, and the storey's walls from
    /// the one below. A copy takes the selection's elements on the level shown (not the site's objects drawn under a
    /// storey).
    pub(super) fn copy_menu(&mut self, ui: &mut egui::Ui) {
        let Some(opened) = &self.opened else {
            return;
        };
        let (shown, names) = (opened.level, opened.level_names());
        let some = !self.copied().is_empty();
        ui.separator();
        let mut to = None;
        if ui
            .add_enabled(
                some && shown + 1 < names.len(),
                egui::Button::new("Copy to the storey above"),
            )
            .clicked()
        {
            to = Some(shown + 1);
        }
        if ui
            .add_enabled(
                some && shown >= 2,
                egui::Button::new("Copy to the storey below"),
            )
            .clicked()
        {
            to = Some(shown - 1);
        }
        ui.add_enabled_ui(some, |ui| {
            ui.menu_button("Copy to the level", |ui| {
                for (index, name) in names.iter().enumerate().filter(|&(i, _)| i != shown) {
                    if ui.button(name).clicked() {
                        to = Some(index);
                    }
                }
            });
        });
        let below = ui
            .add_enabled(
                self.storey_under().is_some(),
                egui::Button::new("Copy the walls of the storey below"),
            )
            .on_hover_text(
                "Its outer walls, without their doors and windows, those drawn here already passed over; \
                 a wall reaching the top of its storey reaches the top of this one",
            )
            .clicked();
        if let Some(to) = to {
            self.copy_to(to, ui.ctx());
        } else if below {
            self.walls_from_below(ui.ctx());
        }
    }

    /// The selection's elements on the level shown, in the order they were selected.
    fn copied(&self) -> Vec<Id> {
        let Some(opened) = &self.opened else {
            return Vec::new();
        };
        let project = &opened.bundle.project;
        let shown = LevelRef::at(project, opened.level);
        self.selection()
            .into_iter()
            .filter(|&id| shown.is_some() && LevelRef::holding(project, id) == shown)
            .collect()
    }

    /// Copies the selection's elements on the level shown to the level `to` (0 the site), as one edit; or says why
    /// not.
    fn copy_to(&mut self, to: usize, ctx: &egui::Context) {
        let ids = self.copied();
        let Some(opened) = &self.opened else {
            return;
        };
        let project = &opened.bundle.project;
        let (Some(from), Some(target)) = (
            LevelRef::at(project, opened.level),
            LevelRef::at(project, to),
        ) else {
            return;
        };
        let edit = Edit::CopyToLevel {
            from,
            ids,
            to: target,
            fresh: project.fresh_id(),
        };
        let name = opened.level_names().swap_remove(to);
        if let Some(count) = self.copied_into(to, &edit, ctx) {
            let elements = if count == 1 { "element" } else { "elements" };
            self.saving.notice = Some(format!("Copied {count} {elements} to {name}"));
        }
    }

    /// Copies the outer walls of the storey below onto the storey shown, as one edit; or says why not.
    fn walls_from_below(&mut self, ctx: &egui::Context) {
        let Some(opened) = &self.opened else {
            return;
        };
        let project = &opened.bundle.project;
        let Some(storey) = opened
            .level
            .checked_sub(1)
            .and_then(|index| project.storeys.get(index))
        else {
            return;
        };
        let edit = Edit::WallsFromBelow {
            storey: storey.id,
            fresh: project.fresh_id(),
        };
        if self.copied_into(opened.level, &edit, ctx).is_some() {
            // The edit's name says how many were copied, and how many passed over, drawn here already.
            let name = self.opened.as_ref().and_then(|o| o.history.undo_name());
            self.saving.notice = name.map(|name| name.replacen("copy", "Copied", 1));
        }
    }

    /// Applies `edit`, which copies into the level `to`: that level then shown, the copies selected; how many there
    /// are, or `None` when the edit is refused, its reason the news.
    fn copied_into(&mut self, to: usize, edit: &Edit, ctx: &egui::Context) -> Option<usize> {
        let opened = self.opened.as_mut()?;
        let held = |opened: &crate::project::Opened| -> Vec<Id> {
            opened
                .bundle
                .project
                .levels()
                .nth(to)
                .map_or_else(Vec::new, |level| level.ids().collect())
        };
        let before: BTreeSet<Id> = held(opened).into_iter().collect();
        match opened.apply(edit) {
            Ok(levels) => {
                let copies: Vec<Id> = held(opened)
                    .into_iter()
                    .filter(|id| !before.contains(id))
                    .collect();
                self.changed(ctx, &levels);
                self.show_level(to);
                self.select(None);
                self.add_to_selection(&copies);
                Some(copies.len())
            }
            Err(error) => {
                self.error = Some(error.to_string());
                None
            }
        }
    }
}
