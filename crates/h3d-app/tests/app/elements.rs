//! The Elements window and hidden elements.

use eframe::egui;
use eframe::egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::{
    editing_the_sample, ground_wall, ground_walls, harness, harness_picking, open_menu,
    sample_door, sample_window, show_level, tap_model, toggle_hidden,
};

#[test]
fn the_element_list_finds_an_identifier_and_selects_it() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let house = h3d_core::sample::house();
    let wall = house.storeys[0].level.walls[2].id.short();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // Every element of the level listed; the search keeps the one whose identifier holds the text.
    assert!(harness.query_all_by_label_contains("Wall ").count() > 1);
    harness.get_by_label("Find").focus();
    harness.get_by_label("Find").type_text(&wall);
    harness.run();
    // The rows' labels, not their boxes'.
    let found: Vec<_> = harness
        .query_all_by_label_contains("Wall ")
        .filter(|node| node.accesskit_node().role() != egui::accesskit::Role::CheckBox)
        .filter(|node| {
            !node
                .accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with("Delete "))
        })
        .collect();
    assert_eq!(found.len(), 1, "one wall left");
    found[0].click();
    harness.run();
    harness.get_by_label(&format!("Id: {wall}"));
}

#[test]
fn hiding_an_element_takes_it_out_of_the_3d_view() {
    let mut harness = editing_the_sample();
    let all = harness.state_mut().triangles_in_3d().unwrap();
    toggle_hidden(&mut harness, ground_wall(0), "Hide");
    let fewer = harness.state_mut().triangles_in_3d().unwrap();
    assert!(fewer < all, "{fewer} of {all}");
    // Saved with the project, an edit undone as any.
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .hidden
            .contains(&ground_wall(0))
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(all));
    toggle_hidden(&mut harness, ground_wall(0), "Hide");
    toggle_hidden(&mut harness, ground_wall(0), "Show");
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(all));
}

#[test]
fn a_hidden_element_is_greyed_or_gone_in_plan_as_set() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    toggle_hidden(&mut harness, ground_wall(2), "Hide");
    harness.state_mut().select(None);
    harness.run();
    // Greyed, the default: still selectable in plan.
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(harness.state().selected(), Some(ground_wall(2)));
    harness.state_mut().select(None);
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    harness.get_by_label("Gone from the plan").click();
    harness.run();
    harness.get_by_label("Close").click();
    harness.run();
    // Gone: a tap there selects nothing of it; a hidden wall's door goes with it.
    tap_model(&mut harness, [4.0, 7.0]);
    assert_ne!(harness.state().selected(), Some(ground_wall(2)));
    let door_drawn = |harness: &mut Harness<'static, App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .items
            .iter()
            .any(|item| item.element == Some(sample_door()))
    };
    assert!(door_drawn(&mut harness));
    toggle_hidden(&mut harness, ground_wall(0), "Hide");
    assert!(!door_drawn(&mut harness));
    // Nothing to place a door on there.
    harness.get_by_label("Door").click();
    harness.run();
    let openings = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    tap_model(&mut harness, [7.0, 0.0]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        openings
    );
    harness.get_by_label_contains("this wall is hidden");
    let drawn = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .any(|item| item.element == Some(ground_wall(2)));
    assert!(!drawn, "not drawn");
}

#[test]
fn the_elements_list_sorts_by_category_or_by_the_mark() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let north = ground_wall(2).short();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // A row's box hides its element.
    let shown = format!("Shown: Wall {north}");
    assert_eq!(
        harness.get_by_label(&shown).accesskit_node().toggled(),
        Some(Toggled::True)
    );
    harness.get_by_label(&shown).click();
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .hidden
            .contains(&ground_wall(2))
    );
    assert_eq!(
        harness.get_by_label(&shown).accesskit_node().toggled(),
        Some(Toggled::False)
    );
    harness.get_by_label_contains(&format!("{north} (hidden)"));
    // The south wall hidden: its door with it, its box not to tick.
    harness
        .get_by_label(&format!("Shown: Wall {}", ground_wall(0).short()))
        .click();
    harness.run();
    let door = sample_door().short();
    let door_box = format!("Shown: Door {door}");
    let row = harness.get_by_label(&door_box);
    assert!(row.accesskit_node().is_disabled());
    assert_eq!(row.accesskit_node().toggled(), Some(Toggled::False));
    harness.get_by_label_contains(&format!("{door} (hidden with its host)"));
    harness
        .get_by_label(&format!("Shown: Wall {}", ground_wall(0).short()))
        .click();
    harness.run();
    // By category, walls first, in their order; hidden first, the north wall above the others.
    let top = |harness: &Harness<'_, App>| {
        harness
            .query_all_by_label_contains("Shown: ")
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .and_then(|node| node.accesskit_node().label())
            .unwrap()
    };
    assert_eq!(
        top(&harness),
        format!("Shown: Wall {}", ground_wall(0).short())
    );
    harness.get_by_label("Hidden first").click();
    harness.run();
    assert_eq!(top(&harness), shown);
    harness.get_by_label("By category").click();
    harness.run();
    assert_eq!(
        top(&harness),
        format!("Shown: Wall {}", ground_wall(0).short())
    );
    // A window hidden alone, its wall shown: their group first.
    harness.get_by_label(&shown).click();
    harness.run();
    let window = format!("Shown: Window {}", sample_window().short());
    harness.get_by_label(&window).click();
    harness.run();
    harness.get_by_label("Hidden first").click();
    harness.run();
    assert_eq!(
        top(&harness),
        format!("Shown: Wall {}", ground_wall(1).short())
    );
}

