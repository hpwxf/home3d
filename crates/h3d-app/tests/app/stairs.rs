//! Stairs: placed by two taps, their shape and risers in the side panel (lot 9m).

use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::{editing_the_sample, ground_level, tap_model};

#[test]
fn the_stair_tool_places_a_straight_stair() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Stair");
    harness.run();
    // Its rows shown at once, the ground floor's 2.7 m shared by 15 risers of 18 cm unless told otherwise.
    harness.get_by_label("Stair tool");
    harness.get_by_label("Riser: 18.0 cm");
    harness.get_by_label_contains("tap where it starts");
    // Where it starts, then the way it climbs: up the plan's `x`.
    tap_model(&mut harness, [1.0, 3.0]);
    assert!(
        ground_level(&harness).stairs.is_empty(),
        "a start alone places nothing"
    );
    harness.get_by_label_contains("tap the way it climbs");
    tap_model(&mut harness, [3.0, 3.1]);
    let stairs = ground_level(&harness).stairs;
    assert_eq!(stairs.len(), 1);
    let stair = &stairs[0];
    assert!(
        stair.start.distance(glam::DVec2::new(1.0, 3.0)) < 0.05,
        "{stair:?}"
    );
    assert!(
        stair.direction.in_degrees().abs() < 1e-6,
        "snapped by steps: {stair:?}"
    );
    assert_eq!(stair.shape, h3d_core::model::StairShape::Straight);
    assert_eq!(stair.risers(), 15);
    assert_eq!(harness.state().selected(), Some(stair.id));
    harness.get_by_label("Risers: 15");
    // The Stair tool still chosen, whose rows set the next stair: the one placed says its shape and sizes.
    harness.get_by_label("Shape: straight");
    harness.get_by_label("Width: 0.90 m, going: 0.25 m");
    // Built in 3D to the first floor, whose slab it opens; no slab opening stored.
    let project = harness.state().project().unwrap().clone();
    assert_eq!(
        project.storeys[1].level.slab_openings,
        h3d_core::sample::house().storeys[1].level.slab_openings
    );
    let solids = h3d_core::solid::project(
        &project,
        &std::collections::BTreeMap::new(),
        h3d_app::library::embedded(),
    );
    let (_, high) = solids[1]
        .of(stair.id)
        .filter_map(|part| part.mesh.bounds())
        .reduce(|(l, h), (a, b)| (l.min(a), h.max(b)))
        .unwrap();
    // Its last tread a riser under the first floor's, whose slab's edge is the last riser.
    assert!((high.z - 2.52).abs() < 1e-9, "{high}");
    let floor_over = |solids: &h3d_core::solid::Solids| {
        use h3d_core::solid::Surface;
        solids
            .parts
            .iter()
            .filter(|part| matches!(part.surface, Surface::Slab | Surface::Floor))
            .any(|part| {
                part.mesh
                    .hit(glam::DVec3::new(2.5, 3.0, 1.0), glam::DVec3::Z, true)
                    .is_some()
            })
    };
    assert!(
        !floor_over(&solids[2]),
        "the first floor open over the stair"
    );
    // One edit: undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness).stairs.len(), 0, "undone");
}

#[test]
fn an_l_stair_takes_its_turn_and_risers_from_the_panel() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Stair");
    harness.run();
    harness.get_by_label("L").click();
    harness.run();
    harness.get_by_label("Right").click();
    harness.run();
    crate::type_into(&mut harness, "Risers", "16");
    harness.get_by_label("Riser: 16.9 cm");
    tap_model(&mut harness, [1.0, 5.0]);
    tap_model(&mut harness, [3.0, 5.0]);
    let stairs = ground_level(&harness).stairs;
    assert_eq!(
        stairs.len(),
        1,
        "{:?}",
        harness.state().project().unwrap().validate()
    );
    assert_eq!(
        stairs[0].shape,
        h3d_core::model::StairShape::L {
            turn: h3d_core::model::Turn::Right
        }
    );
    let flights: Vec<u32> = stairs[0].flights.iter().map(|f| f.risers).collect();
    assert_eq!(flights, [8, 8]);
    // Too few risers for the storey: refused, and why.
    crate::type_into(&mut harness, "Risers", "8");
    tap_model(&mut harness, [1.0, 1.5]);
    tap_model(&mut harness, [3.0, 1.5]);
    assert_eq!(ground_level(&harness).stairs.len(), 1);
    // Named by what it is, not by an identifier the plan does not show.
    harness.get_by_label_contains("the stair placed: its risers are too high or too low");
    harness.get_by_label_contains("between 13 and 22 cm");
}

