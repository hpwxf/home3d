//! The menu bar and the settings window.

use eframe::egui;
use eframe::egui::accesskit::Toggled;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::platform::Capabilities;

use crate::{
    drawing_walls, ground_walls, harness, open_menu, plan_centre, sample_door, sample_window,
    show_level, tap, tap_model,
};

#[test]
fn the_menu_bar_holds_the_project_s_actions() {
    let mut harness = harness(Capabilities::default());
    // Not in the side panel any more.
    assert!(harness.query_by_label("Open…").is_none());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…");
    harness.get_by_label("Settings…");
    harness.get_by_label("Demos").click();
    harness.run();
    harness.get_by_label("A sample house").click();
    harness.run();
    assert!(harness.state().project().is_some());
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls");
    // The selection's edits: a window duplicated, a wall deleted with its openings.
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    let openings = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Duplicate the selection").click();
    harness.run();
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        openings + 1
    );
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Delete the selection").click();
    harness.run();
    assert!(ground_walls(&harness).iter().all(|wall| wall.id != south));
    // Two families in a row: the Plan content submenu stays open.
    open_menu(&mut harness, "View");
    harness.get_by_label("Plan content").click();
    harness.run();
    harness.get_by_label("Rooms").click();
    harness.run();
    harness.get_by_label("Dimensions").click();
    harness.run();
    for family in ["Rooms", "Dimensions"] {
        assert_eq!(
            harness.get_by_label(family).accesskit_node().toggled(),
            Some(Toggled::False)
        );
    }
    open_menu(&mut harness, "View");
    for item in [
        "Reset views",
        "Walk",
        "Storeys…",
        "Plan content",
        "Elements…",
        "Diagnostics…",
    ] {
        harness.get_by_label(item);
    }
    // What the Storeys window's eyes do now (lot 9y).
    assert!(harness.query_by_label("Every storey in 3D").is_none());
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    show_level(&mut harness, "First floor");
    harness.get_by_label("Level: First floor");
    assert_eq!(
        harness.state().selected(),
        None,
        "a level's selection stays with it"
    );
    // Undo and Redo stay at hand, a tap away.
    harness.get_by_label("Undo");
    harness.get_by_label("Redo");
}

#[test]
fn the_roof_demo_opens_from_the_file_menu_s_demos() {
    let mut harness = harness(Capabilities::default());
    crate::open_demo(&mut harness, "Roofs");
    let project = harness.state().project().expect("the demo open");
    assert_eq!(project.name, "Roof demo");
    assert_eq!(
        project
            .levels()
            .map(|level| level.roofs.len())
            .sum::<usize>(),
        5
    );
}

#[test]
fn the_settings_open_in_a_window_and_are_kept() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    harness.get_by_label("Live Home 3D's look").click();
    harness.run();
    harness.get_by_label("Close").click();
    harness.run();
    assert!(
        harness.query_by_label("Live Home 3D's look").is_none(),
        "closed"
    );
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    let chosen = harness
        .get_by_label("Live Home 3D's look")
        .accesskit_node()
        .toggled();
    assert_eq!(chosen, Some(Toggled::True));
}

#[test]
fn a_tap_that_closes_a_menu_does_nothing_else() {
    let mut harness = drawing_walls();
    let walls = ground_walls(&harness).len();
    open_menu(&mut harness, "View");
    // The closing tap starts no chain; the next two, on one point, start one and end it.
    for at in [[2.0, 2.0], [3.0, 2.0], [3.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_walls(&harness).len(), walls);
    // Outside the edit mode, it selects nothing.
    harness.get_by_label("Edit mode").click();
    harness.run();
    open_menu(&mut harness, "View");
    let centre = plan_centre(&harness);
    tap(&mut harness, centre);
    assert_eq!(harness.state().selected(), None);
}

#[test]
fn the_keys_are_a_menu_s_or_the_settings_while_open() {
    let mut harness = drawing_walls();
    let walls = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    // Escape closing a menu leaves the chain under way.
    open_menu(&mut harness, "View");
    harness.key_press(egui::Key::Escape);
    harness.run();
    tap_model(&mut harness, [3.0, 2.0]);
    assert_eq!(ground_walls(&harness).len(), walls + 1);
    // Backspace with the settings open deletes no selection.
    harness.key_press(egui::Key::Escape);
    harness.run();
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    harness.key_press(egui::Key::Backspace);
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == south));
}
