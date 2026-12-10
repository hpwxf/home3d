//! Walls: drawn tap by tap, typed, aligned with the storey below, cleaned up.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::PickedFile;

use crate::{
    Disk, close_menus, desktop, drag_in_plan, drawing_walls, editing_the_sample, ground_walls,
    harness_on, open_menu, show_level, tap_model,
};

#[test]
fn typing_a_wall_s_thickness_sets_it() {
    let mut harness = editing_the_sample();
    // Tall enough for the selection panel's values to be on screen.
    harness.set_size(egui::vec2(1280.0, 1400.0));
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    // Focused, as a tap on it or the keyboard focuses it: it becomes a text field (still a spin button to
    // accessibility), its value selected.
    harness.get_by_label("Thickness (m)").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    // Key by key, as a person types: the value applies once, on Enter.
    for key in ["0", ".", "3"] {
        harness.get_by_label("Thickness (m)").type_text(key);
        harness.run();
    }
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!((ground_walls(&harness)[0].thickness.in_metres() - 0.3).abs() < 1e-9);
    // One edit: one undo gives the thickness back.
    harness.get_by_label("Undo").click();
    harness.run();
    assert!((ground_walls(&harness)[0].thickness.in_metres() - 0.25).abs() < 1e-9);
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
}

#[test]
fn deleting_a_wall_takes_its_openings() {
    let mut harness = editing_the_sample();
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    let level = &harness.state().project().unwrap().storeys[0].level;
    assert!(level.wall(south).is_none());
    assert!(level.openings.iter().all(|opening| opening.wall != south));
    // The selection gone with it; one undo gives both back.
    assert!(
        harness
            .query_by_label(&format!("Id: {}", south.short()))
            .is_none()
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(
        harness.state().project().unwrap(),
        &h3d_core::sample::house()
    );
}

#[test]
fn showing_a_wall_never_edits_it() {
    // A wall far longer than a value's range shows as it is: selecting it records nothing.
    let mut bundle = h3d_core::sample::bundle();
    let mut long = bundle.project.site.walls[0].clone();
    long.id = h3d_core::Id::from_u128(0x10a6);
    long.start = glam::DVec2::new(-20.0, -20.0);
    long.end = glam::DVec2::new(100.0, -20.0);
    bundle.project.site.walls.push(long.clone());
    let file = PickedFile {
        name: "long.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    harness.set_size(egui::vec2(1280.0, 1400.0));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select_in_3d(Some(long.id));
    harness.run();
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
    assert_eq!(
        harness.state().project().unwrap().site.walls.last(),
        Some(&long)
    );
}

#[test]
fn cleaning_up_the_walls_reports_and_undoes_at_once() {
    // The sample's south wall overshooting its corner by a centimetre, as LH3D leaves walls.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[0].level.walls[0].end.x += 0.01;
    let jittered = bundle.project.clone();
    let file = PickedFile {
        name: "jittered.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls").click();
    harness.run();
    harness.get_by_label("Cleaned up: 1 wall end joined");
    assert_eq!(ground_walls(&harness)[0].end, glam::DVec2::new(9.0, 0.0));
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &jittered);
    // Clean, it says so and records nothing.
    harness.get_by_label("Redo").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls").click();
    harness.run();
    harness.get_by_label("The walls are clean already");
    assert_eq!(
        harness.state().project().unwrap().storeys[0].level.walls[0].end,
        glam::DVec2::new(9.0, 0.0)
    );
}

#[test]
fn aligning_with_the_storey_below_reports_and_undoes_at_once() {
    // The sample's first floor's east wall 2 cm east of the ground floor's, as LH3D leaves walls.
    let mut bundle = h3d_core::sample::bundle();
    for end in [0, 1] {
        let wall = &mut bundle.project.storeys[1].level.walls[1];
        if end == 0 {
            wall.start.x += 0.02;
        } else {
            wall.end.x += 0.02;
        }
    }
    let off = bundle.project.clone();
    let file = PickedFile {
        name: "off.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // The ground floor has nothing below it.
    open_menu(&mut harness, "Edit");
    assert!(
        harness
            .get_by_label("Align with the storey below")
            .accesskit_node()
            .is_disabled()
    );
    show_level(&mut harness, "First floor");
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Align with the storey below").click();
    harness.run();
    harness.get_by_label("Aligned with the storey below: 1 wall moved");
    let east = &harness.state().project().unwrap().storeys[1].level.walls[1];
    assert!((east.start.x - 9.0).abs() < 1e-9 && (east.end.x - 9.0).abs() < 1e-9);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &off);
    // Aligned, it says so and records nothing.
    harness.get_by_label("Redo").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Align with the storey below").click();
    harness.run();
    harness.get_by_label("The walls are aligned with the storey below already");
}

#[test]
fn a_wall_selected_upstairs_lines_up_on_the_storey_below_from_the_panel() {
    // The sample's first floor's east wall 20 cm inside the ground floor's: beyond the storey's reach.
    let mut bundle = h3d_core::sample::bundle();
    let east = bundle.project.storeys[1].level.walls[1].id;
    for wall in &mut bundle.project.storeys[1].level.walls {
        for end in [&mut wall.start, &mut wall.end] {
            if (end.x - 9.0).abs() < 1e-9 {
                end.x = 8.8;
            }
        }
    }
    // A wall standing free in the middle of the first floor, over nothing like it.
    let mut free = bundle.project.storeys[1].level.walls[0].clone();
    (free.id, free.start, free.end) = (
        h3d_core::Id::from_u128(9999),
        glam::DVec2::new(2.0, 3.5),
        glam::DVec2::new(4.0, 3.5),
    );
    bundle.project.storeys[1].level.walls.push(free);
    let off = bundle.project.clone();
    let file = PickedFile {
        name: "off.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    // Absent without a wall selected, and on the ground floor, which has nothing below it.
    assert!(harness.query_by_label("Align with below").is_none());
    let ground_wall = ground_walls(&harness)[1].id;
    harness.state_mut().select(Some(ground_wall));
    harness.run();
    assert!(harness.query_by_label("Align with below").is_none());
    show_level(&mut harness, "First floor");
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Align with below").click();
    harness.run();
    harness.get_by_label("Aligned with the storey below: 3 walls moved");
    let walls = &harness.state().project().unwrap().storeys[1].level.walls;
    assert!((walls[1].start.x - 9.0).abs() < 1e-9 && (walls[1].end.x - 9.0).abs() < 1e-9);
    // Its neighbours stretched to it.
    assert!((walls[0].end.x - 9.0).abs() < 1e-9 && (walls[2].start.x - 9.0).abs() < 1e-9);
    // Lined up, it says so and records nothing.
    harness.get_by_label("Align with below").click();
    harness.run();
    harness.get_by_label("The wall is aligned with the storey below already");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &off);
    // Over nothing it could line up on: refused, saying why.
    harness
        .state_mut()
        .select(Some(h3d_core::Id::from_u128(9999)));
    harness.run();
    harness.get_by_label("Align with below").click();
    harness.run();
    harness.get_by_label_contains("no wall of the storey below lies under this one");
    assert_eq!(harness.state().project().unwrap(), &off);
    // A room selected: absent.
    let room = harness.state().project().unwrap().storeys[1].level.rooms[0].id;
    harness.state_mut().select(Some(room));
    harness.run();
    assert!(harness.query_by_label("Align with below").is_none());
}

#[test]
fn a_wall_drawn_upstairs_snaps_to_the_storey_below() {
    let mut harness = drawing_walls();
    // The ground floor has none below it.
    assert!(!harness.state_mut().storey_below_drawn());
    show_level(&mut harness, "First floor");
    assert!(harness.state_mut().storey_below_drawn());
    let upper = |harness: &Harness<'static, App>| {
        harness.state().project().unwrap().storeys[1]
            .level
            .walls
            .clone()
    };
    let before = upper(&harness).len();
    // From near the foot of the ground floor's partition, at x = 5.7, which the first floor lacks: onto its end
    // rather than along the first floor's south wall.
    for at in [[5.72, 0.02], [5.0, 3.0], [5.0, 3.0]] {
        tap_model(&mut harness, at);
    }
    let walls = upper(&harness);
    assert_eq!(walls.len(), before + 1);
    assert!(
        (walls[before].start - glam::DVec2::new(5.7, 0.0)).length() < 1e-9,
        "{:?}",
        walls[before].start
    );
    // Left out from View > Layers: neither drawn nor snapped to. Near the partition's head, at (5.7, 7), the first
    // floor's own north wall taken instead.
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness
        .get_by_label("Storey below in the edit mode")
        .click();
    harness.run();
    close_menus(&mut harness);
    assert!(!harness.state_mut().storey_below_drawn());
    for at in [[5.72, 6.98], [5.0, 4.0], [5.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    let walls = upper(&harness);
    assert_eq!(walls.len(), before + 2);
    assert!(
        (walls[before + 1].start - glam::DVec2::new(5.72, 7.0)).length() < 1e-3,
        "{:?}",
        walls[before + 1].start
    );
    // Outside the edit mode, not drawn either.
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(!harness.state_mut().storey_below_drawn());
}

#[test]
fn a_chain_of_taps_draws_joined_walls() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    // In the living room: an L of two walls, ended by a tap on its last point.
    for at in [[1.0, 2.0], [3.0, 2.0], [3.0, 4.0], [3.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    let (first, second) = (&walls[before], &walls[before + 1]);
    assert!((first.start - glam::DVec2::new(1.0, 2.0)).length() < 0.01);
    assert_eq!(first.end, second.start, "joined");
    assert!((second.end - glam::DVec2::new(3.0, 4.0)).length() < 0.01);
    assert_eq!(
        first.thickness,
        h3d_core::Length::metres(0.2),
        "the tool's thickness"
    );
    // Mitred at their shared end: their footprints share both corners there.
    let footprints = h3d_core::plan::footprints(&walls);
    let (a, b) = (&footprints[before], &footprints[before + 1]);
    assert!(
        (a.end.left - b.start.left).length() < 1e-9
            && (a.end.right - b.start.right).length() < 1e-9
    );
    // The chain ended: the next tap starts another.
    tap_model(&mut harness, [1.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 2);
    // Undo takes back the last wall drawn, one at a time.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before + 1);
}

#[test]
fn a_wall_ending_on_another_s_face_joins_it_in_a_t() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    // From the living room down to the south wall's inner face, a few centimetres off it: snapped onto it.
    for at in [[2.0, 3.0], [2.0, 0.14], [2.0, 0.14]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let new = &walls[before];
    assert!(
        new.end.y <= 0.125 + 1e-9,
        "on the face or the axis: {:?}",
        new.end
    );
    // A T: the new wall's footprint stops at the south wall's face.
    let footprint = &h3d_core::plan::footprints(&walls)[before];
    assert!(
        (footprint.end.left.y - 0.125).abs() < 1e-6 && (footprint.end.right.y - 0.125).abs() < 1e-6,
        "{footprint:?}"
    );
}

#[test]
fn a_typed_length_sets_the_wall_being_drawn() {
    // On a keyboard: the pointer aiming east in the plan, the length typed there, Enter.
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    let east = harness.state().plan_to_screen([2.3, 2.0]).unwrap();
    harness.hover_at(east);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("2.55".to_owned()));
    harness.run();
    // Backspace is the length's, not a Delete of the selection.
    harness.key_press(egui::Key::Backspace);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let new = &walls[before];
    assert!((new.length().in_metres() - 2.5).abs() < 1e-9, "{new:?}");
    assert!(new.direction().dot(glam::DVec2::X) > 0.999, "{new:?}");
}

#[test]
fn a_finger_aims_then_types_the_length_and_the_angle() {
    // On the iPad: no hover; a drag aims, the side panel's fields take the numbers.
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    drag_in_plan(&mut harness, [1.5, 2.5], [3.0, 2.0]);
    // The aim shown: 2 m east.
    let shown = harness
        .get_by_label("Next length (m)")
        .accesskit_node()
        .value()
        .unwrap_or_default();
    assert!(shown.starts_with("2.0"), "{shown}");
    let type_in = |harness: &mut Harness<'static, App>, field: &str, text: &str| {
        harness.get_by_label(field).focus();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.get_by_label(field).type_text(text);
        harness.key_press(egui::Key::Enter);
        harness.run();
    };
    type_in(&mut harness, "Next length (m)", "1.5");
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    // The first point a tap's, through the screen's f32 points.
    assert!(
        (walls[before].end - glam::DVec2::new(2.5, 2.0)).length() < 1e-5,
        "{:?}",
        walls[before]
    );
    // An angle typed aims the next wall: 90°, north.
    type_in(&mut harness, "Next angle (°)", "90");
    type_in(&mut harness, "Next length (m)", "2");
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    assert!(
        (walls[before + 1].end - glam::DVec2::new(2.5, 4.0)).length() < 1e-5,
        "{:?}",
        walls[before + 1]
    );
}

#[test]
fn showing_the_wall_being_drawn_draws_nothing() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    // Aimed far out of the house, and close to the last point: only shown.
    for at in [[400.0, 2.0], [1.001, 2.0]] {
        let pos = harness.state().plan_to_screen(at).unwrap();
        harness.hover_at(pos);
        harness.run();
    }
    assert_eq!(ground_walls(&harness).len(), before);
}

#[test]
fn the_chain_ends_with_escape_another_level_or_tool() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    let starts_afresh = |harness: &mut Harness<'static, App>| {
        let count = ground_walls(harness).len();
        tap_model(harness, [2.0, 5.0]);
        assert_eq!(
            ground_walls(harness).len(),
            count,
            "a tap starts a chain, draws nothing"
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
    };
    tap_model(&mut harness, [1.0, 2.0]);
    harness.key_press(egui::Key::Escape);
    harness.run();
    starts_afresh(&mut harness);
    // Another tool, and back.
    tap_model(&mut harness, [1.0, 2.0]);
    harness.get_by_label("Select").click();
    harness.run();
    harness.get_by_label("Wall").click();
    harness.run();
    starts_afresh(&mut harness);
    // An undo of an edit not the chain's: a chain only started has drawn nothing to take back.
    tap_model(&mut harness, [1.0, 2.0]);
    tap_model(&mut harness, [3.0, 2.0]);
    assert_eq!(ground_walls(&harness).len(), before + 1);
    harness.key_press(egui::Key::Escape);
    harness.run();
    tap_model(&mut harness, [1.0, 5.0]);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before);
    starts_afresh(&mut harness);
    // Another level: a chain of the ground floor draws nothing on it once the first floor shows.
    tap_model(&mut harness, [1.0, 2.0]);
    show_level(&mut harness, "First floor");
    harness.run();
    tap_model(&mut harness, [3.0, 2.0]);
    show_level(&mut harness, "Ground floor");
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before);
    let upper = harness.state().project().unwrap().storeys[1]
        .level
        .walls
        .len();
    assert_eq!(
        upper,
        h3d_core::sample::house().storeys[1].level.walls.len()
    );
}

