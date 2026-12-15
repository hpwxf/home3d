//! The side panel's layout and the edit mode's tools in a narrow or short plan (lot 9f): a header of a fixed height,
//! each tool's and element's fields in fixed places, every option within the panel, the tools within reach.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;

use crate::{
    Disk, chosen_tool, editing_the_sample, furnished, ground_wall, harness, harness_on, open_menu,
    sample_door, sample_door_selected, table, tap_model,
};

/// The side panel's width, unfolded (points).
const SIDE: f32 = 240.0;

/// The status bar's height along the window's bottom (points).
const STATUS: f32 = 24.0;

/// Where the widgets `labels` are drawn.
fn rects<const N: usize>(harness: &Harness<'_, App>, labels: [&str; N]) -> [egui::Rect; N] {
    labels.map(|label| harness.get_by_label(label).rect())
}

#[test]
fn the_wall_tool_s_fields_stay_put_after_a_save() {
    // In a browser: the project's state one line before a save ("Changes not saved"), two after (where it is kept,
    // and when).
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk);
    harness.set_size(egui::vec2(1280.0, 1400.0));
    let door = sample_door_selected(&mut harness);
    harness.get_by_label("Edit mode").click();
    harness.run();
    crate::choose(&mut harness, "Wall");
    harness.run();
    harness.state_mut().select(Some(door));
    harness.run();
    let fields = [
        "Wall thickness (m)",
        "Wall height (m)",
        "Width (m)",
        "Flip hinges",
    ];
    let before = rects(&harness, fields);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Changes not saved");
    assert_eq!(rects(&harness, fields), before, "edited");
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    harness.get_by_label("Last saved 2026-12-09 14:45");
    assert_eq!(rects(&harness, fields), before, "saved");
    // A chain started: the next wall's length and angle, greyed until then, in the same places.
    assert!(
        harness
            .get_by_label("Next length (m)")
            .accesskit_node()
            .is_disabled()
    );
    tap_model(&mut harness, [2.0, 2.0]);
    assert!(
        !harness
            .get_by_label("Next length (m)")
            .accesskit_node()
            .is_disabled()
    );
    assert_eq!(rects(&harness, fields), before, "a chain started");
}

#[test]
fn an_opening_s_fields_stay_put_from_one_leaf_to_two() {
    let mut harness = harness(Capabilities::default());
    harness.set_size(egui::vec2(1280.0, 1400.0));
    sample_door_selected(&mut harness);
    // One leaf: its hinges said among the door's lines, a line the door of two leaves has not.
    harness.get_by_label("Hinges: start side");
    let fields = [
        "Width (m)",
        "Height (m)",
        "Sill (m)",
        "Duplicate",
        "Delete",
        "Flip hinges",
        "Flip side",
        "1",
        "2",
        "3",
        "Sliding",
    ];
    let before = rects(&harness, fields);
    // The count on one row after its name, in figures alone.
    let leaves = harness.get_by_label("Leaves:").rect();
    let counts = rects(&harness, ["1", "2", "3"]);
    assert!(
        counts
            .iter()
            .all(|count| (count.top() - leaves.top()).abs() < 1.0 && count.left() > leaves.right()),
        "{leaves:?} {counts:?}"
    );
    harness.get_by_label("2").click();
    harness.run();
    harness.get_by_label("Leaves: 2");
    assert_eq!(rects(&harness, fields), before, "two leaves");
    harness.get_by_label("Sliding").click();
    harness.run();
    harness.get_by_label("Leaves: 2, sliding");
    assert_eq!(rects(&harness, fields), before, "sliding");
    // Nothing to flip on sliding leaves: greyed where they were.
    for flip in ["Flip hinges", "Flip side"] {
        assert!(
            harness.get_by_label(flip).accesskit_node().is_disabled(),
            "{flip}"
        );
    }
}

#[test]
fn the_sliding_option_shows_in_a_narrow_panel() {
    let mut harness = harness(Capabilities::default());
    harness.set_size(egui::vec2(1280.0, 1400.0));
    sample_door_selected(&mut harness);
    for option in ["1", "2", "3", "Sliding"] {
        let rect = harness.get_by_label(option).rect();
        assert!(
            rect.left() >= 0.0 && rect.right() <= SIDE,
            "{option}: {rect:?} past the side panel"
        );
    }
    // Within reach: a tap on it sets it.
    harness.get_by_label("Sliding").click();
    harness.run();
    let door = sample_door();
    let sliding = harness
        .state()
        .project()
        .unwrap()
        .storeys
        .iter()
        .flat_map(|storey| &storey.level.openings)
        .find(|opening| opening.id == door)
        .unwrap()
        .filling
        .sliding;
    assert!(sliding);
}

