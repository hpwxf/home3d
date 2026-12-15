//! Rooms, slab openings and floors: filled from the walls or drawn corner by corner.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::{
    drag_in_plan, editing_the_sample, ground_level, harness_picking, open_menu, sample_door,
    show_level, tap_model,
};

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
    crate::choose(&mut harness, "Room");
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
    crate::choose(&mut harness, "Room");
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
    crate::choose(&mut harness, "Slab opening");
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
    crate::choose(&mut harness, "Slab opening");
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
    crate::choose(&mut harness, "Slab");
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
    crate::choose(&mut harness, "Room");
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
    crate::choose(&mut harness, "Room");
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
    crate::choose(&mut harness, "Slab");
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
    crate::choose(&mut harness, "Slab");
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

/// The sample with its ground floor's east wall stopping 15 cm short of the north wall's inner face, open in the edit
/// mode: the kitchen leaks there, between the east wall's end and the north wall.
fn leaking_kitchen() -> Harness<'static, App> {
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[0].level.walls[1].end = glam::DVec2::new(9.0, 6.725);
    let picked = PickedFile {
        name: "leaking.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    crate::show_level(&mut harness, "Ground floor");
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness
}

#[test]
fn a_failed_fill_shows_its_gap() {
    let mut harness = leaking_kitchen();
    crate::choose(&mut harness, "Room");
    harness.run();
    let rooms = ground_level(&harness).rooms;
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(ground_level(&harness).rooms, rooms, "nothing made");
    // Marked in the plan: the gaps the plan paints, as the app keeps them.
    let gaps = harness.state().gaps_shown().to_vec();
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        (gaps[0].width().in_metres() - 0.15).abs() < 1e-6,
        "{gaps:?}"
    );
    let middle = (gaps[0].from + gaps[0].to) / 2.0;
    assert!(
        middle.distance(glam::DVec2::new(8.94, 6.8)) < 0.1,
        "between the east wall's end and the north wall: {gaps:?}"
    );
    // Said in the status bar, with where.
    harness.get_by_label_contains("a gap of 15.0 cm at (");
    // Another level: the marker and the news gone, its place being the ground floor's.
    show_level(&mut harness, "First floor");
    assert_eq!(harness.state().gaps_shown(), []);
    assert!(harness.query_by_label_contains("a gap of").is_none());
    show_level(&mut harness, "Ground floor");
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(harness.state().gaps_shown().len(), 1);
    // Another tool: the marker and the news gone.
    crate::choose(&mut harness, "Slab");
    harness.run();
    assert_eq!(harness.state().gaps_shown(), []);
    assert!(harness.query_by_label_contains("a gap of").is_none());
    // The Slab tool fills from the walls too, and leaks there as well.
    let floor = harness.state().project().unwrap().storeys[0].floor.clone();
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0].floor,
        floor,
        "nothing set"
    );
    assert_eq!(harness.state().gaps_shown().len(), 1);
    harness.get_by_label_contains("a gap of 15.0 cm at (");
    // A fill that succeeds: the living room, closed, made again; the marker gone with the news.
    crate::choose(&mut harness, "Room");
    harness.run();
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(harness.state().gaps_shown().len(), 1);
    tap_model(&mut harness, [1.0, 1.0]);
    assert_eq!(harness.state().gaps_shown(), []);
    assert!(harness.query_by_label_contains("a gap of").is_none());
}

