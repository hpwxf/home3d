//! Elements copied to another level (lot 9p, journal/D-009): the selection copied to the storey above or below, a
//! storey's walls drawn from the outer walls of the one below.

use std::collections::HashMap;

use glam::DVec2;

use super::{EditError, LevelRef, level_of, level_of_mut};
use crate::align::outer_sides;
use crate::id::Id;
use crate::model::{Level, Project, Wall};
use crate::plan::joins::NODE_TOLERANCE;
use crate::units::Length;

/// How close a wall's end must be to its storey's top, metres, to be taken as reaching it: a centimetre, for a
/// project whose walls were typed a hair off.
const AT_THE_TOP: f64 = 0.01;

/// Copies the elements `ids` of `from` into `to`, as [`super::Edit::CopyToLevel`] says; names what it did.
pub(super) fn copy_to(
    project: &mut Project,
    from: LevelRef,
    ids: &[Id],
    to: LevelRef,
    fresh: Id,
) -> Result<String, EditError> {
    if from == to {
        return Err(EditError::SameLevel);
    }
    let source = level_of(project, from).ok_or(EditError::NoLevel)?;
    level_of(project, to).ok_or(EditError::NoLevel)?;
    if let Some(&missing) = ids.iter().find(|&&id| !source.ids().any(|held| held == id)) {
        return Err(EditError::NoElement(missing));
    }
    let heights = Heights::between(project, from, to);
    let first = project.layers.first().map(|layer| layer.id);
    let copies = copies((source, first), ids, true, fresh, &heights);
    let count = copies.count();
    if count == 0 {
        return Err(EditError::NothingToCopy);
    }
    let name = format!(
        "copy {} to {}",
        if count == 1 {
            "an element".to_owned()
        } else {
            format!("{count} elements")
        },
        level_name(project, to)
    );
    copies.put_in(level_of_mut(project, to).ok_or(EditError::NoLevel)?);
    Ok(name)
}

/// Copies the outer walls of the storey under `storey` onto it, as [`super::Edit::WallsFromBelow`] says.
pub(super) fn walls_from_below(
    project: &mut Project,
    storey: Id,
    fresh: Id,
) -> Result<String, EditError> {
    let index = project
        .storeys
        .iter()
        .position(|s| s.id == storey)
        .ok_or(EditError::NoLevel)?;
    let below = index
        .checked_sub(1)
        .map(|below| &project.storeys[below])
        .ok_or(EditError::NoStoreyBelow)?;
    let upper = &project.storeys[index].level;
    let outer = outer_walls(&below.level);
    let ids: Vec<Id> = outer
        .iter()
        .filter(|wall| !upper.walls.iter().any(|drawn| overlaps(wall, drawn)))
        .map(|wall| wall.id)
        .collect();
    if ids.is_empty() {
        return Err(EditError::NoOuterWalls);
    }
    let passed = outer.len() - ids.len();
    let (from, to) = (LevelRef::Storey(below.id), LevelRef::Storey(storey));
    let heights = Heights::between(project, from, to);
    let first = project.layers.first().map(|layer| layer.id);
    let copies = copies((&below.level, first), &ids, false, fresh, &heights);
    let count = copies.count();
    copies.put_in(&mut project.storeys[index].level);
    let passed = if passed > 0 {
        format!(", {passed} drawn there already passed over")
    } else {
        String::new()
    };
    Ok(format!(
        "copy {count} outer wall{} from the storey below{passed}",
        if count == 1 { "" } else { "s" }
    ))
}

/// The level's name in an edit's name: its storey's, "storey 2" for one without a name, or "the site".
fn level_name(project: &Project, level: LevelRef) -> String {
    let LevelRef::Storey(id) = level else {
        return "the site".to_owned();
    };
    let index = project.storeys.iter().position(|s| s.id == id);
    match index.map(|index| (index, &project.storeys[index].name)) {
        Some((_, name)) if !name.is_empty() => name.clone(),
        Some((index, _)) => format!("storey {}", index + 1),
        None => String::new(),
    }
}

/// How far apart, radians, two walls' axes may turn and still lie in line: 2°, Align with the storey below's
/// tolerance.
const IN_LINE: f64 = 0.035;

