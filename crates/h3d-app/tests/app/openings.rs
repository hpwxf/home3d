//! Doors and windows: placed, sized, flipped, duplicated, dragged.

use eframe::egui;
use eframe::egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};
use h3d_core::plan::Family;
use h3d_core::plan::Primitive;

use crate::{
    Disk, drag_in_plan, editing_the_sample, ground_level, ground_walls, harness, harness_on,
    harness_picking, open_menu, sample_door, sample_door_selected, sample_window, show_level,
    tap_model, type_into,
};

#[test]
fn a_door_flips_from_the_selection_panel() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    let door = h3d_core::sample::house().storeys[0]
        .level
        .openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Door)
        .unwrap()
        .id;
    // Where the door's arc is centred, in the drawing painted.
    let hinge = |harness: &mut Harness<'_, App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Arc { centre, .. } if item.element == Some(door) => Some(*centre),
                _ => None,
            })
            .unwrap()
    };
    harness.state_mut().select(Some(door));
    harness.run();
    let before = hinge(&mut harness);
    harness.get_by_label(&format!("Id: {}", door.short()));
    harness.get_by_label("Copy id").click();
    harness.step();
    assert!(
        harness
            .output()
            .platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText(door.short())),
        "the identifier copied"
    );
    harness.get_by_label("Hinges: start side");
    harness.get_by_label("Opens to: left face");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    let flipped = hinge(&mut harness);
    assert!(
        flipped.distance(before) > 0.5,
        "drawn again: {before} {flipped}"
    );
    harness.get_by_label("Flip side").click();
    harness.run();
    harness.get_by_label("Opens to: right face");
    assert!(hinge(&mut harness).distance(flipped) > 0.1);
    // Two leaves: two arcs.
    harness.get_by_label("2").click();
    harness.run();
    harness.get_by_label("Leaves: 2");
    let arcs = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .filter(|item| {
            item.element == Some(door) && matches!(item.primitive, Primitive::Arc { .. })
        })
        .count();
    assert_eq!(arcs, 2);
}

#[test]
fn a_window_flips_and_slides_from_the_selection_panel() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    let window = h3d_core::sample::house().storeys[0]
        .level
        .openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Window)
        .unwrap()
        .id;
    let arcs = |harness: &mut Harness<'_, App>| -> Vec<_> {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .items
            .iter()
            .filter_map(|item| match &item.primitive {
                Primitive::Arc { centre, .. } if item.element == Some(window) => Some(*centre),
                _ => None,
            })
            .collect()
    };
    harness.state_mut().select(Some(window));
    harness.run();
    let before = arcs(&mut harness);
    assert_eq!(before.len(), 1, "a window's leaf, open");
    harness.get_by_label("Flip side").click();
    harness.run();
    harness.get_by_label("Opens to: right face");
    assert!(arcs(&mut harness)[0].distance(before[0]) > 0.1);
    // Sliding: no swing, nothing to flip. (A taller window, for the panel's last row to be on screen.)
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Sliding").click();
    harness.run();
    harness.get_by_label("Leaves: 1, sliding");
    assert_eq!(arcs(&mut harness), []);
    // Greyed where it was, the fields after it unmoved (lot 9f).
    assert!(
        harness
            .get_by_label("Flip side")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn symbols_follow_the_chosen_convention() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    // The convention is a setting, across projects.
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    let chosen = |harness: &Harness<'_, App>, label: &str| {
        harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(chosen(&harness, "French symbols") && !chosen(&harness, "Live Home 3D's look"));
    // LH3D's look frames every opening across its wall; French drawing frames none.
    let frames = |harness: &mut Harness<'_, App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .on(Family::Openings)
            .filter(|item| matches!(item.primitive, Primitive::Line { closed: true, .. }))
            .count()
    };
    assert_eq!(frames(&mut harness), 0);
    harness.get_by_label("Live Home 3D's look").click();
    harness.run();
    assert!(chosen(&harness, "Live Home 3D's look") && !chosen(&harness, "French symbols"));
    assert_ne!(frames(&mut harness), 0);
}

