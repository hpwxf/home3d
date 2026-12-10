//! Split levels: a room's floor offset typed in its panel.

use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::{editing_the_sample, ground_level, select_room, type_into};

/// The sample's kitchen's floor offset, metres.
fn kitchen_offset(harness: &egui_kittest::Harness<'static, h3d_app::App>) -> f64 {
    ground_level(harness)
        .rooms
        .iter()
        .find(|room| room.name == "Kitchen")
        .unwrap()
        .floor_offset
        .in_metres()
}

#[test]
fn a_room_s_floor_offset_typed_is_one_edit() {
    let mut harness = editing_the_sample();
    let before = ground_level(&harness);
    select_room(&mut harness, "Kitchen");
    type_into(&mut harness, "Floor offset (m)", "0.17");
    assert!((kitchen_offset(&harness) - 0.17).abs() < 1e-9);
    // The room alone changed: what stands in it follows its floor when derived.
    let mut expected = before.clone();
    expected
        .rooms
        .iter_mut()
        .find(|room| room.name == "Kitchen")
        .unwrap()
        .floor_offset = h3d_core::Length::metres(0.17);
    assert_eq!(ground_level(&harness), expected);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness), before);
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
    // Lowered through the ground floor's slab, 0.2 m thick: refused, nothing recorded.
    type_into(&mut harness, "Floor offset (m)", "-0.3");
    assert_eq!(ground_level(&harness), before);
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
    // Raised to the storey's height, 2.7 m, where the next begins: the field holds it there, and the core refuses it.
    type_into(&mut harness, "Floor offset (m)", "5");
    assert_eq!(ground_level(&harness), before);
}
