//! What each view shows besides the level shown (lot 9y, journal/D-010): in the plan, other levels drawn faded; in
//! 3D, the levels drawn. Each view follows the level shown until the user taps one of its eyes in the Storeys
//! window, which makes the choice theirs, kept as levels change, until Follow the level shown.

use std::collections::HashSet;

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
    /// Its name in an eye's: "Ground floor in plan".
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::ThreeD => "3D",
        }
    }
}

/// The levels each view draws: the user's choice, or `None` while it follows the level shown. Kept by reference, so
/// that a storey added or removed leaves the choice of the others as it was.
#[derive(Debug, Default)]
pub(super) struct Shown {
    plan: Option<HashSet<LevelRef>>,
    three_d: Option<HashSet<LevelRef>>,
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

    /// Both views following the level shown again.
    pub(super) fn follow(&mut self) {
        *self = Self::default();
    }

    /// Whether both views follow the level shown.
    pub(super) fn following(&self) -> bool {
        self.plan.is_none() && self.three_d.is_none()
    }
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