#[test]
fn undo_takes_back_a_flipped_hinge() {
    let mut harness = harness(Capabilities::default());
    let door = sample_door_selected(&mut harness);
    let drawn = harness.state_mut().plan().unwrap().clone();
    // Nothing to undo yet.
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    assert_ne!(harness.state_mut().plan().unwrap(), &drawn);
    harness.get_by_label("Undo").click();
    harness.run();
    // The door hangs as before, drawn as before, still selected.
    harness.get_by_label("Hinges: start side");
    assert_eq!(harness.state_mut().plan().unwrap(), &drawn);
    harness.get_by_label(&format!("Id: {}", door.short()));
    harness.get_by_label("Redo").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    assert!(harness.get_by_label("Redo").accesskit_node().is_disabled());
}

#[test]
fn a_flipped_hinge_keeps_the_textures() {
    let mut harness = harness(Capabilities::default());
    // Tall enough for the diagnostics' window to hold every line.
    harness.set_size(egui::vec2(1280.0, 1600.0));
    sample_door_selected(&mut harness);
    open_menu(&mut harness, "View");
    harness.get_by_label("Diagnostics…").click();
    harness.run();
    let scene = |harness: &Harness<'_, App>| {
        harness
            .get_by_label_contains("3D scene: built in ")
            .accesskit_node()
            .value()
            .unwrap_or_default()
    };
    // Built when the project opened; an edit derives the solids again, not the textures (journal/D-009).
    assert!(
        !scene(&harness).contains("textures kept"),
        "{}",
        scene(&harness)
    );
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert!(
        scene(&harness).contains("textures kept"),
        "{}",
        scene(&harness)
    );
}

#[test]
fn a_door_selected_in_3d_on_another_storey_flips_its_hinges() {
    // The first floor shown; the ground floor's door selected, as a tap in 3D on the storey below selects it.
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    show_level(&mut harness, "First floor");
    harness.run();
    harness.state_mut().select_in_3d(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    // An edit of the ground floor, undone as any other.
    harness.get_by_label("Undo").click();
    harness.run();
    harness.get_by_label("Hinges: start side");
}

/// The sample's ground floor's opening `id`.
fn ground_opening(
    harness: &Harness<'static, App>,
    id: h3d_core::Id,
) -> Option<h3d_core::model::Opening> {
    let level = &harness.state().project()?.storeys[0].level;
    level
        .openings
        .iter()
        .find(|opening| opening.id == id)
        .cloned()
}

#[test]
fn a_tap_on_a_wall_places_a_window() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Window");
    harness.run();
    let before = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    // On the north wall, which runs west from (9, 7): 5 m along it.
    tap_model(&mut harness, [4.0, 7.05]);
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    assert_eq!(level.openings.len(), before + 1);
    let window = level.openings.last().unwrap();
    assert_eq!(window.wall, level.walls[2].id);
    assert_eq!(window.filling.kind, h3d_core::model::FillingKind::Window);
    assert_eq!(
        window.filling.asset, None,
        "no mesh named: built from our kit"
    );
    let extent = window.extent().unwrap();
    assert!((extent.start.in_metres() - 4.4).abs() < 1e-4, "{extent:?}");
    assert_eq!(harness.state().selected(), Some(window.id));
    harness.get_by_label("Sill (m)");
    // Off any wall: nothing placed.
    tap_model(&mut harness, [4.0, 3.5]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        before + 1
    );
    // A door, on the partition.
    crate::choose(&mut harness, "Door");
    harness.run();
    tap_model(&mut harness, [5.7, 5.0]);
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    assert_eq!(
        level.openings.last().unwrap().filling.kind,
        h3d_core::model::FillingKind::Door
    );
    assert_eq!(level.openings.len(), before + 2);
}

#[test]
fn typing_a_sill_raises_the_window() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    type_into(&mut harness, "Sill (m)", "1");
    let extent = ground_opening(&harness, sample_window())
        .unwrap()
        .extent()
        .unwrap();
    assert!((extent.sill.in_metres() - 1.0).abs() < 1e-9, "{extent:?}");
    assert!(
        (extent.head.in_metres() - 2.25).abs() < 1e-9,
        "its height kept: {extent:?}"
    );
    // A width keeps its middle; a height its sill.
    type_into(&mut harness, "Width (m)", "1");
    type_into(&mut harness, "Height (m)", "1.5");
    let extent = ground_opening(&harness, sample_window())
        .unwrap()
        .extent()
        .unwrap();
    assert!((extent.start.in_metres() - 2.1).abs() < 1e-9, "{extent:?}");
    assert!((extent.width.in_metres() - 1.0).abs() < 1e-9, "{extent:?}");
    assert!((extent.head.in_metres() - 2.5).abs() < 1e-9, "{extent:?}");
    // One undo per field: the height's, its head back where the sill left it.
    harness.get_by_label("Undo").click();
    harness.run();
    let extent = ground_opening(&harness, sample_window())
        .unwrap()
        .extent()
        .unwrap();
    assert!((extent.head.in_metres() - 2.25).abs() < 1e-9, "{extent:?}");
    assert!((extent.width.in_metres() - 1.0).abs() < 1e-9, "{extent:?}");
}

