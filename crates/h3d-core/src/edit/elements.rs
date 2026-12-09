//! Edits of any element (journal/D-009): put in a level, removed with what goes with it, moved.

use glam::DVec2;

use super::walls::move_wall;
use super::{EditError, Element};
use crate::id::Id;
use crate::model::{Level, Opening, Wall};
use crate::units::Length;

/// Adds `element` to `level`, or replaces the one with its identifier; names what it did.
pub(super) fn put(level: &mut Level, element: Element) -> String {
    /// Puts `item` in place of the one with its identifier, or at the end; whether it replaced one.
    fn place<T>(items: &mut Vec<T>, item: T, id: impl Fn(&T) -> Id) -> bool {
        if let Some(existing) = items.iter_mut().find(|existing| id(existing) == id(&item)) {
            *existing = item;
            true
        } else {
            items.push(item);
            false
        }
    }
    let kind = element.kind();
    let replaced = match element {
        Element::Wall(e) => place(&mut level.walls, e, |e| e.id),
        Element::Opening(e) => place(&mut level.openings, e, |e| e.id),
        Element::Room(e) => place(&mut level.rooms, e, |e| e.id),
        Element::SlabOpening(e) => place(&mut level.slab_openings, e, |e| e.id),
        Element::Object(e) => place(&mut level.objects, e, |e| e.id),
    };
    format!("{} {kind}", if replaced { "change" } else { "add" })
}

/// Removes the element `id` from `level`, with what goes with it; names what it did.
pub(super) fn remove(level: &mut Level, id: Id) -> Result<String, EditError> {
    /// Removes the item with identifier `id` from `items`; whether it was there.
    fn take<T>(items: &mut Vec<T>, id: Id, of: impl Fn(&T) -> Id) -> bool {
        let count = items.len();
        items.retain(|item| of(item) != id);
        items.len() != count
    }
    let mut gone = vec![id];
    let kind = if take(&mut level.walls, id, |e| e.id) {
        // A wall's openings go with it.
        gone.extend(level.openings.iter().filter(|o| o.wall == id).map(|o| o.id));
        level.openings.retain(|o| o.wall != id);
        "a wall"
    } else if take(&mut level.openings, id, |e| e.id) {
        "an opening"
    } else if take(&mut level.rooms, id, |e| e.id) {
        "a room"
    } else if take(&mut level.slab_openings, id, |e| e.id) {
        "a slab opening"
    } else if take(&mut level.objects, id, |e| e.id) {
        "an object"
    } else if let Some(index) = level.roofs.iter().position(|roof| roof.id == id) {
        gone.extend(level.roofs[index].windows.iter().map(|w| w.id));
        level.roofs.remove(index);
        "a roof"
    } else if take(&mut level.measurements, id, |e| e.id) {
        "a measurement"
    } else if take(&mut level.underlays, id, |e| e.id) {
        "an underlay"
    } else if take(&mut level.panels, id, |e| e.id) {
        "a panel"
    } else {
        return Err(EditError::NoElement(id));
    };
    for binding in level.measurements.iter_mut().flat_map(|m| &mut m.bindings) {
        if binding.is_some_and(|b| gone.contains(&b.element)) {
            *binding = None;
        }
    }
    Ok(format!("remove {kind}"))
}

/// How far `opening` slides along `wall` when moved `along` metres: as far as keeps it within the wall's ends, or
/// within where it already lay past them (an import's slack).
fn slid(opening: &Opening, wall: &Wall, along: f64) -> Length {
    let Some(extent) = opening.extent() else {
        return Length::metres(along);
    };
    let start = extent.start.in_metres();
    let last = (wall.length() - extent.width).in_metres();
    let wanted = (start + along).min(last.max(start)).max(start.min(0.0));
    Length::metres(wanted - start)
}

