//! Edits of rooms (journal/D-009): a room cut in two, two rooms merged; and the tests of the edits of rooms,
//! slab openings and floor slabs.

use glam::DVec2;

use super::EditError;
use crate::id::Id;
use crate::model::{Level, Room};

/// Cuts the room `room` of `level` along `cut`: the larger part keeps it, the other becomes the room `new`, nameless,
/// with the same floor.
pub(super) fn split_room(
    level: &mut Level,
    room: Id,
    cut: &[DVec2],
    new: Id,
) -> Result<String, EditError> {
    let index = level
        .rooms
        .iter()
        .position(|r| r.id == room)
        .ok_or(EditError::NoElement(room))?;
    let (one, other) = level.rooms[index]
        .outline
        .split(cut)
        .ok_or(EditError::NotACut)?;
    let (larger, smaller) = if one.area() >= other.area() {
        (one, other)
    } else {
        (other, one)
    };
    if level.hidden.contains(&room) {
        level.hidden.insert(new);
    }
    let kept = &mut level.rooms[index];
    kept.outline = larger.counter_clockwise();
    let part = Room {
        id: new,
        name: String::new(),
        outline: smaller.counter_clockwise(),
        floor: kept.floor,
        floor_offset: kept.floor_offset,
    };
    level.rooms.insert(index + 1, part);
    // The new part on its source's layer (journal/D-new-layers).
    if let Some(&on) = level.layer_of.get(&room) {
        level.layer_of.insert(new, on);
    }
    Ok("cut a room".to_owned())
}

/// Merges the room `other` of `level` into `keep`: one outline over both and the strips between their edges that face
/// across a wall at most ([`bridges`]), a hole narrower than that filled too (where a wall turns between them); its
/// corners theirs again where the union rounded them, none left in line along the seam.
pub(super) fn merge_rooms(level: &mut Level, keep: Id, other: Id) -> Result<String, EditError> {
    const SAME: f64 = 1e-5;
    let find = |id: Id| {
        level
            .rooms
            .iter()
            .position(|r| r.id == id)
            .ok_or(EditError::NoElement(id))
    };
    let (kept, merged) = (find(keep)?, find(other)?);
    if kept == merged {
        return Err(EditError::SameRoom);
    }
    // Merged at one height, one of the floors would move unasked: the user sets them level first (lot 9x).
    if level.rooms[kept].floor_offset != level.rooms[merged].floor_offset {
        return Err(EditError::FloorsDiffer);
    }
    let first = level.rooms[kept].outline.clone().counter_clockwise();
    let second = level.rooms[merged].outline.clone().counter_clockwise();
    // Rooms facing each other across a wall, or a hair apart where they were drawn askew: the strip between their
    // facing edges joins them, as wide as the level's thickest wall at most.
    let reach = level
        .walls
        .iter()
        .map(|wall| wall.thickness.in_metres())
        .fold(0.0, f64::max)
        + MERGE_SLACK;
    let mut pieces = vec![first.points().to_vec(), second.points().to_vec()];
    pieces.extend(bridges(first.points(), second.points(), reach));
    // A room cut again from its seam has a corner on the seam its neighbour lacks, a hair off the line: each piece
    // takes the others' corners lying on its edges, and a seam is the same points on both sides.
    let all: Vec<DVec2> = pieces.iter().flatten().copied().collect();
    let outlines: Vec<Vec<DVec2>> = pieces
        .iter()
        .map(|piece| with_corners_on(piece, &all))
        .collect();
    let corners: Vec<DVec2> = outlines.iter().flatten().copied().collect();
    let shapes = crate::plan::shapes::union(&outlines);
    let [shape] = &shapes[..] else {
        return Err(EditError::NotTouching);
    };
    // Where the wall between them turns, its corner is left out of the strips, enclosed: a hole no wider than a wall
    // is filled; a wider one is the rooms'.
    if shape.holes.iter().any(|hole| narrowness(hole) > reach) {
        return Err(EditError::MergeLeavesHole);
    }
    let outline: Vec<DVec2> = shape
        .outline
        .iter()
        .map(|point| {
            corners
                .iter()
                .copied()
                .find(|corner| corner.distance(*point) < SAME)
                .unwrap_or(*point)
        })
        .collect();
    level.rooms[kept].outline = crate::geometry::Polygon::new(outline)
        .simplified()
        .counter_clockwise();
    level.rooms.remove(merged);
    Ok("merge rooms".to_owned())
}