#[test]
fn the_hanging_an_imported_mesh_shows_is_said_in_its_panel() {
    // A door with a mesh whose hanging the import could not read (journal/D-005, R13): the user says the
    // mesh shows the hanging set, so that flips mirror it from then on.
    let mut bundle = h3d_core::sample::bundle();
    let door = bundle.project.storeys[0]
        .level
        .openings
        .iter_mut()
        .find(|opening| opening.id == sample_door())
        .unwrap();
    door.filling.asset = Some(h3d_core::model::AssetRef::Bundle(
        "meshes/door.glb".to_owned(),
    ));
    door.filling.mesh_hanging = None;
    bundle
        .files
        .insert("meshes/door.glb".to_owned(), b"glTF".to_vec());
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("The 3D shows this hanging").click();
    harness.run();
    let door = ground_opening(&harness, sample_door()).unwrap();
    assert_eq!(door.filling.mesh_hanging, Some(door.filling.leaf));
    assert!(
        harness
            .query_by_label("The 3D shows this hanging")
            .is_none()
    );
    // An edit, undone as any.
    harness.get_by_label("Undo").click();
    harness.run();
    let door = ground_opening(&harness, sample_door()).unwrap();
    assert_eq!(door.filling.mesh_hanging, None);
}

#[test]
fn a_placed_door_has_its_mesh() {
    // Built from the embedded door kit (journal/D-011): no mesh named, a mesh drawn.
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Door");
    harness.run();
    tap_model(&mut harness, [5.7, 5.0]);
    let project = harness.state().project().unwrap().clone();
    let door = project.storeys[0].level.openings.last().unwrap();
    assert_eq!(door.filling.kind, h3d_core::model::FillingKind::Door);
    assert_eq!(door.filling.asset, None);
    let solids = h3d_core::solid::project(
        &project,
        &std::collections::BTreeMap::new(),
        h3d_app::library::embedded(),
    );
    assert!(solids[1].of(door.id).count() > 0, "the door drawn in 3D");
}

#[test]
fn changing_the_leaves_of_an_imported_window_builds_ours() {
    // An imported window's mesh shows one leaf: two leaves are ours to build, its mesh dropped
    // (journal/D-011); undone, it comes back.
    let mut bundle = h3d_core::sample::bundle();
    let window = bundle.project.storeys[0]
        .level
        .openings
        .iter_mut()
        .find(|opening| opening.id == sample_window())
        .unwrap();
    let mesh = h3d_core::model::AssetRef::Bundle("meshes/window.glb".to_owned());
    window.filling.asset = Some(mesh.clone());
    window.filling.mesh_hanging = Some(window.filling.leaf);
    bundle
        .files
        .insert("meshes/window.glb".to_owned(), b"glTF".to_vec());
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    harness.get_by_label("2").click();
    harness.run();
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_eq!(window.filling.leaves, 2);
    assert_eq!(window.filling.asset, None, "ours to build");
    assert_eq!(window.filling.mesh_hanging, None);
    assert_eq!(window.filling.fitted, None);
    harness.get_by_label("Undo").click();
    harness.run();
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_eq!(window.filling.asset, Some(mesh));
}

#[test]
fn a_project_kept_in_the_browser_opens_after_its_mesh_comes_back() {
    // An imported window made ours drops its mesh from the model, and an undo names it again: the browser's keeping
    // must still hold it, or the project no longer opens there (journal/D-011).
    let mut bundle = h3d_core::sample::bundle();
    let window = bundle.project.storeys[0]
        .level
        .openings
        .iter_mut()
        .find(|opening| opening.id == sample_window())
        .unwrap();
    let mesh = h3d_core::model::AssetRef::Bundle("meshes/window.glb".to_owned());
    window.filling.asset = Some(mesh.clone());
    bundle
        .files
        .insert("meshes/window.glb".to_owned(), b"glTF".to_vec());
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let disk = Disk::browser();
    let mut first = harness_on(Capabilities::default(), Some(picked), disk.clone());
    open_menu(&mut first, "File");
    first.get_by_label("Open…").click();
    first.run();
    open_menu(&mut first, "File");
    first.get_by_label("Save").click();
    first.run();
    // Opened again from the browser's list in another session, its files not yet kept by this one.
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness
        .query_all_by_label("Sample house")
        .last()
        .unwrap()
        .click();
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    harness.get_by_label("2").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    harness.get_by_label("Undo").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let kept = disk.kept("Sample house");
    let window = kept.project.storeys[0]
        .level
        .openings
        .iter()
        .find(|opening| opening.id == sample_window())
        .unwrap();
    assert_eq!(window.filling.asset, Some(mesh));
}