#[test]
fn a_stair_needs_a_floor_above_and_its_risers_follow_the_level() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Stair");
    harness.run();
    // Risers typed on the ground floor, then the first floor shown: its own 2.5 m asks its own count, 14 of 17.9 cm.
    crate::type_into(&mut harness, "Risers", "8");
    harness.get_by_label("Riser: 33.8 cm");
    crate::show_level(&mut harness, "First floor");
    harness.get_by_label("Riser: 17.9 cm");
    // The site's ground lies at the ground floor's height: nothing to climb to, said before any tap, and a tap places
    // nothing.
    crate::show_level(&mut harness, "Site");
    harness.get_by_label("No floor above to climb to");
    harness.get_by_label_contains("Stair: no floor above to climb to");
    tap_model(&mut harness, [1.0, -1.0]);
    tap_model(&mut harness, [3.0, -1.0]);
    assert_eq!(harness.state().project().unwrap().site.stairs.len(), 0);
    harness.get_by_label_contains("show a storey to place a stair on it");
}

#[test]
fn a_stair_started_in_a_raised_room_climbs_from_its_floor() {
    // At the landing of 9m beside 9x: the kitchen raised 0.9 m within the ground floor's 2.7 m, a stair started in it
    // climbs the 1.8 m left, 10 risers of 18 cm, as `validate` and its solid reckon it; 15 over the storey's 2.7 m
    // would each climb 12 cm there, under the least, and the tap be refused.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[0].level.rooms[1].floor_offset = h3d_core::units::Length::metres(0.9);
    let picked = h3d_app::platform::PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness =
        crate::harness_picking(h3d_app::platform::Capabilities::default(), Some(picked));
    crate::open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    crate::show_level(&mut harness, "Ground floor");
    harness.get_by_label("Edit mode").click();
    harness.run();
    crate::choose(&mut harness, "Stair");
    harness.run();
    // Before a start, the storey's floor: 15 risers of 18 cm.
    harness.get_by_label("Riser: 18.0 cm");
    tap_model(&mut harness, [7.3, 1.0]);
    // Started in the kitchen: its floor, 10 risers of 18 cm.
    harness.get_by_label("Riser: 18.0 cm");
    tap_model(&mut harness, [7.3, 3.0]);
    let stairs = ground_level(&harness).stairs;
    assert_eq!(stairs.len(), 1, "placed, not refused");
    assert_eq!(stairs[0].risers(), 10);
}

#[test]
fn escape_drops_a_stair_s_start() {
    // The user's check of 2b: Escape left the start tapped, the next tap placing a stair from it.
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Stair");
    harness.run();
    tap_model(&mut harness, [1.0, 3.0]);
    harness.get_by_label_contains("tap the way it climbs");
    harness.key_press(eframe::egui::Key::Escape);
    harness.run();
    harness.get_by_label_contains("tap where it starts");
    // The tool still chosen: the next tap starts afresh, and nothing is placed.
    tap_model(&mut harness, [1.0, 1.5]);
    assert_eq!(
        ground_level(&harness).stairs.len(),
        0,
        "a start alone places nothing"
    );
    tap_model(&mut harness, [3.0, 1.5]);
    let stairs = ground_level(&harness).stairs;
    assert_eq!(stairs.len(), 1);
    assert!(
        stairs[0].start.distance(glam::DVec2::new(1.0, 1.5)) < 0.05,
        "{stairs:?}"
    );
}