/// How much wider than the level's thickest wall a gap between two rooms merged may be: rooms drawn a little apart
/// (metres).
const MERGE_SLACK: f64 = 0.02;

/// How wide a closed contour is: twice its area over its perimeter, its width for a long strip, its side for a square
/// (metres).
fn narrowness(contour: &[DVec2]) -> f64 {
    let perimeter: f64 = (0..contour.len())
        .map(|i| contour[i].distance(contour[(i + 1) % contour.len()]))
        .sum();
    if perimeter <= 0.0 {
        return 0.0;
    }
    2.0 * crate::plan::shapes::signed_area(contour).abs() / perimeter
}

/// The strips between the edges of `first` and `second` (both counter-clockwise) that face each other: parallel
/// within a degree, `second`'s outside `first` within `reach`, each strip where their lengths overlap, along `reach`
/// at least, `second`'s edge crossing into `first` by `reach` at most (rooms drawn askew, overlapping a hair). A strip
/// is four points: two on `first`'s edge, two on `second`'s.
fn bridges(first: &[DVec2], second: &[DVec2], reach: f64) -> Vec<Vec<DVec2>> {
    const SEAM: f64 = 1e-6;
    let parallel = 1f64.to_radians().cos();
    let edges = |points: &[DVec2]| -> Vec<(DVec2, DVec2)> {
        (0..points.len())
            .map(|i| (points[i], points[(i + 1) % points.len()]))
            .filter(|(a, b)| a.distance(*b) > SEAM)
            .collect()
    };
    let mut strips = Vec::new();
    for (a0, a1) in edges(first) {
        let length = a0.distance(a1);
        let along = (a1 - a0) / length;
        // Outward, the outline turning counter-clockwise.
        let out = DVec2::new(along.y, -along.x);
        for (b0, b1) in edges(second) {
            if (b1 - b0).normalize().dot(along) > -parallel {
                continue;
            }
            let (off0, off1) = ((b0 - a0).dot(out), (b1 - a0).dot(out));
            let (nearest, furthest) = (off0.min(off1), off0.max(off1));
            if furthest > reach || nearest < -reach || furthest <= SEAM {
                continue;
            }
            let (t0, t1) = ((b0 - a0).dot(along), (b1 - a0).dot(along));
            let (low, high) = (t0.min(t1).max(0.0), t0.max(t1).min(length));
            // Facing along less than a wall's thickness: rooms meeting by a corner, no strip.
            if high - low < reach {
                continue;
            }
            // The point of `first`'s edge, then of `second`'s, `t` along `first`'s; their own ends where they are.
            let on_first = |t: f64| match t {
                t if t <= 0.0 => a0,
                t if t >= length => a1,
                t => a0 + along * t,
            };
            let on_second = |t: f64| {
                if (t - t0).abs() <= SEAM {
                    b0
                } else if (t - t1).abs() <= SEAM {
                    b1
                } else {
                    b0 + (b1 - b0) * ((t - t0) / (t1 - t0))
                }
            };
            // Where `second`'s edge crosses `first`'s, the strip crosses itself: its two triangles, each filled under the
            // union's non-zero rule, the one inside `first` adding nothing.
            strips.push(vec![
                on_first(low),
                on_first(high),
                on_second(high),
                on_second(low),
            ]);
        }
    }
    strips
}