#[test]
fn the_floor_tool_says_it_follows_the_storey_below() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    show_level(&mut harness, "First floor");
    crate::choose(&mut harness, "Slab");
    harness.run();
    // In the status bar, and in the tool's panel, naming the storey.
    harness.get_by_label_contains("and of those below on Ground floor, on which it rests");
    harness.get_by_label("Floor slab tool");
    let row = harness.get_by_label("Rests on the walls below too").rect();
    // Drawing corners, it follows nothing; its row in the panel says so, where it was.
    harness.get_by_label("Draw corners").click();
    harness.run();
    assert!(harness.query_by_label_contains("storey below").is_none());
    let corners = harness.get_by_label("Drawn corner by corner").rect();
    assert_eq!((corners.min, corners.height()), (row.min, row.height()));
    // On the ground floor, nothing below to follow.
    harness.get_by_label("Fill from the walls").click();
    harness.run();
    show_level(&mut harness, "Ground floor");
    assert!(harness.query_by_label_contains("storey below").is_none());
    harness.get_by_label_contains("floor slab under their outer faces");
    assert_eq!(
        harness.get_by_label("Rests on these walls").rect().min,
        row.min
    );
}

#[test]
fn a_floor_filled_says_it_is_the_slab_not_a_room_s_floor() {
    // The user's reproduction: on the sample's first floor the bedroom, the floor seen, covers part of the storey;
    // deleted, the Slab tool lays the storey's slab, already there, and nothing seemed to happen.
    let mut harness = editing_the_sample();
    show_level(&mut harness, "First floor");
    let bedroom = harness.state().project().unwrap().storeys[1].level.rooms[0].id;
    harness.state_mut().select(Some(bedroom));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    crate::choose(&mut harness, "Slab");
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    let floor = harness.state().project().unwrap().storeys[1]
        .floor
        .clone()
        .unwrap();
    assert!(
        has_corner(&floor.outline, [9.125, 7.125]),
        "{:?}",
        floor.outline
    );
    harness.get_by_label_contains("Floor slab set");
    harness.get_by_label_contains("the Room tool");
    // Filled again, the slab is there already: said as an error is, in colour, where a second "Floor slab set" went
    // unseen with the plan unchanged (the user's check); one undo still goes back to the sample's slab.
    tap_model(&mut harness, [2.0, 2.0]);
    harness.get_by_label_contains("Slab already there");
    assert!(harness.query_by_label_contains("Floor slab set").is_none());
    harness.get_by_label("Undo").click();
    harness.run();
    let floor = harness.state().project().unwrap().storeys[1]
        .floor
        .clone()
        .unwrap();
    assert!(
        !has_corner(&floor.outline, [9.125, 7.125]),
        "{:?}",
        floor.outline
    );
    harness.get_by_label("Redo").click();
    harness.run();
    // The floor seen: a room, over the whole storey, its walls having no partition.
    crate::choose(&mut harness, "Room");
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    let rooms = &harness.state().project().unwrap().storeys[1].level.rooms;
    assert_eq!(rooms.len(), 1);
    assert!(
        has_corner(&rooms[0].outline, [8.875, 6.875]),
        "{:?}",
        rooms[0].outline
    );
}

/// The sample, its storeys' walls replaced: the first floor a 4 m square from the origin, its east wall stopping 50
/// cm short of the south wall, or gone; the ground floor a ring from -2 to 6 m whose north wall stops 15 cm short of
/// the east wall's face. Open on the first floor in the edit mode, the Slab tool chosen.
fn over_a_leaking_storey(upper_east: bool) -> Harness<'static, App> {
    let wall = |n: u128, start: [f64; 2], end: [f64; 2]| {
        let mut wall = h3d_core::sample::house().storeys[0].level.walls[0].clone();
        wall.id = h3d_core::Id::from_u128(0xf100_0000 + n);
        (wall.start, wall.end) = (start.into(), end.into());
        wall
    };
    let mut bundle = h3d_core::sample::bundle();
    let ground = &mut bundle.project.storeys[0].level;
    ground.walls = vec![
        wall(11, [-2.0, -2.0], [6.0, -2.0]),
        wall(12, [6.0, -2.0], [6.0, 6.0]),
        wall(13, [5.725, 6.0], [-2.0, 6.0]),
        wall(14, [-2.0, 6.0], [-2.0, -2.0]),
    ];
    ground.openings.clear();
    ground.measurements.clear();
    let mut upper = vec![
        wall(1, [0.0, 0.0], [4.0, 0.0]),
        wall(3, [4.0, 4.0], [0.0, 4.0]),
        wall(4, [0.0, 4.0], [0.0, 0.0]),
    ];
    if upper_east {
        upper.push(wall(2, [4.0, 4.0], [4.0, 0.625]));
    }
    bundle.project.storeys[1].level.walls = upper;
    let picked = PickedFile {
        name: "two storeys.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    show_level(&mut harness, "First floor");
    crate::choose(&mut harness, "Slab");
    harness.run();
    harness
}