/// The edit mode's tools: Select's group and Add's, Object left out (it opens the catalogue's window over the plan).
const TOOLS: [&str; 15] = [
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
    "Stair",
    "Roof",
    "Measure",
    "Text",
];

/// The tools a tap chooses with nothing selected, Add first, so that each kind is its tool rather than narrowing
/// Select (lot 9y): Split and Merge with… wait for a selection.
const CHOSEN: [&str; 13] = [
    "Add",
    "Stair",
    "Wall",
    "Door",
    "Window",
    "Opening",
    "Room",
    "Slab opening",
    "Slab",
    "Roof",
    "Measure",
    "Text",
    "Select",
];

/// Every tool within `within`, on one line, and each a tap chooses chosen by a tap at its middle.
fn tools_reachable(harness: &mut Harness<'static, App>, within: egui::Rect) {
    let line = harness.get_by_label("Select").rect().height();
    for tool in TOOLS.iter().chain(&["Object"]) {
        let rect = harness.get_by_label(tool).rect();
        assert!(within.contains_rect(rect), "{tool}: {rect:?} in {within:?}");
        assert!(rect.height() <= line + 0.5, "{tool}: {rect:?}");
    }
    for tool in CHOSEN {
        harness.get_by_label(tool).click();
        harness.run();
        assert!(chosen_tool(harness, tool), "{tool}");
    }
}

#[test]
fn the_edit_mode_s_tools_stay_reachable_in_a_plan_80_points_wide() {
    // The iPad's narrowest split view, the plan alone beside the side panel: the plan 80 points wide.
    let mut harness = editing_the_sample();
    harness.get_by_label("Plan view").click();
    harness.run();
    harness.set_size(egui::vec2(SIDE + 80.0, 800.0));
    harness.run();
    let plan = harness.state().view_rects()[1].unwrap();
    assert!((plan.width() - 80.0).abs() < 2.0, "{plan:?}");
    let screen = harness.ctx.content_rect();
    let views = egui::Rect::from_min_max(
        egui::pos2(screen.left(), plan.top()),
        egui::pos2(screen.right(), screen.bottom() - STATUS),
    );
    tools_reachable(&mut harness, views);
    // The side panel folded: the plan takes its room, the tools over it.
    let fold = harness.get_by_label("Side panel");
    assert_eq!(
        fold.accesskit_node().role(),
        egui::accesskit::Role::DisclosureTriangle
    );
    assert_eq!(fold.accesskit_node().data().is_expanded(), Some(true));
    fold.click();
    harness.run();
    assert_eq!(
        harness
            .get_by_label("Side panel")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(false)
    );
    let plan = harness.state().view_rects()[1].unwrap();
    assert!(plan.width() > 250.0, "{plan:?}");
    tools_reachable(&mut harness, plan);
    // And unfolded again.
    harness.get_by_label("Side panel").click();
    harness.run();
    let plan = harness.state().view_rects()[1].unwrap();
    assert!((plan.width() - 80.0).abs() < 2.0, "{plan:?}");
}

#[test]
fn the_edit_mode_s_tools_stay_reachable_in_a_short_plan() {
    // A narrow window, the views stacked: the plan under the 3D view, shorter than its tools on their lines.
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(420.0, 400.0));
    harness.run();
    let plan = harness.state().view_rects()[1].unwrap();
    assert!(plan.height() < 180.0 && plan.width() < 200.0, "{plan:?}");
    // The views' top, under the menu bar: the panel goes over the 3D view, never over the bar.
    let [three_d, _] = harness.state().view_rects();
    let screen = harness.ctx.content_rect();
    let views = egui::Rect::from_min_max(
        egui::pos2(screen.left(), three_d.unwrap().top()),
        egui::pos2(screen.right(), screen.bottom() - STATUS),
    );
    tools_reachable(&mut harness, views);
}

/// Where the edit mode's panel is: its header and its tools, with the frame's margin.
fn edit_panel(harness: &Harness<'_, App>) -> egui::Rect {
    TOOLS
        .iter()
        .chain(&["Object", "Edit mode"])
        .map(|label| {
            // The tool, not a heading of the same name in the side panel ("Wall" for a wall selected).
            let nodes: Vec<_> = harness.query_all_by_label(label).collect();
            nodes
                .iter()
                .find(|node| node.accesskit_node().role() != egui::accesskit::Role::Label)
                .unwrap_or(&nodes[0])
                .rect()
        })
        .fold(egui::Rect::NOTHING, egui::Rect::union)
        .expand(8.0)
}

