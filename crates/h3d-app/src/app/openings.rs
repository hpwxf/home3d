//! Doors, windows and empty openings edited (lot 4h): placed on a wall by a tap, their width, height and sill typed,
//! duplicated beside themselves; dragged along their wall onto their neighbours, in `editing/select.rs`. Each is kept
//! within its wall's free stretches (`h3d_core::snap::free_spans`): an opening there cuts into no other wall.

use eframe::egui;
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::{FillingKind, Level, Opening, OpeningExtent, Wall};
use h3d_core::plan::Layer;
use h3d_core::snap::{free_spans, within_free_span};
use h3d_core::units::Length;

use super::{App, length_fields};

impl App {
    /// A tap at `point` with the Door, Window or Opening tool: an opening of `kind` on the wall under it, shown, at its
    /// default size, its middle as near where tapped as the wall's free stretches allow; selected once placed. Where
    /// it cannot go, a message says why.
    pub(super) fn place_opening(
        &mut self,
        kind: FillingKind,
        point: DVec2,
        reach: f64,
        ctx: &egui::Context,
    ) {
        let Some(opened) = &self.opened else {
            return;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let shown = opened.shown();
        let wall = self
            .layers
            .contains(&Layer::Walls)
            .then(|| wall_under(shown, point, reach))
            .flatten();
        let Some((wall, along)) = wall else {
            self.error = Some("tap on a wall to place it there".to_owned());
            return;
        };
        if shown.hidden_ids().contains(&wall.id) {
            self.error = Some("this wall is hidden: show it first".to_owned());
            return;
        }
        let mut opening = Opening::new(
            opened.bundle.project.fresh_id(),
            &wall,
            kind,
            Length::metres(along),
        );
        let Some(extent) = opening.extent() else {
            return;
        };
        let Some(start) = within_free_span(shown, wall.id, extent.width, extent.start) else {
            self.error = Some(format!("no room for a {} on this wall", kind_name(kind)));
            return;
        };
        opening.position = opening.position + (start - extent.start);
        if shown.openings.iter().any(|other| opening.overlaps(other)) {
            self.error = Some("it would overlap another opening of this wall".to_owned());
            return;
        }
        self.put_new(level, opening, ctx);
    }

    /// The selected opening's width, height and sill, typed or dragged (metres): a width keeps its middle where its
    /// wall's free stretch allows, a height its sill, a sill its height; each an edit, a drag one edit. A door's or
    /// window's mesh follows (journal/D-005, R10). And Duplicate.
    pub(super) fn opening_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some((level, holding, opening)) = holding(project, id) else {
            return;
        };
        let Some(extent) = opening.extent() else {
            return;
        };
        let height = extent.head - extent.sill;
        let names = ["Width (m)", "Height (m)", "Sill (m)"];
        let values = [extent.width, height, extent.sill].map(Length::in_metres);
        if let Some(touched) = length_fields(ui, ("opening values", id), &names, &values, 0.0) {
            let value = Length::metres(touched.value);
            let changed = match touched.index {
                0 => {
                    let middle = Length::metres(
                        extent.start.in_metres() + (extent.width - value).in_metres() / 2.0,
                    );
                    OpeningExtent {
                        start: within_free_span(holding, opening.wall, value, middle)
                            .unwrap_or(middle),
                        width: value,
                        ..extent
                    }
                }
                1 => OpeningExtent {
                    head: extent.sill + value,
                    ..extent
                },
                _ => OpeningExtent {
                    sill: value,
                    head: value + height,
                    ..extent
                },
            };
            match opening.reshaped(changed) {
                Some(reshaped) => {
                    let edit = Edit::Put {
                        level,
                        element: Element::Opening(reshaped),
                    };
                    self.field_edit(ui.ctx(), &edit, touched);
                }
                None => self.error = Some("an opening needs a width and a height".to_owned()),
            }
        }
        if ui.button("Duplicate").clicked() {
            self.duplicate(id, ui.ctx());
        }
    }

    /// A copy of the opening `id` beside it on its wall, with its mesh and its leaves, selected once placed; or why
    /// not. An object's copy beside it ([`App::duplicate_object`]); nothing for another element.
    pub(super) fn duplicate(&mut self, id: Id, ctx: &egui::Context) {
        if self.duplicate_object(id, ctx) {
            return;
        }
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some((level, holding, opening)) = holding(project, id) else {
            return;
        };
        let spans = free_spans(holding, opening.wall);
        match opening.beside(project.fresh_id(), &spans, &holding.openings) {
            Some(copy) => self.put_new(level, copy, ctx),
            None => self.error = Some("no room for a copy beside it on its wall".to_owned()),
        }
    }

    /// Puts the new `opening` in `level`, then selects it; or says why the edit was refused.
    fn put_new(&mut self, level: LevelRef, opening: Opening, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let id = opening.id;
        match opened.apply(&Edit::Put {
            level,
            element: Element::Opening(opening),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(id));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }
}

/// The opening `id` of `project`, with its level, named and held.
fn holding(project: &h3d_core::model::Project, id: Id) -> Option<(LevelRef, &Level, Opening)> {
    let level = LevelRef::holding(project, id)?;
    let held = project
        .levels()
        .find(|level| level.openings.iter().any(|opening| opening.id == id))?;
    let opening = held
        .openings
        .iter()
        .find(|opening| opening.id == id)?
        .clone();
    Some((level, held, opening))
}

/// What the user calls an opening of `kind`.
fn kind_name(kind: FillingKind) -> &'static str {
    match kind {
        FillingKind::Door => "door",
        FillingKind::Window => "window",
        FillingKind::None => "opening",
    }
}

/// The wall of `level` under `point`, and how far along its axis from its start: the nearest whose body, widened by
/// `reach` (metres), holds the point between its ends.
pub(super) fn wall_under(level: &Level, point: DVec2, reach: f64) -> Option<(Wall, f64)> {
    level
        .walls
        .iter()
        .filter_map(|wall| {
            let along = (point - wall.start).dot(wall.direction());
            let off = (point - wall.start - wall.direction() * along).length();
            let inside = (0.0..=wall.length().in_metres()).contains(&along)
                && off <= wall.thickness.in_metres() / 2.0 + reach;
            inside.then_some((off, wall, along))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, wall, along)| (wall.clone(), along))
}
