//! Split levels (lot 9x, journal/D-005): a room's floor raised or lowered within its storey, the slab under its zone
//! and what stands in it following, a doorway at the higher of its two floors, a riser where floors of two heights
//! meet off the walls; the offset an edit of its own. On the sample house, its kitchen raised or lowered one riser,
//! and on a house laid out as the user's: a landing and four rooms, each a riser above or below it.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use glam::{DVec2, DVec3};
use h3d_core::edit::{Edit, EditError, Element, History, LevelRef, apply};
use h3d_core::geometry::Polygon;
use h3d_core::id::Id;
use h3d_core::library::Library;
use h3d_core::model::{FillingKind, Level, Object, Opening, Project, Room, Wall, WallMaterials};
use h3d_core::plan::{Family, Primitive, Symbols};
use h3d_core::solid::{self, Solids, Surface};
use h3d_core::units::{Angle, Length};
use h3d_core::{Bundle, floors, sample};

/// One riser, metres.
const RISER: f64 = 0.17;

/// How far a room's floor lies over its slab's top (journal/D-008, R3).
const OVER_SLAB: f64 = 0.005;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// `metres` in whole millimetres.
#[expect(clippy::cast_possible_truncation, reason = "millimetres of a house")]
fn mm(metres: f64) -> i64 {
    (metres * 1000.0).round() as i64
}

/// The sample's ground floor's kitchen: from 5.75 to 8.875 along `x`, 0.2 to 6.8 along `y`, east of the partition
/// at `x` 5.7, 0.1 thick; the outer walls' faces at 0.125 and 6.875 leave a strip of 7.5 cm south and north of it.
fn kitchen(project: &Project) -> Room {
    project.storeys[0].level.rooms[1].clone()
}

/// The sample with its kitchen's floor `offset` metres above the ground floor's.
fn with_kitchen_at(offset: f64) -> Bundle {
    let mut bundle = sample::bundle();
    bundle.project.storeys[0].level.rooms[1].floor_offset = Length::metres(offset);
    bundle
}

/// A door, 0.9 m wide and 2.1 m high, in the sample's partition between the living room and the kitchen, its middle
/// 3.5 m from its start: from 3.05 to 3.95 along `y`.
fn door_through_the_partition(bundle: &mut Bundle) -> Id {
    let id = bundle.project.fresh_id();
    let level = &mut bundle.project.storeys[0].level;
    let door = Opening::new(id, &level.walls[4], FillingKind::Door, Length::metres(3.5));
    level.openings.push(door);
    id
}

/// The ground floor's solids, with no library.
fn ground(bundle: &Bundle) -> Solids {
    storey_solids(&bundle.project)
}

/// The first storey's solids, with no library.
fn storey_solids(project: &Project) -> Solids {
    solid::project(
        project,
        &std::collections::BTreeMap::new(),
        &Library::default(),
    )
    .swap_remove(1)
}

/// The box around the parts of `element` that are `surface`.
fn bounds_of(solids: &Solids, element: Id, surface: Surface) -> (DVec3, DVec3) {
    solids
        .of(element)
        .filter(|part| part.surface == surface)
        .filter_map(|part| part.mesh.bounds())
        .reduce(|(low, high), (l, h)| (low.min(l), high.max(h)))
        .unwrap()
}

/// The volume of the storey's floor slab, its top, edges and underside together.
fn slab_volume(solids: &Solids) -> f64 {
    solids
        .parts
        .iter()
        .filter(|part| matches!(part.slot, Some(h3d_core::model::MaterialSlot::Slab(_))))
        .map(|part| part.mesh.volume())
        .sum()
}

/// The heights of the slab's top over `point`, the rooms' floors left out, highest first.
fn slab_tops_at(solids: &Solids, point: DVec2) -> Vec<f64> {
    tops_at(
        solids
            .parts
            .iter()
            .filter(|part| matches!(part.slot, Some(h3d_core::model::MaterialSlot::Slab(_)))),
        point,
    )
}