/// The fields `labels` of the side panel clear of the edit mode's panel; a tap on each of `typed` takes the keys.
fn fields_clear(harness: &mut Harness<'static, App>, labels: &[&str], typed: &[&str]) {
    let panel = edit_panel(harness);
    for label in labels.iter().chain(typed) {
        let rect = harness.get_by_label(label).rect();
        assert!(!rect.intersects(panel), "{label}: {rect:?} under {panel:?}");
    }
    for label in typed {
        harness.get_by_label(label).click();
        harness.run();
        assert!(
            harness.get_by_label(label).accesskit_node().is_focused(),
            "{label}"
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
    }
}

#[test]
fn the_edit_mode_s_panel_covers_no_field_in_the_narrowest_split_view() {
    // The iPad's narrowest split view, the plan alone beside the side panel: the panel goes over the side panel, clear
    // of its fields, whatever the selection.
    let mut harness = furnished();
    harness.get_by_label("Plan view").click();
    harness.run();
    harness.set_size(egui::vec2(SIDE + 80.0, 700.0));
    harness.run();
    let actions = ["Copy id", "Delete", "Hide"];
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    fields_clear(
        &mut harness,
        &actions,
        &[
            "Thickness (m)",
            "Start height (m)",
            "End height (m)",
            "Length (m)",
        ],
    );
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    fields_clear(
        &mut harness,
        &[
            "Duplicate",
            "Flip hinges",
            "Flip side",
            "1",
            "2",
            "3",
            "Sliding",
        ],
        &["Width (m)", "Height (m)", "Sill (m)"],
    );
    harness.state_mut().select(Some(table().id));
    harness.run();
    fields_clear(
        &mut harness,
        &["Replace with…", "Duplicate"],
        &["Angle (°)", "Above floor (m)"],
    );
    crate::choose(&mut harness, "Wall");
    harness.run();
    fields_clear(
        &mut harness,
        &[
            "Wall thickness (m)",
            "Wall height (m)",
            "Next length (m)",
            "Next angle (°)",
            "Alignment",
            "Left",
            "Axis",
            "Right",
            "Right angle",
        ],
        &["x (m)", "y (m)"],
    );
}

#[test]
fn the_edit_mode_s_tools_scroll_by_touch_in_a_window_shorter_than_them() {
    // The plan alone in a window lower than the panel unfolded: its tools scroll, by a finger's drag. Text, the last
    // tool, out of sight first (Floor, before the landing of 9m, 9l and 9q, which made Add's lines run under "Add").
    let mut harness = editing_the_sample();
    harness.get_by_label("Plan view").click();
    harness.run();
    harness.set_size(egui::vec2(420.0, 260.0));
    harness.run();
    let plan = harness.state().view_rects()[1].unwrap();
    let floor = |harness: &Harness<'_, App>| harness.get_by_label("Text").rect();
    assert!(
        floor(&harness).bottom() > plan.bottom(),
        "{:?}",
        floor(&harness)
    );
    // A finger: egui's scrolling by a drag is for touch.
    for phase in [egui::TouchPhase::Start, egui::TouchPhase::End] {
        harness.event(egui::Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(0),
            phase,
            pos: plan.right_bottom() - egui::vec2(4.0, 4.0),
            force: None,
        });
    }
    harness.run();
    let start = harness.get_by_label("Add").rect().center();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    for up in [15.0, 30.0, 45.0, 60.0, 75.0, 90.0] {
        harness.hover_at(start - egui::vec2(0.0, up));
        harness.run();
    }
    harness.drop_at(start - egui::vec2(0.0, 90.0));
    for _ in 0..10 {
        harness.step();
    }
    harness.run();
    assert!(plan.contains_rect(floor(&harness)), "{:?}", floor(&harness));
    crate::choose(&mut harness, "Text");
    harness.run();
    assert!(chosen_tool(&harness, "Text"));
}

#[test]
fn the_wall_tool_s_fields_are_named_apart_from_the_selection_s() {
    // The Wall tool chosen keeps the selection: its fields and the selected wall's or object's each named once.
    let mut harness = furnished();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    crate::choose(&mut harness, "Wall");
    harness.run();
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    for label in ["Length (m)", "Next length (m)", "Next angle (°)"] {
        assert_eq!(harness.query_all_by_label(label).count(), 1, "{label}");
    }
    harness.state_mut().select(Some(table().id));
    harness.run();
    assert_eq!(harness.query_all_by_label("Angle (°)").count(), 1);
}

#[test]
fn a_tap_shows_the_header_s_name_whole() {
    // A name longer than the side panel is cut short; the iPad has no hover: a tap shows it whole.
    let name = "A house with a name much too long for the side panel's width";
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.name = name.to_owned();
    let picked = h3d_app::platform::PickedFile {
        name: "long.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = crate::harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    assert!(
        harness.get_by_label(name).rect().right() <= SIDE,
        "cut short"
    );
    assert_eq!(harness.query_all_by_label(name).count(), 1);
    harness.get_by_label(name).click();
    harness.run();
    assert_eq!(harness.query_all_by_label(name).count(), 2, "shown whole");
}

