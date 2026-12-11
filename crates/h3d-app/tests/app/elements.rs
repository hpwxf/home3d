//! The Elements window and hidden elements; the walls see-through in the edit mode.

use eframe::egui;
use eframe::egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::select::in_3d_view;
use crate::{
    Disk, FakePlatform, MemoryStorage, editing_the_sample, ground_level, ground_wall, ground_walls,
    harness, harness_picking, open_menu, sample_door, sample_window, show_level, tap, tap_model,
    toggle_hidden,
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
    // The rows' labels, not their boxes' nor the category's heading.
    let found: Vec<_> = harness
        .query_all_by_label_contains("Wall ")
        .filter(|node| {
            ![
                egui::accesskit::Role::CheckBox,
                egui::accesskit::Role::Label,
            ]
            .contains(&node.accesskit_node().role())
        })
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
    crate::choose(&mut harness, "Door");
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
    // The eye says it: no word more on the row (the user's check of 9za).
    assert!(
        harness
            .query_by_label_contains(&format!("{north} (hidden)"))
            .is_none()
    );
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
    assert!(
        harness
            .query_by_label_contains("(hidden with its host)")
            .is_none()
    );
    harness
        .get_by_label(&format!("Shown: Wall {}", ground_wall(0).short()))
        .click();
    harness.run();
    // By category, walls first (after the floor slab, never hidden), in their order; hidden first, the north wall
    // above the others.
    let top = |harness: &Harness<'_, App>| {
        harness
            .query_all_by_label_contains("Shown: ")
            .filter(|node| {
                // A row's eye: not the floor slab's, nor a category's ("Shown: walls", lot 9y).
                node.accesskit_node().label().is_some_and(|label| {
                    !label.starts_with("Shown: Floor slab")
                        && label["Shown: ".len()..].starts_with(char::is_uppercase)
                })
            })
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
    // The tree, the hidden first: an opening goes with its wall (by category, doors have a heading of their own).
    harness.get_by_label("Hidden first").click();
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
    // Rows left out, said before the selection's and after it, and in each category past the room, under its own
    // heading (the tree, at the user's check of 9za).
    let row = harness
        .query_all_by_label_contains(&last.short())
        .map(|node| node.rect().center().y)
        .fold(f32::NAN, f32::max);
    let more: Vec<f32> = harness
        .query_all_by_label_contains("more: narrow the search")
        .map(|node| node.rect().center().y)
        .collect();
    assert!(
        more.iter().any(|&y| y < row) && more.iter().any(|&y| y > row),
        "{more:?} around {row}"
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
    // A door looked for, the hidden first: listed under its wall, the window not; the selection listed all the same.
    harness.get_by_label("Hidden first").click();
    harness.run();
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

#[test]
fn the_floor_slab_is_listed() {
    let mut harness = editing_the_sample();
    let ground = &h3d_core::sample::house().storeys[0];
    // A tap in 3D on its edge, under the south wall, selects it, as the view first fits the house.
    let edge = in_3d_view(&harness, glam::Vec3::new(4.5, 0.0, -0.1));
    tap(&mut harness, edge);
    assert_eq!(harness.state().selected(), Some(ground.id));
    harness.state_mut().select(None);
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // The storey's floor slab, first, named after its storey; selected by its storey's identifier.
    let rows = element_rows_with(&harness, &["Floor slab ", "Wall "]);
    assert!(
        rows[0].0.starts_with("Floor slab Ground floor") && rows[0].0.contains(&ground.id.short()),
        "{rows:#?}"
    );
    harness.get_by_label(&rows[0].0).click();
    harness.run();
    assert_eq!(harness.state().selected(), Some(ground.id));
    harness.get_by_label("Floor slab");
    harness.get_by_label("Thickness (m)");
    // The side panel's Hide greyed: no element of the level, it has no hidden mark (the window's own Hide folds it).
    let side = harness
        .query_all_by_label("Hide")
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap();
    assert!(side.accesskit_node().is_disabled());
    // Deleted alone, the storey left without a slab; undone as any edit.
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .floor
            .is_none()
    );
    assert_eq!(element_rows_with(&harness, &["Floor slab "]).len(), 0);
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .floor
            .is_some()
    );
}

