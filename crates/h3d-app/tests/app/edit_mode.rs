//! The edit mode's panel: its header and its tools.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;

use crate::{
    chosen_tool, editing_the_sample, ground_level, ground_wall, ground_walls, harness, open_menu,
    select_room, tap, tap_model,
};

#[test]
fn the_edit_mode_unfolds_its_tools_in_two_groups() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    // Folded, the edit mode's header is no tool among others, and shows none.
    let header = harness.get_by_label("Edit mode");
    assert_eq!(
        header.accesskit_node().role(),
        egui::accesskit::Role::DisclosureTriangle
    );
    assert_eq!(header.accesskit_node().data().is_expanded(), Some(false));
    for tool in ["Select", "Split", "Merge with…", "Add", "Wall", "Slab"] {
        assert!(harness.query_by_label(tool).is_none(), "{tool}");
    }
    // Unfolded, sideways, floating over the plan, which does not move, in two rows beside the header: Add, Select,
    // Split and Merge with…; then the kinds (lot 9y).
    harness.set_size(egui::vec2(1600.0, 800.0));
    harness.run();
    let corner = harness.state().plan_to_screen([0.0, 0.0]).unwrap();
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert_eq!(
        harness
            .get_by_label("Edit mode")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    assert_eq!(harness.state().plan_to_screen([0.0, 0.0]).unwrap(), corner);
    let rect = |label: &str| harness.get_by_label(label).rect();
    let row = |labels: &[&str]| {
        for pair in labels.windows(2) {
            assert!(rect(pair[1]).left() > rect(pair[0]).right(), "{pair:?}");
            assert!(
                (rect(pair[1]).top() - rect(pair[0]).top()).abs() < 1.0,
                "{pair:?}"
            );
        }
    };
    row(&["Edit mode", "Add", "Select", "Split", "Merge with…"]);
    row(&[
        "Wall",
        "Door",
        "Window",
        "Opening",
        "Room",
        "Slab opening",
        "Slab",
    ]);
    assert!(rect("Wall").top() >= rect("Select").bottom() - 0.5);
    assert!((rect("Wall").left() - rect("Add").left()).abs() < 1.0);
    // Two rows high: nothing under the header but the second row.
    assert!(rect("Slab").bottom() - rect("Edit mode").top() < 3.0 * rect("Select").height());
    assert!(chosen_tool(&harness, "Select"));
    // Fitted, the house clear of the panel.
    let north = harness.state().plan_to_screen([5.0, 7.0]).unwrap();
    assert!(north.y > rect("Slab").bottom(), "{north:?}");
    // Two taps between its tools with the Wall tool draw nothing: the panel takes them.
    let between = |a: &str, b: &str| {
        egui::pos2(
            f32::midpoint(rect(a).right(), rect(b).left()),
            rect(a).center().y,
        )
    };
    let (first, second) = (between("Split", "Merge with…"), between("Wall", "Door"));
    crate::choose(&mut harness, "Wall");
    harness.run();
    let walls = ground_walls(&harness).len();
    tap(&mut harness, first);
    tap(&mut harness, second);
    assert_eq!(ground_walls(&harness).len(), walls);
    harness.get_by_label("Select").click();
    harness.run();
    harness.set_size(egui::vec2(1280.0, 800.0));
    harness.run();
    let walls = ground_walls(&harness).len();
    // Folded again, the edit mode is off: a tap selects.
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(harness.query_by_label("Wall").is_none());
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(ground_walls(&harness).len(), walls);
    assert_eq!(harness.state().selected(), Some(ground_wall(2)));
}

#[test]
fn split_and_merge_wait_for_a_wall_or_a_room_selected() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let greyed = |harness: &Harness<'_, App>, label: &str| {
        harness.get_by_label(label).accesskit_node().is_disabled()
    };
    // Nothing selected, a door selected: both greyed.
    assert!(greyed(&harness, "Split") && greyed(&harness, "Merge with…"));
    let door = ground_level(&harness).openings[0].id;
    harness.state_mut().select(Some(door));
    harness.run();
    assert!(greyed(&harness, "Split") && greyed(&harness, "Merge with…"));
    // A room: both.
    select_room(&mut harness, "Living room");
    assert!(!greyed(&harness, "Split") && !greyed(&harness, "Merge with…"));
    // A wall: both; Split then cuts that wall and no other.
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    assert!(!greyed(&harness, "Split") && !greyed(&harness, "Merge with…"));
    harness.get_by_label("Split").click();
    harness.run();
    let walls = ground_walls(&harness).len();
    tap_model(&mut harness, [0.0, 3.0]);
    assert_eq!(
        ground_walls(&harness).len(),
        walls,
        "the west wall, not selected"
    );
    harness.get_by_label_contains("not on the selected wall");
    assert!(chosen_tool(&harness, "Split"));
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(ground_walls(&harness).len(), walls + 1);
    // Done, back to Select, the wall still selected.
    assert!(chosen_tool(&harness, "Select"));
    assert_eq!(harness.state().selected(), Some(ground_wall(2)));
    // Chosen, then the selection no longer a wall nor a room: back to Select.
    harness.get_by_label("Split").click();
    harness.run();
    harness.state_mut().select(Some(door));
    harness.run();
    assert!(chosen_tool(&harness, "Select"));
    // Chosen, then Escape: back to Select.
    select_room(&mut harness, "Living room");
    harness.get_by_label("Merge with…").click();
    harness.run();
    assert!(chosen_tool(&harness, "Merge with…"));
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(chosen_tool(&harness, "Select"));
}