#[test]
fn a_duplicated_window_keeps_its_mesh_and_its_leaves() {
    let mut bundle = h3d_core::sample::bundle();
    let window = &mut bundle.project.storeys[0].level.openings[1];
    window.filling.asset = Some(h3d_core::model::AssetRef::Library("door".to_owned()));
    window.filling.leaves = 2;
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    harness.get_by_label("Duplicate").click();
    harness.run();
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    let copy = level.openings.last().unwrap();
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_ne!(copy.id, window.id);
    assert_eq!(copy.filling, window.filling, "its mesh and its leaves");
    // Beside it, 10 cm apart.
    assert!((copy.extent().unwrap().start.in_metres() - 3.3).abs() < 1e-9);
    assert_eq!(harness.state().selected(), Some(copy.id));
}

#[test]
fn an_opening_dragged_snaps_to_its_neighbour() {
    let mut harness = editing_the_sample();
    // A second window on the east wall, from 4.5 m to 5.7 m along it.
    crate::choose(&mut harness, "Window");
    harness.run();
    tap_model(&mut harness, [9.0, 5.1]);
    let added = harness.state().selected().unwrap();
    harness.get_by_label("Select").click();
    harness.run();
    // Dragged down to start 3.25 m along: within reach of the first window's last side, at 3.2 m.
    drag_in_plan(&mut harness, [9.0, 5.1], [9.0, 3.85]);
    let extent = ground_opening(&harness, added).unwrap().extent().unwrap();
    assert!((extent.start.in_metres() - 3.2).abs() < 1e-9, "{extent:?}");
}

#[test]
fn an_opening_tool_s_drag_pans_and_moves_no_wall() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Door");
    harness.run();
    let walls = ground_walls(&harness);
    let before = harness.state().plan_to_screen([0.0, 3.5]).unwrap();
    drag_in_plan(&mut harness, [0.0, 3.5], [0.6, 3.5]);
    assert_eq!(ground_walls(&harness), walls);
    let after = harness.state().plan_to_screen([0.0, 3.5]).unwrap();
    assert!(
        (after - before).length() > 10.0,
        "panned: {before:?} {after:?}"
    );
}

#[test]
fn an_opening_placed_cuts_into_no_other_wall() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Window");
    harness.run();
    // At the north-east corner: on the east wall, up to the north wall's inner face (7 - 0.125).
    tap_model(&mut harness, [8.99, 6.97]);
    let window = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .last()
        .unwrap()
        .clone();
    let extent = window.extent().unwrap();
    assert!(
        ((extent.start + extent.width).in_metres() - 6.875).abs() < 1e-9,
        "{extent:?}"
    );
    // On the north wall, where the partition stands on it (3.25 to 3.35 m along it): beside it.
    tap_model(&mut harness, [5.7, 7.0]);
    let window = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .last()
        .unwrap()
        .clone();
    let extent = window.extent().unwrap();
    let (first, last) = (
        extent.start.in_metres(),
        (extent.start + extent.width).in_metres(),
    );
    assert!(last <= 3.25 + 1e-9 || first >= 3.35 - 1e-9, "{extent:?}");
    // On the sample's window (2.0 to 3.2 m along the east wall), nearer its first side: beside it, before that side,
    // saying so (lot 9o; refused until then).
    let count = ground_level(&harness).openings.len();
    tap_model(&mut harness, [9.0, 2.5]);
    assert_eq!(ground_level(&harness).openings.len(), count + 1);
    let extent = ground_level(&harness)
        .openings
        .last()
        .unwrap()
        .extent()
        .unwrap();
    assert!(
        ((extent.start + extent.width).in_metres() - 2.0).abs() < 1e-9,
        "{extent:?}"
    );
    harness.get_by_label_contains("moved beside");
}