/// The heights of the faces of `parts` turned up over `point`, highest first.
fn tops_at<'a>(parts: impl Iterator<Item = &'a h3d_core::solid::Part>, point: DVec2) -> Vec<f64> {
    let mut tops: Vec<f64> = parts
        .flat_map(|part| part.mesh.corners())
        .filter(|[a, b, c]| {
            let flat = close(a.z, b.z) && close(a.z, c.z) && (*b - *a).cross(*c - *a).z > 0.0;
            let [a, b, c] = [a.truncate(), b.truncate(), c.truncate()];
            let sides = [
                (b - a).perp_dot(point - a),
                (c - b).perp_dot(point - b),
                (a - c).perp_dot(point - c),
            ];
            flat && sides.iter().all(|&side| side >= 0.0)
        })
        .map(|[a, ..]| a.z)
        .collect();
    tops.sort_by(|a, b| b.total_cmp(a));
    tops.dedup_by(|a, b| close(*a, *b));
    tops
}

/// The heights of the reveals of the wall `wall`, millimetres, once each.
fn reveal_heights(solids: &Solids, wall: Id) -> Vec<i64> {
    let mut heights: Vec<i64> = solids
        .of(wall)
        .filter(|part| part.surface == Surface::Reveal)
        .flat_map(|part| part.mesh.positions.iter().map(|p| mm(p.z)))
        .collect();
    heights.sort_unstable();
    heights.dedup();
    heights
}

/// A box with no mesh standing at `at`, its bottom `z` above the floor it stands on.
fn a_box(id: Id, name: &str, at: DVec3, size: DVec3) -> Object {
    Object {
        id,
        name: name.to_owned(),
        asset: None,
        position: at,
        rotation: Angle::ZERO,
        size,
        tilt: h3d_core::units::Angle::ZERO,
    }
}

#[test]
fn a_room_raised_one_riser_lifts_its_floor_and_slab() {
    let flat = sample::bundle();
    let room = kitchen(&flat.project);
    // Its floor's zone: out to the faces of the walls enclosing it, the strips the room stops short of included.
    let zone = 3.125 * 6.75;
    let before = ground(&flat);
    for offset in [RISER, -RISER] {
        let moved = with_kitchen_at(offset);
        let solids = ground(&moved);
        let (low, high) = bounds_of(&solids, room.id, Surface::Floor);
        assert!(close(low.z, offset + OVER_SLAB), "{offset}: {low}");
        assert!(close(high.z, offset + OVER_SLAB), "{offset}: {high}");
        // The slab's top under the kitchen's zone follows, its underside stays: no trench along its walls. Lowered,
        // its walls' footprints go down with it (`a_lowered_room_s_walls_reach_its_floor`).
        let grown = slab_volume(&solids) - slab_volume(&before);
        if offset > 0.0 {
            assert!((grown - offset * zone).abs() < 1e-6, "{offset}: {grown}");
        } else {
            assert!(grown < offset * zone + 1e-6, "{offset}: {grown}");
            assert_eq!(slab_tops_at(&solids, DVec2::new(5.7, 2.0)), [offset]);
        }
        assert_eq!(slab_tops_at(&solids, DVec2::new(7.0, 0.16)), [offset]);
        assert_eq!(slab_tops_at(&solids, DVec2::new(3.0, 0.16)), [0.0]);
        let (low, high) = solids
            .parts
            .iter()
            .filter(|part| matches!(part.slot, Some(h3d_core::model::MaterialSlot::Slab(_))))
            .filter_map(|part| part.mesh.bounds())
            .reduce(|(low, high), (l, h)| (low.min(l), high.max(h)))
            .unwrap();
        assert!(close(low.z, -0.2), "{offset}: {low}");
        assert!(close(high.z, offset.max(0.0)), "{offset}: {high}");
    }
    // Lowered through its slab (0.2 m thick), or raised to the storey's height (2.7 m): refused.
    for offset in [-0.25, 2.7] {
        let mut project = flat.project.clone();
        let moved = Room {
            floor_offset: Length::metres(offset),
            ..room.clone()
        };
        let level = LevelRef::Storey(project.storeys[0].id);
        let refused = apply(
            &mut project,
            &Edit::Put {
                level,
                element: Element::Room(moved),
            },
        );
        assert!(matches!(refused, Err(EditError::Refused(_))), "{refused:?}");
        assert_eq!(project, flat.project);
    }
    // A storey without a slab: the room's floor alone moves.
    let mut bare = with_kitchen_at(-0.25);
    bare.project.storeys[0].floor = None;
    let solids = ground(&bare);
    let (low, _) = bounds_of(&solids, room.id, Surface::Floor);
    assert!(close(low.z, -0.25 + OVER_SLAB), "{low}");
    assert!(
        !solids
            .parts
            .iter()
            .any(|part| part.surface == Surface::Slab)
    );
}