#[test]
fn a_wall_drawn_takes_the_tool_s_values_and_steps() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    for (field, value) in [("Wall thickness (m)", "0.3"), ("Wall height (m)", "3")] {
        harness.get_by_label(field).focus();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.get_by_label(field).type_text(value);
        harness.key_press(egui::Key::Enter);
        harness.run();
    }
    let before = ground_walls(&harness).len();
    // A tap 31° from the last point, 2.003 m away: on 30°, 2 m.
    let from = glam::DVec2::new(1.0, 2.0);
    let at = from + glam::DVec2::from_angle(31f64.to_radians()) * 2.003;
    tap_model(&mut harness, from.into());
    tap_model(&mut harness, at.into());
    let walls = ground_walls(&harness);
    let new = &walls[before];
    assert_eq!(new.thickness, h3d_core::Length::metres(0.3));
    assert_eq!(
        (new.height_start, new.height_end),
        (h3d_core::Length::metres(3.0), h3d_core::Length::metres(3.0))
    );
    let expected = from + glam::DVec2::from_angle(30f64.to_radians()) * 2.0;
    assert!(
        (new.end - expected).length() < 1e-6,
        "{:?} {expected:?}",
        new.end
    );
}

#[test]
fn a_chain_of_one_wall_does_not_close_over_itself() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    for at in [[1.0, 2.0], [3.0, 2.0], [1.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_walls(&harness).len(), before + 1);
    // Ended: the next tap starts a chain.
    tap_model(&mut harness, [2.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 1);
}

#[test]
fn a_closed_chain_joins_its_last_wall_to_its_first() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    for at in [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 4);
    assert_eq!(walls[before + 3].end, walls[before].start, "closed");
    // Closed, the chain ended: a tap starts nothing joined to it.
    tap_model(&mut harness, [2.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 4);
}

#[test]
fn drawing_a_wall_a_drag_aims_it_rather_than_pans() {
    let mut harness = drawing_walls();
    tap_model(&mut harness, [1.0, 2.0]);
    let start = harness.state().plan_to_screen([1.0, 2.0]).unwrap();
    drag_in_plan(&mut harness, [1.5, 2.5], [3.0, 2.0]);
    assert_eq!(
        harness.state().plan_to_screen([1.0, 2.0]).unwrap(),
        start,
        "the plan stays"
    );
    // Aimed: the side panel shows the wall the drag aims, 2 m east; a tap where the finger lifted draws it.
    let shown = harness
        .get_by_label("Next length (m)")
        .accesskit_node()
        .value()
        .unwrap_or_default();
    assert!(shown.starts_with("2.0"), "{shown}");
    tap_model(&mut harness, [3.0, 2.0]);
    let walls = ground_walls(&harness);
    assert!((walls.last().unwrap().end - glam::DVec2::new(3.0, 2.0)).length() < 0.01);
}
/// Five rooms by four, 4 m square, each node moved by `off` of its index, the rows' walls then the columns', from the
/// identifier `first`: as `h3d_core::align`'s tests draw them.
fn rooms(off: impl Fn(usize) -> glam::DVec2, first: u128) -> Vec<h3d_core::model::Wall> {
    let node = |i: usize, j: usize| {
        #[expect(clippy::cast_precision_loss, reason = "a handful of rooms")]
        let at = glam::DVec2::new(4.0 * i as f64, 4.0 * j as f64);
        at + off(i * 5 + j)
    };
    let mut ends = Vec::new();
    for j in 0..=4 {
        for i in 0..5 {
            ends.push((node(i, j), node(i + 1, j)));
        }
    }
    for i in 0..=5 {
        for j in 0..4 {
            ends.push((node(i, j), node(i, j + 1)));
        }
    }
    ends.into_iter()
        .zip(first..)
        .map(|((start, end), id)| h3d_core::model::Wall {
            id: h3d_core::id::Id::from_u128(id),
            start,
            end,
            thickness: h3d_core::units::Length::metres(0.2),
            height_start: h3d_core::units::Length::metres(2.5),
            height_end: h3d_core::units::Length::metres(2.5),
            materials: h3d_core::model::WallMaterials::default(),
        })
        .collect()
}

/// A number in [-0.5, 0.5) drawn from `k` and `salt`, as `h3d_core::align`'s tests draw it.
fn noise(k: usize, salt: u64) -> f64 {
    let mut x = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    #[expect(clippy::cast_precision_loss, reason = "under ten thousand")]
    let unit = (x % 10_000) as f64 / 10_000.0;
    unit - 0.5
}

#[test]
fn walls_too_far_off_to_square_are_said_so() {
    // Over rooms square, the same rooms with corners up to 25 cm off: some cannot be squared to settle. With salt 39
    // the storey is left as it was; with salt 1 its walls only line up.
    for (salt, notice) in [
        (39, "Some walls could not be squared: nothing moved"),
        (
            1,
            "Aligned with the storey below: 7 walls moved; some walls could not be squared",
        ),
    ] {
        let mut bundle = h3d_core::sample::bundle();
        bundle.project.storeys[0].level = h3d_core::model::Level {
            walls: rooms(|_| glam::DVec2::ZERO, 1),
            ..h3d_core::model::Level::default()
        };
        bundle.project.storeys[1].level = h3d_core::model::Level {
            walls: rooms(
                |k| glam::DVec2::new(noise(k, salt), noise(k, salt + 500)) * 0.5,
                100,
            ),
            ..h3d_core::model::Level::default()
        };
        let drawn = bundle.project.clone();
        let file = PickedFile {
            name: "far.h3d".to_owned(),
            bytes: bundle.write().unwrap(),
        };
        let mut harness = harness_on(desktop(), Some(file), Disk::default());
        open_menu(&mut harness, "File");
        harness.get_by_label("Open…").click();
        harness.run();
        show_level(&mut harness, "First floor");
        open_menu(&mut harness, "Edit");
        harness.get_by_label("Align with the storey below").click();
        harness.run();
        harness.get_by_label(notice);
        if salt == 39 {
            assert_eq!(harness.state().project().unwrap(), &drawn);
        }
    }
}

/// Hovers the plan at the model's point `at`, types `text` there as a keyboard gives it, then Enter.
fn type_in_plan(harness: &mut Harness<'static, App>, at: [f64; 2], text: &str) {
    let pos = harness.state().plan_to_screen(at).unwrap();
    harness.hover_at(pos);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text(text.to_owned()));
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
}