/// The rows of the Elements window: each label with its rectangle, top first.
fn element_rows(harness: &Harness<'_, App>) -> Vec<(String, egui::Rect)> {
    let mut rows: Vec<(String, egui::Rect)> = harness
        .query_all_by_label_contains(" ")
        .filter(|node| node.accesskit_node().role() != egui::accesskit::Role::CheckBox)
        .filter_map(|node| {
            let label = node.accesskit_node().label()?;
            let kind = ["Wall ", "Door ", "Window ", "Room ", "Dimension "];
            kind.iter()
                .any(|kind| label.starts_with(kind))
                .then(|| (label, node.rect()))
        })
        .collect();
    rows.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    rows
}

#[test]
fn the_elements_list_shows_openings_under_their_wall() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    let rows = element_rows(&harness);
    let at = |short: String| {
        rows.iter()
            .position(|(label, _)| label.contains(&short))
            .unwrap()
    };
    let (south, east, door) = (
        at(ground_wall(0).short()),
        at(ground_wall(1).short()),
        at(sample_door().short()),
    );
    // The door right under the south wall, indented; the east wall after them.
    assert_eq!(door, south + 1, "{rows:#?}");
    assert!(
        rows[door].1.left() > rows[south].1.left() + 4.0,
        "{rows:#?}"
    );
    assert!(east > door);
}

/// The Elements window's list, as the window shows it: from under its order's choice, 360 points tall.
fn list_area(harness: &Harness<'_, App>) -> (f32, f32) {
    let top = harness.get_by_label("Hidden first").rect().bottom();
    (top, top + 362.0)
}

/// Whether the row of the element `id` shows whole in the Elements window's list.
fn row_in_view(harness: &Harness<'_, App>, id: h3d_core::Id) -> bool {
    let (top, bottom) = list_area(harness);
    element_rows(harness)
        .into_iter()
        .find(|(label, _)| label.contains(&id.short()))
        .is_some_and(|(_, rect)| rect.top() >= top && rect.bottom() <= bottom)
}

/// The sample with `count` more walls on its ground floor, identified from `0xa11_0000`, as a file to open.
fn many_walls(count: u128) -> PickedFile {
    let mut bundle = h3d_core::sample::bundle();
    let template = bundle.project.storeys[0].level.walls[0].clone();
    for n in 0..count {
        let mut wall = template.clone();
        wall.id = h3d_core::Id::from_u128(0xa11_0000 + n);
        #[expect(clippy::cast_precision_loss, reason = "a small count")]
        let y = 10.0 + n as f64;
        (wall.start, wall.end) = (glam::DVec2::new(0.0, y), glam::DVec2::new(3.0, y));
        bundle.project.storeys[0].level.walls.push(wall);
    }
    PickedFile {
        name: "many.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    }
}

#[test]
fn the_selected_element_is_shown_in_the_list() {
    // A ground floor of many walls: the last past the list's 200 rows.
    let last = h3d_core::Id::from_u128(0xa11_0000 + 249);
    let mut harness = harness_picking(Capabilities::default(), Some(many_walls(250)));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // Selected first, then the window opened: scrolled to.
    harness.state_mut().select(Some(last));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    harness.run();
    assert!(row_in_view(&harness, last));
    // Rows left out, said before the selection's and after it.
    assert_eq!(
        harness
            .query_all_by_label_contains("more: narrow the search")
            .count(),
        2
    );
    // Scrolled away by hand, then the window opened again: back to it.
    let (top, _) = list_area(&harness);
    let over = egui::pos2(harness.get_by_label("Find").rect().center().x, top + 100.0);
    harness.hover_at(over);
    harness.run();
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 100_000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(!row_in_view(&harness, last), "scrolled away");
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    harness.run();
    assert!(row_in_view(&harness, last));
    // Scrolled away again, the selection cleared, then chosen again: back to it.
    harness.hover_at(over);
    harness.run();
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 100_000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    harness.state_mut().select(None);
    harness.run();
    harness.state_mut().select(Some(last));
    harness.run();
    harness.run();
    assert!(row_in_view(&harness, last));
}

#[test]
fn the_list_finds_a_child_under_its_host_and_deletes_once_sure() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // A door looked for: listed under its wall, the window not; the selection listed all the same.
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    harness.get_by_label("Find").focus();
    harness.get_by_label("Find").type_text("Door");
    harness.run();
    let rows: Vec<String> = element_rows(&harness)
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows[0].contains(&ground_wall(0).short()) && rows[1].contains(&sample_door().short()));
    assert!(rows[2].contains(&ground_wall(2).short()), "{rows:?}");
    harness.get_by_label("Find").focus();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.key_press(egui::Key::Backspace);
    harness.run();
    // The bin asks first; another tap forgets it.
    let north = ground_wall(2);
    let bin = format!("Delete Wall {}", north.short());
    harness.get_by_label(&bin).click();
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
    harness.get_by_label("Hidden first").click();
    harness.run();
    assert!(harness.query_by_label("Sure ?").is_none());
    harness.get_by_label(&bin).click();
    harness.run();
    harness.get_by_label("Sure ?").click();
    harness.run();
    assert!(ground_walls(&harness).iter().all(|wall| wall.id != north));
    // Undone as any deletion.
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
}