#[test]
fn a_riser_lies_where_floors_of_two_heights_meet_off_the_walls() {
    // Through a door in the partition: the doorway takes the higher floor, the kitchen's; one riser, across it, on
    // its face towards the living room, the lower.
    let mut bundle = with_kitchen_at(RISER);
    door_through_the_partition(&mut bundle);
    let room = kitchen(&bundle.project);
    let level = &bundle.project.storeys[0].level;
    let risers = floors::risers(level);
    assert_eq!(risers.len(), 1, "{risers:?}");
    let riser = &risers[0];
    assert_eq!(riser.room, room.id);
    assert!(close(riser.low.in_metres(), 0.0) && close(riser.high.in_metres(), RISER));
    let (south, north) = (riser.from.y.min(riser.to.y), riser.from.y.max(riser.to.y));
    assert!(
        close(riser.from.x, 5.65) && close(riser.to.x, 5.65),
        "{riser:?}"
    );
    assert!(close(south, 3.05) && close(north, 3.95), "{riser:?}");
    // The lower floor, the living room's side, on its right.
    let along = riser.to - riser.from;
    assert!(DVec2::new(along.y, -along.x).x < 0.0, "{riser:?}");
    // Drawn in plan with the room, heavier than the outlines.
    let drawing = h3d_core::plan::drawing(level, Symbols::default());
    let drawn = drawing.on(Family::Rooms).any(|item| {
        item.element == Some(room.id)
            && matches!(&item.primitive, Primitive::Line { points, closed: false, .. }
                if points.len() == 2
                    && points.iter().all(|p| close(p.x, 5.65))
                    && points.iter().any(|p| close(p.y, 3.05))
                    && points.iter().any(|p| close(p.y, 3.95)))
    });
    assert!(drawn, "{:?}", drawing.on(Family::Rooms).collect::<Vec<_>>());
    // Built in 3D, from the lower floor to the upper, standing over the slab's step as a floor over its top; the
    // doorway's slab at the kitchen's floor.
    let solids = ground(&bundle);
    let (low, high) = bounds_of(&solids, room.id, Surface::Riser);
    assert!(
        close(low.x, 5.65 - OVER_SLAB) && close(high.x, 5.65 - OVER_SLAB),
        "{low} {high}"
    );
    assert!(close(low.y, 3.05) && close(high.y, 3.95), "{low} {high}");
    assert!(
        close(low.z, OVER_SLAB) && close(high.z, RISER + OVER_SLAB),
        "{low} {high}"
    );
    assert_eq!(slab_tops_at(&solids, DVec2::new(5.7, 3.5)), [RISER]);

    // Open plan, the partition gone: one region holds both rooms, each floor its outline and the strips between it
    // and the walls it runs along; the riser runs the kitchen's whole west edge, from wall face to wall face.
    for offset in [RISER, -RISER] {
        let mut open = with_kitchen_at(offset);
        let level = &mut open.project.storeys[0].level;
        level.walls.remove(4);
        let risers = floors::risers(level);
        assert_eq!(risers.len(), 1, "{offset}: {risers:?}");
        let riser = &risers[0];
        let (south, north) = (riser.from.y.min(riser.to.y), riser.from.y.max(riser.to.y));
        assert!(
            close(riser.from.x, 5.75) && close(south, 0.125) && close(north, 6.875),
            "{riser:?}"
        );
        assert!(close(riser.low.in_metres(), offset.min(0.0)), "{riser:?}");
        assert!(close(riser.high.in_metres(), offset.max(0.0)), "{riser:?}");
        let along = riser.to - riser.from;
        let right = DVec2::new(along.y, -along.x).x;
        // Lowered, the kitchen is the lower floor: on the right.
        assert!(right * offset < 0.0, "{offset}: {riser:?}");
    }
    // Floors at one height: no riser.
    let flat = sample::bundle();
    assert_eq!(floors::risers(&flat.project.storeys[0].level), []);
}

