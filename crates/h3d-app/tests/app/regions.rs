//! Rooms, slab openings and floors: filled from the walls or drawn corner by corner.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use h3d_app::App;

use crate::{drag_in_plan, editing_the_sample, ground_level, sample_door, show_level, tap_model};

/// Whether `polygon` has a corner at `at`, within a nanometre.
fn has_corner(polygon: &h3d_core::geometry::Polygon, at: [f64; 2]) -> bool {
    polygon
        .points()
        .iter()
        .any(|p| p.distance(glam::DVec2::from(at)) < 1e-9)
}

#[test]
fn a_tap_inside_walls_makes_the_room_again_along_their_faces() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Room").click();
    harness.run();
    let living = ground_level(&harness).rooms[0].clone();
    tap_model(&mut harness, [1.0, 1.0]);
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 2, "made again, not added");
    let room = &level.rooms[0];
    assert_eq!((room.id, &room.name), (living.id, &living.name));
    // Down to the walls' inner faces, from the 0.2 m the sample drew.
    assert!(
        has_corner(&room.outline, [0.125, 0.125]) && has_corner(&room.outline, [5.65, 6.875]),
        "{:?}",
        room.outline
    );
    assert_eq!(harness.state().selected(), Some(living.id));
    // In a wall, closing nothing: nothing, and why.
    tap_model(&mut harness, [4.0, 0.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 2);
    harness.get_by_label_contains("tap inside walls");
}

#[test]
fn a_room_drawn_corner_by_corner_closes_on_its_first() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Room").click();
    harness.run();
    harness.get_by_label("Draw corners").click();
    harness.run();
    // Two corners then the first: too few, nothing made.
    for at in [[1.0, 1.0], [3.0, 1.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_level(&harness).rooms.len(), 2);
    assert!(
        harness.query_by_label_contains("cross").is_none(),
        "ended, not refused"
    );
    // Clockwise, as a hand may go: kept counter-clockwise.
    for at in [[1.0, 1.0], [1.0, 3.0], [3.0, 3.0], [3.0, 1.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 3);
    let room = level.rooms.last().unwrap();
    assert_eq!(room.outline.points().len(), 4);
    assert!(
        (room.outline.signed_area() - 4.0).abs() < 1e-6,
        "counter-clockwise: {:?}",
        room.outline
    );
    assert_eq!(harness.state().selected(), Some(room.id));
}

#[test]
fn escape_ends_a_region_being_drawn() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Slab opening").click();
    harness.run();
    for at in [[2.0, 2.0], [3.0, 2.0], [3.0, 3.0]] {
        tap_model(&mut harness, at);
    }
    harness.key_press(egui::Key::Escape);
    harness.run();
    // Ended: a tap on the first corner starts afresh, closing nothing.
    tap_model(&mut harness, [2.0, 2.0]);
    assert_eq!(ground_level(&harness).slab_openings, Vec::new());
}

#[test]
fn a_slab_opening_is_drawn_corner_by_corner() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Slab opening").click();
    harness.run();
    for at in [[2.0, 2.0], [3.0, 2.0], [3.0, 3.0], [2.0, 3.0], [2.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    let level = ground_level(&harness);
    assert_eq!(level.slab_openings.len(), 1);
    assert!((level.slab_openings[0].outline.area() - 1.0).abs() < 1e-6);
    // The slab opened by it, in 3D.
    let slab = |project: &h3d_core::model::Project| -> f64 {
        h3d_core::solid::project(
            project,
            &std::collections::BTreeMap::new(),
            h3d_app::library::embedded(),
        )[1]
        .parts
        .iter()
        .filter(|part| part.surface == h3d_core::solid::Surface::Slab)
        .map(|part| part.mesh.volume())
        .sum()
    };
    let opened = slab(&h3d_core::sample::house()) - slab(harness.state().project().unwrap());
    assert!((opened - 0.2).abs() < 1e-4, "{opened}");
}

#[test]
fn a_room_s_corner_snaps_to_a_wall_corner() {
    let mut harness = editing_the_sample();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    // Its corner at (0.125, 0.2), dragged near the walls' inner corner.
    drag_in_plan(&mut harness, [0.125, 0.2], [0.13, 0.13]);
    let room = ground_level(&harness).rooms[0].clone();
    assert!(
        has_corner(&room.outline, [0.125, 0.125]),
        "{:?}",
        room.outline
    );
}

#[test]
fn the_floor_tool_fills_along_the_walls_and_moves_the_floor_s_corners() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Floor").click();
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(
        has_corner(&outline, [-0.125, -0.125]) && has_corner(&outline, [9.125, 7.125]),
        "{outline:?}"
    );
    // Its corner dragged out: the slab follows, one edit.
    drag_in_plan(&mut harness, [9.125, 7.125], [9.6, 7.6]);
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(!has_corner(&outline, [9.125, 7.125]), "{outline:?}");
    assert!(
        outline
            .points()
            .iter()
            .any(|p| p.distance(glam::DVec2::new(9.6, 7.6)) < 0.05),
        "{outline:?}"
    );
    harness.get_by_label("Undo").click();
    harness.run();
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(has_corner(&outline, [9.125, 7.125]));
}

