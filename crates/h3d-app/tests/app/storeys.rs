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
    crate::open_storeys(&mut harness);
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
    // The new storey shown, empty, named by its rank from the ground: the plan where the ground floor left it, not on
    // the origin.
    harness.get_by_label("Level: L+1");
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
    harness.get_by_label("L+1").click();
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
            ("L+2".to_owned(), 5.2)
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
    assert_eq!(shown(&harness), "L+1");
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
    assert_eq!(shown(&harness), "L+1");
    // Removed, the storey under it shown; undone, the storey brought back.
    harness.get_by_label("Remove this storey").click();
    harness.run();
    assert_eq!(shown(&harness), "Ground floor");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(shown(&harness), "L+1");
}

#[test]
fn a_new_storey_s_name_is_its_own_and_a_name_is_never_empty() {
    let mut harness = storeys_window();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    harness.get_by_label("Add a storey above").click();
    harness.run();
    assert_eq!(shown(&harness), "L+2");
    // L+1 removed, the storeys above come down: the next one, named by its rank, is never a name taken.
    harness.get_by_label("L+1").click();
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

/// Whether the eye or the box named `name` is on.
fn on(harness: &Harness<'static, App>, name: &str) -> bool {
    harness.get_by_label(name).accesskit_node().toggled()
        == Some(eframe::egui::accesskit::Toggled::True)
}

#[test]
fn the_storeys_window_opens_from_view() {
    let mut harness = harness(desktop());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    // No longer in the Level menu, which keeps the levels and Import underlay… (lot 9y).
    open_menu(&mut harness, "Level: Ground floor");
    assert!(harness.query_by_label("Storeys…").is_none());
    harness.get_by_label("Import underlay…");
    close_menus(&mut harness);
    open_menu(&mut harness, "View");
    harness.get_by_label("Storeys…").click();
    harness.run();
    close_menus(&mut harness);
    harness.get_by_label("Storey name");
    // Every level, the site too, an eye for the plan and one for 3D, under the columns' names (the user's check); the
    // level shown in both, its eyes greyed.
    let (plan, three_d) = (
        harness.get_by_label("2D").rect(),
        harness.get_by_label("3D").rect(),
    );
    let eye = |name: &str| harness.get_by_label(name).rect();
    assert!((plan.center().x - eye("Site in plan").center().x).abs() < 1.0);
    assert!((three_d.center().x - eye("Site in 3D").center().x).abs() < 1.0);
    assert!(plan.bottom() <= eye("First floor in plan").top());
    for level in ["Site", "Ground floor", "First floor"] {
        for view in ["plan", "3D"] {
            harness.get_by_label(&format!("{level} in {view}"));
        }
    }
    for view in ["plan", "3D"] {
        let eye = format!("Ground floor in {view}");
        assert!(on(&harness, &eye), "{eye}");
        assert!(harness.get_by_label(&eye).accesskit_node().is_disabled());
    }
    // By default, the plan shows the site under the ground floor, the 3D view the site.
    assert!(on(&harness, "Site in plan") && on(&harness, "Site in 3D"));
    assert!(!on(&harness, "First floor in plan") && !on(&harness, "First floor in 3D"));
    // The plan's families stay in View > Plan content.
    assert!(harness.query_by_label("Rooms").is_none());
}

#[test]
fn a_storey_hidden_in_3d_leaves_the_scene() {
    let mut harness = storeys_window();
    let bundle = h3d_core::sample::bundle();
    let solids =
        h3d_core::solid::project(&bundle.project, &bundle.files, h3d_app::library::embedded());
    let triangles =
        |levels: &[usize]| -> usize { levels.iter().map(|&level| solids[level].triangles()).sum() };
    harness.get_by_label("First floor").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [0, 1, 2]);
    harness.get_by_label("Ground floor in 3D").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [0, 2]);
    assert_eq!(
        harness.state_mut().triangles_in_3d(),
        Some(triangles(&[0, 2]))
    );
    // The choice kept as the level shown changes, the level shown drawn whatever its eye said, the first floor kept.
    harness.get_by_label("Ground floor").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [0, 1, 2]);
    // Under ground: the storey above and the site left out.
    harness.get_by_label("First floor in 3D").click();
    harness.run();
    harness.get_by_label("Site in 3D").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [1]);
    // Following the level shown again: the storeys up to it.
    harness.get_by_label("Follow the level shown").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [0, 1]);
    harness.get_by_label("First floor").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [0, 1, 2]);
}

#[test]
fn a_storey_shown_in_plan_is_drawn_faded() {
    let mut harness = storeys_window();
    // On the first floor, by default, the site and the ground floor under it, faded, the edit mode off.
    harness.get_by_label("First floor").click();
    harness.run();
    assert_eq!(harness.state_mut().levels_in_plan(), [0, 1]);
    assert!(harness.state_mut().storey_below_drawn());
    harness.get_by_label("Ground floor in plan").click();
    harness.run();
    assert_eq!(harness.state_mut().levels_in_plan(), [0]);
    assert!(!harness.state_mut().storey_below_drawn());
    // From the ground floor, the first floor over it, faded too, then the site left out.
    harness.get_by_label("Ground floor").click();
    harness.run();
    assert_eq!(harness.state_mut().levels_in_plan(), [0]);
    harness.get_by_label("First floor in plan").click();
    harness.run();
    harness.get_by_label("Site in plan").click();
    harness.run();
    assert_eq!(harness.state_mut().levels_in_plan(), [2]);
    harness.get_by_label("Follow the level shown").click();
    harness.run();
    assert_eq!(harness.state_mut().levels_in_plan(), [0]);
}

#[test]
fn another_project_opened_follows_the_level_shown_again() {
    // The eyes' choice is of the project's levels (the review of 9y): another project opened, the views follow its
    // level shown, its storeys drawn.
    let mut harness = storeys_window();
    harness.get_by_label("Site in 3D").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [1]);
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    assert_eq!(harness.state().levels_in_3d(), [0, 1]);
    assert!(
        harness
            .get_by_label("Follow the level shown")
            .accesskit_node()
            .is_disabled()
    );
}