#[test]
fn a_sofa_in_a_raised_room_stands_on_its_floor() {
    let mut bundle = with_kitchen_at(RISER);
    let sofa = bundle.project.fresh_id();
    let [armchair, on_face, in_wall] = [1, 2, 3].map(|n| Id::from_u128(sofa.as_u128() + n));
    let level = &mut bundle.project.storeys[0].level;
    let socket = DVec3::new(0.08, 0.04, 0.08);
    level.objects.extend([
        a_box(
            sofa,
            "Sofa",
            DVec3::new(7.0, 3.0, 0.0),
            DVec3::new(2.0, 0.9, 0.8),
        ),
        a_box(
            armchair,
            "Armchair",
            DVec3::new(3.0, 3.0, 0.0),
            DVec3::new(0.9, 0.9, 0.8),
        ),
        // Against the south wall's face (at 0.125), in the strip the kitchen stops short of: in no room's outline.
        a_box(on_face, "Socket", DVec3::new(7.0, 0.145, 0.3), socket),
        // Its box in the south wall's thickness, reaching neither face.
        a_box(in_wall, "Socket", DVec3::new(7.0, 0.05, 0.3), socket),
    ]);
    let solids = ground(&bundle);
    for (id, floor) in [
        (sofa, RISER),
        (armchair, 0.0),
        (on_face, RISER + 0.3),
        (in_wall, RISER + 0.3),
    ] {
        let (low, _) = bounds_of(&solids, id, Surface::Mesh);
        assert!(close(low.z, floor), "{id:?}: {low}");
    }
    // Measured from the floor it stands on, its height stored is as it was.
    let level = &bundle.project.storeys[0].level;
    assert_eq!(level.objects[0].position.z, 0.0);
    assert!(close(
        floors::object_floor(level, &level.objects[0]).in_metres(),
        RISER
    ));
}

#[test]
fn a_door_is_measured_from_its_doorway_and_a_window_from_its_room() {
    for offset in [RISER, -RISER] {
        let mut bundle = with_kitchen_at(offset);
        let door = door_through_the_partition(&mut bundle);
        let project = &bundle.project;
        let level = &project.storeys[0].level;
        let slab = project.storeys[0].floor.as_ref();
        let window = level.openings[1].clone();
        let (east, partition) = (level.walls[1].id, level.walls[4].id);
        // The window in the kitchen's outer wall: the kitchen's floor, the outside having none.
        assert!(close(
            floors::opening_floor(level, slab, &window).in_metres(),
            offset
        ));
        // The door between the living room and the kitchen: its doorway's, the higher of the two, so that its head
        // stands 2.1 m over the floor stepped on in it.
        let door = level.openings.iter().find(|o| o.id == door).unwrap();
        let doorway = offset.max(0.0);
        assert!(close(
            floors::opening_floor(level, slab, door).in_metres(),
            doorway
        ));
        let solids = ground(&bundle);
        let east = reveal_heights(&solids, east);
        assert!(east.contains(&mm(0.9 + offset)), "{offset}: {east:?}");
        assert!(!east.contains(&mm(0.9)), "{offset}: {east:?}");
        let partition = reveal_heights(&solids, partition);
        assert!(
            partition.contains(&mm(2.1 + doorway)),
            "{offset}: {partition:?}"
        );
        // Lowered, the kitchen does not take the door down with it.
        if offset < 0.0 {
            assert!(!partition.contains(&mm(2.1 + offset)), "{partition:?}");
        }
    }
}

