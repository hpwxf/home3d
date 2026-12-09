//! The regions a level's walls enclose (lot 4i, journal/D-009): a room's outline along the walls' inner faces,
//! made by a tap inside them; a floor slab's along their outer faces. Derived from the walls' joined footprints, whose
//! openings are no gaps; nothing here is stored.

use glam::DVec2;

use super::joins::footprints;
use super::shapes::{Shape, intersection, union};
use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{Level, Room};

/// The region the walls of `level` enclose around `point`, as a room's outline: along the walls' inner faces,
/// counter-clockwise. `None` where the point is in no closed region: outside the walls, in a wall (a free-standing
/// one too), or in a space the walls leave open. Of regions nested one in another, the innermost holding the point;
/// a block of walls standing inside a region (a pillar) is not taken out of it.
#[must_use]
pub fn enclosed(level: &Level, point: DVec2) -> Option<Polygon> {
    let shapes = walls(&[level]);
    if shapes.iter().any(|shape| filled(shape, point)) {
        return None;
    }
    shapes
        .into_iter()
        .flat_map(|shape| shape.holes)
        .map(|hole| Polygon::new(hole).counter_clockwise())
        .filter(|hole| hole.contains(point))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
}

/// The outline of the walls of `levels` around `point`, as a floor slab's: along their outer faces, counter-clockwise,
/// the largest that holds the point. A storey's floor rests on the walls below it as much as it carries its own: the
/// app gives both levels, each level's walls joined among themselves. `None` where no walls stand around it.
#[must_use]
pub fn around(levels: &[&Level], point: DVec2) -> Option<Polygon> {
    walls(levels)
        .into_iter()
        .map(|shape| Polygon::new(shape.outline).counter_clockwise())
        .filter(|outline| outline.contains(point))
        .max_by(|a, b| a.area().total_cmp(&b.area()))
}

/// The room a tap at `point` makes in `level`: the region the walls enclose there ([`enclosed`]). The room that
/// overlaps that region most, by at least half the smaller of the two, is made again, keeping its identifier, its
/// name and its floor's material: a room drawn loosely is found even where the tap is not in it, and one drawn
/// across a partition is not taken for its neighbour's. Else a new room takes the identifier `fresh`, no name and
/// no floor material. `None` where the point is in no closed region.
#[must_use]
pub fn room_at(level: &Level, point: DVec2, fresh: Id) -> Option<Room> {
    let outline = enclosed(level, point)?;
    let area = outline.area();
    let room = level
        .rooms
        .iter()
        .map(|room| (overlap(&outline, &room.outline), room))
        .filter(|(shared, room)| *shared >= 0.5 * area.min(room.outline.area()))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or_else(
            || Room {
                id: fresh,
                name: String::new(),
                outline: outline.clone(),
                floor: None,
            },
            |(_, room)| room.clone(),
        );
    Some(Room { outline, ..room })
}

/// The area two polygons share.
fn overlap(a: &Polygon, b: &Polygon) -> f64 {
    intersection(&[a.points().to_vec()], &[b.points().to_vec()])
        .iter()
        .map(Shape::area)
        .sum()
}

/// Whether `point` is in the filled part of `shape`: within its outline, in none of its holes.
fn filled(shape: &Shape, point: DVec2) -> bool {
    Polygon::new(shape.outline.clone()).contains(point)
        && !shape
            .holes
            .iter()
            .any(|hole| Polygon::new(hole.clone()).contains(point))
}

