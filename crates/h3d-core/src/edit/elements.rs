//! Edits of any element (journal/D-009): put in a level, removed with what goes with it, moved.

use glam::DVec2;

use super::walls::move_wall;
use super::{EditError, Element, LevelRef, level_of, level_of_mut};
use crate::id::Id;
use crate::model::{Level, Opening, Project, Wall};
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
    // An opening put on another wall is moved there (journal/D-009, R26).
    let moved = matches!(&element, Element::Opening(new)
        if level.openings.iter().any(|old| old.id == new.id && old.wall != new.wall));
    let replaced = match element {
        Element::Wall(mut e) => {
            // Its top set by the user: no longer the closing's to give back (lot 10d).
            if let Some(old) = level.walls.iter().find(|old| old.id == e.id)
                && (old.height_start, old.height_end, old.apex)
                    != (e.height_start, e.height_end, e.apex)
            {
                e.closes = None;
            }
            place(&mut level.walls, *e, |e| e.id)
        }
        Element::Opening(e) => place(&mut level.openings, e, |e| e.id),
        Element::Room(e) => place(&mut level.rooms, e, |e| e.id),
        Element::SlabOpening(e) => place(&mut level.slab_openings, e, |e| e.id),
        Element::Object(e) => place(&mut level.objects, e, |e| e.id),
        Element::Roof(e) => place(&mut level.roofs, e, |e| e.id),
        Element::Measurement(e) => place(&mut level.measurements, e, |e| e.id),
        Element::Underlay(e) => place(&mut level.underlays, e, |e| e.id),
        Element::Stair(e) => place(&mut level.stairs, e, |e| e.id),
        Element::Text(e) => place(&mut level.texts, e, |e| e.id),
    };
    let verb = match (moved, replaced) {
        (true, _) => "move",
        (false, true) => "change",
        (false, false) => "add",
    };
    format!("{verb} {kind}")
}

/// Puts each of `elements` in `level`, in order, as [`put`] does; names what the last did.
pub(super) fn put_several(level: &mut Level, elements: &[Element]) -> String {
    elements
        .iter()
        .map(|element| put(level, element.clone()))
        .last()
        .unwrap_or_else(|| "put nothing".to_owned())
}

/// Whether `element` may be put: a roof without LH3D's faces only if the generator builds it, its windows on a slope
/// within their sides' faces (journal/D-009, R29); every other element, and a roof keeping LH3D's faces, may.
pub(super) fn built(element: &Element) -> Result<(), EditError> {
    match element {
        Element::Roof(roof) if roof.imported_faces.is_empty() => {
            crate::solid::generates(roof).map_err(EditError::RoofNotBuilt)
        }
        _ => Ok(()),
    }
}

