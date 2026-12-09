//! Split and Merge with: walls and rooms cut, merged.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::{
    chosen_tool, close_menus, drawing_walls, editing_the_sample, ground_level, ground_wall,
    ground_walls, harness_picking, open_menu, select_room, tap_model, toggle_hidden,
};

#[test]
fn the_split_tool_cuts_a_wall_where_tapped() {
    let mut harness = editing_the_sample();
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    let before = ground_walls(&harness).len();
    // On the north wall, which runs west from (9, 7): cut 5 m along it, at x = 4, the tap 3 mm off taken to the
    // centimetre.
    tap_model(&mut harness, [4.003, 7.02]);
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let north = walls.iter().find(|wall| wall.id == ground_wall(2)).unwrap();
    assert!(
        north.end.distance(glam::DVec2::new(4.0, 7.0)) < 1e-6,
        "{north:?}"
    );
    let new = walls
        .iter()
        .find(|wall| wall.start.distance(glam::DVec2::new(4.0, 7.0)) < 1e-6)
        .unwrap();
    assert!(new.end.distance(glam::DVec2::new(0.0, 7.0)) < 1e-9);
    // One undo puts it back whole.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before);
}

#[test]
fn a_room_is_cut_from_a_wall_s_end_to_the_opposite_wall() {
    let mut harness = drawing_walls();
    // A wall stopping short, from the west wall 2 m into the living room, then the room filled around it.
    for at in [[0.0, 4.0], [2.0, 4.0], [2.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    harness.get_by_label("Room").click();
    harness.run();
    tap_model(&mut harness, [1.0, 1.0]);
    let rooms = ground_level(&harness).rooms.len();
    // From the wall's end to the partition, across: two rooms.
    select_room(&mut harness, "Living room");
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [2.15, 4.0]);
    assert_eq!(
        ground_level(&harness).rooms.len(),
        rooms,
        "a cut begun, nothing cut yet"
    );
    tap_model(&mut harness, [5.6, 4.0]);
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), rooms + 1);
    assert!(chosen_tool(&harness, "Select"), "cut: back to Select");
    let living = level
        .rooms
        .iter()
        .find(|room| room.name == "Living room")
        .unwrap();
    let other = level
        .rooms
        .iter()
        .find(|room| room.name.is_empty())
        .unwrap();
    // Split along y = 4: the living room keeps the larger part.
    assert!(living.outline.area() > other.outline.area());
    assert!(
        other.outline.points().iter().all(|p| p.y >= 4.0 - 1e-6)
            || other.outline.points().iter().all(|p| p.y <= 4.0 + 1e-6)
    );
}

#[test]
fn merge_with_joins_the_room_tapped() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].clone();
    // The living room cut in two, across.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    tap_model(&mut harness, [5.6, 4.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
    // Selected, Merge with…, then the other part tapped.
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    harness.get_by_label_contains("tap a room touching");
    let other = ground_level(&harness)
        .rooms
        .iter()
        .find(|r| r.name.is_empty())
        .unwrap()
        .outline
        .clone();
    let inside = other
        .points()
        .iter()
        .fold(glam::DVec2::ZERO, |sum, p| sum + *p)
        / 4.0;
    tap_model(&mut harness, inside.into());
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 2);
    let merged = level
        .rooms
        .iter()
        .find(|room| room.id == living.id)
        .unwrap();
    assert!(chosen_tool(&harness, "Select"), "merged: back to Select");
    assert!(
        (merged.outline.area() - living.outline.area()).abs() < 1e-6,
        "{:?}",
        merged.outline
    );
    // Asked, then Escape: the next tap selects, merges nothing.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 2);
    assert_ne!(harness.state().selected(), Some(living.id));
    // The living room cut from its south edge at x = 2 to its west edge at y = 4 (clear of the tools over the plan):
    // its south-western corner, the rest of the living room between, too far from the kitchen, refused, saying why.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [2.0, 0.2]);
    tap_model(&mut harness, [0.125, 4.0]);
    let west = ground_level(&harness)
        .rooms
        .iter()
        .find(|r| r.name.is_empty())
        .unwrap()
        .id;
    harness.state_mut().select(Some(west));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
    harness.get_by_label_contains("face each other across a wall at most");
    // The kitchen, across the partition from the living room: merged, the floor under the partition.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [7.0, 3.0]);
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 2);
    assert!(level.rooms.iter().any(|r| r.id == living.id));
    assert!(level.rooms.iter().all(|r| r.name != "Kitchen"));
}

