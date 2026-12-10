//! What the edit mode's tools snap to: the level's points and lines, the storey below's walls (journal/D-009); a
//! direction forced; what was snapped to, said and named in the plan (lot 9n).

use eframe::egui::{self, Color32, Pos2};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::snap::{Constraint, LineKind, PointKind, Snapped, Target, Targets};

use super::App;

impl App {
    /// The pointer's point snapped to the level's points and lines (the storey's floor's corners included), else by
    /// steps from `from`, the point drawn last.
    pub(in crate::app) fn snap_from(
        &self,
        point: DVec2,
        reach: f64,
        from: Option<DVec2>,
    ) -> Snapped {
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

    /// The pointer's point drawn from `from` put on the line `constraint` allows through it, then snapped along that
    /// line to the targets [`App::snap_from`] takes ([`Targets::snap_forced`]).
    pub(in crate::app) fn snap_forced(
        &self,
        point: DVec2,
        reach: f64,
        from: DVec2,
        constraint: Constraint,
    ) -> Snapped {
        let Some(opened) = &self.opened else {
            return Snapped {
                point,
                target: Target::Free,
            };
        };
        let polygons = floor_polygons(opened);
        self.targets(opened, &polygons, &self.hidden_out())
            .snap_forced(point, reach, from, constraint)
    }

    /// What `target` is, in words for the status bar ("a wall's face") and in one for the plan ("face"), and whether it
    /// is the storey below's; `None` for nothing within reach (journal/D-009, R24).
    pub(in crate::app) fn target_words(
        &self,
        target: &Target,
    ) -> Option<(&'static str, &'static str, bool)> {
        let (said, named, element) = match *target {
            Target::Point { element, kind, .. } => {
                let (said, named) = match kind {
                    PointKind::End => ("a wall's end", "end"),
                    PointKind::Corner => ("a corner", "corner"),
                    PointKind::Side => ("an opening's side", "side"),
                };
                (said, named, Some(element))
            }
            Target::Line { element, kind, .. } => {
                let (said, named) = match kind {
                    LineKind::Axis => ("a wall's axis", "axis"),
                    LineKind::Face => ("a wall's face", "face"),
                };
                (said, named, Some(element))
            }
            // Squared, the step is along the right angle, by the centimetre.
            Target::Step { .. }
                if self.editing.tool() == super::Tool::Wall
                    && self.editing.wall_choices.squared =>
            {
                ("a right angle, by the centimetre", "square", None)
            }
            Target::Step { .. } => ("a step of 15° and 1 cm", "step", None),
            Target::Free => return None,
        };
        let below = element.is_some_and(|id| {
            self.below_shown()
                && self
                    .storey_under()
                    .is_some_and(|storey| storey.level.ids().any(|held| held == id))
        });
        Some((said, named, below))
    }

    /// The name of what a point snapped to, beside it at `pos` on screen, "below" after it for the storey below's.
    pub(super) fn paint_target_name(&self, painter: &egui::Painter, pos: Pos2, target: &Target) {
        let Some((_, named, below)) = self.target_words(target) else {
            return;
        };
        let text = if below {
            format!("{named} below")
        } else {
            named.to_owned()
        };
        painter.text(
            pos + egui::vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::proportional(11.0),
            Color32::from_rgb(40, 150, 220),
        );
    }

    /// The targets of the level shown ([`Targets::of`]), and the walls of the storey below while the plan draws them
    /// (journal/D-009, R13): what a wall drawn or dragged lines up on.
    pub(super) fn targets(
        &self,
        opened: &crate::project::Opened,
        polygons: &[(Id, &[DVec2])],
        except: &[Id],
    ) -> Targets {
        let targets = Targets::of(opened.shown(), polygons, except);
        match self.storey_under() {
            // The storey below's hidden elements gone from the plan, as set, are no targets either.
            Some(below) if self.below_shown() => {
                let gone = self.settings.hidden_in_plan == crate::settings::HiddenInPlan::Gone;
                let hidden = below.level.hidden_ids().into_iter().filter(|_| gone);
                // Nor what is on a layer hidden in plan (journal/D-new-layers).
                let layers = self.shown.layers_hidden(crate::app::shown::View::Plan);
                let off = crate::app::shown::on_hidden_layers(
                    &opened.bundle.project,
                    &below.level,
                    layers,
                );
                let except: Vec<Id> = except.iter().copied().chain(hidden).chain(off).collect();
                targets.and_walls_of(&below.level, &except)
            }
            _ => targets,
        }
    }

    /// The elements the plan does not draw, being hidden and set to be gone from it, or on a layer hidden in plan
    /// (journal/D-new-layers): nothing to snap to.
    pub(in crate::app) fn hidden_out(&self) -> Vec<Id> {
        let gone = self.settings.hidden_in_plan == crate::settings::HiddenInPlan::Gone;
        let Some(opened) = &self.opened else {
            return Vec::new();
        };
        let level = opened.shown();
        let layers = self.shown.layers_hidden(crate::app::shown::View::Plan);
        let mut out: Vec<Id> =
            crate::app::shown::on_hidden_layers(&opened.bundle.project, level, layers)
                .into_iter()
                .collect();
        if gone {
            out.extend(level.hidden_ids());
        }
        out
    }
}

/// The storey shown's floor slab's outline, by the storey's identifier, for snapping to its corners; none on the
/// site or without a slab.
pub(super) fn floor_polygons(opened: &crate::project::Opened) -> Vec<(Id, &[DVec2])> {
    opened
        .level
        .checked_sub(1)
        .and_then(|index| opened.bundle.project.storeys.get(index))
        .and_then(|storey| Some((storey.id, storey.floor.as_ref()?.outline.points())))
        .into_iter()
        .collect()
}