/// Removes the element `id` from `level`, with what goes with it; names what it did. A roof whose gables walls close
/// gives them back as they were first (lot 10d, at the user's check): those Close the gables put go, those it raised
/// come back down.
pub(super) fn remove(level: &mut Level, id: Id) -> Result<String, EditError> {
    /// Removes the item with identifier `id` from `items`; whether it was there.
    fn take<T>(items: &mut Vec<T>, id: Id, of: impl Fn(&T) -> Id) -> bool {
        let count = items.len();
        items.retain(|item| of(item) != id);
        items.len() != count
    }
    let closed = level.roofs.iter().any(|roof| roof.id == id)
        && level
            .walls
            .iter()
            .any(|wall| wall.closes.is_some_and(|closing| closing.roof == id));
    let reopened = if closed {
        super::gables::reopen(level, id)?
    } else {
        (0, 0)
    };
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
        gone.extend(level.roofs[index].slope_windows().map(|w| w.id));
        level.roofs.remove(index);
        "a roof"
    } else if take(&mut level.measurements, id, |e| e.id) {
        "a measurement"
    } else if take(&mut level.underlays, id, |e| e.id) {
        "an underlay"
    } else if take(&mut level.panels, id, |e| e.id) {
        "a panel"
    } else if take(&mut level.stairs, id, |e| e.id) {
        "a stair"
    } else if take(&mut level.texts, id, |e| e.id) {
        "a text"
    } else if let Some(side) = level
        .roofs
        .iter_mut()
        .flat_map(|roof| &mut roof.sides)
        .find(|side| side.windows.iter().any(|window| window.id == id))
    {
        // Placed on a slope by the roof tool, it goes alone (lot 9l): its hole closes.
        side.windows.retain(|window| window.id != id);
        "a roof window"
    } else if let Some(roof) = level.roofs.iter_mut().find(|roof| {
        roof.windows.iter().any(|window| {
            window.id == id && (roof.imported_faces.is_empty() || crate::roofing::is_ours(window))
        })
    }) {
        // LH3D's, on a roof no longer keeping LH3D's faces: no longer part of an imported shape (lot 9l); or one of
        // ours on a roof keeping them, dressed by the roof window kit, which never was (the user's check of 9t).
        roof.windows.retain(|window| window.id != id);
        "a roof window"
    } else if level.roofs.iter().any(|roof| holds_window(roof, id)) {
        return Err(EditError::RoofWindowAlone(id));
    } else {
        return Err(EditError::NoElement(id));
    };
    for binding in level.measurements.iter_mut().flat_map(|m| &mut m.bindings) {
        if binding.is_some_and(|b| gone.contains(&b.element)) {
            *binding = None;
        }
    }
    if closed {
        return Ok(format!(
            "remove {kind}, the walls closing its gables given back{}",
            super::gables::reopened(reopened)
        ));
    }
    Ok(format!("remove {kind}"))
}

/// Whether `id` is one of `roof`'s imported windows while the roof keeps LH3D's faces, which they belong to: they go
/// only with their roof. One placed on a slope, or LH3D's once the roof's faces are dropped, goes alone (lot 9l), as
/// do ours placed by the Window tool on such a roof (journal/D-005).
fn holds_window(roof: &crate::model::Roof, id: Id) -> bool {
    !roof.imported_faces.is_empty()
        && roof
            .windows
            .iter()
            .any(|window| window.id == id && !crate::roofing::is_ours(window))
}

