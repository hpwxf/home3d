//! Stairs: placed by two taps, their shape and risers in the side panel (lot 9m).

use egui_kittest::kittest::Queryable as _;

use crate::{editing_the_sample, ground_level, tap_model};

#[test]
fn the_stair_tool_places_a_straight_stair() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Stair").click();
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
    harness.get_by_label("Stair").click();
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
    harness.get_by_label("Stair").click();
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
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness.get_by_label("Stair").click();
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