/// Moves the element `id` of `level` by `by`, in plan; names what it did.
pub(super) fn moved(level: &mut Level, id: Id, by: DVec2) -> Result<String, EditError> {
    if let Some(index) = level.walls.iter().position(|w| w.id == id) {
        move_wall(level, index, by, by);
        return Ok("move a wall".to_owned());
    }
    if let Some(index) = level.openings.iter().position(|o| o.id == id) {
        let along = level
            .wall(level.openings[index].wall)
            .map_or(Length::ZERO, |wall| {
                slid(&level.openings[index], wall, wall.direction().dot(by))
            });
        let opening = &mut level.openings[index];
        opening.position = opening.position + along;
        return Ok("move an opening".to_owned());
    }
    if let Some(room) = level.rooms.iter_mut().find(|r| r.id == id) {
        room.outline = room.outline.translated(by);
        return Ok("move a room".to_owned());
    }
    if let Some(hole) = level.slab_openings.iter_mut().find(|h| h.id == id) {
        hole.outline = hole.outline.translated(by);
        return Ok("move a slab opening".to_owned());
    }
    if let Some(object) = level.objects.iter_mut().find(|o| o.id == id) {
        object.position += by.extend(0.0);
        return Ok("move an object".to_owned());
    }
    Err(EditError::NoElement(id))
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use crate::edit::tests::ground;
    use crate::edit::{Edit, EditError, Element, History, LevelRef};
    use crate::id::Id;
    use crate::model::Project;
    use crate::sample;
    use crate::units::Length;

    /// The sample's ground floor's longest wall without an opening.
    fn bare_wall(project: &Project) -> crate::model::Wall {
        let level = &project.storeys[0].level;
        level
            .walls
            .iter()
            .filter(|wall| !level.openings.iter().any(|opening| opening.wall == wall.id))
            .max_by(|a, b| a.length().in_metres().total_cmp(&b.length().in_metres()))
            .expect("the sample has a wall without opening")
            .clone()
    }

    #[test]
    fn a_door_placed_on_a_wall_cuts_it() {
        use crate::model::{FillingKind, Opening};
        use crate::plan::{Layer, Symbols, drawing};
        let mut house = sample::house();
        let level = ground(&house);
        let wall = bare_wall(&house);
        let middle = wall.length().in_metres() / 2.0;
        // Across the wall at its middle, from face to face.
        let across: Vec<DVec2> = [-0.45, -0.2, 0.0, 0.2, 0.45]
            .iter()
            .map(|t| {
                wall.start
                    + wall.direction() * middle
                    + wall.direction().perp() * (t * wall.thickness.in_metres())
            })
            .collect();
        let walls_at = |house: &Project, point: DVec2| {
            drawing(&house.storeys[0].level, Symbols::default())
                .hit(point, 0.0, |layer| layer == Layer::Walls)
        };
        assert!(
            across
                .iter()
                .all(|point| walls_at(&house, *point) == Some(wall.id))
        );
        let door = Opening::new(
            house.fresh_id(),
            &wall,
            FillingKind::Door,
            Length::metres(middle),
        );
        History::default()
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(door),
                },
            )
            .unwrap();
        for point in &across {
            assert_eq!(walls_at(&house, *point), None, "{point:?}");
        }
        // In 3D, a hole through the wall: its volume less by the door's, 0.9 by 2.1 m by the wall's thickness.
        let volume = |house: &Project| -> f64 {
            crate::solid::project(
                house,
                &std::collections::BTreeMap::new(),
                &crate::library::Library::default(),
            )[1]
            .of(wall.id)
            .map(|part| part.mesh.volume())
            .sum()
        };
        let hole = 0.9 * 2.1 * wall.thickness.in_metres();
        let lost = volume(&sample::house()) - volume(&house);
        assert!((lost - hole).abs() < 1e-6, "{lost} for {hole}");
    }

    #[test]
    fn an_opening_dragged_stays_within_its_wall() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let wall = house.storeys[0].level.wall(door.wall).unwrap().clone();
        let width = door.extent().unwrap().width;
        let mut history = History::default();
        for (by, start) in [(100.0, wall.length() - width), (-100.0, Length::ZERO)] {
            history
                .drag(
                    &mut house,
                    &Edit::Move {
                        level,
                        id: door.id,
                        by: wall.direction() * by,
                    },
                )
                .unwrap();
            let extent = house.storeys[0].level.openings[0].extent().unwrap();
            assert!(
                (extent.start - start).in_metres().abs() < 1e-9,
                "{extent:?}"
            );
        }
    }

    #[test]
    fn removing_a_wall_takes_its_openings_and_undo_gives_them_back() {
        let mut house = sample::house();
        let original = house.clone();
        let wall = house.storeys[0].level.openings[0].wall;
        let mut history = History::default();
        let level = ground(&house);
        history
            .apply(&mut house, &Edit::Remove { level, id: wall })
            .unwrap();
        let after = &house.storeys[0].level;
        assert!(after.wall(wall).is_none());
        assert!(after.openings.iter().all(|o| o.wall != wall));
        assert_eq!(
            after.openings.len(),
            original.storeys[0].level.openings.len() - 1
        );
        // The dimension bound to the wall keeps its points, unbound.
        assert_eq!(after.measurements[0].bindings, [None, None]);
        assert_eq!(
            after.measurements[0].start,
            original.storeys[0].level.measurements[0].start
        );
        assert_eq!(history.undo_name(), Some("remove a wall"));
        assert_eq!(history.undo(&mut house), Some(vec![level]));
        assert_eq!(house, original);
    }

    #[test]
    fn an_opening_moves_along_its_wall_only() {
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let along = house.storeys[0].level.wall(door.wall).unwrap().direction();
        let by = along * 0.3 + along.perp() * 2.0;
        History::default()
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: door.id,
                    by,
                },
            )
            .unwrap();
        let moved = &house.storeys[0].level.openings[0];
        assert!(
            (moved.position - door.position - Length::metres(0.3))
                .in_metres()
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn a_roof_window_alone_is_not_removed() {
        let mut house = sample::house();
        let (index, storey) = house
            .storeys
            .iter_mut()
            .enumerate()
            .find(|(_, storey)| !storey.level.roofs.is_empty())
            .expect("the sample's roof");
        let window = crate::model::RoofWindow {
            id: Id::from_u128(0x5c1),
            name: String::new(),
            outline: vec![glam::DVec3::ZERO, glam::DVec3::X, glam::DVec3::Y],
            asset: None,
        };
        storey.level.roofs[0].windows.push(window);
        let level = LevelRef::at(&house, index + 1).unwrap();
        let before = house.clone();
        let edit = Edit::Remove {
            level,
            id: Id::from_u128(0x5c1),
        };
        assert_eq!(
            History::default().apply(&mut house, &edit),
            Err(EditError::NoElement(Id::from_u128(0x5c1)))
        );
        assert_eq!(house, before);
        // The roof removed takes it with it.
        let roof = house.storeys[index].level.roofs[0].id;
        History::default()
            .apply(&mut house, &Edit::Remove { level, id: roof })
            .unwrap();
        assert!(
            !house.storeys[index]
                .level
                .ids()
                .any(|id| id == Id::from_u128(0x5c1))
        );
    }

    #[test]
    fn a_put_adds_or_replaces_by_identifier() {
        let mut house = sample::house();
        let level = ground(&house);
        let mut history = History::default();
        let mut door = house.storeys[0].level.openings[0].clone();
        door.filling.leaf.flip_hinges();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(door.clone()),
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level.openings[0], door);
        assert_eq!(history.undo_name(), Some("change an opening"));
        door.id = crate::id::Id::from_u128(0xd002);
        door.position = door.position + Length::metres(2.0);
        let count = house.storeys[0].level.openings.len();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Opening(door),
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level.openings.len(), count + 1);
        assert_eq!(history.undo_name(), Some("add an opening"));
        // An element put with another kind's identifier is refused: an identifier is used once.
        let mut room = house.storeys[0].level.rooms[0].clone();
        room.id = house.storeys[0].level.walls[0].id;
        let edit = Edit::Put {
            level,
            element: Element::Room(room),
        };
        assert!(matches!(
            history.apply(&mut house, &edit),
            Err(EditError::Refused(_))
        ));
    }

    #[test]
    fn adding_an_object_is_undone() {
        // An object of our library placed from the catalogue (lot 5f): one edit, undone as any.
        let mut house = crate::sample::house();
        let before = house.clone();
        let level = LevelRef::Storey(house.storeys[0].id);
        let tree = crate::model::Object {
            id: house.fresh_id(),
            name: "Broadleaf tree".to_owned(),
            asset: Some(crate::model::AssetRef::Library("broadleaf-tree".to_owned())),
            position: glam::DVec3::new(3.0, 3.0, 0.0),
            rotation: crate::units::Angle::ZERO,
            size: glam::DVec3::new(6.2, 6.2, 7.7),
        };
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Object(tree.clone()),
                },
            )
            .unwrap();
        assert_eq!(house.storeys[0].level.objects.last(), Some(&tree));
        history.undo(&mut house);
        assert_eq!(house, before);
    }
}