/// Removes each of `elements` from its level, with what goes with it; names what it did. An element given twice
/// counts once; an imported roof window whose roof is not among them stays (journal/D-005), the name saying so, and
/// alone is refused; a window on a slope goes with its roof, or alone.
pub(super) fn remove_several(
    project: &mut Project,
    elements: &[(LevelRef, Id)],
) -> Result<String, EditError> {
    let mut given: Vec<(LevelRef, Id)> = Vec::new();
    for &element in elements {
        if !given.contains(&element) {
            given.push(element);
        }
    }
    // A roof window goes with its roof: taken by it when its roof is given too, else left.
    let (mut windows, mut kept) = (Vec::new(), Vec::new());
    for &(level_ref, id) in &given {
        if level_ref == LevelRef::Storey(id) {
            // A storey's floor slab, by its storey's identifier (journal/D-009, R27).
            if !project
                .storeys
                .iter()
                .any(|s| s.id == id && s.floor.is_some())
            {
                return Err(EditError::NoElement(id));
            }
            continue;
        }
        let level = level_of(project, level_ref).ok_or(EditError::NoLevel)?;
        if !level.ids().any(|held| held == id) {
            return Err(EditError::NoElement(id));
        }
        let roof = level.roofs.iter().find(|roof| holds_window(roof, id));
        match roof {
            Some(roof) if given.contains(&(level_ref, roof.id)) => windows.push(id),
            Some(_) => kept.push(id),
            None => {}
        }
    }
    given.retain(|(_, id)| !kept.contains(id));
    if let (true, Some(&window)) = (given.is_empty(), kept.first()) {
        return Err(EditError::RoofWindowAlone(window));
    }
    // Walls before the roofs they close: a roof gives back the walls closing its gables, which those given go first.
    given.sort_by_key(|&(level, id)| {
        level_of(project, level).is_some_and(|held| held.roofs.iter().any(|roof| roof.id == id))
    });
    let mut name = String::new();
    for &(level, id) in &given {
        if level == LevelRef::Storey(id) {
            if let Some(storey) = project.storeys.iter_mut().find(|s| s.id == id) {
                storey.floor = None;
            }
            "remove a floor slab".clone_into(&mut name);
            continue;
        }
        let level = level_of_mut(project, level).ok_or(EditError::NoLevel)?;
        // What an earlier one took (a wall's openings) is gone already; a roof's windows go with it.
        if !windows.contains(&id) && level.ids().any(|held| held == id) {
            name = remove(level, id)?;
        }
    }
    if given.len() != 1 {
        name = format!("remove {} elements", given.len());
    }
    if !kept.is_empty() {
        name.push_str(" (roof windows stay with their roofs)");
    }
    Ok(name)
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
    // The user's check of 2b: a stair whole, the void it opens above following it (journal/D-003, R3).
    if let Some(stair) = level.stairs.iter_mut().find(|s| s.id == id) {
        stair.start += by;
        return Ok("move a stair".to_owned());
    }
    // Lot 9q: a free text; a measurement whole, its ends no longer an element's points once moved, so unbound.
    if let Some(text) = level.texts.iter_mut().find(|t| t.id == id) {
        text.position += by;
        return Ok("move a text".to_owned());
    }
    if let Some(measurement) = level.measurements.iter_mut().find(|m| m.id == id) {
        measurement.start += by.extend(0.0);
        measurement.end += by.extend(0.0);
        measurement.bindings = [None, None];
        return Ok("move a measurement".to_owned());
    }
    Err(EditError::NoElement(id))
}