/// Whether the wall `below` is drawn already by `drawn`: in line with it (within [`IN_LINE`], both ends of `below`
/// within half the thicker wall of `drawn`'s axis, their footprints overlapping) and overlapping it along it by more
/// than [`NODE_TOLERANCE`]. A wall drawn over part of the one below, or a few centimetres off it, counts.
fn overlaps(below: &Wall, drawn: &Wall) -> bool {
    let along = drawn.direction();
    if along == DVec2::ZERO || below.direction().perp_dot(along).abs() > IN_LINE.sin() {
        return false;
    }
    let reach = below.thickness.max(drawn.thickness).in_metres() / 2.0;
    let off = |p: DVec2| (p - drawn.start).perp_dot(along).abs();
    if off(below.start) > reach || off(below.end) > reach {
        return false;
    }
    let at = |p: DVec2| (p - drawn.start).dot(along);
    let (a, b) = (at(below.start), at(below.end));
    let overlap = a.max(b).min(drawn.length().in_metres()) - a.min(b).max(0.0);
    overlap > NODE_TOLERANCE
}

/// The walls of `level` with one face looking out of the storey and the other in, as Align with the storey below
/// tells them ([`crate::align::outer_side`]): its envelope, in the level's order.
fn outer_walls(level: &Level) -> Vec<&Wall> {
    level
        .walls
        .iter()
        .zip(outer_sides(level))
        .filter_map(|(wall, side)| side.map(|_| wall))
        .collect()
}

/// How a wall's height is carried from one level to another: an end at the top of its storey goes to the top of the
/// storey copied into; other ends, and any to or from the site, are kept. A storey's top is the underside of the
/// floor slab above it (the next storey's elevation less its slab's thickness, above this storey's elevation), or its
/// height for the top storey: an imported storey's height (LH3D's, the slab above stacked over it), and the
/// sample's too (its height reaching the next floor's top). A top within [`AT_THE_TOP`] of the storey's height is
/// its height exactly, LH3D's elevations being rounded.
struct Heights {
    tops: Option<(Length, Length)>,
}

impl Heights {
    fn between(project: &Project, from: LevelRef, to: LevelRef) -> Self {
        let top = |level: LevelRef| {
            let LevelRef::Storey(id) = level else {
                return None;
            };
            let index = project.storeys.iter().position(|s| s.id == id)?;
            let storey = &project.storeys[index];
            let top = project
                .storeys
                .get(index + 1)
                .map_or(storey.height, |above| {
                    let slab = above
                        .floor
                        .as_ref()
                        .map_or(Length::ZERO, |slab| slab.thickness);
                    above.elevation - slab - storey.elevation
                });
            Some(if (top - storey.height).abs().in_metres() <= AT_THE_TOP {
                storey.height
            } else {
                top
            })
        };
        Self {
            tops: top(from).zip(top(to)),
        }
    }

    fn carried(&self, height: Length) -> Length {
        match self.tops {
            Some((from, to)) if (height - from).abs().in_metres() <= AT_THE_TOP => to,
            _ => height,
        }
    }
}

/// The copies of a level's elements, with fresh identifiers, ready to be put in another level.
struct Copies(Level);

impl Copies {
    /// How many elements were copied, a wall's openings and a roof's windows among them.
    fn count(&self) -> usize {
        self.0.ids().count()
    }

    /// Puts the copies at the end of `level`'s lists of their kinds.
    fn put_in(self, level: &mut Level) {
        let Level {
            walls,
            openings,
            rooms,
            slab_openings,
            roofs,
            measurements,
            underlays,
            objects,
            panels,
            stairs,
            texts,
            hidden: _,
            layer_of,
        } = self.0;
        level.layer_of.extend(layer_of);
        level.walls.extend(walls);
        level.openings.extend(openings);
        level.rooms.extend(rooms);
        level.slab_openings.extend(slab_openings);
        level.roofs.extend(roofs);
        level.measurements.extend(measurements);
        level.underlays.extend(underlays);
        level.objects.extend(objects);
        level.panels.extend(panels);
        level.stairs.extend(stairs);
        level.texts.extend(texts);
    }
}