/// The union of the walls' joined footprints, each level's walls joined among themselves: the walls as the plan fills
/// them, openings no gaps. Its points are the footprints' corners again where they lie within a hundredth of a
/// millimetre of one: the union rounds them to its own grid.
pub(crate) fn walls(levels: &[&Level]) -> Vec<Shape> {
    const SAME: f64 = 1e-5;
    let outlines: Vec<Vec<DVec2>> = levels
        .iter()
        .flat_map(|level| footprints(&level.walls))
        .map(|footprint| footprint.outline().points().to_vec())
        .collect();
    let corners: Vec<DVec2> = outlines.iter().flatten().copied().collect();
    let exact = |contour: Vec<DVec2>| -> Vec<DVec2> {
        contour
            .into_iter()
            .map(|point| {
                corners
                    .iter()
                    .copied()
                    .find(|corner| corner.distance(point) < SAME)
                    .unwrap_or(point)
            })
            .collect()
    };
    union(&outlines)
        .into_iter()
        .map(|shape| Shape {
            outline: exact(shape.outline),
            holes: shape.holes.into_iter().map(exact).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{around, enclosed, room_at};
    use crate::id::Id;
    use crate::sample;

    /// The bounds of `polygon`, and its area.
    fn bounds_and_area(polygon: &crate::geometry::Polygon) -> (DVec2, DVec2, f64) {
        let (low, high) = polygon.bounds().expect("points");
        (low, high, polygon.signed_area())
    }

    fn near(a: DVec2, b: DVec2) -> bool {
        a.distance(b) < 1e-12
    }

    #[test]
    fn a_tap_inside_walls_makes_the_room_their_faces_enclose() {
        // The sample's ground floor: outer walls 0.25 m thick around (0, 0) to (9, 7), a partition 0.1 m thick at
        // x = 5.7, a door in the south wall that is no gap.
        let level = &sample::house().storeys[0].level;
        let living = enclosed(level, DVec2::new(1.0, 0.3)).expect("a closed region");
        let (low, high, area) = bounds_and_area(&living);
        assert!(
            near(low, DVec2::new(0.125, 0.125)) && near(high, DVec2::new(5.65, 6.875)),
            "{living:?}"
        );
        assert!(
            (area - 5.525 * 6.75).abs() < 1e-9,
            "counter-clockwise, its area: {area}"
        );
        let kitchen = enclosed(level, DVec2::new(8.0, 6.0)).expect("a closed region");
        let (low, high, _) = bounds_and_area(&kitchen);
        assert!(
            near(low, DVec2::new(5.75, 0.125)) && near(high, DVec2::new(8.875, 6.875)),
            "{kitchen:?}"
        );
    }

    #[test]
    fn a_tap_in_a_room_makes_it_again_keeping_its_name() {
        let mut level = sample::house().storeys[0].level.clone();
        let living = level.rooms[0].clone();
        // Its outline drawn loosely: made again along the walls' faces.
        level.rooms[0].outline =
            crate::geometry::Polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(2.0, 2.0));
        let room =
            room_at(&level, DVec2::new(2.0, 2.0), Id::from_u128(99)).expect("a closed region");
        assert_eq!(
            (room.id, &room.name, room.floor),
            (living.id, &living.name, living.floor)
        );
        let (low, high, _) = bounds_and_area(&room.outline);
        assert!(near(low, DVec2::new(0.125, 0.125)) && near(high, DVec2::new(5.65, 6.875)));
        // Where no room is: a new one.
        level.rooms.clear();
        let room =
            room_at(&level, DVec2::new(2.0, 2.0), Id::from_u128(99)).expect("a closed region");
        assert_eq!(
            (room.id, room.name.as_str(), room.floor),
            (Id::from_u128(99), "", None)
        );
    }

    #[test]
    fn a_tap_outside_any_closed_region_makes_nothing() {
        let mut level = sample::house().storeys[0].level.clone();
        assert_eq!(enclosed(&level, DVec2::new(-3.0, 2.0)), None, "outside");
        assert_eq!(enclosed(&level, DVec2::new(0.0, 3.0)), None, "in a wall");
        // The east wall gone: the kitchen is open.
        let east = level.walls[1].id;
        level.walls.retain(|wall| wall.id != east);
        level.openings.retain(|opening| opening.wall != east);
        assert_eq!(
            enclosed(&level, DVec2::new(8.0, 6.0)),
            None,
            "open to the outside"
        );
        assert_eq!(
            room_at(&level, DVec2::new(8.0, 6.0), Id::from_u128(99)),
            None
        );
        assert!(
            enclosed(&level, DVec2::new(1.0, 1.0)).is_some(),
            "the living room still closed"
        );
    }

    #[test]
    fn a_floor_runs_along_the_walls_outer_faces() {
        let level = &sample::house().storeys[0].level;
        let floor = around(&[level], DVec2::new(2.0, 2.0)).expect("walls around");
        let (low, high, area) = bounds_and_area(&floor);
        assert!(
            near(low, DVec2::new(-0.125, -0.125)) && near(high, DVec2::new(9.125, 7.125)),
            "{floor:?}"
        );
        assert!(area > 0.0);
        // In a wall too, and nowhere outside.
        assert!(around(&[level], DVec2::new(0.0, 3.0)).is_some());
        assert_eq!(around(&[level], DVec2::new(-3.0, 2.0)), None);
    }

    /// A wall from `start` to `end`, 0.2 m thick, identified by `n`.
    fn wall(n: u128, start: [f64; 2], end: [f64; 2]) -> crate::model::Wall {
        crate::model::Wall {
            id: Id::from_u128(n),
            start: DVec2::from(start),
            end: DVec2::from(end),
            thickness: crate::units::Length::metres(0.2),
            height_start: crate::units::Length::metres(2.5),
            height_end: crate::units::Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
        }
    }

    /// The four walls of a square from `low` to `high`, their identifiers from `n`.
    fn square(n: u128, low: f64, high: f64) -> Vec<crate::model::Wall> {
        vec![
            wall(n, [low, low], [high, low]),
            wall(n + 1, [high, low], [high, high]),
            wall(n + 2, [high, high], [low, high]),
            wall(n + 3, [low, high], [low, low]),
        ]
    }

    #[test]
    fn of_regions_one_in_another_the_innermost_is_taken_and_a_wall_is_none() {
        let mut walls = square(1, 0.0, 10.0);
        walls.extend(square(5, 3.0, 7.0));
        let level = crate::model::Level {
            walls,
            ..crate::model::Level::default()
        };
        let inner = enclosed(&level, DVec2::new(5.0, 5.0)).expect("the inner ring");
        let (low, high, _) = bounds_and_area(&inner);
        assert!(
            near(low, DVec2::new(3.1, 3.1)) && near(high, DVec2::new(6.9, 6.9)),
            "{inner:?}"
        );
        // Between the rings: the outer region, the inner block of walls not taken out.
        let outer = enclosed(&level, DVec2::new(1.0, 1.0)).expect("the outer region");
        assert!(near(outer.bounds().unwrap().1, DVec2::new(9.9, 9.9)));
        // On the inner ring's wall: in no region.
        assert_eq!(enclosed(&level, DVec2::new(3.0, 5.0)), None);
    }

    #[test]
    fn the_room_made_again_is_the_one_overlapping_the_region_most() {
        use crate::geometry::Polygon;
        let mut level = sample::house().storeys[0].level.clone();
        // The living room drawn across the partition, a metre into the kitchen.
        level.rooms[0].outline =
            Polygon::rectangle(DVec2::new(0.125, 0.125), DVec2::new(6.6, 6.75));
        let kitchen = level.rooms[1].clone();
        let room = room_at(&level, DVec2::new(6.0, 3.0), Id::from_u128(99)).unwrap();
        assert_eq!((room.id, &room.name), (kitchen.id, &kitchen.name));
        // A room drawn small, away from the tap: found all the same.
        level.rooms[1].outline = Polygon::rectangle(DVec2::new(8.0, 6.0), DVec2::new(0.5, 0.5));
        let room = room_at(&level, DVec2::new(6.5, 1.0), Id::from_u128(99)).unwrap();
        assert_eq!(room.id, kitchen.id);
    }

    #[test]
    fn a_floor_rests_on_the_walls_below_as_on_its_own() {
        // A storey whose own walls stand on part of the one below.
        let ground = &sample::house().storeys[0].level;
        let upper = crate::model::Level {
            walls: square(50, 0.0, 4.0),
            ..crate::model::Level::default()
        };
        let floor = around(&[&upper, ground], DVec2::new(2.0, 2.0)).expect("walls around");
        let (low, high, _) = bounds_and_area(&floor);
        assert!(
            near(low, DVec2::new(-0.125, -0.125)) && near(high, DVec2::new(9.125, 7.125)),
            "{floor:?}"
        );
        // With no walls of its own, the ones below.
        let empty = crate::model::Level::default();
        assert!(around(&[&empty, ground], DVec2::new(2.0, 2.0)).is_some());
    }
}