/// Takes the underlay `id` from the level `from` to the level `to`, as it lies in plan, its hidden mark with it, last
/// of `to`'s underlays; names what it did.
pub(super) fn underlay_to_level(
    project: &mut Project,
    id: Id,
    from: LevelRef,
    to: LevelRef,
) -> Result<String, EditError> {
    level_of(project, to).ok_or(EditError::NoLevel)?;
    if from == to {
        return Err(EditError::SameLevel);
    }
    let level = level_of_mut(project, from).ok_or(EditError::NoLevel)?;
    let index = level
        .underlays
        .iter()
        .position(|underlay| underlay.id == id)
        .ok_or(EditError::NoElement(id))?;
    let underlay = level.underlays.remove(index);
    let hidden = level.hidden.remove(&id);
    // Its layer goes with it, as its mark does (journal/D-013).
    let on = level.layer_of.remove(&id);
    let level = level_of_mut(project, to).ok_or(EditError::NoLevel)?;
    level.underlays.push(underlay);
    if hidden {
        level.hidden.insert(id);
    }
    if let Some(on) = on {
        level.layer_of.insert(id, on);
    }
    Ok("move an underlay to another level".to_owned())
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
        use crate::plan::{Family, Symbols, drawing};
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
                .hit(point, 0.0, |family| family == Family::Walls)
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
            Err(EditError::RoofWindowAlone(Id::from_u128(0x5c1)))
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
    fn floor_slabs_among_several_are_removed_in_the_same_edit() {
        // A storey's floor slab, named by its storey's identifier on its storey's level (lot 9u), with a wall.
        let mut house = sample::house();
        let original = house.clone();
        let (ground_id, upper_id) = (house.storeys[0].id, house.storeys[1].id);
        let wall = house.storeys[0].level.walls[0].id;
        let ground_level = LevelRef::Storey(ground_id);
        let mut history = History::default();
        let slabs = Edit::RemoveSeveral {
            elements: vec![
                (ground_level, ground_id),
                (LevelRef::Storey(upper_id), upper_id),
                (ground_level, wall),
            ],
        };
        history.apply(&mut house, &slabs).unwrap();
        assert!(house.storeys.iter().all(|storey| storey.floor.is_none()));
        assert!(house.storeys[0].level.wall(wall).is_none());
        assert_eq!(history.undo_name(), Some("remove 3 elements"));
        history.undo(&mut house);
        assert_eq!(house, original);
        // One alone is named; a storey without a slab, or a storey's identifier on another level, is no element.
        let one = Edit::RemoveSeveral {
            elements: vec![(ground_level, ground_id)],
        };
        history.apply(&mut house, &one).unwrap();
        assert_eq!(history.undo_name(), Some("remove a floor slab"));
        assert_eq!(
            history.apply(&mut house, &one),
            Err(EditError::NoElement(ground_id))
        );
        let elsewhere = Edit::RemoveSeveral {
            elements: vec![(LevelRef::Site, upper_id)],
        };
        assert_eq!(
            history.apply(&mut house, &elsewhere),
            Err(EditError::NoElement(upper_id))
        );
    }

    #[test]
    fn several_elements_removed_as_one_edit_undone_at_once() {
        // The selection deleted (lot 9g): a wall with its door, the door itself, a room, the measurement, the roof
        // upstairs, the site's underlay and car, over three levels.
        let mut house = sample::house();
        let original = house.clone();
        let (ground_level, upper, site) = (
            ground(&house),
            LevelRef::Storey(house.storeys[1].id),
            LevelRef::Site,
        );
        let level = &house.storeys[0].level;
        let door = level.openings[0].clone();
        let elements = vec![
            (ground_level, door.wall),
            (ground_level, door.id),
            (ground_level, level.rooms[0].id),
            (ground_level, level.measurements[0].id),
            (upper, house.storeys[1].level.roofs[0].id),
            (site, house.site.underlays[0].id),
            (site, house.site.objects[0].id),
        ];
        let mut history = History::default();
        let changed = history
            .apply(
                &mut house,
                &Edit::RemoveSeveral {
                    elements: elements.clone(),
                },
            )
            .unwrap();
        assert_eq!(changed, vec![ground_level, upper, site]);
        for (_, id) in &elements {
            assert!(
                house
                    .levels()
                    .all(|level| level.ids().all(|held| held != *id))
            );
        }
        assert_eq!(history.undo_name(), Some("remove 7 elements"));
        // One undo gives every one back, as it was; one redo takes them all again.
        history.undo(&mut house);
        assert_eq!(house, original);
        assert_eq!(history.undo_name(), None);
        history.redo(&mut house);
        assert_eq!(house.storeys[1].level.roofs, []);
        assert_eq!(house.site.objects, []);
        // One the level does not hold refuses them all.
        let mut again = original.clone();
        let edit = Edit::RemoveSeveral {
            elements: vec![
                (ground_level, door.wall),
                (ground_level, Id::from_u128(0xdead)),
            ],
        };
        assert_eq!(
            History::default().apply(&mut again, &edit),
            Err(EditError::NoElement(Id::from_u128(0xdead)))
        );
        assert_eq!(again, original);
    }

    /// The sample with a window on its roof; the upper storey, the roof's and the window's identifiers.
    fn with_roof_window() -> (Project, LevelRef, Id, Id) {
        let mut house = sample::house();
        let upper = LevelRef::Storey(house.storeys[1].id);
        let roof = &mut house.storeys[1].level.roofs[0];
        let window = Id::from_u128(0x5c2);
        roof.windows.push(crate::model::RoofWindow {
            id: window,
            name: String::new(),
            outline: vec![
                glam::DVec3::new(1.0, 1.0, 3.0),
                glam::DVec3::new(1.5, 1.0, 3.0),
                glam::DVec3::new(1.5, 1.5, 3.0),
            ],
            asset: None,
        });
        let roof = roof.id;
        (house, upper, roof, window)
    }

    #[test]
    fn a_roof_window_among_several_stays_unless_its_roof_goes() {
        // A rectangle round a skylight, or a shift tap on it: it goes only with its roof (journal/D-005), the
        // rest of the set removed all the same, and the edit says so.
        let (mut house, upper, roof, window) = with_roof_window();
        let wall = house.storeys[1].level.walls[0].id;
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::RemoveSeveral {
                    elements: vec![(upper, window), (upper, wall)],
                },
            )
            .unwrap();
        let level = &house.storeys[1].level;
        assert!(level.wall(wall).is_none());
        assert!(level.ids().any(|id| id == window));
        assert_eq!(
            history.undo_name(),
            Some("remove a wall (roof windows stay with their roofs)")
        );
        // Listed before its roof, it goes with it, whatever the order.
        let (mut house, ..) = with_roof_window();
        history
            .apply(
                &mut house,
                &Edit::RemoveSeveral {
                    elements: vec![(upper, window), (upper, roof)],
                },
            )
            .unwrap();
        assert_eq!(house.storeys[1].level.roofs, []);
        assert_eq!(history.undo_name(), Some("remove 2 elements"));
        // Alone, it is refused, saying why.
        let (mut house, ..) = with_roof_window();
        let before = house.clone();
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::RemoveSeveral {
                    elements: vec![(upper, window)],
                },
            ),
            Err(EditError::RoofWindowAlone(window))
        );
        assert_eq!(house, before);
    }

    #[test]
    fn a_window_on_a_slope_goes_alone_or_with_its_roof() {
        // Placed on a side's slope (lot 9h) by the roof tool (lot 9l): removed alone, unlike LH3D's roof windows.
        let mut house = sample::house();
        let upper = LevelRef::Storey(house.storeys[1].id);
        let roof = &mut house.storeys[1].level.roofs[0];
        let window = Id::from_u128(0x5c4);
        roof.sides[0].windows.push(crate::model::SlopeWindow {
            id: window,
            name: String::new(),
            offset: DVec2::new(1.0, 1.0),
            size: DVec2::new(0.78, 1.18),
            asset: None,
        });
        let roof = roof.id;
        let before = house.clone();
        let mut history = History::default();
        for edit in [
            Edit::Remove {
                level: upper,
                id: window,
            },
            Edit::RemoveSeveral {
                elements: vec![(upper, window)],
            },
        ] {
            history.apply(&mut house, &edit).unwrap();
            assert_eq!(history.undo_name(), Some("remove a roof window"));
            let level = &house.storeys[1].level;
            assert_eq!(level.roofs.len(), 1, "its roof stays");
            assert_eq!(level.roofs[0].slope_windows().count(), 0);
            history.undo(&mut house);
            assert_eq!(house, before);
        }
        history
            .apply(
                &mut house,
                &Edit::RemoveSeveral {
                    elements: vec![(upper, window), (upper, roof)],
                },
            )
            .unwrap();
        assert_eq!(house.storeys[1].level.roofs, []);
        assert_eq!(history.undo_name(), Some("remove 2 elements"));
    }

    #[test]
    fn an_edited_roof_s_imported_windows_go_alone() {
        // LH3D's roof window goes only with its roof while the roof keeps LH3D's faces; once a side is set and the
        // faces gone, it is no longer part of an imported shape: removed alone (lot 9l's review).
        let mut house = sample::house();
        let upper = LevelRef::Storey(house.storeys[1].id);
        let window = Id::from_u128(0x5c6);
        let roof = &mut house.storeys[1].level.roofs[0];
        roof.windows.push(crate::model::RoofWindow {
            id: window,
            name: String::new(),
            outline: vec![
                glam::DVec3::new(2.0, 1.0, 3.0),
                glam::DVec3::new(3.0, 1.0, 3.0),
                glam::DVec3::new(3.0, 2.0, 3.7),
            ],
            asset: None,
        });
        let remove = Edit::Remove {
            level: upper,
            id: window,
        };
        let mut history = History::default();
        assert_eq!(
            history.apply(&mut house, &remove),
            Err(EditError::RoofWindowAlone(window))
        );
        let mut edited = house.storeys[1].level.roofs[0].clone();
        edited.imported_faces.clear();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level: upper,
                    element: Element::Roof(edited),
                },
            )
            .unwrap();
        history.apply(&mut house, &remove).unwrap();
        assert_eq!(history.undo_name(), Some("remove a roof window"));
        assert_eq!(house.storeys[1].level.roofs[0].windows.len(), 0);
    }

    #[test]
    fn a_roof_the_generator_refuses_is_not_put() {
        // A roof without LH3D's faces would draw nothing: the edit is refused, saying why (lot 9l).
        let mut house = sample::house();
        let upper = LevelRef::Storey(house.storeys[1].id);
        let settings = crate::roofing::RoofSettings {
            shape: crate::roofing::RoofShape::Gable,
            pitch: crate::units::Angle::degrees(35.0),
            overhang: Length::metres(0.4),
            thickness: Length::metres(0.25),
            turned: false,
            level_ridges: true,
        };
        let mut roof = crate::roofing::over(
            house.fresh_id(),
            crate::geometry::Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)),
            Length::metres(2.5),
            &settings,
        );
        let before = house.clone();
        let mut history = History::default();
        let mut steep = roof.clone();
        steep.sides[0].kind = crate::model::RoofSideKind::Slope {
            pitch: crate::units::Angle::degrees(80.0),
        };
        let put = |roof: crate::model::Roof| Edit::Put {
            level: upper,
            element: Element::Roof(roof),
        };
        assert_eq!(
            history.apply(&mut house, &put(steep)),
            Err(EditError::RoofNotBuilt(crate::solid::Refused::Side))
        );
        assert_eq!(house, before);
        // A window past its side's slope, over the ridge 3 m in.
        roof.sides[0].windows.push(crate::model::SlopeWindow {
            id: Id::from_u128(0x5c5),
            name: String::new(),
            offset: DVec2::new(2.0, 3.5),
            size: DVec2::new(0.78, 1.18),
            asset: None,
        });
        assert_eq!(
            history.apply(&mut house, &put(roof.clone())),
            Err(EditError::RoofNotBuilt(crate::solid::Refused::Window))
        );
        roof.sides[0].windows[0].offset.y = 1.0;
        history.apply(&mut house, &put(roof)).unwrap();
        // A roof keeping LH3D's faces draws them: put as it is.
        let mut imported = house.storeys[1].level.roofs[0].clone();
        assert_ne!(imported.imported_faces.len(), 0);
        imported.name = "renamed".to_owned();
        history.apply(&mut house, &put(imported)).unwrap();
    }

    #[test]
    fn several_removed_are_named_by_what_goes() {
        // An element given twice counts once; a wall with its door, two.
        let mut house = sample::house();
        let level = ground(&house);
        let door = house.storeys[0].level.openings[0].clone();
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::RemoveSeveral {
                    elements: vec![(level, door.wall), (level, door.wall)],
                },
            )
            .unwrap();
        assert_eq!(history.undo_name(), Some("remove a wall"));
        history.undo(&mut house);
        history
            .apply(
                &mut house,
                &Edit::RemoveSeveral {
                    elements: vec![(level, door.id), (level, door.wall), (level, door.id)],
                },
            )
            .unwrap();
        assert_eq!(history.undo_name(), Some("remove 2 elements"));
    }

    #[test]
    fn a_roof_a_measurement_and_an_underlay_are_put_and_undone() {
        // `Element` covers them (lot 9g): each replaced by its identifier, one edit each.
        let mut house = sample::house();
        let original = house.clone();
        let mut history = History::default();
        let mut roof = house.storeys[1].level.roofs[0].clone();
        roof.name = "Roof".to_owned();
        let mut measurement = house.storeys[0].level.measurements[0].clone();
        measurement.offset = Length::metres(-1.2);
        let mut underlay = house.site.underlays[0].clone();
        underlay.opacity = 0.8;
        for (level, element, name) in [
            (
                LevelRef::Storey(house.storeys[1].id),
                Element::Roof(roof.clone()),
                "change a roof",
            ),
            (
                ground(&house),
                Element::Measurement(measurement.clone()),
                "change a measurement",
            ),
            (
                LevelRef::Site,
                Element::Underlay(underlay.clone()),
                "change an underlay",
            ),
        ] {
            history
                .apply(&mut house, &Edit::Put { level, element })
                .unwrap();
            assert_eq!(history.undo_name(), Some(name));
        }
        assert_eq!(house.storeys[1].level.roofs, [roof]);
        assert_eq!(house.storeys[0].level.measurements, [measurement]);
        assert_eq!(house.site.underlays, [underlay]);
        while history.undo(&mut house).is_some() {}
        assert_eq!(house, original);
    }

    #[test]
    fn an_underlay_given_to_another_level_is_undone_at_once() {
        // The site's plan given to the first floor (lot 9j): one edit over both levels, its hidden mark with it.
        let mut house = sample::house();
        let original = house.clone();
        let underlay = house.site.underlays[0].clone();
        house.site.hidden.insert(underlay.id);
        let hidden = house.clone();
        let upstairs = LevelRef::Storey(house.storeys[1].id);
        let mut history = History::default();
        let edit = Edit::UnderlayToLevel {
            underlay: underlay.id,
            from: LevelRef::Site,
            to: upstairs,
        };
        let changed = history.apply(&mut house, &edit).unwrap();
        assert_eq!(changed, [LevelRef::Site, upstairs]);
        assert_eq!(
            history.undo_name(),
            Some("move an underlay to another level")
        );
        assert_eq!(house.site.underlays, [] as [crate::model::Underlay; 0]);
        assert_eq!(
            house.storeys[1].level.underlays,
            std::slice::from_ref(&underlay)
        );
        assert!(house.storeys[1].level.hidden.contains(&underlay.id));
        assert!(!house.site.hidden.contains(&underlay.id));
        history.undo(&mut house).unwrap();
        assert_eq!(house, hidden);
        // Not where it is said to be, to a level that is not there or to its own: refused, the project as it was.
        let mut house = original.clone();
        for (from, to, error) in [
            (upstairs, LevelRef::Site, EditError::NoElement(underlay.id)),
            (
                LevelRef::Site,
                LevelRef::Storey(Id::from_u128(0xdead)),
                EditError::NoLevel,
            ),
            // To the level it is on: nothing to do.
            (LevelRef::Site, LevelRef::Site, EditError::SameLevel),
        ] {
            let edit = Edit::UnderlayToLevel {
                underlay: underlay.id,
                from,
                to,
            };
            assert_eq!(History::default().apply(&mut house, &edit), Err(error));
            assert_eq!(house, original);
        }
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
            tilt: crate::units::Angle::ZERO,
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

    #[test]
    fn a_stair_and_a_text_are_put_and_removed_whole() {
        // Reserved by lot 9h for the tools of 9m and 9q: put, changed and removed as any element.
        use crate::model::{Flight, Stair, StairMaterials, StairShape, Text, Turn};
        let mut house = sample::house();
        let before = house.clone();
        let level = ground(&house);
        let stair = Stair {
            id: house.fresh_id(),
            name: String::new(),
            start: DVec2::new(5.0, 4.0),
            direction: crate::units::Angle::degrees(90.0),
            shape: StairShape::L { turn: Turn::Right },
            flights: vec![Flight { risers: 3 }, Flight { risers: 12 }],
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: StairMaterials::default(),
        };
        let text = Text {
            id: Id::from_u128(stair.id.as_u128() + 1),
            content: "Pantry".to_owned(),
            position: DVec2::new(7.0, 3.0),
            size: Length::metres(0.25),
            rotation: crate::units::Angle::ZERO,
        };
        let mut history = History::default();
        for element in [Element::Stair(stair.clone()), Element::Text(text.clone())] {
            history
                .apply(&mut house, &Edit::Put { level, element })
                .unwrap();
        }
        assert_eq!(house.storeys[0].level.stairs, vec![stair.clone()]);
        assert_eq!(house.storeys[0].level.texts, vec![text.clone()]);
        // A U wants two flights: the edit is refused, the model left as it was.
        let u = Stair {
            shape: StairShape::U {
                turn: Turn::Left,
                gap: Length::ZERO,
            },
            flights: vec![Flight { risers: 15 }],
            ..stair.clone()
        };
        assert!(matches!(
            history.apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Stair(u)
                }
            ),
            Err(EditError::Refused(_))
        ));
        for id in [stair.id, text.id] {
            history
                .apply(&mut house, &Edit::Remove { level, id })
                .unwrap();
        }
        assert!(
            house.storeys[0].level.stairs.is_empty() && house.storeys[0].level.texts.is_empty()
        );
        for _ in 0..4 {
            history.undo(&mut house);
        }
        assert_eq!(house, before);
    }

    #[test]
    fn a_free_measurement_is_put_and_undone() {
        // Lot 9q: a dimension line between two points the user tapped, bound to nothing, at an offset given by a
        // third tap; drawn with its value, moved whole, undone.
        use crate::model::Measurement;
        use crate::plan::{Family, Primitive, Symbols, drawing};
        let mut house = sample::house();
        let before = house.clone();
        let level = ground(&house);
        let (start, end) = (DVec2::new(1.5, 2.0), DVec2::new(4.0, 2.0));
        let offset = Measurement::offset_through(start, end, DVec2::new(2.5, 3.0));
        assert!((offset.in_metres() - 1.0).abs() < 1e-12, "{offset:?}");
        let measurement = Measurement::free(house.fresh_id(), start, end, offset);
        assert_eq!(measurement.bindings, [None, None]);
        assert!((measurement.length().in_metres() - 2.5).abs() < 1e-12);
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::Measurement(measurement.clone()),
                },
            )
            .unwrap();
        assert_eq!(history.undo_name(), Some("add a measurement"));
        assert_eq!(
            house.storeys[0].level.measurements.last(),
            Some(&measurement)
        );
        let values: Vec<String> = drawing(&house.storeys[0].level, Symbols::default())
            .items
            .into_iter()
            .filter(|item| {
                item.family == Family::Dimensions && item.element == Some(measurement.id)
            })
            .filter_map(|item| match item.primitive {
                Primitive::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(values, ["2.50"]);
        // Moved whole, a free measurement keeps its length; a bound one comes loose, its points no longer the
        // element's.
        let by = DVec2::new(0.5, -0.25);
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: measurement.id,
                    by,
                },
            )
            .unwrap();
        let moved = house.storeys[0].level.measurements.last().unwrap().clone();
        assert_eq!(moved.start.truncate(), start + by);
        assert_eq!(moved.end.truncate(), end + by);
        assert_eq!(moved.offset, offset);
        let bound = house.storeys[0].level.measurements[0].id;
        history
            .apply(
                &mut house,
                &Edit::Move {
                    level,
                    id: bound,
                    by,
                },
            )
            .unwrap();
        assert_eq!(
            house.storeys[0].level.measurements[0].bindings,
            [None, None]
        );
        assert_eq!(house.validate(), Vec::new());
        while history.undo(&mut house).is_some() {}
        assert_eq!(house, before);
    }
}