/// A wall 2.5 m high.
fn wall(id: u128, start: [f64; 2], end: [f64; 2], thickness: f64) -> Wall {
    Wall {
        id: Id::from_u128(id),
        start: start.into(),
        end: end.into(),
        thickness: Length::metres(thickness),
        height_start: Length::metres(2.5),
        height_end: Length::metres(2.5),
        materials: WallMaterials::default(),
        apex: None,
        closes: None,
        roof: None,
    }
}

/// A house laid out as the user's split level (lot 9x), 10 m square inside walls 0.25 m thick: a landing from 4 to
/// 6 along `x`, between partitions `thickness` thick, and four rooms off it, south-west, north-west, south-east and
/// north-east of it, their floors `offsets` metres above the landing's, the partitions between them at `y` 5. Each
/// room stops `short` of the walls' faces, as an imported room may; one door from the landing into each room, its
/// middle at `y` 2.5 or 7.5; a window in the west wall of each western room; with `between`, a door from the
/// south-west room into the north-west one, its middle at `x` 2.
fn user_s_house(thickness: f64, short: f64, offsets: [f64; 4], between: bool) -> Project {
    let half = thickness / 2.0;
    let face = 0.125 + short;
    let corners = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let mut level = Level::default();
    for i in 0..4 {
        level.walls.push(wall(
            100 + i as u128,
            corners[i],
            corners[(i + 1) % 4],
            0.25,
        ));
    }
    level.walls.extend([
        wall(104, [4.0, 0.0], [4.0, 10.0], thickness),
        wall(105, [6.0, 0.0], [6.0, 10.0], thickness),
        wall(106, [0.0, 5.0], [4.0, 5.0], thickness),
        wall(107, [6.0, 5.0], [10.0, 5.0], thickness),
    ]);
    let room = |id: u128, name: &str, low: [f64; 2], high: [f64; 2], offset: f64| Room {
        id: Id::from_u128(id),
        name: name.to_owned(),
        outline: Polygon::rectangle(low.into(), DVec2::from(high) - DVec2::from(low)),
        floor: None,
        floor_offset: Length::metres(offset),
    };
    let inner = half + short;
    level.rooms = vec![
        room(
            200,
            "Landing",
            [4.0 + inner, face],
            [6.0 - inner, 10.0 - face],
            0.0,
        ),
        room(
            201,
            "SW",
            [face, face],
            [4.0 - inner, 5.0 - inner],
            offsets[0],
        ),
        room(
            202,
            "NW",
            [face, 5.0 + inner],
            [4.0 - inner, 10.0 - face],
            offsets[1],
        ),
        room(
            203,
            "SE",
            [6.0 + inner, face],
            [10.0 - face, 5.0 - inner],
            offsets[2],
        ),
        room(
            204,
            "NE",
            [6.0 + inner, 5.0 + inner],
            [10.0 - face, 10.0 - face],
            offsets[3],
        ),
    ];
    let mut openings = vec![
        (300, 4, FillingKind::Door, 2.5),
        (301, 4, FillingKind::Door, 7.5),
        (302, 5, FillingKind::Door, 2.5),
        (303, 5, FillingKind::Door, 7.5),
        // The west wall runs from (0, 10) to (0, 0): at 2.5 from its start, the north-west room's.
        (304, 3, FillingKind::Window, 2.5),
        (305, 3, FillingKind::Window, 7.5),
    ];
    if between {
        openings.push((306, 6, FillingKind::Door, 2.0));
    }
    for (id, wall, kind, at) in openings {
        let opening = Opening::new(
            Id::from_u128(id),
            &level.walls[wall],
            kind,
            Length::metres(at),
        );
        level.openings.push(opening);
    }
    let mut project = sample::house();
    project.storeys.truncate(1);
    project.storeys[0].floor.as_mut().unwrap().outline =
        Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 10.0));
    project.storeys[0].level = level;
    project
}