/// `outline` with those of `others` lying on its edges, within a micrometre and away from its own corners, put in
/// as corners of its own, in order along each edge.
fn with_corners_on(outline: &[DVec2], others: &[DVec2]) -> Vec<DVec2> {
    const SEAM: f64 = 1e-6;
    let mut points = Vec::with_capacity(outline.len() + others.len());
    for (index, &start) in outline.iter().enumerate() {
        let end = outline[(index + 1) % outline.len()];
        points.push(start);
        let edge = end - start;
        let length = edge.length();
        if length <= SEAM {
            continue;
        }
        let direction = edge / length;
        let mut on: Vec<(f64, DVec2)> = others
            .iter()
            .filter_map(|&point| {
                let along = (point - start).dot(direction);
                let off = (point - start).perp_dot(direction).abs();
                (along > SEAM && along < length - SEAM && off <= SEAM).then_some((along, point))
            })
            .collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.extend(on.into_iter().map(|(_, point)| point));
    }
    points
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use proptest::prelude::*;

    use crate::edit::tests::ground;
    use crate::edit::{Edit, EditError, Element, History};
    use crate::id::Id;
    use crate::model::Project;
    use crate::sample;

    /// The volume of the floor slab of `house`'s storey `index`, as the 3D view builds it.
    fn slab_volume(house: &Project, index: usize) -> f64 {
        crate::solid::project(
            house,
            &std::collections::BTreeMap::new(),
            &crate::library::Library::default(),
        )[index + 1]
            .parts
            .iter()
            .filter(|part| part.surface == crate::solid::Surface::Slab)
            .map(|part| part.mesh.volume())
            .sum()
    }

    #[test]
    fn a_slab_opening_drawn_opens_the_slab() {
        use crate::geometry::Polygon;
        use crate::model::SlabOpening;
        let mut house = sample::house();
        let level = ground(&house);
        let before = slab_volume(&house, 0);
        let hole = SlabOpening {
            id: house.fresh_id(),
            outline: Polygon::rectangle(DVec2::new(2.0, 2.0), DVec2::new(1.0, 1.5)),
        };
        History::default()
            .apply(
                &mut house,
                &Edit::Put {
                    level,
                    element: Element::SlabOpening(hole),
                },
            )
            .unwrap();
        let thickness = house.storeys[0]
            .floor
            .as_ref()
            .unwrap()
            .thickness
            .in_metres();
        let lost = before - slab_volume(&house, 0);
        assert!((lost - 1.5 * thickness).abs() < 1e-9, "{lost}");
    }

    #[test]
    fn a_storey_s_floor_follows_its_edited_outline() {
        let mut house = sample::house();
        let storey = house.storeys[0].id;
        // Along the walls' outer faces, as the Slab tool fills it.
        let outline =
            crate::plan::regions::around(&[&house.storeys[0].level], DVec2::new(2.0, 2.0)).unwrap();
        let mut floor = house.storeys[0].floor.clone().unwrap();
        floor.outline = outline.clone();
        History::default()
            .apply(
                &mut house,
                &Edit::SetFloor {
                    storey,
                    floor: Some(floor.clone()),
                },
            )
            .unwrap();
        let expected = outline.area() * floor.thickness.in_metres();
        assert!((slab_volume(&house, 0) - expected).abs() < 1e-9);
        assert!((outline.area() - 9.25 * 7.25).abs() < 1e-9);
    }

    #[test]
    fn a_room_cut_edge_to_edge_makes_two() {
        let mut house = sample::house();
        let level = ground(&house);
        let living = house.storeys[0].level.rooms[0].clone();
        let new = Id::from_u128(0xc0_0003);
        // Across the living room (0.125..5.625 by 0.2..6.8), at y = 4, from edge to edge.
        let cut = vec![DVec2::new(0.125, 4.0), DVec2::new(5.625, 4.0)];
        History::default()
            .apply(
                &mut house,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut,
                    new,
                },
            )
            .unwrap();
        let rooms = &house.storeys[0].level.rooms;
        let kept = rooms.iter().find(|r| r.id == living.id).unwrap();
        let other = rooms.iter().find(|r| r.id == new).unwrap();
        assert_eq!(
            (kept.name.as_str(), other.floor),
            (living.name.as_str(), living.floor)
        );
        // The larger part keeps the name: 5.5 by 3.8 against 5.5 by 2.8.
        assert!(
            (kept.outline.area() - 5.5 * 3.8).abs() < 1e-9,
            "{:?}",
            kept.outline
        );
        assert!(
            (other.outline.area() - 5.5 * 2.8).abs() < 1e-9,
            "{:?}",
            other.outline
        );
        // Hidden, its other part hidden too.
        let mut hidden = sample::house();
        hidden.storeys[0].level.hidden.insert(living.id);
        let cut = vec![DVec2::new(0.125, 4.0), DVec2::new(5.625, 4.0)];
        History::default()
            .apply(
                &mut hidden,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut,
                    new,
                },
            )
            .unwrap();
        assert!(hidden.storeys[0].level.hidden.contains(&new));
        // A cut that does not reach the edge: refused.
        let short = vec![DVec2::new(0.125, 2.0), DVec2::new(3.0, 2.0)];
        assert_eq!(
            History::default().apply(
                &mut house,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut: short,
                    new: Id::from_u128(9)
                }
            ),
            Err(EditError::NotACut)
        );
    }

    #[test]
    fn two_rooms_touching_merge_into_one() {
        // The living room split at y = 4, then merged back: one room, its outline as before.
        let mut house = sample::house();
        let level = ground(&house);
        let living = house.storeys[0].level.rooms[0].clone();
        let new = Id::from_u128(0xc0_0003);
        let cut = vec![DVec2::new(0.125, 4.0), DVec2::new(5.625, 4.0)];
        let mut history = History::default();
        history
            .apply(
                &mut house,
                &Edit::SplitRoom {
                    level,
                    room: living.id,
                    cut,
                    new,
                },
            )
            .unwrap();
        history
            .apply(
                &mut house,
                &Edit::MergeRooms {
                    level,
                    keep: living.id,
                    other: new,
                },
            )
            .unwrap();
        let rooms = &house.storeys[0].level.rooms;
        assert_eq!(rooms.len(), 2, "the kitchen and the living room");
        let merged = rooms.iter().find(|r| r.id == living.id).unwrap();
        assert!((merged.outline.area() - living.outline.area()).abs() < 1e-9);
        assert_eq!(
            merged.outline.points().len(),
            4,
            "no point left on the seam: {:?}",
            merged.outline
        );
        assert_eq!(
            (merged.name.as_str(), merged.floor),
            (living.name.as_str(), living.floor)
        );
        let kitchen = rooms.iter().find(|r| r.id != living.id).unwrap().id;
        // With itself: refused.
        assert_eq!(
            history.apply(
                &mut house,
                &Edit::MergeRooms {
                    level,
                    keep: living.id,
                    other: living.id
                }
            ),
            Err(EditError::SameRoom)
        );
        // The kitchen, across the partition (0.1 m thick, 0.125 m between the rooms' edges): merged, the floor under
        // the partition, the partition kept.
        let walls = house.storeys[0].level.walls.len();
        let area = |house: &Project, id: Id| {
            house.storeys[0]
                .level
                .rooms
                .iter()
                .find(|r| r.id == id)
                .unwrap()
                .outline
                .area()
        };
        let both = area(&house, living.id) + area(&house, kitchen);
        history
            .apply(
                &mut house,
                &Edit::MergeRooms {
                    level,
                    keep: living.id,
                    other: kitchen,
                },
            )
            .unwrap();
        let level_after = &house.storeys[0].level;
        assert_eq!(level_after.rooms.len(), 1);
        assert_eq!(level_after.walls.len(), walls);
        let merged = &level_after.rooms[0].outline;
        assert_eq!(merged.points().len(), 4, "{merged:?}");
        assert!(
            (merged.area() - (both + 0.125 * 6.6)).abs() < 1e-9,
            "{merged:?}"
        );
    }

    #[test]
    fn rooms_merge_across_a_wall_or_a_slight_misalignment_and_no_further() {
        use crate::geometry::Polygon;
        use crate::model::Room;
        let room = |n: u128, points: &[(f64, f64)]| Room {
            id: Id::from_u128(n),
            name: String::new(),
            outline: Polygon::new(points.iter().map(|&(x, y)| DVec2::new(x, y)).collect()),
            floor: None,
            floor_offset: crate::units::Length::ZERO,
        };
        let merge = |east: Room| {
            let mut house = sample::house();
            let level = ground(&house);
            let rooms = &mut house.storeys[0].level.rooms;
            rooms.truncate(1);
            let west = rooms[0].id;
            rooms.push(east);
            History::default()
                .apply(
                    &mut house,
                    &Edit::MergeRooms {
                        level,
                        keep: west,
                        other: Id::from_u128(7),
                    },
                )
                .map(|_| house.storeys[0].level.rooms[0].outline.clone())
        };
        // The living room's east edge at x = 5.625, from y = 0.2 to 6.8; the level's thickest wall 0.25 m.
        // Turned by a fraction of a degree, 3 to 5 mm off: merged, the sliver between filled, eight corners.
        let slight = merge(room(
            7,
            &[(5.628, 1.0), (7.0, 1.0), (7.0, 5.0), (5.630, 5.0)],
        ))
        .unwrap();
        let sliver = f64::midpoint(0.003, 0.005) * 4.0;
        assert!(
            (slight.area() - (5.5 * 6.6 + 5.484 + sliver)).abs() < 1e-9,
            "{slight:?}"
        );
        assert_eq!(slight.points().len(), 8, "{slight:?}");
        // Askew and overlapping it by 2 mm at one end: no notch left.
        let askew = merge(room(
            7,
            &[(5.623, 1.0), (7.0, 1.0), (7.0, 5.0), (5.627, 5.0)],
        ))
        .unwrap();
        assert_eq!(askew.points().len(), 8, "{askew:?}");
        // Turned by 2 degrees, within reach all along: not facing, refused.
        let turned = 5.635 + 4.0 * 2f64.to_radians().tan();
        assert_eq!(
            merge(room(
                7,
                &[(5.635, 1.0), (7.0, 1.0), (7.0, 5.0), (turned, 5.0)]
            )),
            Err(EditError::NotTouching)
        );
        // Across 0.26 m, within the thickest wall and its slack: merged, the strip between filled where they face.
        let across = merge(room(
            7,
            &[(5.885, 1.0), (7.0, 1.0), (7.0, 5.0), (5.885, 5.0)],
        ))
        .unwrap();
        assert!(
            (across.area() - (5.5 * 6.6 + 1.375 * 4.0)).abs() < 1e-9,
            "{across:?}"
        );
        // Across 0.4 m: no wall that thick, refused.
        assert_eq!(
            merge(room(
                7,
                &[(6.025, 1.0), (7.0, 1.0), (7.0, 5.0), (6.025, 5.0)]
            )),
            Err(EditError::NotTouching)
        );
        // Beside it, facing none of its edges (past its north-east corner): refused.
        assert_eq!(
            merge(room(7, &[(5.7, 6.9), (7.0, 6.9), (7.0, 8.0), (5.7, 8.0)])),
            Err(EditError::NotTouching)
        );
        // Facing it along a centimetre only, across a wall's junction: no neck between them, refused.
        assert_eq!(
            merge(room(
                7,
                &[(5.875, 6.79), (7.0, 6.79), (7.0, 8.0), (5.875, 8.0)]
            )),
            Err(EditError::NotTouching)
        );
    }

    #[test]
    fn rooms_merge_round_the_corner_of_a_wall_between_them() {
        use crate::geometry::Polygon;
        use crate::model::Room;
        let room = |n: u128, points: &[(f64, f64)]| Room {
            id: Id::from_u128(n),
            name: String::new(),
            outline: Polygon::new(points.iter().map(|&(x, y)| DVec2::new(x, y)).collect()),
            floor: None,
            floor_offset: crate::units::Length::ZERO,
        };
        let merge = |first: Room, second: Room| {
            let mut house = sample::house();
            let level = ground(&house);
            house.storeys[0].level.rooms = vec![first, second];
            History::default()
                .apply(
                    &mut house,
                    &Edit::MergeRooms {
                        level,
                        keep: Id::from_u128(1),
                        other: Id::from_u128(2),
                    },
                )
                .map(|_| house.storeys[0].level.rooms[0].outline.clone())
        };
        // A room in the corner of an L, the L's wall (0.25 m) turning between them: the corner's square filled.
        let l = room(
            1,
            &[
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 5.0),
                (5.0, 5.0),
                (5.0, 10.0),
                (0.0, 10.0),
            ],
        );
        let corner = room(2, &[(5.25, 5.25), (10.0, 5.25), (10.0, 10.0), (5.25, 10.0)]);
        let merged = merge(l, corner).unwrap();
        assert!((merged.area() - 100.0).abs() < 1e-9, "{merged:?}");
        // In a U, walls on three sides.
        let u = room(
            1,
            &[
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 10.0),
                (7.0, 10.0),
                (7.0, 3.0),
                (3.0, 3.0),
                (3.0, 10.0),
                (0.0, 10.0),
            ],
        );
        let inside = room(2, &[(3.25, 3.25), (6.75, 3.25), (6.75, 10.0), (3.25, 10.0)]);
        let merged = merge(u, inside).unwrap();
        assert!((merged.area() - 100.0).abs() < 1e-9, "{merged:?}");
    }

    #[test]
    fn rooms_merged_round_a_hole_are_refused_and_so_is_a_shared_corner() {
        use crate::geometry::Polygon;
        use crate::model::Room;
        let room = |n: u128, points: &[(f64, f64)]| Room {
            id: Id::from_u128(n),
            name: String::new(),
            outline: Polygon::new(points.iter().map(|&(x, y)| DVec2::new(x, y)).collect()),
            floor: None,
            floor_offset: crate::units::Length::ZERO,
        };
        let mut house = sample::house();
        let level = ground(&house);
        // A U and the bar across its mouth: a hole between them.
        let u = room(
            1,
            &[
                (0.0, 0.0),
                (3.0, 0.0),
                (3.0, 3.0),
                (2.0, 3.0),
                (2.0, 1.0),
                (1.0, 1.0),
                (1.0, 3.0),
                (0.0, 3.0),
            ],
        );
        let bar = room(2, &[(0.0, 3.0), (3.0, 3.0), (3.0, 4.0), (0.0, 4.0)]);
        // A square sharing only the bar's corner.
        let corner = room(3, &[(3.0, 4.0), (4.0, 4.0), (4.0, 5.0), (3.0, 5.0)]);
        house.storeys[0].level.rooms = vec![u, bar, corner];
        let merge = |keep: u128, other: u128| Edit::MergeRooms {
            level,
            keep: Id::from_u128(keep),
            other: Id::from_u128(other),
        };
        assert_eq!(
            History::default().apply(&mut house, &merge(1, 2)),
            Err(EditError::MergeLeavesHole)
        );
        assert_eq!(
            History::default().apply(&mut house, &merge(2, 3)),
            Err(EditError::NotTouching)
        );
    }

    proptest! {
        #[test]
        fn a_room_cut_twice_merges_back_across_its_seam(
            west in 1.0..6.0, east in 1.0..6.0, along in 0.05..0.95, slant in -1.0..1.0,
        ) {
            // The living room (x from 0.125 to 5.625, y from 0.2 to 6.8) cut from its west edge to its east, its points
            // as the app gives them, through `f32`; then its part above cut again from a point of the seam up to its
            // top edge. The part below merges with each of the two above: they share a stretch of the seam.
            let through_f32 = |point: DVec2| point.as_vec2().as_dvec2();
            let mut house = sample::house();
            let level = ground(&house);
            let living = house.storeys[0].level.rooms[0].clone();
            let (start, end) = (
                through_f32(DVec2::new(0.125, west)),
                through_f32(DVec2::new(5.625, east)),
            );
            let first = Id::from_u128(0xd0_0001);
            let mut history = History::default();
            history
                .apply(&mut house, &Edit::SplitRoom { level, room: living.id, cut: vec![start, end], new: first })
                .unwrap();
            let rooms = &house.storeys[0].level.rooms;
            let outline = |id: Id| rooms.iter().find(|room| room.id == id).unwrap().outline.clone();
            let (above, below) = if outline(first).points().iter().any(|p| p.y > 6.7) {
                (first, living.id)
            } else {
                (living.id, first)
            };
            let above_outline = outline(above);
            let on = above_outline.closest(through_f32(start + (end - start) * along)).unwrap();
            let top = above_outline.closest(DVec2::new(on.x + slant, 6.8)).unwrap();
            prop_assume!(top.y > 6.79 && (top.x - 0.125).abs() > 0.05 && (top.x - 5.625).abs() > 0.05);
            let second = Id::from_u128(0xd0_0002);
            history
                .apply(&mut house, &Edit::SplitRoom { level, room: above, cut: vec![on, top], new: second })
                .unwrap();
            for other in [above, second] {
                let mut merged = house.clone();
                let area = |house: &Project, id: Id| {
                    house.storeys[0].level.rooms.iter().find(|room| room.id == id).unwrap().outline.area()
                };
                let both = area(&merged, below) + area(&merged, other);
                History::default()
                    .apply(&mut merged, &Edit::MergeRooms { level, keep: below, other })
                    .map_err(|error| TestCaseError::fail(format!("{other:?}: {error}")))?;
                prop_assert!((area(&merged, below) - both).abs() < 1e-6);
            }
        }
    }
}