#[test]
fn hidden_walls_take_no_opening() {
    let mut harness = editing_the_sample();
    crate::toggle_family(&mut harness, "Walls");
    crate::choose(&mut harness, "Door");
    harness.run();
    let count = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        count
    );
    harness.get_by_label_contains("tap on a wall");
}

#[test]
fn command_d_duplicates_the_selected_window() {
    let mut harness = editing_the_sample();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    let count = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::D);
    harness.run();
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    assert_eq!(level.openings.len(), count + 1);
    assert_eq!(
        harness.state().selected(),
        Some(level.openings.last().unwrap().id)
    );
}

#[test]
fn a_door_made_sectional_greys_its_leaves_in_their_places() {
    let mut harness = harness(Capabilities::default());
    harness.set_size(egui::vec2(1280.0, 1400.0));
    let door = sample_door_selected(&mut harness);
    let fields = [
        "Width (m)",
        "Flip hinges",
        "Flip side",
        "1",
        "2",
        "3",
        "Sliding",
        "Sectional",
    ];
    let before = fields.map(|label| harness.get_by_label(label).rect());
    // Beside Sliding, on its row, within the side panel's field column (`FIELD_COLUMN`, 172 points from the
    // window's left, the side panel's).
    let (sliding, sectional) = (before[6], before[7]);
    assert!(
        (sectional.center().y - sliding.center().y).abs() < 1.0
            && sectional.left() > sliding.right(),
        "{sliding:?} {sectional:?}"
    );
    assert!(sectional.right() <= 172.0, "{sectional:?}");
    harness.get_by_label("Sectional").click();
    harness.run();
    harness.get_by_label("Sectional leaf");
    assert_eq!(
        fields.map(|label| harness.get_by_label(label).rect()),
        before,
        "the fields in their places"
    );
    // One leaf of sections, with no hinges, sliding, nor count: greyed; it still runs up to one face or the other.
    for greyed in ["Flip hinges", "1", "2", "3", "Sliding"] {
        assert!(
            harness.get_by_label(greyed).accesskit_node().is_disabled(),
            "{greyed}"
        );
    }
    assert!(
        !harness
            .get_by_label("Flip side")
            .accesskit_node()
            .is_disabled()
    );
    let filling = |harness: &Harness<'_, App>| {
        harness
            .state()
            .project()
            .unwrap()
            .storeys
            .iter()
            .flat_map(|storey| &storey.level.openings)
            .find(|opening| opening.id == door)
            .unwrap()
            .filling
            .clone()
    };
    assert_eq!(
        filling(&harness).leaf_kind,
        h3d_core::model::LeafKind::Sectional
    );
    // Drawn with no swing, its leaf lying open dashed.
    let drawn = |harness: &mut Harness<'_, App>| -> (usize, usize) {
        let plan = harness.state_mut().plan().unwrap();
        let mine = plan.items.iter().filter(|item| item.element == Some(door));
        mine.fold((0, 0), |(arcs, dashed), item| match item.primitive {
            Primitive::Arc { .. } => (arcs + 1, dashed),
            Primitive::Line { dashed: true, .. } => (arcs, dashed + 1),
            _ => (arcs, dashed),
        })
    };
    assert_eq!(drawn(&mut harness), (0, 1));
    // One edit: undone, a swinging door again.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(
        filling(&harness).leaf_kind,
        h3d_core::model::LeafKind::Rigid
    );
    assert_eq!(drawn(&mut harness), (1, 0));
    // A window has no sectional leaf.
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    assert!(
        harness
            .get_by_label("Sectional")
            .accesskit_node()
            .is_disabled()
    );
}

/// `bundle` opened from the file picker, on its ground floor, in the edit mode.
fn editing(bundle: &h3d_core::Bundle) -> Harness<'static, App> {
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    crate::show_level(&mut harness, "Ground floor");
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness
}

/// The extent of the opening last added to the sample's ground floor, from its first side to its last (metres along
/// its wall), and its sill and head.
fn last_extent(harness: &Harness<'static, App>) -> h3d_core::model::OpeningExtent {
    ground_level(harness)
        .openings
        .last()
        .unwrap()
        .extent()
        .unwrap()
}

