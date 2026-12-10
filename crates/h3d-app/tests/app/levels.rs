//! Elements copied across levels (lot 9p): the selection to another level, a storey's walls from the one below.

use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_core::Id;

use super::{Capabilities, harness, open_menu, show_level};

/// The sample open on its ground floor, its walls selected.
fn the_ground_walls_selected() -> egui_kittest::Harness<'static, h3d_app::App> {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let walls: Vec<Id> = h3d_core::sample::house().storeys[0]
        .level
        .walls
        .iter()
        .map(|w| w.id)
        .collect();
    harness.state_mut().select(None);
    for id in walls {
        harness.state_mut().toggle_selected(id);
    }
    harness.run();
    harness
}

#[test]
fn copy_to_the_storey_above() {
    let mut harness = the_ground_walls_selected();
    let original = harness.state().project().unwrap().clone();
    // The ground floor has no storey below to copy to.
    open_menu(&mut harness, "Edit");
    assert!(
        harness
            .get_by_label("Copy to the storey below")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Copy to the storey above").click();
    harness.run();
    // Its five walls and their door and window, shown on the first floor, selected.
    harness.get_by_label("Copied 7 elements to First floor");
    harness.get_by_label("Level: First floor");
    let project = harness.state().project().unwrap();
    let (ground, upper) = (&project.storeys[0].level, &project.storeys[1].level);
    let walls = &upper.walls[upper.walls.len() - 5..];
    for (wall, copy) in ground.walls.iter().zip(walls) {
        assert_eq!((wall.start, wall.end), (copy.start, copy.end));
        assert_ne!(wall.id, copy.id);
    }
    let openings = &upper.openings[upper.openings.len() - 2..];
    assert!(
        openings
            .iter()
            .all(|o| walls.iter().any(|w| w.id == o.wall))
    );
    let selection = harness.state().selection();
    assert_eq!(selection.len(), 7);
    assert!(walls.iter().all(|w| selection.contains(&w.id)));
    // One edit, undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &original);
}

#[test]
fn a_selection_is_copied_to_any_level_from_a_list() {
    let mut harness = the_ground_walls_selected();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Copy to the level").click();
    harness.run();
    harness.get_by_label("Site").click();
    harness.run();
    harness.get_by_label("Copied 7 elements to Site");
    let site = &harness.state().project().unwrap().site;
    assert_eq!(site.walls.len(), 1 + 5);
    // Nothing selected on the level shown: nothing to copy.
    harness.state_mut().select(None);
    harness.run();
    open_menu(&mut harness, "Edit");
    assert!(
        harness
            .get_by_label("Copy to the storey above")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_storey_s_walls_are_copied_from_the_outer_walls_below() {
    let mut harness = the_ground_walls_selected();
    show_level(&mut harness, "First floor");
    // The sample's first floor stands on the ground floor's outer walls already.
    open_menu(&mut harness, "Edit");
    harness
        .get_by_label("Copy the walls of the storey below")
        .click();
    harness.run();
    harness.get_by_label_contains("no outer wall of the storey below to copy");
    // Its north and west walls gone, those below come up, the two still there passed over, the partition and the
    // openings left.
    let walls: Vec<Id> = harness.state().project().unwrap().storeys[1].level.walls[2..]
        .iter()
        .map(|w| w.id)
        .collect();
    harness.state_mut().select(None);
    for id in walls {
        harness.state_mut().toggle_selected(id);
    }
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Delete the selection").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness
        .get_by_label("Copy the walls of the storey below")
        .click();
    harness.run();
    harness.get_by_label(
        "Copied 2 outer walls from the storey below, 2 drawn there already passed over",
    );
    let upper = &harness.state().project().unwrap().storeys[1].level;
    assert_eq!(upper.walls.len(), 4);
    assert_eq!(upper.openings, Vec::new());
    assert_eq!(harness.state().selection().len(), 2);
}