#[test]
fn a_narrow_plan_keeps_the_tools_over_it() {
    // The views stacked, the plan 180 points wide: every tool within the plan, its name
    // on one line, Add's tools on several lines. Tall enough for the house to stay clear of the panel's band under the
    // tools' rows (the Roof tool's made one more, lot 9l, and Measure and Text, lot 9q: 900 points left the plan short
    // of a third under it).
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(420.0, 960.0));
    harness.run();
    let [_, plan] = harness.state().view_rects();
    let plan = plan.unwrap();
    let rect = |label: &str| harness.get_by_label(label).rect();
    let line = rect("Select").height();
    for tool in [
        "Select",
        "Split",
        "Merge with…",
        "Add",
        "Wall",
        "Door",
        "Window",
        "Opening",
        "Room",
        "Slab opening",
        "Slab",
        "Roof",
    ] {
        assert!(
            plan.contains_rect(rect(tool)),
            "{tool}: {:?} in {plan:?}",
            rect(tool)
        );
        assert!(
            rect(tool).height() <= line + 0.5,
            "{tool}: {:?}",
            rect(tool)
        );
    }
    assert!(rect("Room").top() >= rect("Wall").bottom() - 0.5);
    // Add's next lines run under "Add" (at the landing of 9m, 9l and 9q, a line shorter so).
    assert!(
        (rect("Room").left() - rect("Add").left()).abs() < 0.5,
        "{:?} {:?} {:?}",
        rect("Add"),
        rect("Wall"),
        rect("Room")
    );
    // The house clear of the panel, the plan its whole width.
    let (west, east) = (
        harness.state().plan_to_screen([0.0, 7.0]).unwrap(),
        harness.state().plan_to_screen([9.0, 7.0]).unwrap(),
    );
    assert!(east.x - west.x > 100.0, "{west:?} {east:?}");
    assert!(west.y > rect("Roof").bottom(), "{west:?}");
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(harness.query_by_label("Wall").is_none(), "folded");
}

#[test]
fn a_finger_pressing_a_field_is_told_to_the_page_for_the_keyboard() {
    // The user's check on the iPad (9w): the keyboard came only on a second tap. The page is told, while a finger
    // presses a field the user types into, so that it focuses the hidden input as that finger lifts.
    let disk = crate::Disk::default();
    let mut harness = crate::harness_on(
        h3d_app::platform::Capabilities::default(),
        None,
        disk.clone(),
    );
    crate::open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness.state_mut().select(Some(crate::ground_wall(0)));
    harness.run();
    let pressed = || *disk.field_pressed.lock().unwrap();
    let field = harness
        .get_all_by_label("Thickness (m)")
        .find(|node| node.accesskit_node().role() == eframe::egui::accesskit::Role::SpinButton)
        .expect("the thickness's field")
        .rect()
        .center();
    harness.drag_at(field);
    harness.run();
    assert!(pressed(), "pressed on the field");
    harness.drop_at(field);
    harness.run();
    harness.run();
    assert!(!pressed(), "lifted");
    // Tapped, a number field says it takes the keyboard in its click's very frame, a button still (the user's check
    // on the iPad): else eframe blurs the input the page focused within the touch.
    for pressed in [true, false] {
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(field));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: field,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
        harness.step();
    }
    assert!(
        harness.output().platform_output.ime.is_some(),
        "the keyboard kept in the click's frame"
    );
    harness.run();
    // Pressing the plan is no field.
    let plan = crate::plan_centre(&harness);
    harness.drag_at(plan);
    harness.run();
    assert!(!pressed(), "the plan");
    harness.drop_at(plan);
    harness.run();
}