#[test]
fn a_window_tapped_beside_a_door_fits_between() {
    // The south wall's stretch between the west wall's inner face (0.125 m) and the door (from 1.0 m): 0.875 m,
    // narrower than a window's 1.2 m.
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Window");
    harness.run();
    let count = ground_level(&harness).openings.len();
    tap_model(&mut harness, [0.5, 0.0]);
    assert_eq!(ground_level(&harness).openings.len(), count + 1, "placed");
    let extent = last_extent(&harness);
    assert!(
        (extent.start.in_metres() - 0.125).abs() < 1e-9,
        "{extent:?}"
    );
    assert!(
        (extent.width.in_metres() - 0.875).abs() < 1e-9,
        "{extent:?}"
    );
    harness.get_by_label_contains("narrowed to 0.88 m");
    // Tapped on the door: beside it, in the nearest stretch wide enough, at its full width, saying so.
    tap_model(&mut harness, [1.5, 0.0]);
    assert_eq!(ground_level(&harness).openings.len(), count + 2, "placed");
    let extent = last_extent(&harness);
    assert!((extent.start.in_metres() - 1.93).abs() < 1e-9, "{extent:?}");
    assert!((extent.width.in_metres() - 1.2).abs() < 1e-9, "{extent:?}");
    harness.get_by_label_contains("moved beside");
}

#[test]
fn a_door_in_a_low_wall_fits_its_height() {
    // The partition lowered to 1.8 m: a door's 2.1 m comes down to it, a window keeps its sill under it.
    let mut bundle = h3d_core::sample::bundle();
    let partition = &mut bundle.project.storeys[0].level.walls[4];
    partition.height_start = h3d_core::units::Length::metres(1.8);
    partition.height_end = h3d_core::units::Length::metres(1.8);
    let mut harness = editing(&bundle);
    crate::choose(&mut harness, "Door");
    harness.run();
    tap_model(&mut harness, [5.7, 2.0]);
    let extent = last_extent(&harness);
    assert!(extent.sill.in_metres().abs() < 1e-9, "{extent:?}");
    assert!((extent.head.in_metres() - 1.8).abs() < 1e-9, "{extent:?}");
    harness.get_by_label_contains("lowered to 1.80 m");
    crate::choose(&mut harness, "Window");
    harness.run();
    tap_model(&mut harness, [5.7, 5.0]);
    let extent = last_extent(&harness);
    assert!((extent.sill.in_metres() - 0.9).abs() < 1e-9, "{extent:?}");
    assert!((extent.head.in_metres() - 1.8).abs() < 1e-9, "{extent:?}");
}

#[test]
fn an_opening_tool_s_sizes_are_typed_before_placing() {
    // The Door tool's rows: the sizes of the next door, in the field column, named apart from a selected door's.
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    crate::choose(&mut harness, "Door");
    harness.run();
    for name in ["Door width (m)", "Door height (m)", "Door sill (m)"] {
        let rect = harness.get_by_label(name).rect();
        assert!(
            rect.right() <= 172.0,
            "{name}: {rect:?} past the field column"
        );
    }
    type_into(&mut harness, "Door width (m)", "0.8");
    type_into(&mut harness, "Door height (m)", "2");
    tap_model(&mut harness, [5.7, 2.0]);
    let extent = last_extent(&harness);
    assert!((extent.width.in_metres() - 0.8).abs() < 1e-9, "{extent:?}");
    assert!((extent.head.in_metres() - 2.0).abs() < 1e-9, "{extent:?}");
    // The door placed is selected: its fields and the tool's, each named once.
    for name in ["Width (m)", "Door width (m)"] {
        assert_eq!(harness.query_all_by_label(name).count(), 1, "{name}");
    }
}

#[test]
fn a_tap_in_the_gap_selects_the_opening() {
    // A slab opening drawn over the door, and an empty opening on the partition: a tap in either's gap, between its
    // jambs, selects it, outside the edit mode and in it.
    let mut bundle = h3d_core::sample::bundle();
    let level = &mut bundle.project.storeys[0].level;
    level.slab_openings.push(h3d_core::model::SlabOpening {
        id: h3d_core::Id::from_u128(0x0a),
        outline: h3d_core::geometry::Polygon::rectangle(
            glam::DVec2::new(0.8, -0.6),
            glam::DVec2::new(1.4, 1.2),
        ),
    });
    let partition = level.walls[4].clone();
    let mut empty = h3d_core::model::Opening::new(
        h3d_core::Id::from_u128(0x0b),
        &partition,
        h3d_core::model::FillingKind::None,
        h3d_core::units::Length::metres(2.0),
    );
    empty.filling.name = "Gap".to_owned();
    level.openings.push(empty);
    let mut harness = editing(&bundle);
    harness.get_by_label("Edit mode").click();
    harness.run();
    for editing in [false, true] {
        tap_model(&mut harness, [1.45, 0.05]);
        assert_eq!(
            harness.state().selected(),
            Some(sample_door()),
            "the door, editing: {editing}"
        );
        tap_model(&mut harness, [5.72, 2.0]);
        assert_eq!(
            harness.state().selected(),
            Some(h3d_core::Id::from_u128(0x0b)),
            "the empty opening, editing: {editing}"
        );
        harness.get_by_label("Edit mode").click();
        harness.run();
    }
}

