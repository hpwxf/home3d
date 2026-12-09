//! A project's storeys edited (lot 9i, journal/D-009, R-new-whole): added, removed, renamed, raised or lowered, made
//! taller or shorter, the storeys above following so that the stack stays as it was built. These edits change the
//! project's list of storeys, which no level's snapshot holds: the history keeps every storey for them.

use super::{Edit, EditError};
use crate::id::Id;
use crate::model::{Project, Storey};
use crate::units::Length;

/// How near a storey's top must lie to the next storey's floor for the two to be stacked, the lower one's height
/// following the upper one's floor (metres): a millimetre, LH3D's heights and elevations written to it.
const STACKED: f64 = 0.001;

/// Changes the project's storeys as `edit` says, an edit of the storeys themselves ([`Edit::whole`]).
pub(super) fn change(project: &mut Project, edit: &Edit) -> Result<String, EditError> {
    match edit {
        Edit::AddStorey { storey } => Ok(add(project, (**storey).clone())),
        Edit::RemoveStorey { storey } => remove(project, *storey),
        Edit::SetStorey {
            storey,
            name,
            elevation,
            height,
        } => set(project, *storey, name, *elevation, *height),
        _ => unreachable!("only an edit of the storeys themselves comes here"),
    }
}

/// Inserts `storey` by its elevation, before the first storey whose floor lies at it or above, and moves that one
/// and those above it up by as much as the new storey reaches into it; the storey below, reaching past its floor,
/// ends at it.
fn add(project: &mut Project, storey: Storey) -> String {
    let index = project
        .storeys
        .iter()
        .position(|other| other.elevation >= storey.elevation)
        .unwrap_or(project.storeys.len());
    if let Some(below) = index
        .checked_sub(1)
        .map(|below| &mut project.storeys[below])
        && below.elevation + below.height > storey.elevation
    {
        below.height = storey.elevation - below.elevation;
    }
    if let Some(next) = project.storeys.get(index) {
        let by = storey.elevation + storey.height - next.elevation;
        if by > Length::ZERO {
            lift(&mut project.storeys[index..], by);
        }
    }
    project.storeys.insert(index, storey);
    "add a storey".to_owned()
}

/// Removes the storey `id`; over another, those above it come down so that the next one's floor takes its.
fn remove(project: &mut Project, id: Id) -> Result<String, EditError> {
    let index = position(project, id)?;
    if project.storeys.len() == 1 {
        return Err(EditError::LastStorey);
    }
    let removed = project.storeys.remove(index);
    if index > 0
        && let Some(next) = project.storeys.get(index)
    {
        let by = removed.elevation - next.elevation;
        lift(&mut project.storeys[index..], by);
    }
    Ok("remove a storey".to_owned())
}

/// Renames the storey `id`, sets its elevation and height: those above move with its top, the storey below, stacked
/// under it or reaching past its new floor, ends at that floor; one with a gap under the floor keeps it.
fn set(
    project: &mut Project,
    id: Id,
    name: &str,
    elevation: Length,
    height: Length,
) -> Result<String, EditError> {
    let index = position(project, id)?;
    let old = project.storeys[index].clone();
    if index > 0 {
        let below = &mut project.storeys[index - 1];
        // Above it, not merely not under it: an elevation that is no number is refused too.
        if elevation.partial_cmp(&below.elevation) != Some(std::cmp::Ordering::Greater) {
            return Err(EditError::StoreysOutOfOrder);
        }
        let top = below.elevation + below.height;
        if (top - old.elevation).in_metres().abs() <= STACKED || top > elevation {
            below.height = elevation - below.elevation;
        }
    }
    let by = elevation + height - (old.elevation + old.height);
    lift(&mut project.storeys[index + 1..], by);
    let storey = &mut project.storeys[index];
    name.clone_into(&mut storey.name);
    storey.elevation = elevation;
    storey.height = height;
    let what = if elevation > old.elevation {
        "raise a storey"
    } else if elevation < old.elevation {
        "lower a storey"
    } else if height != old.height {
        "set a storey's height"
    } else {
        "rename a storey"
    };
    Ok(what.to_owned())
}

/// The place of the storey `id` among the project's storeys.
fn position(project: &Project, id: Id) -> Result<usize, EditError> {
    project
        .storeys
        .iter()
        .position(|storey| storey.id == id)
        .ok_or(EditError::NoLevel)
}