#[test]
fn the_user_s_split_level_has_a_riser_per_door_on_its_doorway_s_lower_face() {
    // South-west and south-east a riser up, north-west and north-east a riser down.
    let offsets = [RISER, -RISER, RISER, -RISER];
    for thickness in [0.07, 0.1, 0.15] {
        for short in [0.0, 0.075] {
            let case = format!("partitions {thickness}, rooms {short} short");
            let project = user_s_house(thickness, short, offsets, false);
            let level = &project.storeys[0].level;
            let slab = project.storeys[0].floor.as_ref();
            let half = thickness / 2.0;
            // One riser per door, on the face of its doorway towards the lower floor, across the door's width.
            let mut risers = floors::risers(level);
            risers.sort_by(|a, b| (a.from.x + a.from.y).total_cmp(&(b.from.x + b.from.y)));
            assert_eq!(risers.len(), 4, "{case}: {risers:?}");
            for (x, y, low, high) in [
                (4.0 + half, 2.5, 0.0, RISER),
                (4.0 - half, 7.5, -RISER, 0.0),
                (6.0 - half, 2.5, 0.0, RISER),
                (6.0 + half, 7.5, -RISER, 0.0),
            ] {
                let found = risers.iter().any(|riser| {
                    close(riser.from.x, x)
                        && close(riser.to.x, x)
                        && close(riser.from.y.min(riser.to.y), y - 0.45)
                        && close(riser.from.y.max(riser.to.y), y + 0.45)
                        && close(riser.low.in_metres(), low)
                        && close(riser.high.in_metres(), high)
                });
                assert!(found, "{case}: none at {x}, {y}: {risers:?}");
            }
            // The doors measured from their doorways, the higher floor; the windows from their rooms.
            let floors: Vec<i64> = level
                .openings
                .iter()
                .map(|opening| mm(floors::opening_floor(level, slab, opening).in_metres()))
                .collect();
            assert_eq!(floors, [170, 0, 170, 0, -170, 170], "{case}");
            // The slab's top: each room's out to the walls' faces, each doorway at its floor.
            let solids = storey_solids(&project);
            for (x, y, top) in [
                (2.0, 2.5, RISER),
                (2.0, 0.13, RISER),
                (0.13, 7.5, -RISER),
                (5.0, 0.13, 0.0),
                (4.0, 2.5, RISER),
                (4.0, 7.5, 0.0),
                (6.0, 7.5, 0.0),
            ] {
                assert_eq!(
                    slab_tops_at(&solids, DVec2::new(x, y)),
                    [top],
                    "{case}: at {x}, {y}"
                );
            }
            // No face of the partition on its doorways' floors: the wall is open under a doorway.
            for y in [2.5, 7.5] {
                let wall = tops_at(solids.of(level.walls[4].id), DVec2::new(4.0, y));
                assert!(wall.iter().all(|&z| z > 2.0), "{case}: at {y}: {wall:?}");
            }
            // The door into the north-west room: 2.1 m over the landing, which its doorway is level with.
            let reveals = reveal_heights(&solids, level.walls[4].id);
            assert!(
                reveals.contains(&2100) && reveals.contains(&2270),
                "{case}: {reveals:?}"
            );
            assert!(!reveals.contains(&1930), "{case}: {reveals:?}");
        }
    }
}

#[test]
fn a_doorway_between_rooms_on_one_floor_is_level_with_them() {
    for thickness in [0.07, 0.15] {
        let project = user_s_house(thickness, 0.0, [RISER, RISER, RISER, -RISER], true);
        let level = &project.storeys[0].level;
        let risers = floors::risers(level);
        // The landing's four doors, none in the doorway between the two raised rooms.
        assert_eq!(risers.len(), 4, "{thickness}: {risers:?}");
        assert!(
            risers
                .iter()
                .all(|riser| (riser.from.y - 5.0).abs() > 0.5 && (riser.to.y - 5.0).abs() > 0.5),
            "{thickness}: {risers:?}"
        );
        let solids = storey_solids(&project);
        assert_eq!(
            slab_tops_at(&solids, DVec2::new(2.0, 5.0)),
            [RISER],
            "{thickness}"
        );
    }
}