#[test]
fn a_tap_near_a_room_s_edge_begins_its_cut_and_a_hidden_wall_is_not_cut() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    let (walls, rooms) = (
        ground_walls(&harness).len(),
        ground_level(&harness).rooms.len(),
    );
    // A centimetre into the west wall, by the living room's edge (x = 0.125): the room's cut begins.
    tap_model(&mut harness, [0.115, 3.0]);
    assert_eq!(ground_walls(&harness).len(), walls, "no wall cut");
    tap_model(&mut harness, [5.6, 3.0]);
    assert_eq!(ground_level(&harness).rooms.len(), rooms + 1);
    // Hidden, the north wall selected is not to be cut: Split stays greyed.
    toggle_hidden(&mut harness, ground_wall(2), "Hide");
    assert!(harness.get_by_label("Split").accesskit_node().is_disabled());
    assert_eq!(ground_walls(&harness).len(), walls);
}

#[test]
fn a_merge_asked_for_goes_with_its_selection() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    tap_model(&mut harness, [5.6, 4.0]);
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    // Another element selected: the merge forgotten; a tap on the other part selects it.
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    tap_model(&mut harness, [3.0, 5.5]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
}

#[test]
fn hidden_rooms_are_neither_cut_nor_merged() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].id;
    // The living room cut in two, then its new part hidden: Merge with… finds no room there.
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    tap_model(&mut harness, [5.6, 4.0]);
    let part = ground_level(&harness)
        .rooms
        .iter()
        .find(|r| r.name.is_empty())
        .unwrap()
        .id;
    harness.get_by_label("Select").click();
    harness.run();
    toggle_hidden(&mut harness, part, "Hide");
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [3.0, 5.5]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
    harness.get_by_label_contains("no other room there");
    // Hidden, the living room takes no cut: Split stays greyed.
    harness.key_press(egui::Key::Escape);
    harness.run();
    toggle_hidden(&mut harness, living, "Hide");
    assert!(harness.get_by_label("Split").accesskit_node().is_disabled());
    assert!(
        harness
            .get_by_label("Merge with…")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_tap_on_the_selected_wall_s_far_half_cuts_it() {
    // A low window, the plan small, the house clear of the tools floating over its top-left corner.
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1400.0, 600.0));
    harness.run();
    harness.state_mut().select(Some(ground_wall(3)));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    let walls = ground_walls(&harness).len();
    // On the west wall's outer half (its axis at x = 0, the living room's edge at 0.125 the other side).
    tap_model(&mut harness, [-0.08, 3.0]);
    assert_eq!(ground_walls(&harness).len(), walls + 1, "the wall cut");
}

#[test]
fn a_cut_under_way_goes_with_its_room_and_escape_ends_it_first() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let rooms = ground_level(&harness).rooms.len();
    select_room(&mut harness, "Living room");
    harness.get_by_label("Split").click();
    harness.run();
    // Escape during a cut ends the cut, Split kept; a second, back to Select.
    tap_model(&mut harness, [0.2, 4.0]);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(chosen_tool(&harness, "Split"));
    tap_model(&mut harness, [5.6, 4.0]);
    assert_eq!(
        ground_level(&harness).rooms.len(),
        rooms,
        "a new cut begun, none ended"
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(chosen_tool(&harness, "Select"));
    // Another room selected while a cut is drawn: the cut ends, and the next tap on the first room's edge begins one.
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    select_room(&mut harness, "Kitchen");
    select_room(&mut harness, "Living room");
    tap_model(&mut harness, [5.6, 4.0]);
    assert_eq!(
        ground_level(&harness).rooms.len(),
        rooms,
        "the cut ended with its selection"
    );
}

