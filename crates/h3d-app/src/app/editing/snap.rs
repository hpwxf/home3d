//! What the edit mode's tools snap to: the level's points and lines, the storey below's walls (journal/D-009).

use glam::DVec2;
use h3d_core::Id;
use h3d_core::snap::{Snapped, Target, Targets};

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
    pub(in crate::app) fn hidden_out(&self) -> Vec<Id> {
        let gone = self.settings.hidden_in_plan == crate::settings::HiddenInPlan::Gone;
        match &self.opened {
            Some(opened) if gone => opened.shown().hidden_ids().into_iter().collect(),
            _ => Vec::new(),
        }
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