#[test]
fn a_room_s_floor_offset_is_undone_alone() {
    let mut project = sample::house();
    let sofa = project.fresh_id();
    project.storeys[0].level.objects.push(a_box(
        sofa,
        "Sofa",
        DVec3::new(7.0, 3.0, 0.0),
        DVec3::new(2.0, 0.9, 0.8),
    ));
    let original = project.clone();
    let storey = LevelRef::Storey(project.storeys[0].id);
    let raised = Room {
        floor_offset: Length::metres(RISER),
        ..kitchen(&project)
    };
    let mut history = History::default();
    history
        .apply(
            &mut project,
            &Edit::Put {
                level: storey,
                element: Element::Room(raised.clone()),
            },
        )
        .unwrap();
    // Nothing standing in it is edited: it follows the floor when derived.
    let mut expected = original.clone();
    expected.storeys[0].level.rooms[1] = raised.clone();
    assert_eq!(project, expected);
    history
        .apply(
            &mut project,
            &Edit::Move {
                level: storey,
                id: sofa,
                by: DVec2::new(0.5, 0.0),
            },
        )
        .unwrap();
    history.undo(&mut project).unwrap();
    assert_eq!(project, expected);
    history.undo(&mut project).unwrap();
    assert_eq!(project, original);
    history.redo(&mut project).unwrap();
    assert_eq!(project, expected);
}

#[test]
fn rooms_on_two_floors_are_not_merged() {
    let mut project = with_kitchen_at(RISER).project;
    let before = project.clone();
    let level = &project.storeys[0].level;
    let edit = Edit::MergeRooms {
        level: LevelRef::Storey(project.storeys[0].id),
        keep: level.rooms[0].id,
        other: level.rooms[1].id,
    };
    assert_eq!(apply(&mut project, &edit), Err(EditError::FloorsDiffer));
    assert_eq!(project, before);
    // At one height, they merge across the partition as before.
    project.storeys[0].level.rooms[1].floor_offset = Length::ZERO;
    assert!(apply(&mut project, &edit).is_ok());
}

#[test]
fn a_room_alone_in_a_larger_enclosure_raises_its_floor_only() {
    // The south-west enclosure holding a room of 2 by 2 m only, raised a riser, away from the walls.
    let mut project = user_s_house(0.1, 0.0, [RISER, 0.0, 0.0, 0.0], false);
    let sofa = Id::from_u128(400);
    let level = &mut project.storeys[0].level;
    level.rooms[1].outline = Polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(2.0, 2.0));
    level.objects.push(a_box(
        sofa,
        "Sofa",
        DVec3::new(3.5, 4.0, 0.0),
        DVec3::new(0.8, 0.8, 0.8),
    ));
    let level = &project.storeys[0].level;
    let slab = project.storeys[0].floor.as_ref();
    let solids = storey_solids(&project);
    assert_eq!(slab_tops_at(&solids, DVec2::new(2.0, 2.0)), [RISER]);
    for (x, y) in [(3.5, 4.0), (0.9, 2.0), (0.16, 2.0)] {
        assert_eq!(
            slab_tops_at(&solids, DVec2::new(x, y)),
            [0.0],
            "at {x}, {y}"
        );
    }
    assert!(close(
        floors::object_floor(level, &level.objects[0]).in_metres(),
        0.0
    ));
    // The window in the enclosure's west wall, far from the room: the storey's floor.
    let window = level
        .openings
        .iter()
        .find(|o| o.id == Id::from_u128(305))
        .unwrap();
    assert!(close(
        floors::opening_floor(level, slab, window).in_metres(),
        0.0
    ));
    // A riser round the room's outline, not past it.
    let risers = floors::risers(level);
    assert!(
        risers.iter().all(|riser| [riser.from, riser.to]
            .iter()
            .all(|p| (0.999..=3.001).contains(&p.x) && (0.999..=3.001).contains(&p.y))),
        "{risers:?}"
    );
    assert!((risers.iter().map(|r| r.from.distance(r.to)).sum::<f64>() - 8.0).abs() < 1e-6);
}