/// A tap in the plan at the model's point `at`, shift held, as a keyboard gives it.
fn shift_tap_model(harness: &mut Harness<'static, App>, at: [f64; 2]) {
    let pos = harness.state().plan_to_screen(at).unwrap();
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    for pressed in [true, false] {
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(pos));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::SHIFT,
        });
        harness.run();
    }
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

/// What the side panel's field `label` shows.
fn shown(harness: &Harness<'static, App>, label: &str) -> String {
    harness
        .get_by_label(label)
        .accesskit_node()
        .value()
        .unwrap_or_default()
}

/// Whether `a` and `b` lie within ten micrometres of each other: a tap goes through the screen's f32 points.
fn near(a: glam::DVec2, b: [f64; 2]) -> bool {
    a.distance(b.into()) < 1e-5
}

#[test]
fn a_wall_drawn_by_its_face_lies_beside_the_taps() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    harness.get_by_label("Left").click();
    harness.run();
    // An L in the living room, by the walls' left faces, the tool's 0.2 m thick.
    for at in [[1.0, 2.0], [3.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    // Under way, the chain keeps the face it started with: the choice greyed.
    assert!(harness.get_by_label("Axis").accesskit_node().is_disabled());
    for at in [[3.0, 4.0], [3.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    let (first, second) = (&walls[before], &walls[before + 1]);
    // Their axes half a thickness right of the taps, joined where those lines cross.
    assert!(near(first.start, [1.0, 1.9]), "{first:?}");
    assert!(near(first.end, [3.1, 1.9]), "{first:?}");
    assert_eq!(first.end, second.start, "joined");
    assert!(near(second.end, [3.1, 4.0]), "{second:?}");
    // Their left faces through the taps, meeting at the corner tapped.
    let footprints = h3d_core::plan::footprints(&walls);
    let (a, b) = (&footprints[before], &footprints[before + 1]);
    assert!(near(a.start.left, [1.0, 2.0]), "{a:?}");
    assert!(
        near(a.end.left, [3.0, 2.0]) && near(b.start.left, [3.0, 2.0]),
        "{a:?} {b:?}"
    );
    assert!(near(b.end.left, [3.0, 4.0]), "{b:?}");
    // The right face, a closed square drawn clockwise: every wall outside the taps, the last joined to the first.
    harness.get_by_label("Right").click();
    harness.run();
    for at in [[1.0, 5.0], [1.0, 6.0], [2.0, 6.0], [2.0, 5.0], [1.0, 5.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 6);
    let square = &walls[before + 2..];
    assert!(near(square[0].start, [0.9, 4.9]), "{square:?}");
    assert_eq!(square[3].end, square[0].start, "closed");
    for pair in square.windows(2) {
        assert_eq!(pair[0].end, pair[1].start, "joined");
    }
}

#[test]
fn shift_squares_the_next_wall() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    // A first wall 4° off the plan's x axis, shift held: on the axis.
    let from = glam::DVec2::new(1.0, 1.5);
    let tilted = |angle: f64, length: f64, from: glam::DVec2| {
        let at = from + glam::DVec2::from_angle(angle.to_radians()) * length;
        [at.x, at.y]
    };
    tap_model(&mut harness, from.into());
    shift_tap_model(&mut harness, tilted(4.0, 2.5, from));
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let first = walls[before].clone();
    assert!(
        first.direction().dot(glam::DVec2::X) > 1.0 - 1e-12,
        "{first:?}"
    );
    // The next tapped 98° from it, shift held: square to it, its length the tap's along that way.
    shift_tap_model(&mut harness, tilted(98.0, 2.5, first.end));
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    let second = &walls[before + 1];
    assert!(
        second.direction().dot(first.direction()).abs() < 1e-12,
        "{second:?}"
    );
    // Without shift, the same tap is not squared: the right angle was shift's.
    tap_model(&mut harness, tilted(188.0, 2.5, second.end));
    let walls = ground_walls(&harness);
    let third = &walls[before + 2];
    assert!(
        third.direction().dot(second.direction()).abs() > 1e-3,
        "{third:?}"
    );
    // Right angle, for a finger, does as shift does.
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Right angle").click();
    harness.run();
    let from = glam::DVec2::new(1.0, 4.5);
    tap_model(&mut harness, from.into());
    tap_model(&mut harness, tilted(-5.0, 2.5, from));
    let walls = ground_walls(&harness);
    let fourth = walls.last().unwrap();
    assert!(
        fourth.direction().dot(glam::DVec2::X) > 1.0 - 1e-12,
        "{fourth:?}"
    );
}

#[test]
fn an_undo_keeps_the_chain_going() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    for at in [[1.0, 2.0], [3.0, 2.0], [3.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_walls(&harness).len(), before + 2);
    // The last wall taken back: the chain goes on from its start.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before + 1);
    tap_model(&mut harness, [3.0, 0.9]);
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    assert_eq!(walls[before].end, walls[before + 1].start, "joined");
    assert!(
        near(walls[before + 1].end, [3.0, 0.9]),
        "{:?}",
        walls[before + 1]
    );
    // Back to its first point, every wall taken back: a tap there still draws from it.
    for _ in 0..2 {
        harness.get_by_label("Undo").click();
        harness.run();
    }
    assert_eq!(ground_walls(&harness).len(), before);
    tap_model(&mut harness, [1.0, 4.0]);
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    assert!(near(walls[before].start, [1.0, 2.0]), "{:?}", walls[before]);
    // Redo ends it, as any edit not the chain's: the next tap starts another.
    harness.get_by_label("Undo").click();
    harness.run();
    harness.get_by_label("Redo").click();
    harness.run();
    tap_model(&mut harness, [2.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 1);
}

#[test]
fn typed_lengths_draw_three_walls_in_a_row() {
    // The user's report: a length typed then Enter once drew nothing, saying nothing. An undo had ended the chain,
    // and the keys then went nowhere.
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 1.0]);
    type_in_plan(&mut harness, [1.5, 1.0], "2");
    type_in_plan(&mut harness, [3.0, 1.5], "1.5");
    assert_eq!(ground_walls(&harness).len(), before + 2);
    harness.get_by_label("Undo").click();
    harness.run();
    type_in_plan(&mut harness, [3.0, 1.5], "2");
    type_in_plan(&mut harness, [2.5, 3.0], "2");
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 3);
    let drawn = &walls[before..];
    for (wall, end) in drawn.iter().zip([[3.0, 1.0], [3.0, 3.0], [1.0, 3.0]]) {
        assert!(near(wall.end, end), "{drawn:?}");
    }
    for pair in drawn.windows(2) {
        assert_eq!(pair[0].end, pair[1].start, "joined");
    }
    // No chain under way, a length typed draws nothing, and says why.
    harness.key_press(egui::Key::Escape);
    harness.run();
    type_in_plan(&mut harness, [2.0, 5.0], "2");
    assert_eq!(ground_walls(&harness).len(), before + 3);
    harness.get_by_label_contains("a length goes on from the last point drawn");
}

#[test]
fn typed_coordinates_start_and_end_walls() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    let type_point = |harness: &mut Harness<'static, App>, x: &str, y: &str| {
        for (field, text) in [("x (m)", x), ("y (m)", y)] {
            harness.get_by_label(field).focus();
            harness.run();
            harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            harness.run();
            harness.get_by_label(field).type_text(text);
            harness.run();
        }
        harness.key_press(egui::Key::Enter);
        harness.run();
    };
    // The first point typed starts the chain, the next ends a wall there, exactly.
    type_point(&mut harness, "1.234", "2");
    type_point(&mut harness, "3.5", "2,25");
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    assert_eq!(walls[before].start, glam::DVec2::new(1.234, 2.0));
    assert_eq!(walls[before].end, glam::DVec2::new(3.5, 2.25));
    // Not a number, or not a finite one: said, nothing drawn.
    for (x, y) in [("3.5", "north"), ("NaN", "3"), ("3.5", "inf")] {
        type_point(&mut harness, x, y);
        assert_eq!(ground_walls(&harness).len(), before + 1, "{x} {y}");
        harness.get_by_label_contains("not a coordinate");
    }
    for (field, text, said) in [
        ("Next length (m)", "inf", "not a length"),
        ("Next angle (°)", "NaN", "not an angle"),
    ] {
        crate::type_into(&mut harness, field, text);
        assert_eq!(ground_walls(&harness).len(), before + 1, "{field}");
        harness.get_by_label_contains(said);
    }
}