/// The copies of the elements `ids` of `source`, in its order, with their identifiers from `fresh` on: a wall's
/// openings with it when `openings`, a roof's windows with it; heights carried by `heights`; a measurement's ends
/// bound to an element copied re-bound to its copy, the others unbound. The copies are shown: a hidden mark stays with
/// the original. Each copy is on its original's layer, named even when it is the first, `first` (journal/D-013):
/// an edit putting what it adds on the layer chosen leaves it there.
fn copies(
    (source, first): (&Level, Option<Id>),
    ids: &[Id],
    openings: bool,
    fresh: Id,
    heights: &Heights,
) -> Copies {
    let given = |id: Id| ids.contains(&id);
    let mut next = fresh.as_u128();
    let mut renamed: HashMap<Id, Id> = HashMap::new();
    let mut new = |old: Id| {
        let id = Id::from_u128(next);
        next = next.wrapping_add(1);
        renamed.insert(old, id);
        id
    };
    let mut level = Level::default();
    for wall in source.walls.iter().filter(|w| given(w.id)) {
        let mut copy = wall.clone();
        copy.id = new(wall.id);
        copy.height_start = heights.carried(wall.height_start);
        copy.height_end = heights.carried(wall.height_end);
        if let Some(apex) = &mut copy.apex {
            apex.height = heights.carried(apex.height);
        }
        // A copy closes no gable of the level it goes to.
        copy.closes = None;
        level.walls.push(copy);
    }
    let walls: HashMap<Id, Id> = level
        .walls
        .iter()
        .zip(source.walls.iter().filter(|w| given(w.id)))
        .map(|(copy, wall)| (wall.id, copy.id))
        .collect();
    if openings {
        for opening in &source.openings {
            if let Some(&wall) = walls.get(&opening.wall) {
                let mut copy = opening.clone();
                (copy.id, copy.wall) = (new(opening.id), wall);
                level.openings.push(copy);
            }
        }
    }
    macro_rules! copied {
        ($list:ident) => {
            for element in source.$list.iter().filter(|e| given(e.id)) {
                let mut copy = element.clone();
                copy.id = new(element.id);
                level.$list.push(copy);
            }
        };
    }
    copied!(rooms);
    copied!(slab_openings);
    for roof in source.roofs.iter().filter(|r| given(r.id)) {
        let mut copy = roof.clone();
        copy.id = new(roof.id);
        for window in &mut copy.windows {
            window.id = new(window.id);
        }
        for window in copy.sides.iter_mut().flat_map(|side| &mut side.windows) {
            window.id = new(window.id);
        }
        level.roofs.push(copy);
    }
    copied!(measurements);
    copied!(underlays);
    copied!(objects);
    copied!(panels);
    copied!(stairs);
    copied!(texts);
    for (old, new) in &renamed {
        if let Some(on) = source.layer_of.get(old).copied().or(first) {
            level.layer_of.insert(*new, on);
        }
    }
    for binding in level.measurements.iter_mut().flat_map(|m| &mut m.bindings) {
        *binding = binding.and_then(|mut b| {
            b.element = *renamed.get(&b.element)?;
            Some(b)
        });
    }
    // A wall rising to a roof copied with it rises to the roof's copy; to another, to none (journal/D-005,
    // R-new-bound): the roof stays over the level copied from.
    for wall in &mut level.walls {
        wall.roof = wall.roof.and_then(|roof| renamed.get(&roof).copied());
    }
    Copies(level)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::{Edit, EditError, History, LevelRef, apply};
    use crate::id::Id;
    use crate::model::Project;
    use crate::sample;
    use crate::units::Length;

    fn storey(project: &Project, index: usize) -> LevelRef {
        LevelRef::Storey(project.storeys[index].id)
    }

    #[test]
    fn a_wall_copied_keeps_its_apex() {
        let mut house = sample::house();
        let wall = &mut house.storeys[0].level.walls[1];
        let apex = crate::model::Apex {
            along: wall.length() / 2.0,
            height: Length::metres(3.4),
        };
        wall.apex = Some(apex);
        // Closing a gable on its level: not on the level the copy goes to.
        wall.closes = Some(crate::model::Closing {
            roof: Id::from_u128(0x500),
            raised: None,
        });
        let id = wall.id;
        let fresh = house.fresh_id();
        let edit = Edit::CopyToLevel {
            from: storey(&house, 0),
            ids: vec![id],
            to: storey(&house, 1),
            fresh,
        };
        History::default().apply(&mut house, &edit).unwrap();
        let copy = house.storeys[1]
            .level
            .walls
            .iter()
            .find(|w| w.apex.is_some())
            .expect("the copy");
        assert_eq!(copy.apex, Some(apex));
        assert_eq!(copy.closes, None);
    }

    #[test]
    fn walls_copied_up_keep_their_openings() {
        let mut house = sample::house();
        let original = house.clone();
        let ground = &house.storeys[0].level;
        // The ground floor's walls, the door and the window in them going with them.
        let ids: Vec<Id> = ground.walls.iter().map(|w| w.id).collect();
        let (walls, openings) = (ground.walls.clone(), ground.openings.clone());
        let before: BTreeSet<Id> = house.storeys[1].level.ids().collect();
        let fresh = house.fresh_id();
        let edit = Edit::CopyToLevel {
            from: storey(&house, 0),
            ids,
            to: storey(&house, 1),
            fresh,
        };
        let mut history = History::default();
        history.apply(&mut house, &edit).unwrap();
        let upper = &house.storeys[1].level;
        let copies: Vec<_> = upper
            .walls
            .iter()
            .filter(|w| !before.contains(&w.id))
            .collect();
        assert_eq!(copies.len(), walls.len(), "every wall copied");
        for (wall, copy) in walls.iter().zip(&copies) {
            assert_ne!(wall.id, copy.id, "a fresh identifier");
            assert_eq!((wall.start, wall.end), (copy.start, copy.end), "in place");
            assert_eq!(wall.thickness, copy.thickness);
        }
        let opening_copies: Vec<_> = upper
            .openings
            .iter()
            .filter(|o| !before.contains(&o.id))
            .collect();
        assert_eq!(
            opening_copies.len(),
            openings.len(),
            "the openings with their walls"
        );
        for (opening, copy) in openings.iter().zip(&opening_copies) {
            let host = walls.iter().position(|w| w.id == opening.wall).unwrap();
            assert_eq!(copy.wall, copies[host].id, "re-pointed to its wall's copy");
            assert_ne!(copy.id, opening.id);
            assert_eq!(
                (copy.position, &copy.outline, &copy.filling),
                (opening.position, &opening.outline, &opening.filling)
            );
        }
        assert_eq!(
            house.storeys[0], original.storeys[0],
            "the ground floor kept"
        );
        assert_eq!(house.validate(), Vec::new());
        // One edit, undone at once.
        history.undo(&mut house);
        assert_eq!(house, original);
    }

    #[test]
    fn a_measurement_copied_is_bound_to_the_copies_and_unbound_from_the_rest() {
        let mut house = sample::house();
        let ground = &house.storeys[0].level;
        // Bound at both ends to the south wall.
        let (south, measurement) = (ground.walls[0].id, ground.measurements[0].clone());
        let fresh = house.fresh_id();
        let (from, to) = (storey(&house, 0), storey(&house, 1));
        let both = Edit::CopyToLevel {
            from,
            ids: vec![measurement.id, south],
            to,
            fresh,
        };
        let mut copied = house.clone();
        assert_eq!(
            apply(&mut copied, &both).as_deref(),
            Ok("copy 3 elements to First floor")
        );
        let upper = &copied.storeys[1].level;
        let wall = upper.walls.last().unwrap().id;
        let copy = upper.measurements.last().unwrap();
        assert!(
            copy.bindings
                .iter()
                .all(|b| b.is_some_and(|b| b.element == wall))
        );
        assert_eq!((copy.start, copy.end), (measurement.start, measurement.end));
        // Alone, its ends keep their points, unbound.
        let alone = Edit::CopyToLevel {
            from,
            ids: vec![measurement.id],
            to,
            fresh,
        };
        apply(&mut house, &alone).unwrap();
        let copy = house.storeys[1].level.measurements.last().unwrap();
        assert_eq!(copy.bindings, [None, None]);
        assert_eq!((copy.start, copy.end), (measurement.start, measurement.end));
    }

    #[test]
    fn walls_as_tall_as_their_storey_take_the_height_of_the_one_they_go_to() {
        let mut house = sample::house();
        // The ground floor's walls stop under the first floor's slab: 2.7 m less 0.2 m.
        house.storeys[1].height = Length::metres(3.0);
        let mut low = house.storeys[0].level.walls[4].clone();
        (low.id, low.height_start) = (house.fresh_id(), Length::metres(1.0));
        house.storeys[0].level.walls.push(low.clone());
        let ids: Vec<Id> = house.storeys[0].level.walls.iter().map(|w| w.id).collect();
        let edit = Edit::CopyToLevel {
            from: storey(&house, 0),
            fresh: house.fresh_id(),
            ids,
            to: storey(&house, 1),
        };
        apply(&mut house, &edit).unwrap();
        let walls = &house.storeys[1].level.walls;
        let copies = &walls[walls.len() - 6..];
        // The first floor has no storey above: its walls go up to its own height.
        for copy in &copies[..5] {
            assert_eq!(
                (copy.height_start, copy.height_end),
                (Length::metres(3.0), Length::metres(3.0))
            );
        }
        // A low end is kept; the other, at the top, follows.
        assert_eq!(
            (copies[5].height_start, copies[5].height_end),
            (Length::metres(1.0), Length::metres(3.0))
        );
        // To or from the site, every height is kept.
        let ids: Vec<Id> = house.site.walls.iter().map(|w| w.id).collect();
        let fence = house.site.walls[0].clone();
        let edit = Edit::CopyToLevel {
            from: LevelRef::Site,
            fresh: house.fresh_id(),
            ids,
            to: storey(&house, 1),
        };
        apply(&mut house, &edit).unwrap();
        let copy = house.storeys[1].level.walls.last().unwrap();
        assert_eq!(
            (copy.height_start, copy.height_end),
            (fence.height_start, fence.height_end)
        );
    }

    #[test]
    fn a_level_copied_whole_takes_every_kind_with_it() {
        let mut house = sample::house();
        let upper = &house.storeys[1].level;
        let ids: Vec<Id> = upper.ids().collect();
        let count = ids.len();
        let edit = Edit::CopyToLevel {
            from: storey(&house, 1),
            fresh: house.fresh_id(),
            ids,
            to: LevelRef::Site,
        };
        let before = house.site.ids().count();
        apply(&mut house, &edit).unwrap();
        assert_eq!(house.site.ids().count(), before + count);
        let upper = &house.storeys[1].level;
        assert_eq!(
            house.site.roofs.last().unwrap().outline,
            upper.roofs[0].outline
        );
        assert_eq!(house.site.rooms.last().unwrap().name, upper.rooms[0].name);
        assert_eq!(house.validate(), Vec::new());
    }

    #[test]
    fn a_copy_into_its_own_level_or_of_nothing_is_refused() {
        let mut house = sample::house();
        let original = house.clone();
        let ground = &house.storeys[0].level;
        let (wall, door) = (ground.walls[0].id, ground.openings[0].id);
        let copy = |ids: Vec<Id>, to| Edit::CopyToLevel {
            from: storey(&original, 0),
            ids,
            to,
            fresh: original.fresh_id(),
        };
        let upper = storey(&original, 1);
        assert_eq!(
            apply(&mut house, &copy(vec![wall], storey(&original, 0))),
            Err(EditError::SameLevel)
        );
        // A door goes only with its wall.
        assert_eq!(
            apply(&mut house, &copy(vec![door], upper)),
            Err(EditError::NothingToCopy)
        );
        assert_eq!(
            apply(&mut house, &copy(Vec::new(), upper)),
            Err(EditError::NothingToCopy)
        );
        let elsewhere = original.storeys[1].level.walls[0].id;
        assert_eq!(
            apply(&mut house, &copy(vec![elsewhere], upper)),
            Err(EditError::NoElement(elsewhere))
        );
        assert_eq!(house, original);
    }

    #[test]
    fn a_storey_s_walls_are_drawn_from_the_outer_walls_below() {
        let mut house = sample::house();
        house.storeys[1].level.walls.clear();
        let ground = house.storeys[0].level.clone();
        let edit = Edit::WallsFromBelow {
            storey: house.storeys[1].id,
            fresh: house.fresh_id(),
        };
        let mut history = History::default();
        history.apply(&mut house, &edit).unwrap();
        assert_eq!(
            history.undo_name(),
            Some("copy 4 outer walls from the storey below")
        );
        let upper = &house.storeys[1].level;
        // The four outer walls, not the partition, and none of their openings.
        assert_eq!(upper.walls.len(), 4);
        for (wall, copy) in ground.walls[..4].iter().zip(&upper.walls) {
            assert_eq!(
                (wall.start, wall.end, wall.thickness),
                (copy.start, copy.end, copy.thickness)
            );
        }
        assert_eq!(upper.openings, Vec::new());
        // Drawn already: a second time copies nothing.
        let again = Edit::WallsFromBelow {
            storey: house.storeys[1].id,
            fresh: house.fresh_id(),
        };
        assert_eq!(
            history.apply(&mut house, &again),
            Err(EditError::NoOuterWalls)
        );
        let lowest = Edit::WallsFromBelow {
            storey: house.storeys[0].id,
            fresh: house.fresh_id(),
        };
        assert_eq!(
            history.apply(&mut house, &lowest),
            Err(EditError::NoStoreyBelow)
        );
        // Walls that enclose nothing have no outside to tell.
        house.storeys[0].level.walls.truncate(2);
        house.storeys[0].level.openings.clear();
        house.storeys[1].level.walls.clear();
        assert_eq!(
            history.apply(&mut house, &again),
            Err(EditError::NoOuterWalls)
        );
    }

    #[test]
    fn walls_of_an_imported_storey_reaching_its_top_take_the_top_of_the_one_they_go_to() {
        // As the LH3D importer builds storeys: walls as tall as the storey, the next storey's elevation past it by
        // the slab above's thickness, give or take LH3D's own rounding (a tenth of a micrometre on the user's
        // project); elevations that do not add up exactly in binary.
        let mut house = sample::house();
        let (elevation, height, slab) = (0.37, 2.61, 0.23);
        house.storeys[0].elevation = Length::metres(elevation);
        house.storeys[0].height = Length::metres(height);
        house.storeys[1].elevation = Length::metres(elevation + height + slab + 1e-7);
        house.storeys[1].height = Length::metres(2.4);
        house.storeys[1].floor.as_mut().unwrap().thickness = Length::metres(slab);
        for wall in &mut house.storeys[0].level.walls {
            (wall.height_start, wall.height_end) = (Length::metres(height), Length::metres(height));
        }
        house.storeys[1].level.walls.clear();
        let edit = Edit::WallsFromBelow {
            storey: house.storeys[1].id,
            fresh: house.fresh_id(),
        };
        apply(&mut house, &edit).unwrap();
        // The first floor is the top storey: its top is its height.
        let walls = &house.storeys[1].level.walls;
        assert_eq!(walls.len(), 4);
        for wall in walls {
            assert_eq!(
                (wall.height_start, wall.height_end),
                (Length::metres(2.4), Length::metres(2.4))
            );
        }
        // Copied back down, they reach the ground floor's top again.
        let ids = walls.iter().map(|w| w.id).collect();
        let down = Edit::CopyToLevel {
            from: storey(&house, 1),
            ids,
            to: storey(&house, 0),
            fresh: house.fresh_id(),
        };
        apply(&mut house, &down).unwrap();
        // Exactly: the storey's height, not the elevations' sum.
        let copy = house.storeys[0].level.walls.last().unwrap();
        assert_eq!(copy.height_start, Length::metres(height));
    }

    #[test]
    fn the_sample_s_top_storey_s_walls_under_its_roof_keep_their_height() {
        // The first floor's walls stand 2.3 m tall under its roof, below its 2.5 m top: copied down, kept as drawn.
        let mut house = sample::house();
        let ids: Vec<Id> = house.storeys[1].level.walls.iter().map(|w| w.id).collect();
        let edit = Edit::CopyToLevel {
            from: storey(&house, 1),
            ids,
            to: storey(&house, 0),
            fresh: house.fresh_id(),
        };
        apply(&mut house, &edit).unwrap();
        let copy = house.storeys[0].level.walls.last().unwrap();
        assert_eq!(
            (copy.height_start, copy.height_end),
            (Length::metres(2.3), Length::metres(2.3))
        );
    }

    #[test]
    fn walls_below_overlapping_a_wall_already_drawn_are_passed_over() {
        let mut house = sample::house();
        let upper = &mut house.storeys[1].level;
        // The south wall drawn halfway only, the east wall 2 cm off the one below; north and west gone.
        upper.walls[0].end.x = 4.5;
        upper.walls[1].start.x += 0.02;
        upper.walls[1].end.x += 0.02;
        upper.walls.truncate(2);
        let edit = Edit::WallsFromBelow {
            storey: house.storeys[1].id,
            fresh: house.fresh_id(),
        };
        assert_eq!(
            apply(&mut house, &edit).as_deref(),
            Ok("copy 2 outer walls from the storey below, 2 drawn there already passed over")
        );
        let ground = &house.storeys[0].level.walls;
        let upper = &house.storeys[1].level.walls;
        assert_eq!(upper.len(), 4);
        assert_eq!(
            (upper[2].start, upper[3].start),
            (ground[2].start, ground[3].start)
        );
    }
}