#[test]
fn rooms_short_of_the_walls_in_one_enclosure_have_no_trench() {
    // The partition between the two western rooms gone: they share an enclosure, each 7.5 cm short of the faces.
    let mut project = user_s_house(0.1, 0.075, [RISER, -RISER, RISER, -RISER], false);
    project.storeys[0].level.walls.remove(6);
    let level = &project.storeys[0].level;
    let solids = storey_solids(&project);
    for (x, y, top) in [
        (2.0, 0.16, RISER),
        (0.16, 2.5, RISER),
        (3.9, 2.0, RISER),
        (0.16, 7.5, -RISER),
        (3.9, 8.0, -RISER),
    ] {
        assert_eq!(
            slab_tops_at(&solids, DVec2::new(x, y)),
            [top],
            "at {x}, {y}"
        );
    }
    // Under the south-west room's door, one riser, on its doorway's face towards the landing.
    let under: Vec<_> = floors::risers(level)
        .into_iter()
        .filter(|riser| {
            let y = f64::midpoint(riser.from.y, riser.to.y);
            (2.05..=2.95).contains(&y) && (3.5..=4.5).contains(&riser.from.x)
        })
        .collect();
    assert_eq!(under.len(), 1, "{under:?}");
    assert!(close(under[0].from.x, 4.05), "{under:?}");
}

#[test]
fn a_lowered_room_s_walls_reach_its_floor() {
    let project = user_s_house(0.1, 0.075, [RISER, -RISER, RISER, -RISER], false);
    let level = &project.storeys[0].level;
    let solids = storey_solids(&project);
    let foot = |wall: usize| {
        solids
            .of(level.walls[wall].id)
            .filter_map(|part| part.mesh.bounds())
            .map(|(low, _)| low.z)
            .fold(f64::INFINITY, f64::min)
    };
    // The west wall and the partitions beside the north-west room go down to its floor; the south wall, between
    // the raised rooms and the landing, stands on the storey's floor.
    for wall in [3, 4, 6] {
        assert!(close(foot(wall), -RISER), "wall {wall}: {}", foot(wall));
    }
    assert!(close(foot(0), 0.0), "{}", foot(0));
    // Under a lowered wall the slab lies at its foot, so that no edge of it shows at the wall's foot; its doorway
    // stays at the landing's floor.
    assert_eq!(slab_tops_at(&solids, DVec2::new(4.0, 9.0)), [-RISER]);
    assert_eq!(slab_tops_at(&solids, DVec2::new(4.0, 7.5)), [0.0]);
}

#[test]
fn a_stair_in_a_raised_room_stands_on_its_floor() {
    // 9m's stairs beside 9x's floors, at landing: a stair whose start lies in the kitchen raised one riser stands on
    // the kitchen's floor, its rise the next storey's floor less that, its risers checked against it.
    use h3d_core::model::{Flight, Stair, StairMaterials, StairShape};
    let mut bundle = with_kitchen_at(RISER);
    let id = bundle.project.fresh_id();
    let stair = Stair {
        id,
        name: String::new(),
        start: DVec2::new(7.3, 1.0),
        direction: Angle::degrees(90.0),
        shape: StairShape::Straight,
        flights: vec![Flight { risers: 14 }],
        width: Length::metres(0.9),
        going: Length::metres(0.25),
        materials: StairMaterials::default(),
    };
    let level = &bundle.project.storeys[0].level;
    let foot = floors::stair_foot(level, &stair).in_metres();
    assert!(close(foot, RISER), "{foot}");
    bundle.project.storeys[0].level.stairs.push(stair);
    assert_eq!(bundle.project.validate(), Vec::new());
    let solids = ground(&bundle);
    let (low, high) = bounds_of(&solids, id, Surface::Stair);
    let next = bundle.project.storeys[1].elevation.in_metres();
    // From the kitchen's floor; its last tread a riser under the next storey's floor, its last riser the slab's edge.
    let each = (next - RISER) / 14.0;
    assert!(close(low.z, RISER), "{low}");
    assert!(close(high.z, next - each), "{high}");
    // Twelve risers climb the 2.53 m left at 21 cm each; ten would climb 25 cm: refused as too high.
    bundle.project.storeys[0].level.stairs[0].flights[0].risers = 10;
    assert_ne!(bundle.project.validate(), Vec::new());
}