#[test]
fn a_category_is_deleted_at_once() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    let (walls, openings) = (
        ground_walls(&harness).len(),
        ground_level(&harness).openings.len(),
    );
    assert!(walls > 1 && openings > 0);
    // Each category under a heading of its own, its bin asking first, as a row's does.
    harness.get_by_label(&format!("Walls ({walls})"));
    let bin = format!("Delete the {walls} walls");
    harness.get_by_label(&bin).click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), walls);
    harness.get_by_label("Sure ?").click();
    harness.run();
    // Every wall gone with its openings, in one edit: one undo gives them all back.
    assert_eq!(ground_walls(&harness).len(), 0);
    assert_eq!(ground_level(&harness).openings.len(), 0);
    assert!(harness.query_by_label(&bin).is_none());
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), walls);
    assert_eq!(ground_level(&harness).openings.len(), openings);
    // The search narrows the category to what it lists.
    harness.get_by_label("Find").focus();
    harness.get_by_label("Find").type_text("Room");
    harness.run();
    harness.get_by_label("Delete the 2 rooms").click();
    harness.run();
    harness.get_by_label("Sure ?").click();
    harness.run();
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 0);
    assert_eq!(level.walls.len(), walls);
    // Doors under a heading of their own: the search's door alone, its wall neither listed nor deleted. A heading of
    // one says so as its bin does.
    harness.get_by_label("Find").focus();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.get_by_label("Find").type_text("Door");
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Delete the 1 wall")
            .is_none()
    );
    assert_eq!(element_rows_with(&harness, &["Wall "]).len(), 0);
    harness.get_by_label("Door (1)");
    harness.get_by_label("Delete the 1 door").click();
    harness.run();
    harness.get_by_label("Sure ?").click();
    harness.run();
    let level = ground_level(&harness);
    assert_eq!(level.walls.len(), walls);
    assert!(
        level
            .openings
            .iter()
            .all(|opening| opening.id != sample_door())
    );
    assert_eq!(level.openings.len(), openings - 1);
    // Hidden first, no categories: no heading to delete.
    harness.get_by_label("Hidden first").click();
    harness.run();
    assert!(
        harness
            .query_by_label(&format!("Walls ({walls})"))
            .is_none()
    );
}

#[test]
fn floor_slabs_selected_with_others_are_deleted_in_one_edit() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let house = h3d_core::sample::house();
    let (ground, upper) = (house.storeys[0].id, house.storeys[1].id);
    let floors = |harness: &Harness<'_, App>| {
        harness
            .state()
            .project()
            .unwrap()
            .storeys
            .iter()
            .filter(|storey| storey.floor.is_some())
            .count()
    };
    // Both storeys' slabs, as two taps in 3D with shift give them: one Delete, one edit.
    harness.state_mut().select(Some(ground));
    harness.state_mut().toggle_selected(upper);
    harness.run();
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert_eq!(floors(&harness), 0);
    assert_eq!(harness.state().selection(), []);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(floors(&harness), 2);
    // A slab and a wall, the slab's bin in the list deleting both.
    harness.state_mut().select(Some(ground));
    harness.state_mut().toggle_selected(ground_wall(1));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // The floor slab's row comes first.
    harness
        .query_all_by_label("Delete the 2 selected")
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click();
    harness.run();
    harness.get_by_label("Sure ?").click();
    harness.run();
    assert_eq!(floors(&harness), 1);
    assert!(
        ground_walls(&harness)
            .iter()
            .all(|wall| wall.id != ground_wall(1))
    );
}

#[test]
fn the_elements_window_is_resized_by_its_corner() {
    let mut harness = harness_picking(Capabilities::default(), Some(many_walls(60)));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    let window = |harness: &Harness<'_, App>| {
        harness
            .ctx
            .memory(|memory| memory.area_rect(egui::Id::unique("elements")))
            .unwrap()
    };
    // The rows shown whole within the window.
    let shown = |harness: &Harness<'_, App>| {
        let rect = window(harness);
        element_rows(harness)
            .into_iter()
            .filter(|(_, row)| row.top() >= rect.top() && row.bottom() <= rect.bottom())
            .count()
    };
    let (before, rows) = (window(&harness), shown(&harness));
    // Its corner dragged down and right: taller, wider, more rows shown.
    let corner = before.right_bottom() - egui::vec2(3.0, 3.0);
    harness.hover_at(corner);
    harness.run();
    harness.drag_at(corner);
    harness.run();
    for step in 1..=4 {
        #[expect(clippy::cast_precision_loss, reason = "a few steps")]
        let by = egui::vec2(40.0, 60.0) * step as f32;
        harness.hover_at(corner + by);
        harness.run();
    }
    harness.drop_at(corner + egui::vec2(160.0, 240.0));
    harness.run();
    let after = window(&harness);
    assert!(
        after.height() > before.height() + 200.0 && after.width() > before.width() + 120.0,
        "{before:?} then {after:?}"
    );
    assert!(
        shown(&harness) > rows + 5,
        "{rows} then {}",
        shown(&harness)
    );
}

