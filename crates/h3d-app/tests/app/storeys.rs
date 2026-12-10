//! A project's storeys (lot 9i): the Storeys window adding, setting and removing them, the plan's framing kept per
//! level.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;

use crate::{close_menus, desktop, harness, open_menu, type_into};

/// The sample open on its ground floor, the Storeys window open.
fn storeys_window() -> Harness<'static, App> {
    let mut harness = harness(desktop());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    open_menu(&mut harness, "Level: Ground floor");
    harness.get_by_label("Storeys…").click();
    harness.run();
    close_menus(&mut harness);
    harness
}

/// The storeys' names and elevations, upwards (metres).
fn storeys(harness: &Harness<'static, App>) -> Vec<(String, f64)> {
    harness
        .state()
        .project()
        .unwrap()
        .storeys
        .iter()
        .map(|storey| (storey.name.clone(), storey.elevation.in_metres()))
        .collect()
}

#[test]
fn an_empty_storey_keeps_the_plan_where_it_was() {
    let mut harness = storeys_window();
    let corner = harness.state().plan_to_screen([0.0, 0.0]).unwrap();
    let far = harness.state().plan_to_screen([9.0, 7.0]).unwrap();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    // The new storey shown, empty: the plan where the ground floor left it, not on the origin.
    harness.get_by_label("Level: Storey 3");
    assert_eq!(
        harness.state().project().unwrap().storeys[1].level,
        h3d_core::model::Level::default()
    );
    assert_eq!(harness.state().plan_to_screen([0.0, 0.0]).unwrap(), corner);
    assert_eq!(harness.state().plan_to_screen([9.0, 7.0]).unwrap(), far);
    // Back on the ground floor, and up again: each where it was.
    harness.get_by_label("Ground floor").click();
    harness.run();
    assert_eq!(harness.state().plan_to_screen([0.0, 0.0]).unwrap(), corner);
    harness.get_by_label("Storey 3").click();
    harness.run();
    assert_eq!(harness.state().plan_to_screen([9.0, 7.0]).unwrap(), far);
}