#[test]
fn an_upper_floor_names_its_own_gap_before_the_storey_below_s() {
    // Its own gap, which the user can close on the storey shown, rather than the one below that the fill also
    // follows.
    let mut harness = over_a_leaking_storey(true);
    tap_model(&mut harness, [2.0, 2.0]);
    let gaps = harness.state().gaps_shown().to_vec();
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!((gaps[0].width().in_metres() - 0.5).abs() < 1e-6, "{gaps:?}");
    harness.get_by_label_contains("a gap of 50.0 cm at (");
    assert!(
        harness
            .query_by_label_contains("Ground floor's walls")
            .is_none()
    );
    // None of its own within reach: the gap below, said to be there, and the way out.
    let mut harness = over_a_leaking_storey(false);
    tap_model(&mut harness, [2.0, 2.0]);
    let gaps = harness.state().gaps_shown().to_vec();
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        (gaps[0].width().in_metres() - 0.15).abs() < 1e-6,
        "{gaps:?}"
    );
    harness.get_by_label_contains("a gap of 15.0 cm at (");
    harness.get_by_label_contains("on Ground floor's walls");
    harness.get_by_label_contains("(Draw corners)");
}

#[test]
fn the_slab_tool_removes_the_storey_s_slab() {
    // The user's check: the slab, which no tap selects, could not be removed.
    let mut harness = editing_the_sample();
    show_level(&mut harness, "Ground floor");
    crate::choose(&mut harness, "Slab");
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .floor
            .is_some()
    );
    harness.get_by_label("Remove the slab").click();
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .floor
            .is_none()
    );
    harness.get_by_label_contains("Floor slab removed");
    // Nothing left to remove: the button stays in its place, greyed; on the site, which has no slab, too.
    assert!(
        harness
            .get_by_label("Remove the slab")
            .accesskit_node()
            .is_disabled()
    );
    show_level(&mut harness, "Site");
    assert!(
        harness
            .get_by_label("Remove the slab")
            .accesskit_node()
            .is_disabled()
    );
    show_level(&mut harness, "Ground floor");
    // One edit, undone as one.
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .floor
            .is_some()
    );
    // Laid again by a fill once removed.
    harness.get_by_label("Remove the slab").click();
    harness.run();
    tap_model(&mut harness, [2.0, 3.0]);
    assert!(
        harness.state().project().unwrap().storeys[0]
            .floor
            .is_some()
    );
    harness.get_by_label_contains("Floor slab set");
}

#[test]
fn a_selected_slab_s_thickness_is_set_in_the_side_panel() {
    // The user's check of 2b: the side panel's fields set what is selected; the slab's thickness was only said.
    let mut harness = crate::editing_the_sample();
    let storey = harness.state().project().unwrap().storeys[0].id;
    harness.state_mut().select(Some(storey));
    harness.run();
    crate::type_into(&mut harness, "Thickness (m)", "0.3");
    let floor = |harness: &egui_kittest::Harness<'static, h3d_app::App>| {
        harness.state().project().unwrap().storeys[0]
            .floor
            .clone()
            .unwrap()
    };
    assert!((floor(&harness).thickness.in_metres() - 0.3).abs() < 1e-9);
    harness.get_by_label("Undo").click();
    harness.run();
    assert!((floor(&harness).thickness.in_metres() - 0.2).abs() < 1e-9);
}