/// The sample in the edit mode, the Room tool chosen and drawing corners.
fn drawing_rooms() -> Harness<'static, App> {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Room").click();
    harness.run();
    harness.get_by_label("Draw corners").click();
    harness.run();
    harness
}

#[test]
fn a_room_being_drawn_ends_with_another_tool_another_edit_or_its_last_corner() {
    let mut harness = drawing_rooms();
    let three = [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0]];
    let closes_nothing = |harness: &mut Harness<'static, App>| {
        let rooms = ground_level(harness).rooms.len();
        tap_model(harness, [1.0, 1.0]);
        assert_eq!(
            ground_level(harness).rooms.len(),
            rooms,
            "the outline had ended"
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
    };
    // Another tool, and back.
    for at in three {
        tap_model(&mut harness, at);
    }
    harness.get_by_label("Select").click();
    harness.run();
    harness.get_by_label("Room").click();
    harness.run();
    closes_nothing(&mut harness);
    // Another edit: the sample's door deleted from its panel.
    for at in three {
        tap_model(&mut harness, at);
    }
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    closes_nothing(&mut harness);
    // A tap on its last corner.
    for at in three {
        tap_model(&mut harness, at);
    }
    tap_model(&mut harness, [3.0, 3.0]);
    closes_nothing(&mut harness);
}

#[test]
fn backspace_takes_back_a_corner_and_deletes_nothing() {
    let mut harness = drawing_rooms();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    for at in [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [5.0, 5.0]] {
        tap_model(&mut harness, at);
    }
    harness.key_press(egui::Key::Backspace);
    harness.run();
    assert!(
        ground_level(&harness)
            .rooms
            .iter()
            .any(|room| room.id == living),
        "still there"
    );
    for at in [[1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let room = ground_level(&harness).rooms.last().unwrap().clone();
    assert_eq!(room.outline.points().len(), 4, "{:?}", room.outline);
    assert!(!has_corner(&room.outline, [5.0, 5.0]));
}

#[test]
fn an_outline_whose_sides_cross_is_refused_and_kept() {
    let mut harness = drawing_rooms();
    let rooms = ground_level(&harness).rooms.len();
    // A bow tie.
    for at in [[1.0, 1.0], [3.0, 3.0], [3.0, 1.0], [1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_level(&harness).rooms.len(), rooms);
    harness.get_by_label_contains("its sides cross");
    // Kept: two corners taken back, two others, and it closes.
    for _ in 0..2 {
        harness.key_press(egui::Key::Backspace);
        harness.run();
    }
    for at in [[1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), rooms + 1);
    assert!(level.rooms.last().unwrap().outline.is_simple());
}

#[test]
fn a_floor_s_corner_snaps_to_a_wall_s_outer_corner_and_keeps_the_selection() {
    let mut harness = editing_the_sample();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Floor").click();
    harness.run();
    // The sample's slab from (0, 0) to (9, 7): its corner near the walls' outer corner, at 0.125 m out.
    drag_in_plan(&mut harness, [9.0, 7.0], [9.12, 7.13]);
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(has_corner(&outline, [9.125, 7.125]), "{outline:?}");
    assert_eq!(harness.state().selected(), Some(sample_door()));
    // A tap on a corner, filling nothing: the corner stays where it was dragged.
    tap_model(&mut harness, [9.125, 7.125]);
    let again = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert_eq!(again, outline);
}

#[test]
fn an_upper_floor_fills_over_the_walls_below_too() {
    let mut harness = editing_the_sample();
    show_level(&mut harness, "First floor");
    harness.run();
    // The first floor's east wall deleted: the ground floor's still bears the slab.
    let east = harness.state().project().unwrap().storeys[1].level.walls[1].id;
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    harness.get_by_label("Floor").click();
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    let outline = harness.state().project().unwrap().storeys[1]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(
        has_corner(&outline, [-0.125, -0.125]) && has_corner(&outline, [9.125, 7.125]),
        "{outline:?}"
    );
    // The site has none.
    show_level(&mut harness, "Site");
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    harness.get_by_label_contains("the site has no floor slab");
}
