//! What each view shows besides the level shown (lot 9y, journal/D-010): in the plan, other levels drawn faded; in
//! 3D, the levels drawn. Each view follows the level shown until the user taps one of its eyes in the Storeys
//! window, which makes the choice theirs, kept as levels change, until Follow the level shown. The project's layers
//! each shown or hidden in either view by their eyes (journal/D-013), for the session.

use std::collections::HashSet;

use h3d_core::Id;
use h3d_core::edit::LevelRef;
use h3d_core::model::Project;

/// A view whose levels the eyes choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    /// The plan: the level shown, the others faded.
    Plan,
    /// The 3D view, orbiting: walking, it draws every level (journal/D-008).
    ThreeD,
}

impl View {
    /// Its key in the packs' messages, as an eye's name says it: "Ground floor in plan".
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::ThreeD => "three-d",
        }
    }
}

/// The levels each view draws: the user's choice, or `None` while it follows the level shown. Kept by reference, so
/// that a storey added or removed leaves the choice of the others as it was.
#[derive(Debug, Default)]
pub(super) struct Shown {
    plan: Option<HashSet<LevelRef>>,
    three_d: Option<HashSet<LevelRef>>,
    /// The layers hidden in plan, then in 3D.
    layers_hidden: [HashSet<Id>; 2],
}

impl Shown {
    fn choice(&self, view: View) -> Option<&HashSet<LevelRef>> {
        match view {
            View::Plan => self.plan.as_ref(),
            View::ThreeD => self.three_d.as_ref(),
        }
    }

    /// The levels `view` draws while `level` is shown, as indices into `project`'s levels, upwards: the level shown
    /// always among them.
    pub(super) fn levels(&self, view: View, project: &Project, level: usize) -> Vec<usize> {
        let count = project.storeys.len() + 1;
        match self.choice(view) {
            None => following(view, level, count),
            Some(chosen) => (0..count)
                .filter(|&index| {
                    index == level
                        || LevelRef::at(project, index).is_some_and(|at| chosen.contains(&at))
                })
                .collect(),
        }
    }

    /// Whether `view` draws the level `index` while `level` is shown.
    pub(super) fn draws(&self, view: View, project: &Project, level: usize, index: usize) -> bool {
        self.levels(view, project, level).contains(&index)
    }

    /// The level `index` shown in `view` or no longer, `level` being shown: the levels it followed until then made
    /// the user's choice, in plan but the one shown. The level shown stays.
    pub(super) fn toggle(&mut self, view: View, project: &Project, level: usize, index: usize) {
        if index == level {
            return;
        }
        // In 3D, the house as the user sees it is what they keep; in plan, the level shown is drawn for being shown,
        // not as a faint guide: another shown, it goes unless chosen.
        let drawn: HashSet<LevelRef> = self
            .levels(view, project, level)
            .into_iter()
            .filter(|&at| view == View::ThreeD || at != level)
            .filter_map(|at| LevelRef::at(project, at))
            .collect();
        let chosen = match view {
            View::Plan => &mut self.plan,
            View::ThreeD => &mut self.three_d,
        };
        let chosen = chosen.get_or_insert(drawn);
        if let Some(at) = LevelRef::at(project, index)
            && !chosen.remove(&at)
        {
            chosen.insert(at);
        }
    }

    /// Both views following the level shown again; the layers' eyes as they were.
    pub(super) fn follow(&mut self) {
        self.plan = None;
        self.three_d = None;
    }

    /// Whether both views follow the level shown.
    pub(super) fn following(&self) -> bool {
        self.plan.is_none() && self.three_d.is_none()
    }

    /// The layers `view` hides.
    pub(super) fn layers_hidden(&self, view: View) -> &HashSet<Id> {
        &self.layers_hidden[usize::from(view == View::ThreeD)]
    }

    /// The layer `layer` shown again in both views: removed, its identifier may come back with a new layer.
    pub(super) fn forget_layer(&mut self, layer: Id) {
        for hidden in &mut self.layers_hidden {
            hidden.remove(&layer);
        }
    }

    /// The layer `layer` hidden in `view`, or shown again.
    pub(super) fn toggle_layer(&mut self, view: View, layer: Id) {
        let hidden = &mut self.layers_hidden[usize::from(view == View::ThreeD)];
        if !hidden.remove(&layer) {
            hidden.insert(layer);
        }
    }
}