#[test]
fn the_target_and_the_point_are_said_before_the_tap() {
    // The user's report: the snap took a storey below's outer corner or its axis without showing which.
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    show_level(&mut harness, "First floor");
    // The first floor's partition is missing: near the ground floor's, at x = 5.7, 0.1 m thick, its east face at 5.75.
    let pos = harness.state().plan_to_screen([5.76, 3.0]).unwrap();
    harness.hover_at(pos);
    harness.run();
    harness.get_by_label_contains("on a wall's face, on the storey below");
    let x = shown(&harness, "x (m)");
    assert!(x.starts_with("5.75"), "{x}");
    // Within the side panel's field column, every row of the tool.
    for label in [
        "Alignment",
        "Left",
        "Axis",
        "Right",
        "Right angle",
        "x (m)",
        "y (m)",
    ] {
        let rect = harness.get_by_label(label).rect();
        assert!(rect.right() <= 172.0 + 0.5, "{label}: {rect:?}");
    }
}

#[test]
fn a_thickness_changed_mid_chain_keeps_the_walls_before_straight() {
    // Each wall's line beside its points by its own thickness: the wall before, 0.2 m thick, keeps its face on its
    // points when the next is drawn 0.4 m thick.
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    harness.get_by_label("Left").click();
    harness.run();
    for at in [[1.0, 2.0], [3.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    crate::type_into(&mut harness, "Wall thickness (m)", "0.4");
    for at in [[3.0, 4.0], [1.0, 4.0], [1.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 4);
    let first = &walls[before];
    // Its end where the second's axis, 0.2 m right of x = 3, meets it; its start where the closing wall's does.
    assert!(near(first.end, [3.2, 1.9]), "{first:?}");
    assert!(near(first.start, [0.8, 1.9]), "{first:?}");
    assert_eq!(walls[before + 3].end, first.start, "closed");
}

#[test]
fn digits_typed_before_a_chain_are_dropped_when_it_starts() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    // A digit typed over the plan with no chain, then a tap starting one: the digit gone, not the first of a length.
    let pos = harness.state().plan_to_screen([1.0, 1.0]).unwrap();
    harness.hover_at(pos);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("2".to_owned()));
    harness.run();
    tap_model(&mut harness, [1.0, 1.0]);
    type_in_plan(&mut harness, [1.5, 1.0], "1");
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    assert!(near(walls[before].end, [2.0, 1.0]), "{:?}", walls[before]);
    // The chain ended, an `x` half typed, then a tap starting another: the field shows where the next point would
    // land again.
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("x (m)").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("x (m)").type_text("7");
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    tap_model(&mut harness, [1.0, 5.0]);
    let pos = harness.state().plan_to_screen([2.5, 5.0]).unwrap();
    harness.hover_at(pos);
    harness.run();
    let x = shown(&harness, "x (m)");
    assert!(x.starts_with("2.5"), "{x}");
}

#[test]
fn a_corner_too_sharp_for_a_face_is_refused() {
    // By a face, a corner turning nearly back would put the walls' corner far past the point tapped.
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    harness.get_by_label("Left").click();
    harness.run();
    for at in [[1.0, 2.0], [4.0, 2.0], [1.5, 2.25]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    assert!(near(walls[before].end, [4.0, 1.9]), "{:?}", walls[before]);
    harness.get_by_label_contains("too sharp");
    // Straight back over it too.
    tap_model(&mut harness, [2.5, 2.0]);
    assert_eq!(ground_walls(&harness).len(), before + 1);
    harness.get_by_label_contains("too sharp");
}

#[test]
fn undoing_a_face_drawn_corner_puts_the_wall_before_back() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    harness.get_by_label("Left").click();
    harness.run();
    for at in [[1.0, 5.0], [3.0, 5.0], [3.0, 6.5]] {
        tap_model(&mut harness, at);
    }
    assert!(near(ground_walls(&harness)[before].end, [3.1, 4.9]));
    harness.get_by_label("Undo").click();
    harness.run();
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    // Back beside its last point, square to it, as before the corner.
    assert!(near(walls[before].end, [3.0, 4.9]), "{:?}", walls[before]);
    // The chain goes on from there, by the same face.
    tap_model(&mut harness, [3.0, 6.0]);
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    assert!(near(walls[before].end, [3.1, 4.9]), "{:?}", walls[before]);
    assert_eq!(walls[before].end, walls[before + 1].start, "joined");
}

#[test]
fn an_undo_while_a_field_is_dragged_ends_the_chain() {
    // The undo takes the drag back, not the chain's last wall: the chain cannot go on from that wall's start.
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    for at in [[1.0, 2.0], [3.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    harness.state_mut().select(Some(crate::ground_wall(0)));
    harness.run();
    let start = harness.get_by_label("Thickness (m)").rect().center();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    for step in [10.0, 20.0, 30.0] {
        harness.hover_at(start + egui::vec2(step, 0.0));
        harness.run();
    }
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    harness.drop_at(start + egui::vec2(30.0, 0.0));
    harness.run();
    assert_eq!(
        ground_walls(&harness).len(),
        before + 1,
        "the wall drawn kept"
    );
    assert!((ground_walls(&harness)[0].thickness.in_metres() - 0.25).abs() < 1e-9);
    // Ended: the next tap starts a chain rather than drawing from (1, 2).
    tap_model(&mut harness, [1.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 1);
}

#[test]
fn the_alignment_s_choices_lie_on_one_line_under_its_name() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let name = harness.get_by_label("Alignment").rect();
    let choices = ["Left", "Axis", "Right"].map(|label| harness.get_by_label(label).rect());
    for choice in &choices {
        assert!(
            choice.top() >= name.bottom() - 0.5,
            "{choice:?} under {name:?}"
        );
        assert!(
            (choice.center().y - choices[0].center().y).abs() < 0.5,
            "{choices:?}: one line"
        );
        assert!(choice.right() <= 172.0 + 0.5, "{choice:?}");
    }
    // Shift said in the status bar before the first tap too, as while the chain goes on.
    harness.get_by_label_contains("shift or Right angle squares it");
    tap_model(&mut harness, [1.0, 2.0]);
    harness.get_by_label_contains("shift or Right angle squares it");
}

#[test]
fn a_wall_drawn_inside_another_along_it_is_refused() {
    // The user's walls (2026-12-09): a wall 0.61 m thick, one standing on it, then one started where they meet, by its
    // right face, 0.2 m thick: its axis 0.1 m into the thick wall, it ran inside it, and the thick wall's end, read as
    // standing on it, came out with a slanted face.
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    let type_point = |harness: &mut Harness<'static, App>, x: &str, y: &str| {
        for (field, text) in [("x (m)", x), ("y (m)", y)] {
            harness.get_by_label(field).focus();
            harness.run();
            harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            harness.run();
            harness.get_by_label(field).type_text(text);
            harness.run();
        }
        harness.key_press(egui::Key::Enter);
        harness.run();
    };
    let end_chain = |harness: &mut Harness<'static, App>| {
        let pos = harness.state().plan_to_screen([2.0, 5.5]).unwrap();
        harness.hover_at(pos);
        harness.run();
        harness.key_press(egui::Key::Escape);
        harness.run();
    };
    crate::type_into(&mut harness, "Wall thickness (m)", "0.61");
    type_point(&mut harness, "3.45", "4.19");
    type_point(&mut harness, "3.45", "2.71");
    end_chain(&mut harness);
    crate::type_into(&mut harness, "Wall thickness (m)", "0.2");
    type_point(&mut harness, "3.45", "3.066");
    type_point(&mut harness, "5.05", "3.066");
    end_chain(&mut harness);
    assert_eq!(ground_walls(&harness).len(), before + 2);
    harness.get_by_label("Right").click();
    harness.run();
    type_point(&mut harness, "3.45", "3.066");
    type_point(&mut harness, "3.45", "2.046");
    assert_eq!(ground_walls(&harness).len(), before + 2, "refused");
    harness.get_by_label_contains("inside another wall");
    // Beside it, flush with its face, it is drawn: by its right face from the thick wall's east face.
    end_chain(&mut harness);
    type_point(&mut harness, "3.755", "2.71");
    type_point(&mut harness, "3.755", "1.7");
    assert_eq!(ground_walls(&harness).len(), before + 3);
}