#[test]
fn an_opening_dragged_onto_another_wall_moves_there() {
    // The sample's window, on the east wall from 2.0 m to 3.2 m, dragged onto the north wall, which runs west from
    // (9, 7): its middle under the pointer, 5 m along it; one edit, undone at once.
    let mut harness = editing_the_sample();
    let north = ground_level(&harness).walls[2].id;
    let east = ground_level(&harness).walls[1].id;
    drag_in_plan(&mut harness, [9.0, 2.6], [4.0, 7.0]);
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_eq!(window.wall, north);
    let extent = window.extent().unwrap();
    assert!((extent.start.in_metres() - 4.4).abs() < 1e-3, "{extent:?}");
    assert!((extent.width.in_metres() - 1.2).abs() < 1e-9, "{extent:?}");
    assert_eq!(harness.state().selected(), Some(sample_window()));
    harness.get_by_label("Undo").click();
    harness.run();
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_eq!(window.wall, east);
    let extent = window.extent().unwrap();
    assert!((extent.start.in_metres() - 2.0).abs() < 1e-9, "{extent:?}");
}

/// A drag in the plan through the model's points `path`, from the first to the last, a frame at each.
fn drag_through(harness: &mut Harness<'static, App>, path: &[[f64; 2]]) {
    let points: Vec<egui::Pos2> = path
        .iter()
        .map(|point| harness.state().plan_to_screen(*point).unwrap())
        .collect();
    harness.hover_at(points[0]);
    harness.run();
    harness.drag_at(points[0]);
    harness.run();
    for point in &points[1..] {
        harness.hover_at(*point);
        harness.run();
    }
    harness.drop_at(*points.last().unwrap());
    harness.run();
}

#[test]
fn a_door_dragged_by_its_leaf_at_a_corner_stays_on_its_wall() {
    // The sample's door against the west wall's inner face, its leaf swung open along it: a drag starting on the leaf,
    // over the west wall's body, slides the door along its own wall, never onto the west wall (lot 9o's review).
    let mut bundle = h3d_core::sample::bundle();
    let level = &mut bundle.project.storeys[0].level;
    let south = level.walls[0].id;
    let door = level
        .openings
        .iter_mut()
        .find(|opening| opening.id == sample_door())
        .unwrap();
    let extent = door.extent().unwrap();
    door.position = door.position + (h3d_core::units::Length::metres(0.125) - extent.start);
    let mut harness = editing(&bundle);
    let (from, to) = ([0.14, 0.9], [0.9, 0.9]);
    let path: Vec<[f64; 2]> = [0.0, 0.02, 0.04, 0.06, 0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|step| [from[0] + (to[0] - from[0]) * step, from[1]])
        .collect();
    drag_through(&mut harness, &path);
    let door = ground_opening(&harness, sample_door()).unwrap();
    assert_eq!(door.wall, south, "{door:?}");
}

#[test]
fn an_opening_dragged_across_a_partition_comes_back_to_its_wall() {
    // The sample's door dragged from its gap over the partition, then left over no wall: back on the south wall,
    // where the pointer's way along it takes it.
    let mut harness = editing_the_sample();
    let south = ground_level(&harness).walls[0].id;
    let partition = ground_level(&harness).walls[4].id;
    drag_through(
        &mut harness,
        &[[1.45, 0.0], [3.0, 0.5], [5.7, 1.0], [6.5, 1.0]],
    );
    let door = ground_opening(&harness, sample_door()).unwrap();
    assert_eq!(door.wall, south, "{door:?}");
    assert_ne!(door.wall, partition);
}