#[test]
fn walls_see_through_in_the_edit_mode() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    // Outside the edit mode, the walls' fill as ever: opaque, the site's under the storey faded.
    let (walls, faded, outlines) = wall_paint(&harness);
    assert!(walls > 0 && outlines > 0, "{walls} {outlines}");
    // In the edit mode, translucent: the underlay under them shows. Their outline stays.
    harness.get_by_label("Edit mode").click();
    harness.run();
    let (opaque, see_through, kept) = wall_paint(&harness);
    assert_eq!((opaque, see_through), (0, walls + faded));
    assert_eq!(kept, outlines);
    // A setting: off, opaque in the edit mode too.
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    let setting = "Walls see-through in the edit mode";
    assert_eq!(
        harness.get_by_label(setting).accesskit_node().toggled(),
        Some(Toggled::True)
    );
    harness.get_by_label(setting).click();
    harness.run();
    harness.get_by_label("Close").click();
    harness.run();
    assert_eq!(wall_paint(&harness), (walls, faded, outlines));
    // Kept across sessions; settings kept before it draw them see-through.
    let mut storage = MemoryStorage::default();
    eframe::App::save(harness.state_mut(), &mut storage);
    let key = "home3d settings".to_owned();
    let kept = storage.0[&key].clone();
    let mut older = storage.clone();
    older
        .0
        .insert(key, kept.replace(",walls_see_through:false", ""));
    let session = |storage: MemoryStorage| {
        Harness::builder().build_eframe(move |cc| {
            App::with_storage(
                cc,
                Box::new(FakePlatform {
                    capabilities: Capabilities::default(),
                    picked: None,
                    disk: Disk::default(),
                    languages: Vec::new(),
                }),
                Some(&storage),
            )
        })
    };
    assert!(!session(storage).state().settings().walls_see_through);
    assert_ne!(older.0["home3d settings"], kept, "{kept}");
    assert!(session(older).state().settings().walls_see_through);
}

/// The walls' fills painted last frame, opaque and see-through or faded (the plan's wall grey, its alpha less than
/// whole), and their outlines (the walls' stroke).
fn wall_paint(harness: &Harness<'_, App>) -> (usize, usize, usize) {
    let grey = egui::Color32::from_rgb(70, 70, 70);
    let outline = egui::Color32::from_rgb(20, 20, 20);
    let (mut opaque, mut see_through, mut outlines) = (0, 0, 0);
    for clipped in &harness.output().shapes {
        match &clipped.shape {
            egui::Shape::Mesh(mesh) => {
                let Some(colour) = mesh.vertices.first().map(|vertex| vertex.color) else {
                    continue;
                };
                if colour == grey {
                    opaque += 1;
                } else if colour.a() < 255
                    && colour.a() > 0
                    && colour.r() == colour.g()
                    && colour.g() == colour.b()
                    && (f32::from(colour.r()) / f32::from(colour.a()) - 70.0 / 255.0).abs() < 0.03
                {
                    see_through += 1;
                }
            }
            egui::Shape::Path(path)
                if path.stroke.color == egui::epaint::ColorMode::Solid(outline) =>
            {
                outlines += 1;
            }
            _ => {}
        }
    }
    (opaque, see_through, outlines)
}