#[test]
fn split_stays_greyed_for_a_wall_the_plan_does_not_show() {
    let mut harness = editing_the_sample();
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Walls").click();
    harness.run();
    close_menus(&mut harness);
    // Selected as the 3D view selects, the Walls layer off in the plan.
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    assert!(harness.get_by_label("Split").accesskit_node().is_disabled());
}

#[test]
fn merge_with_joins_a_wall_in_line() {
    let mut harness = editing_the_sample();
    // The north wall, from (9, 7) to (0, 7), cut at x = 4, then its two parts merged again.
    let north = ground_wall(2);
    harness.state_mut().select(Some(north));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [4.0, 7.0]);
    let walls = ground_walls(&harness).len();
    harness.get_by_label("Merge with…").click();
    harness.run();
    harness.get_by_label_contains("tap a wall in line with the selected one");
    // The south wall, parallel and 7 m away: refused even forced, saying why, the tool kept.
    tap_model(&mut harness, [4.5, 0.0]);
    harness.get_by_label_contains("too far apart or too askew");
    assert_eq!(ground_walls(&harness).len(), walls);
    tap_model(&mut harness, [2.0, 7.0]);
    let after = ground_walls(&harness);
    assert_eq!(after.len(), walls - 1);
    let merged = after.iter().find(|wall| wall.id == north).unwrap();
    assert!(
        merged.end.distance(glam::DVec2::new(0.0, 7.0)) < 1e-9,
        "{merged:?}"
    );
    assert!(chosen_tool(&harness, "Select"));
    // One undo: the two parts again.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), walls);
}

#[test]
fn a_merge_of_walls_out_of_line_asks_to_be_forced() {
    // The sample's north wall, from (9, 7) to (0, 7), drawn as two walls: to (4, 7), then on to (0, 7.05), 5 cm off.
    let mut bundle = h3d_core::sample::bundle();
    let walls = &mut bundle.project.storeys[0].level.walls;
    let north = walls[2].id;
    let mut west = walls[2].clone();
    west.id = h3d_core::Id::from_u128(0xd3_0001);
    (west.start, west.end) = (glam::DVec2::new(4.0, 7.0), glam::DVec2::new(0.0, 7.05));
    walls[2].end = glam::DVec2::new(4.0, 7.0);
    walls.push(west.clone());
    let picked = PickedFile {
        name: "skewed.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    let count = ground_walls(&harness).len();
    harness.state_mut().select(Some(north));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [2.0, 7.03]);
    // Not merged: why, and Merge with… now Force merge.
    assert_eq!(ground_walls(&harness).len(), count);
    harness.get_by_label_contains("tap Force merge to merge them anyway");
    harness.get_by_label("Force merge").click();
    harness.run();
    let after = ground_walls(&harness);
    assert_eq!(after.len(), count - 1);
    let merged = after.iter().find(|wall| wall.id == north).unwrap();
    assert!(merged.end.distance(west.end) < 1e-9, "{merged:?}");
    assert!(harness.query_by_label("Force merge").is_none());
    // Asked again, then another tap in the plan: the confirmation forgotten.
    harness.get_by_label("Undo").click();
    harness.run();
    harness.state_mut().select(Some(north));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [2.0, 7.03]);
    harness.get_by_label("Force merge");
    tap_model(&mut harness, [4.5, 0.0]);
    assert!(harness.query_by_label("Force merge").is_none());
    // The south wall, 7 m away, is not offered: too far even forced.
    harness.get_by_label_contains("too far apart or too askew");
    // Asked, then Escape, another tool, or another selection: forgotten each time.
    let ask = |harness: &mut Harness<'static, App>| {
        harness.state_mut().select(Some(north));
        harness.run();
        harness.get_by_label("Merge with…").click();
        harness.run();
        tap_model(harness, [2.0, 7.03]);
        harness.get_by_label("Force merge");
    };
    ask(&mut harness);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Force merge").is_none(), "Escape");
    ask(&mut harness);
    harness.get_by_label("Door").click();
    harness.run();
    assert!(
        harness.query_by_label("Force merge").is_none(),
        "another tool"
    );
    ask(&mut harness);
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    assert!(
        harness.query_by_label("Force merge").is_none(),
        "another selection"
    );
}