#[test]
fn an_object_under_a_window_takes_the_tap_beside_the_wall() {
    // A radiator against the east wall's inner face, under the sample's window: a tap or a drag on it, off the wall's
    // body, takes the radiator, not the window whose gap it lies beside (lot 9o's review).
    let radiator = h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xf0_0002),
        name: "Radiator".to_owned(),
        asset: None,
        position: glam::DVec3::new(8.8, 2.6, 0.3),
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(0.1, 1.0, 0.6),
        tilt: h3d_core::units::Angle::ZERO,
    };
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[0]
        .level
        .objects
        .push(radiator.clone());
    let mut harness = editing(&bundle);
    tap_model(&mut harness, [8.8, 2.6]);
    assert_eq!(harness.state().selected(), Some(radiator.id));
    let window = ground_opening(&harness, sample_window()).unwrap();
    drag_in_plan(&mut harness, [8.8, 2.6], [8.8, 1.2]);
    let moved = ground_level(&harness)
        .objects
        .into_iter()
        .find(|object| object.id == radiator.id)
        .unwrap();
    assert!(moved.position.y < 2.0, "{moved:?}");
    assert_eq!(ground_opening(&harness, sample_window()).unwrap(), window);
    // In the wall's body, the window's.
    tap_model(&mut harness, [9.0, 2.6]);
    assert_eq!(harness.state().selected(), Some(sample_window()));
}

#[test]
fn an_opening_dragged_onto_a_lower_wall_fits_its_height() {
    // The partition lowered to 1.8 m: the sample's window, its head at 2.15 m, dragged onto it comes down to its top,
    // saying so, as the tools place it.
    let mut bundle = h3d_core::sample::bundle();
    let partition = &mut bundle.project.storeys[0].level.walls[4];
    partition.height_start = h3d_core::units::Length::metres(1.8);
    partition.height_end = h3d_core::units::Length::metres(1.8);
    let partition = partition.id;
    let mut harness = editing(&bundle);
    drag_in_plan(&mut harness, [9.0, 2.6], [5.7, 3.0]);
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_eq!(window.wall, partition);
    let extent = window.extent().unwrap();
    assert!((extent.head.in_metres() - 1.8).abs() < 1e-9, "{extent:?}");
    assert!((extent.sill.in_metres() - 0.9).abs() < 1e-9, "{extent:?}");
    harness.get_by_label_contains("lowered to 1.80 m");
}

#[test]
fn a_window_with_no_leaf_is_fixed() {
    let mut harness = harness(Capabilities::default());
    harness.set_size(egui::vec2(1280.0, 1400.0));
    crate::open_sample(&mut harness);
    // A door opens: no 0 to choose.
    harness.state_mut().select(Some(crate::sample_door()));
    harness.run();
    harness.get_by_label("1");
    assert!(harness.query_by_label("0").is_none());
    let window = crate::sample_window();
    harness.state_mut().select(Some(window));
    harness.run();
    let fields = ["Flip hinges", "Flip side", "0", "1", "2", "3", "Sliding"];
    let before = fields.map(|label| harness.get_by_label(label).rect());
    // 0 to 3 on one row after its name, in French too, whose name is longer.
    let one_row = |harness: &Harness<'_, App>, name: &str| {
        let leaves = harness.get_by_label(name).rect();
        ["0", "1", "2", "3"].iter().all(|count| {
            let count = harness.get_by_label(count).rect();
            (count.top() - leaves.top()).abs() < 3.0 && count.left() > leaves.right()
        })
    };
    assert!(one_row(&harness, "Leaves:"));
    harness.get_by_label("0").click();
    harness.run();
    harness.get_by_label("Fixed glazing");
    let leaves = |harness: &Harness<'_, App>| {
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .iter()
            .find(|o| o.id == window)
            .unwrap()
            .filling
            .leaves
    };
    assert_eq!(leaves(&harness), 0);
    // Nothing opens: no swing in plan, nothing to flip nor slide, greyed where they were.
    let arcs = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .filter(|item| {
            item.element == Some(window) && matches!(item.primitive, Primitive::Arc { .. })
        })
        .count();
    assert_eq!(arcs, 0);
    for greyed in ["Flip hinges", "Flip side", "Sliding"] {
        assert!(
            harness.get_by_label(greyed).accesskit_node().is_disabled(),
            "{greyed}"
        );
    }
    assert_eq!(
        fields.map(|label| harness.get_by_label(label).rect()),
        before,
        "the fields in their places"
    );
    // One edit, undone.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(leaves(&harness), 1);
}