#[test]
fn a_storey_s_elements_hidden_at_once_from_elements() {
    // Ordered by storey (lot 9y): every level from the top, its heading's eye and its categories' hiding or showing
    // what they list at once, as one edit.
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    crate::close_menus(&mut harness);
    harness.get_by_label("By storey").click();
    harness.run();
    let heading = |harness: &Harness<'_, App>, level: &str| {
        harness
            .get_by_label(&format!("Shown: {level}"))
            .rect()
            .top()
    };
    let (first, ground, site) = (
        heading(&harness, "First floor"),
        heading(&harness, "Ground floor"),
        heading(&harness, "Site"),
    );
    assert!(first < ground && ground < site, "from the top");
    // The walls alone listed, in view; the ground floor's hidden at once, one undo showing them again.
    crate::type_into(&mut harness, "Find", "Wall");
    let walls: Vec<h3d_core::Id> = ground_walls(&harness).iter().map(|w| w.id).collect();
    harness.get_by_label("Shown: walls of Ground floor").click();
    harness.run();
    let hidden = ground_level(&harness).hidden;
    assert!(walls.iter().all(|id| hidden.contains(id)), "{hidden:?}");
    assert_eq!(
        harness
            .get_by_label("Shown: walls of Ground floor")
            .accesskit_node()
            .toggled(),
        Some(Toggled::False)
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(ground_level(&harness).hidden.is_empty());
    // The whole ground floor at once, then shown again at once.
    harness.get_by_label("Shown: Ground floor").click();
    harness.run();
    let level = ground_level(&harness);
    assert_eq!(level.hidden, level.ids().collect());
    harness.get_by_label("Shown: Ground floor").click();
    harness.run();
    assert!(ground_level(&harness).hidden.is_empty());
    // A row of another level tapped: that level shown, its element selected.
    let roof = h3d_core::sample::house().storeys[1].level.roofs[0].id;
    let short = roof.short();
    crate::type_into(&mut harness, "Find", &short);
    let row = harness
        .query_all_by_label_contains(&short)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with("Roof "))
        })
        .unwrap();
    row.click();
    harness.run();
    harness.get_by_label("Level: First floor");
    assert_eq!(harness.state().selected(), Some(roof));
}

#[test]
fn the_elements_list_folds_as_a_tree() {
    // The user's check of 9za, a tree "à la Menu Tree": by storey, a level's triangle folds what it holds; a
    // category's folds its rows; the selection newly in a folded node opens it.
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    crate::close_menus(&mut harness);
    let wall = format!("Shown: Wall {}", ground_wall(0).short());
    harness.get_by_label(&wall);
    let walls = harness.get_by_label("Fold walls");
    assert_eq!(walls.accesskit_node().data().is_expanded(), Some(true));
    walls.click();
    harness.run();
    assert!(harness.query_by_label(&wall).is_none(), "folded");
    assert_eq!(
        harness
            .get_by_label("Fold walls")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(false)
    );
    // The wall selected from the plan: its category opens again, its row in view.
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    harness.get_by_label(&wall);
    // By storey: the first floor folded, its rows gone, the ground floor's still there.
    harness.get_by_label("By storey").click();
    harness.run();
    harness.get_by_label("Fold First floor").click();
    harness.run();
    let roof = h3d_core::sample::house().storeys[1].level.roofs[0]
        .id
        .short();
    assert!(
        harness
            .query_by_label(&format!("Shown: Roof {roof}"))
            .is_none()
    );
    harness.get_by_label(&wall);
}

#[test]
fn a_node_holding_the_selection_stays_folded() {
    // The review of the tree: a wall selected, its category folded, it stays folded; a roof's windows fold under it.
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    crate::close_menus(&mut harness);
    harness.get_by_label("Fold walls").click();
    harness.run();
    harness.run();
    assert_eq!(
        harness
            .get_by_label("Fold walls")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(false)
    );
    let wall = format!("Shown: Wall {}", ground_wall(0).short());
    assert!(harness.query_by_label(&wall).is_none());
    // By storey, each category's triangle names its storey; a roof's row folds its windows.
    harness.get_by_label("By storey").click();
    harness.run();
    harness.get_by_label("Fold walls of First floor");
    let house = h3d_core::sample::house();
    let roof = &house.storeys[1].level.roofs[0];
    if let Some(window) = roof.windows.first() {
        let row = format!("Shown: Roof window {}", window.id.short());
        harness.get_by_label(&row);
        harness
            .get_by_label(&format!("Fold Roof {}", roof.id.short()))
            .click();
        harness.run();
        assert!(harness.query_by_label(&row).is_none());
    }
}