/// Moves `storeys` up by `by` (down when negative), what they hold with them: heights are measured from their floors
/// (journal/D-005).
fn lift(storeys: &mut [Storey], by: Length) {
    for storey in storeys {
        storey.elevation = storey.elevation + by;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Edit, EditError, History, LevelRef};
    use crate::id::Id;
    use crate::model::{Level, Project, Storey};
    use crate::sample;
    use crate::units::Length;

    /// An empty storey `id` at `elevation`, `height` high.
    fn storey(id: u128, elevation: f64, height: f64) -> Storey {
        Storey {
            id: Id::from_u128(id),
            name: format!("Storey {id}"),
            elevation: Length::metres(elevation),
            height: Length::metres(height),
            floor: None,
            level: Level::default(),
        }
    }

    /// The storeys' elevations, upwards, metres.
    fn elevations(project: &Project) -> Vec<f64> {
        project
            .storeys
            .iter()
            .map(|storey| storey.elevation.in_metres())
            .collect()
    }

    /// The storeys' heights, upwards, metres.
    fn heights(project: &Project) -> Vec<f64> {
        project
            .storeys
            .iter()
            .map(|storey| storey.height.in_metres())
            .collect()
    }

    fn near(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12)
    }

    #[test]
    fn a_storey_added_then_undone_leaves_the_project_as_it_was() {
        let original = sample::house();
        let mut house = original.clone();
        let mut history = History::default();
        // Over the ground floor (0 m, 2.7 m high), under the first floor (2.7 m).
        let added = storey(0x5701, 2.7, 2.4);
        let levels = history
            .apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(added.clone()),
                },
            )
            .unwrap();
        assert_eq!(levels.len(), 4, "every level of the project after it");
        assert_eq!(house.storeys[1], added);
        // The first floor moved up by the new storey's height.
        assert!(near(&elevations(&house), &[0.0, 2.7, 5.1]), "{house:?}");
        assert_eq!(history.undo_name(), Some("add a storey"));
        let with_it = house.clone();
        history.undo(&mut house);
        assert_eq!(house, original);
        history.redo(&mut house);
        assert_eq!(house, with_it);
        // A storey under the lowest moves nothing; on the top one, nothing either.
        let mut house = original.clone();
        let basement = storey(0x5702, -2.4, 2.4);
        History::default()
            .apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(basement),
                },
            )
            .unwrap();
        assert!(near(&elevations(&house), &[-2.4, 0.0, 2.7]));
        let attic = storey(0x5703, 5.2, 2.0);
        History::default()
            .apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(attic),
                },
            )
            .unwrap();
        assert!(near(&elevations(&house), &[-2.4, 0.0, 2.7, 5.2]));
        // An identifier the project holds already: refused, as any edit adding an issue.
        let twice = storey(0x5703, 9.0, 2.0);
        assert!(matches!(
            History::default().apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(twice)
                }
            ),
            Err(EditError::Refused(_))
        ));
    }

    #[test]
    fn raising_a_storey_moves_the_ones_above() {
        let mut house = sample::house();
        let attic = storey(0x5701, 5.2, 2.0);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(attic),
                },
            )
            .unwrap();
        let first = house.storeys[1].id;
        let set = |elevation: f64, height: f64| Edit::SetStorey {
            storey: first,
            name: "Upstairs".to_owned(),
            elevation: Length::metres(elevation),
            height: Length::metres(height),
        };
        // Raised by 30 cm: the attic above too; the ground floor, which reached it, a storey taller.
        history.apply(&mut house, &set(3.0, 2.5)).unwrap();
        assert!(near(&elevations(&house), &[0.0, 3.0, 5.5]), "{house:?}");
        assert!(near(&heights(&house), &[3.0, 2.5, 2.0]));
        assert_eq!(house.storeys[1].name, "Upstairs");
        // Made 20 cm shorter: the attic comes down by as much, the storey's floor stays.
        history.apply(&mut house, &set(3.0, 2.3)).unwrap();
        assert!(near(&elevations(&house), &[0.0, 3.0, 5.3]));
        assert!(near(&heights(&house), &[3.0, 2.3, 2.0]));
        // Lowered: those above come down with it.
        history.apply(&mut house, &set(2.5, 2.3)).unwrap();
        assert!(near(&elevations(&house), &[0.0, 2.5, 4.8]));
        assert!(near(&heights(&house), &[2.5, 2.3, 2.0]));
        // Down to the ground floor's floor, or under it: refused, nothing changed.
        let before = house.clone();
        assert_eq!(
            history.apply(&mut house, &set(0.0, 2.3)),
            Err(EditError::StoreysOutOfOrder)
        );
        assert_eq!(house, before);
        // A height of nothing: refused as an issue.
        assert!(matches!(
            history.apply(&mut house, &set(2.5, 0.0)),
            Err(EditError::Refused(_))
        ));
        // Each undone back to the sample with its attic.
        for _ in 0..3 {
            history.undo(&mut house);
        }
        assert!(near(&elevations(&house), &[0.0, 2.7, 5.2]));
        assert!(near(&heights(&house), &[2.7, 2.5, 2.0]));
        assert_eq!(house.storeys[1].name, "First floor");
    }

    #[test]
    fn a_storey_removed_takes_what_it_holds_and_the_ones_above_come_down() {
        let original = sample::house();
        let mut house = original.clone();
        let mut history = History::default();
        let attic = storey(0x5701, 5.2, 2.0);
        history
            .apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(attic),
                },
            )
            .unwrap();
        let first = house.storeys[1].clone();
        history
            .apply(&mut house, &Edit::RemoveStorey { storey: first.id })
            .unwrap();
        // The attic takes the first floor's place, over the ground floor.
        assert!(near(&elevations(&house), &[0.0, 2.7]));
        assert!(
            LevelRef::holding(&house, first.level.walls[0].id).is_none(),
            "its walls gone with it"
        );
        assert_eq!(history.undo_name(), Some("remove a storey"));
        history.undo(&mut house);
        assert_eq!(house.storeys[1], first);
        // The lowest removed: the others stay where they are.
        let ground = house.storeys[0].id;
        history
            .apply(&mut house, &Edit::RemoveStorey { storey: ground })
            .unwrap();
        assert!(near(&elevations(&house), &[2.7, 5.2]));
        // The last one kept.
        let mut alone = Project::new("Alone");
        let only = alone.storeys[0].id;
        assert_eq!(
            History::default().apply(&mut alone, &Edit::RemoveStorey { storey: only }),
            Err(EditError::LastStorey)
        );
        // A storey that is not there.
        assert_eq!(
            History::default().apply(
                &mut house,
                &Edit::RemoveStorey {
                    storey: Id::from_u128(0xdead)
                }
            ),
            Err(EditError::NoLevel)
        );
    }

    #[test]
    fn a_storey_edit_undone_keeps_what_changed_outside_the_history() {
        let mut house = sample::house();
        let mut history = History::default();
        let attic = storey(0x5701, 5.2, 2.0);
        history
            .apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(attic),
                },
            )
            .unwrap();
        // Renamed as a browser keeps it under a name of its own, a material added as a picture is imported.
        house.name = "Sample house (2)".to_owned();
        let material = crate::model::Material {
            id: Id::from_u128(0x3a7e),
            name: "Imported".to_owned(),
            colour: crate::model::Colour::linear([0.5, 0.5, 0.5, 1.0]),
            texture: None,
        };
        house.materials.push(material.clone());
        history.undo(&mut house);
        assert_eq!(house.storeys.len(), 2);
        assert_eq!(house.name, "Sample house (2)");
        assert_eq!(house.material(material.id), Some(&material));
        history.redo(&mut house);
        assert_eq!(house.storeys.len(), 3);
        assert_eq!(house.name, "Sample house (2)");
        assert_eq!(house.material(material.id), Some(&material));
    }

    #[test]
    fn a_storey_lowered_into_the_one_below_shortens_it() {
        let mut house = sample::house();
        // A gap of 20 cm under the first floor, as an import may leave.
        house.storeys[0].height = Length::metres(2.5);
        let first = house.storeys[1].id;
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SetStorey {
                    storey: first,
                    name: "First floor".to_owned(),
                    elevation: Length::metres(2.3),
                    height: Length::metres(2.5),
                },
            )
            .unwrap();
        assert!(near(&heights(&house), &[2.3, 2.5]), "{house:?}");
        // Raised again, the gap is not made up: the ground floor stays as it is.
        history
            .apply(
                &mut house,
                &Edit::SetStorey {
                    storey: first,
                    name: "First floor".to_owned(),
                    elevation: Length::metres(2.6),
                    height: Length::metres(2.5),
                },
            )
            .unwrap();
        assert!(
            near(&heights(&house), &[2.6, 2.5]),
            "stacked since: {house:?}"
        );
    }

    #[test]
    fn a_storey_added_inside_the_one_below_is_inserted_over_it() {
        let mut house = sample::house();
        let inside = storey(0x5701, 1.0, 2.4);
        History::default()
            .apply(
                &mut house,
                &Edit::AddStorey {
                    storey: Box::new(inside),
                },
            )
            .unwrap();
        // The ground floor ends at its floor, the first floor over its top.
        assert!(near(&elevations(&house), &[0.0, 1.0, 3.4]), "{house:?}");
        assert!(near(&heights(&house), &[1.0, 2.4, 2.5]));
    }

    #[test]
    fn a_new_project_holds_the_site_and_one_storey() {
        let project = Project::new("Mine");
        assert_eq!(project.name, "Mine");
        assert_eq!(project.storeys.len(), 1);
        assert_eq!(project.site, Level::default());
        assert_eq!(project.storeys[0].elevation, Length::ZERO);
        assert!(project.storeys[0].floor.is_none());
        assert_eq!(project.validate(), Vec::new());
    }
}