#[test]
fn the_storeys_window_adds_sets_and_removes_storeys() {
    let mut harness = storeys_window();
    harness.get_by_label("First floor").click();
    harness.run();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    assert_eq!(
        storeys(&harness),
        [
            ("Ground floor".to_owned(), 0.0),
            ("First floor".to_owned(), 2.7),
            ("Storey 3".to_owned(), 5.2)
        ]
    );
    type_into(&mut harness, "Storey name", "Attic");
    harness.get_by_label("Level: Attic");
    // The first floor raised: the attic with it.
    harness.get_by_label("First floor").click();
    harness.run();
    type_into(&mut harness, "Storey elevation (m)", "3");
    let raised = storeys(&harness);
    assert!((raised[1].1 - 3.0).abs() < 1e-9, "{raised:?}");
    assert!((raised[2].1 - 5.5).abs() < 1e-9, "{raised:?}");
    // Removed, the attic comes down in its place; undone, back.
    harness.get_by_label("Remove this storey").click();
    harness.run();
    let removed = storeys(&harness);
    assert_eq!(removed.len(), 2);
    assert_eq!(removed[1].0, "Attic");
    assert!((removed[1].1 - 3.0).abs() < 1e-9, "{removed:?}");
    // The storey below it shown.
    harness.get_by_label("Level: Ground floor");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(storeys(&harness), raised);
    // The last storey stays: the attic removed, then the first floor, the ground floor is left alone.
    harness.get_by_label("Attic").click();
    harness.run();
    harness.get_by_label("Remove this storey").click();
    harness.run();
    harness.get_by_label("Level: First floor");
    harness.get_by_label("Remove this storey").click();
    harness.run();
    assert_eq!(storeys(&harness).len(), 1);
    assert!(
        harness
            .get_by_label("Remove this storey")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn the_storeys_window_s_buttons_stay_put() {
    let mut harness = storeys_window();
    let at = |harness: &Harness<'static, App>| harness.get_by_label("Add a storey above").rect();
    let before = at(&harness);
    harness.get_by_label("Add a storey above").click();
    harness.run();
    assert_eq!(at(&harness), before, "a storey more in the list");
    // A second tap where the first one was adds another. Pressed, a window asks for frames until the press ends:
    // one step pressed, then released.
    let at_first = before.center();
    for pressed in [true, false] {
        harness
            .input_mut()
            .events
            .push(eframe::egui::Event::PointerMoved(at_first));
        harness
            .input_mut()
            .events
            .push(eframe::egui::Event::PointerButton {
                pos: at_first,
                button: eframe::egui::PointerButton::Primary,
                pressed,
                modifiers: eframe::egui::Modifiers::default(),
            });
        harness.step();
    }
    harness.run();
    assert_eq!(storeys(&harness).len(), 4);
    harness.get_by_label("Remove this storey").click();
    harness.run();
    assert_eq!(at(&harness), before, "a storey less");
}

/// The level shown, as the Level menu names it.
fn shown(harness: &Harness<'static, App>) -> String {
    harness
        .get_by_label_contains("Level: ")
        .accesskit_node()
        .label()
        .unwrap_or_default()
        .trim_start_matches("Level: ")
        .to_owned()
}

#[test]
fn undo_and_redo_show_the_storey_they_bring_back() {
    let mut harness = storeys_window();
    harness.get_by_label("First floor").click();
    harness.run();
    harness.get_by_label("Add a storey under").click();
    harness.run();
    assert_eq!(shown(&harness), "Storey 3");
    // The first floor shown, its place moved by the storey under it, then back when that one is undone.
    harness.get_by_label("First floor").click();
    harness.run();
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(storeys(&harness).len(), 2);
    assert_eq!(shown(&harness), "First floor");
    // Redone, the storey brought back is shown.
    harness.get_by_label("Redo").click();
    harness.run();
    assert_eq!(shown(&harness), "Storey 3");
    // Removed, the storey under it shown; undone, the storey brought back.
    harness.get_by_label("Remove this storey").click();
    harness.run();
    assert_eq!(shown(&harness), "Ground floor");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(shown(&harness), "Storey 3");
}

#[test]
fn a_new_storey_s_name_is_its_own_and_a_name_is_never_empty() {
    let mut harness = storeys_window();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    assert_eq!(shown(&harness), "Storey 4");
    // Storey 3 removed: the next one is not named Storey 4 again.
    harness.get_by_label("Storey 3").click();
    harness.run();
    harness.get_by_label("Remove this storey").click();
    harness.run();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    let names: Vec<String> = storeys(&harness)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "{names:?}");
    // An empty name is refused, the storey keeping its own.
    let before = shown(&harness);
    type_into(&mut harness, "Storey name", "");
    assert_eq!(shown(&harness), before);
}

#[test]
fn reset_views_on_an_empty_storey_fits_the_storey_below() {
    let mut harness = storeys_window();
    harness.get_by_label("First floor").click();
    harness.run();
    let corner = harness.state().plan_to_screen([0.0, 0.0]).unwrap();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Reset views").click();
    harness.run();
    // Not the origin: the first floor under it, fitted.
    assert_eq!(harness.state().plan_to_screen([0.0, 0.0]).unwrap(), corner);
}

#[test]
fn walking_follows_the_storey_s_floor_when_it_moves() {
    let mut harness = storeys_window();
    harness.get_by_label("First floor").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Walk").click();
    harness.run();
    close_menus(&mut harness);
    type_into(&mut harness, "Storey elevation (m)", "3");
    let eye = harness.state().walking_eye().unwrap();
    assert!((f64::from(eye[2]) - 3.0 - 1.6).abs() < 1e-4, "{eye:?}");
}