/// The sample in the edit mode, a straight stair placed from (1, 3) up the plan's `x`, then Select chosen.
fn a_stair_placed() -> (
    egui_kittest::Harness<'static, h3d_app::App>,
    h3d_core::model::Stair,
) {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Stair");
    harness.run();
    tap_model(&mut harness, [1.0, 3.0]);
    tap_model(&mut harness, [3.0, 3.1]);
    harness.get_by_label("Select").click();
    harness.run();
    let stair = ground_level(&harness).stairs[0].clone();
    assert_eq!(harness.state().selected(), Some(stair.id));
    (harness, stair)
}

#[test]
fn a_stair_placed_is_moved_by_a_drag_with_select() {
    // The user's check of 2b: a stair placed could not be moved.
    let (mut harness, stair) = a_stair_placed();
    crate::drag_in_plan(&mut harness, [2.0, 3.0], [2.0, 2.0]);
    let moved = ground_level(&harness).stairs[0].clone();
    assert!(
        moved
            .start
            .distance(stair.start - glam::DVec2::new(0.0, 1.0))
            < 0.05,
        "{moved:?}"
    );
    assert_eq!(Some(moved.id), harness.state().selected(), "still selected");
    // One edit, undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness).stairs[0], stair);
}

#[test]
fn a_selected_stair_s_fields_set_it() {
    // The user's check of 2b: the side panel's fields set the stair selected, with Select chosen.
    let (mut harness, stair) = a_stair_placed();
    crate::type_into(&mut harness, "Stair width (m)", "1.1");
    let set = |harness: &egui_kittest::Harness<'static, h3d_app::App>| {
        ground_level(harness).stairs[0].clone()
    };
    assert!(
        (set(&harness).width.in_metres() - 1.1).abs() < 1e-9,
        "{:?}",
        set(&harness)
    );
    crate::type_into(&mut harness, "Way up (°)", "90");
    assert!(
        (set(&harness).direction.in_degrees() - 90.0).abs() < 1e-6,
        "{:?}",
        set(&harness)
    );
    // An L, its risers shared between its two flights.
    harness.get_by_label("L").click();
    harness.run();
    let flights: Vec<u32> = set(&harness).flights.iter().map(|f| f.risers).collect();
    assert_eq!(flights, [7, 8]);
    assert!(matches!(
        set(&harness).shape,
        h3d_core::model::StairShape::L { .. }
    ));
    harness.get_by_label("Risers: 7 + 8");
    // Typed, one edit; too few for the storey's rise, refused and said why, the stair as it was.
    crate::type_into(&mut harness, "Risers", "16");
    let flights: Vec<u32> = set(&harness).flights.iter().map(|f| f.risers).collect();
    assert_eq!(flights, [8, 8]);
    crate::type_into(&mut harness, "Risers", "3");
    assert_eq!(set(&harness).risers(), 16);
    harness.get_by_label_contains("risers are too high or too low");
    // The well greyed but for a U.
    assert!(
        harness
            .query_all_by_label("Well (m)")
            .any(|node| node.accesskit_node().is_disabled())
    );
    // Each its edit.
    for _ in 0..4 {
        harness.get_by_label("Undo").click();
        harness.run();
    }
    assert_eq!(ground_level(&harness).stairs[0], stair);
}

#[test]
fn the_void_a_stair_opens_is_dashed_in_the_plan_above() {
    // The user's check of 2b: built in 3D, the void was missing from the first floor's plan.
    let (mut harness, stair) = a_stair_placed();
    crate::show_level(&mut harness, "First floor");
    let voids = |harness: &mut egui_kittest::Harness<'static, h3d_app::App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .on(h3d_core::plan::Family::SlabOpenings)
            .filter(|item| item.element.is_none())
            .count()
    };
    assert_eq!(voids(&mut harness), 1);
    // Taken back from the first floor: its plan drawn again, though its own level did not change.
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(
        ground_level(&harness)
            .stairs
            .iter()
            .all(|s| s.id != stair.id)
    );
    assert_eq!(voids(&mut harness), 0);
}