#[test]
fn the_selection_s_actions_stay_put_whatever_its_kind() {
    // Under the selection's kind and id, the same row for a wall, a door and an object: ready for several.
    let mut harness = furnished();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let actions = ["Copy id", "Delete", "Hide"];
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    let wall = rects(&harness, actions);
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    assert_eq!(rects(&harness, actions), wall, "a door");
    harness.state_mut().select(Some(table().id));
    harness.run();
    assert_eq!(rects(&harness, actions), wall, "an object");
}

#[test]
fn the_wheel_scrolls_the_edit_mode_s_tools_in_a_short_window() {
    // The plan alone in a window shorter than the tools: the wheel over the panel scrolls them (lot 9l's review).
    let mut harness = editing_the_sample();
    harness.get_by_label("Plan view").click();
    harness.run();
    harness.set_size(egui::vec2(420.0, 260.0));
    harness.run();
    let before = harness.get_by_label("Slab").rect();
    let over = harness.get_by_label("Add").rect().center();
    harness.hover_at(over);
    harness.run();
    for _ in 0..5 {
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -60.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        harness.run();
    }
    for _ in 0..10 {
        harness.step();
    }
    harness.run();
    let after = harness.get_by_label("Slab").rect();
    assert!(
        after.top() < before.top() - 20.0,
        "{before:?} then {after:?}"
    );
}

#[test]
fn add_then_wall_chooses_the_wall_tool() {
    // Add and Select first, the kinds under them (lot 9y): Add chosen waits for a kind, which is then the tool.
    let mut harness = editing_the_sample();
    assert!(chosen_tool(&harness, "Select"));
    harness.get_by_label("Add").click();
    harness.run();
    assert!(chosen_tool(&harness, "Add"));
    assert!(!chosen_tool(&harness, "Select"));
    harness.get_by_label_contains("Add: choose what to add");
    harness.get_by_label("Wall").click();
    harness.run();
    assert!(chosen_tool(&harness, "Add") && chosen_tool(&harness, "Wall"));
    harness.get_by_label_contains("Wall: tap where the wall starts");
    // Another kind: its tool, Add still chosen.
    harness.get_by_label("Door").click();
    harness.run();
    assert!(chosen_tool(&harness, "Door") && !chosen_tool(&harness, "Wall"));
    // Select again: narrowed to the kind Add had, doors.
    harness.get_by_label("Select").click();
    harness.run();
    assert!(chosen_tool(&harness, "Select") && chosen_tool(&harness, "Door"));
    for kind in ["Add", "Wall"] {
        assert!(!chosen_tool(&harness, kind), "{kind}");
    }
    // Add and Select on one row, before Split and the kinds under them.
    let (add, select, split, wall) = (
        harness.get_by_label("Add").rect(),
        harness.get_by_label("Select").rect(),
        harness.get_by_label("Split").rect(),
        harness.get_by_label("Wall").rect(),
    );
    assert!((add.center().y - select.center().y).abs() < 1.0);
    assert!(add.right() < select.left() && select.right() < split.left());
    assert!(wall.top() > add.bottom());
}

#[test]
fn the_kind_stays_chosen_between_add_and_select() {
    let mut harness = editing_the_sample();
    // Select narrowed to windows, then Add: the Window tool.
    harness.get_by_label("Window").click();
    harness.run();
    assert!(chosen_tool(&harness, "Select") && chosen_tool(&harness, "Window"));
    harness.get_by_label("Add").click();
    harness.run();
    assert!(chosen_tool(&harness, "Add") && chosen_tool(&harness, "Window"));
    harness.get_by_label_contains("Window: tap a wall");
    // Back to Select: still narrowed to windows.
    harness.get_by_label("Select").click();
    harness.run();
    assert!(chosen_tool(&harness, "Select") && chosen_tool(&harness, "Window"));
    assert!(!chosen_tool(&harness, "Add"));
    // Window tapped again: Select takes every kind, and Add waits for one.
    harness.get_by_label("Window").click();
    harness.run();
    assert!(!chosen_tool(&harness, "Window"));
    harness.get_by_label("Add").click();
    harness.run();
    assert!(chosen_tool(&harness, "Add"));
    harness.get_by_label_contains("Add: choose what to add");
    for kind in ["Wall", "Door", "Window"] {
        assert!(!chosen_tool(&harness, kind), "{kind}");
    }
    // Narrowed to doors, the edit mode left and back: every kind again, Add waiting for one.
    harness.get_by_label("Door").click();
    harness.run();
    harness.get_by_label("Select").click();
    harness.run();
    assert!(chosen_tool(&harness, "Door"));
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(chosen_tool(&harness, "Select") && !chosen_tool(&harness, "Door"));
    harness.get_by_label("Add").click();
    harness.run();
    assert!(!chosen_tool(&harness, "Door"));
}