/// The elements of `level` a view leaves out for their layer, among the layers `hidden` (journal/D-013): those
/// on one, with what goes with them, as a hidden mark takes them (a wall's openings, a roof's windows).
pub(super) fn on_hidden_layers(
    project: &Project,
    level: &h3d_core::model::Level,
    hidden: &HashSet<Id>,
) -> HashSet<Id> {
    if hidden.is_empty() {
        return HashSet::new();
    }
    let mut out: HashSet<Id> = level
        .ids()
        .filter(|&id| {
            project
                .layer_of(level, id)
                .is_some_and(|on| hidden.contains(&on))
        })
        .collect();
    let walls: Vec<Id> = level
        .openings
        .iter()
        .filter(|opening| out.contains(&opening.wall))
        .map(|opening| opening.id)
        .collect();
    out.extend(walls);
    let windows: Vec<Id> = level
        .roofs
        .iter()
        .filter(|roof| out.contains(&roof.id))
        .flat_map(|roof| {
            let imported = roof.windows.iter().map(|window| window.id);
            imported.chain(roof.slope_windows().map(|window| window.id))
        })
        .collect();
    out.extend(windows);
    out
}

/// `level` without the elements `off` names (journal/D-013), for the plan to draw: their walls neither in the
/// walls' merged outline nor joined to the others. What a roof holds (its windows) stays with it.
pub(super) fn without(level: &h3d_core::model::Level, off: &HashSet<Id>) -> h3d_core::model::Level {
    let mut kept = level.clone();
    let keep = |id: &Id| !off.contains(id);
    kept.walls.retain(|e| keep(&e.id));
    kept.openings.retain(|e| keep(&e.id));
    kept.rooms.retain(|e| keep(&e.id));
    kept.slab_openings.retain(|e| keep(&e.id));
    kept.roofs.retain(|e| keep(&e.id));
    kept.measurements.retain(|e| keep(&e.id));
    kept.underlays.retain(|e| keep(&e.id));
    kept.objects.retain(|e| keep(&e.id));
    kept.panels.retain(|e| keep(&e.id));
    kept.stairs.retain(|e| keep(&e.id));
    kept.texts.retain(|e| keep(&e.id));
    let held: HashSet<Id> = kept.ids().collect();
    kept.hidden.retain(|id| held.contains(id));
    kept.layer_of.retain(|id, _| held.contains(id));
    kept
}

/// What `view` draws while it follows the level `level` of `count`: in plan, the site under a storey and the storey
/// below, faded, as before the eyes; in 3D, the site and the storeys up to the one shown, every level from the site,
/// the house seen whole from it.
fn following(view: View, level: usize, count: usize) -> Vec<usize> {
    match view {
        View::Plan => match level {
            0 => vec![0],
            1 => vec![0, 1],
            _ => vec![0, level - 1, level],
        },
        View::ThreeD if level == 0 => (0..count).collect(),
        View::ThreeD => (0..=level.min(count - 1)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Shown, View};

    #[test]
    fn the_views_follow_the_level_shown_until_an_eye_is_tapped() {
        let house = h3d_core::sample::house();
        let mut shown = Shown::default();
        // Followed: the site and the storey below in plan, the storeys up to the one shown in 3D.
        assert_eq!(shown.levels(View::Plan, &house, 2), [0, 1, 2]);
        assert_eq!(shown.levels(View::Plan, &house, 0), [0]);
        assert_eq!(shown.levels(View::ThreeD, &house, 1), [0, 1]);
        assert_eq!(shown.levels(View::ThreeD, &house, 0), [0, 1, 2]);
        // The ground floor hidden in 3D from the first floor: the rest kept as it was, the first floor too.
        shown.toggle(View::ThreeD, &house, 2, 1);
        assert_eq!(shown.levels(View::ThreeD, &house, 2), [0, 2]);
        assert_eq!(shown.levels(View::ThreeD, &house, 1), [0, 1, 2]);
        assert!(!shown.following());
        // The level shown cannot be hidden; the plan still follows.
        shown.toggle(View::ThreeD, &house, 1, 1);
        assert_eq!(shown.levels(View::ThreeD, &house, 1), [0, 1, 2]);
        // In plan, the level shown when the choice is made is no faint guide once another is shown.
        shown.toggle(View::Plan, &house, 2, 1);
        assert_eq!(shown.levels(View::Plan, &house, 2), [0, 2]);
        assert_eq!(shown.levels(View::Plan, &house, 1), [0, 1]);
        shown.follow();
        assert!(shown.following());
        assert_eq!(shown.levels(View::ThreeD, &house, 2), [0, 1, 2]);
    }

    #[test]
    fn a_storey_removed_leaves_the_choice_of_the_others() {
        let mut house = h3d_core::sample::house();
        let mut shown = Shown::default();
        // From the ground floor, the first floor shown in plan; the ground floor then removed.
        shown.toggle(View::Plan, &house, 1, 2);
        assert_eq!(shown.levels(View::Plan, &house, 1), [0, 1, 2]);
        house.storeys.remove(0);
        assert_eq!(shown.levels(View::Plan, &house, 1), [0, 1]);
        shown.toggle(View::Plan, &house, 1, 0);
        assert_eq!(shown.levels(View::Plan, &house, 1), [1]);
    }
}