#[test]
fn a_row_clicked_in_the_list_stays_where_it_is() {
    let mut harness = harness_picking(Capabilities::default(), Some(many_walls(60)));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // The lowest row shown whole, clicked: selected where it is, the list not scrolled.
    let (top, bottom) = list_area(&harness);
    let (label, before) = element_rows(&harness)
        .into_iter()
        .filter(|(_, rect)| rect.top() >= top && rect.bottom() <= bottom)
        .max_by(|a, b| a.1.top().total_cmp(&b.1.top()))
        .unwrap();
    harness.get_by_label(&label).click();
    harness.run();
    harness.run();
    let after = element_rows(&harness)
        .into_iter()
        .find(|(other, _)| *other == label)
        .unwrap()
        .1;
    assert!(
        (after.top() - before.top()).abs() < 0.5,
        "{before:?} then {after:?}"
    );
    assert!(harness.state().selected().is_some());
}

#[test]
fn a_bin_tapped_twice_in_place_deletes_nothing() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // Every row's bin at the same right edge.
    let bins: Vec<egui::Rect> = harness
        .query_all_by_label_contains("Delete ")
        .map(|node| node.rect())
        .collect();
    assert!(
        bins.len() > 5
            && bins
                .iter()
                .all(|rect| (rect.right() - bins[0].right()).abs() < 0.5),
        "{bins:?}"
    );
    let north = ground_wall(2);
    let bin = format!("Delete Wall {}", north.short());
    let centre = harness.get_by_label(&bin).rect().center();
    // A second tap where the bin was: forgotten, not confirmed.
    harness.get_by_label(&bin).click();
    harness.run();
    harness.get_by_label("Sure ?");
    // Pressed on the window, egui repaints until released: one frame pressed, then released.
    for pressed in [true, false] {
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(centre));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: centre,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
        harness.step();
    }
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
    assert!(harness.query_by_label("Sure ?").is_none());
    // Escape forgets it too.
    harness.get_by_label(&bin).click();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Sure ?").is_none());
    // Its element deleted elsewhere, then back by an undo: no "Sure ?" with it.
    harness.get_by_label(&bin).click();
    harness.run();
    harness.state_mut().select(Some(north));
    harness.run();
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(ground_walls(&harness).iter().all(|wall| wall.id != north));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
    assert!(harness.query_by_label("Sure ?").is_none());
}

#[test]
fn a_roof_window_has_no_bin_in_the_list() {
    let mut bundle = h3d_core::sample::bundle();
    let roof = &mut bundle.project.storeys[1].level.roofs[0];
    let window = h3d_core::model::RoofWindow {
        id: h3d_core::Id::from_u128(0xf1_0001),
        name: "Skylight".to_owned(),
        outline: vec![
            glam::DVec3::new(2.0, 1.0, 3.0),
            glam::DVec3::new(3.0, 1.0, 3.0),
            glam::DVec3::new(3.0, 2.0, 3.5),
        ],
        asset: None,
    };
    let (roof_id, window_id) = (roof.id, window.id);
    roof.windows.push(window);
    let picked = PickedFile {
        name: "skylight.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    show_level(&mut harness, "First floor");
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // Under its roof; the roof deletable, the window not alone.
    let rows = element_rows_with(&harness, &["Roof ", "Roof window "]);
    let at = |id: h3d_core::Id| {
        rows.iter()
            .position(|(label, _)| label.contains(&id.short()))
            .unwrap()
    };
    assert_eq!(at(window_id), at(roof_id) + 1, "{rows:#?}");
    harness.get_by_label_contains(&format!("Delete Roof {}", roof_id.short()));
    assert!(
        harness
            .query_by_label(&format!("Delete Roof window {}", window_id.short()))
            .is_none()
    );
}

/// The rows of the Elements window whose label starts with one of `kinds`, top first.
fn element_rows_with(harness: &Harness<'_, App>, kinds: &[&str]) -> Vec<(String, egui::Rect)> {
    let mut rows: Vec<(String, egui::Rect)> = harness
        .query_all_by_label_contains(" ")
        .filter(|node| node.accesskit_node().role() != egui::accesskit::Role::CheckBox)
        .filter_map(|node| {
            let label = node.accesskit_node().label()?;
            kinds
                .iter()
                .any(|kind| label.starts_with(kind))
                .then(|| (label, node.rect()))
        })
        .collect();
    rows.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    rows
}
