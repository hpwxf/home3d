//! The catalogue: assets imported, listed and placed.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::{
    Disk, FakePlatform, MemoryStorage, asset, box_glb, close_menus, desktop, drag_in_plan,
    furnished, ground_level, ground_object, harness_on, harness_picking, open_menu, table,
    tap_model, type_into,
};

/// A socket: on a wall's face, 0.3 m above the floor.
fn socket() -> PickedFile {
    asset(
        "test-socket",
        r#"{"home3d":{"label":"Test socket","placement":"wall","height":0.3}}"#,
    )
}

/// A zip of a stool (on the floor), a lamp (under the ceiling, round in plan) and the socket.
fn assets_zip() -> PickedFile {
    use std::io::Write as _;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (path, extras) in [
        (
            "furniture/test-stool.glb",
            r#"{"home3d":{"label":"Test stool"}}"#,
        ),
        (
            "lights/test-lamp.glb",
            r#"{"home3d":{"label":"Test lamp","placement":"ceiling","symbol":"round"}}"#,
        ),
        (
            "electrical/test-socket.glb",
            r#"{"home3d":{"label":"Test socket","placement":"wall","height":0.3}}"#,
        ),
    ] {
        zip.start_file(path, options).unwrap();
        zip.write_all(&box_glb(extras)).unwrap();
    }
    PickedFile {
        name: "assets.zip".to_owned(),
        bytes: zip.finish().unwrap().into_inner(),
    }
}

/// The sample open in the edit mode, `asset` imported through File's Import assets….
fn editing_with_an_import(asset: PickedFile, capabilities: Capabilities) -> Harness<'static, App> {
    let mut harness = harness_picking(capabilities, Some(asset));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Import assets…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness
}

/// The Object tool chosen, and in the catalogue the asset labelled `label`.
fn choose_in_catalogue(harness: &mut Harness<'static, App>, label: &str) {
    harness.get_by_label("Object").click();
    harness.run();
    // Searched first: a long catalogue scrolls, and a tap reaches only what is shown.
    type_into(harness, "Search", label);
    harness.get_by_label(label).click();
    harness.run();
}

#[test]
fn the_catalogue_lists_its_categories_and_searches() {
    let mut harness = editing_with_an_import(socket(), Capabilities::default());
    harness.get_by_label("Object").click();
    harness.run();
    // The embedded tree under its category, the socket imported under its own; no kit, which no one places.
    harness.get_by_label("garden / trees");
    harness.get_by_label("Broadleaf tree");
    harness.get_by_label("Imported");
    harness.get_by_label("Test socket");
    assert!(harness.query_by_label("openings").is_none());
    type_into(&mut harness, "Search", "tree");
    harness.get_by_label("Broadleaf tree");
    assert!(harness.query_by_label("Test socket").is_none());
}

#[test]
fn a_tap_places_the_chosen_object_on_the_floor() {
    let mut harness = editing_with_an_import(assets_zip(), Capabilities::default());
    let before = ground_level(&harness).objects.len();
    choose_in_catalogue(&mut harness, "Test stool");
    tap_model(&mut harness, [3.0, 3.0]);
    let level = ground_level(&harness);
    assert_eq!(level.objects.len(), before + 1);
    let stool = level.objects.last().unwrap();
    assert_eq!(
        stool.asset,
        Some(h3d_core::model::AssetRef::Library("test-stool".to_owned()))
    );
    assert!(
        stool
            .position
            .truncate()
            .distance(glam::DVec2::new(3.0, 3.0))
            < 0.05
    );
    assert_eq!(stool.position.z, 0.0);
    // Its box its mesh's bounds: 0.08 wide, 0.04 deep (glTF's z), 0.08 high (glTF's y).
    assert!(
        (stool.size - glam::DVec3::new(0.08, 0.04, 0.08)).length() < 1e-6,
        "{}",
        stool.size
    );
    assert_eq!(stool.name, "Test stool");
    assert_eq!(harness.state().selected(), Some(stool.id));
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness).objects.len(), before);
}

#[test]
fn a_tree_goes_on_the_site_whatever_the_storey_shown() {
    let mut harness = editing_with_an_import(socket(), Capabilities::default());
    let site = harness.state().project().unwrap().site.objects.len();
    choose_in_catalogue(&mut harness, "Broadleaf tree");
    tap_model(&mut harness, [3.0, 3.0]);
    let project = harness.state().project().unwrap();
    assert_eq!(project.site.objects.len(), site + 1);
    let tree = project.site.objects.last().unwrap();
    assert_eq!(tree.position.z, 0.0);
    // Embedded: not copied into the project.
    assert!(
        !harness
            .state()
            .files()
            .unwrap()
            .contains_key("library/broadleaf-tree.glb")
    );
}

#[test]
fn a_site_object_is_selected_moved_and_deleted_from_a_storey_s_plan() {
    // The site's objects (trees, the car) are drawn under the storey shown: a tap there selects one, a drag moves it
    // and Delete removes it; dragged, it stands against the storey's walls, those the plan shows (journal/D-009,
    // R14). A bush of the site, just west of the sample's house.
    let mut bundle = h3d_core::sample::bundle();
    let bush = h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xb0),
        name: "Bush".to_owned(),
        asset: None,
        position: glam::DVec3::new(-0.8, 3.5, 0.0),
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(1.0, 1.0, 1.0),
        tilt: h3d_core::units::Angle::ZERO,
    };
    bundle.project.site.objects.push(bush.clone());
    let picked = PickedFile {
        name: "garden.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(picked), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // The plan alone, the house and its west side in sight.
    harness.get_by_label("Plan view").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    let site =
        |harness: &Harness<'static, App>| harness.state().project().unwrap().site.objects.clone();
    tap_model(&mut harness, [-0.8, 3.5]);
    assert_eq!(harness.state().selected(), Some(bush.id));
    harness.get_by_label_contains("drag the object's handle to turn it");
    drag_in_plan(&mut harness, [-0.8, 3.5], [-1.8, 3.0]);
    let moved = site(&harness)
        .into_iter()
        .find(|object| object.id == bush.id)
        .unwrap();
    assert!(
        moved
            .position
            .truncate()
            .distance(glam::DVec2::new(-1.8, 3.0))
            < 0.05,
        "{moved:?}"
    );
    assert_eq!(harness.state().selected(), Some(bush.id));
    // The site no longer drawn under the storey: nothing of it to select, and the selection goes.
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Site under storeys").click();
    harness.run();
    assert_eq!(harness.state().selected(), None);
    close_menus(&mut harness);
    tap_model(&mut harness, [-1.8, 3.0]);
    assert_eq!(harness.state().selected(), None);
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Site under storeys").click();
    harness.run();
    close_menus(&mut harness);
    tap_model(&mut harness, [-1.8, 3.0]);
    assert_eq!(harness.state().selected(), Some(bush.id));
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(site(&harness).iter().all(|object| object.id != bush.id));
}

#[test]
fn a_lamp_hangs_under_its_storey_s_ceiling() {
    let mut harness = editing_with_an_import(assets_zip(), Capabilities::default());
    choose_in_catalogue(&mut harness, "Test lamp");
    tap_model(&mut harness, [3.0, 3.0]);
    let project = harness.state().project().unwrap();
    let lamp = project.storeys[0].level.objects.last().unwrap();
    let height = project.storeys[0].height.in_metres();
    assert!((lamp.position.z - (height - lamp.size.z)).abs() < 1e-9);
}

#[test]
fn a_socket_placed_on_a_wall_stands_on_its_face() {
    let mut harness = editing_with_an_import(socket(), Capabilities::default());
    choose_in_catalogue(&mut harness, "Test socket");
    // Near the north wall's inner face, which runs west from (9, 7).
    tap_model(&mut harness, [4.0, 6.85]);
    let level = ground_level(&harness);
    let wall = &level.walls[2];
    let socket = level.objects.last().unwrap();
    assert_eq!(socket.position.z, 0.3, "at its height above the floor");
    let off = (socket.position.truncate() - wall.start)
        .perp_dot(wall.direction())
        .abs();
    let expected = wall.thickness.in_metres() / 2.0 + socket.size.y / 2.0;
    assert!((off - expected).abs() < 1e-9, "{off} != {expected}");
    // Its back against the face: its front, its own -y, facing the room.
    let front =
        glam::DVec2::from_angle(socket.rotation.in_radians()).rotate(glam::DVec2::new(0.0, -1.0));
    assert!(front.dot(glam::DVec2::new(0.0, -1.0)) > 0.999, "{front}");
    // Imported, not embedded: carried by the project.
    assert!(
        harness
            .state()
            .files()
            .unwrap()
            .contains_key("library/test-socket.glb")
    );
}

#[test]
fn replace_with_keeps_the_place_and_the_turn() {
    let mut harness = furnished();
    harness.state_mut().select(Some(table().id));
    harness.run();
    harness.get_by_label("Replace with…").click();
    harness.run();
    // Its size the new asset's, not kept.
    harness.get_by_label("Keep its size").click();
    harness.run();
    harness.get_by_label("Broadleaf tree").click();
    harness.run();
    let replaced = ground_object(&harness, table().id);
    assert_eq!(
        replaced.asset,
        Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned()
        ))
    );
    assert_eq!(replaced.position, table().position);
    assert_eq!(replaced.rotation, table().rotation);
    let size = h3d_app::library::embedded()
        .get("broadleaf-tree")
        .unwrap()
        .size()
        .unwrap();
    assert!((replaced.size - size).length() < 1e-9);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_object(&harness, table().id), table());
}

#[test]
fn a_project_using_an_imported_asset_opens_without_it() {
    // Saved with its copy of the lamp, opened where the lamp was never imported: listed, and round in plan.
    let mut harness = editing_with_an_import(assets_zip(), desktop());
    choose_in_catalogue(&mut harness, "Test lamp");
    tap_model(&mut harness, [3.0, 3.0]);
    let id = ground_level(&harness).objects.last().unwrap().id;
    let bytes = {
        let project = harness.state().project().unwrap().clone();
        let files = harness.state().files().unwrap().clone();
        h3d_core::Bundle { project, files }.write_pruned().unwrap()
    };
    let picked = PickedFile {
        name: "lit.h3d".to_owned(),
        bytes,
    };
    let mut again = harness_picking(desktop(), Some(picked));
    open_menu(&mut again, "File");
    again.get_by_label("Open…").click();
    again.run();
    assert!(
        again
            .state()
            .files()
            .unwrap()
            .contains_key("library/test-lamp.glb")
    );
    let outline = again
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .filter(|item| item.element == Some(id))
        .find_map(|item| match &item.primitive {
            h3d_core::plan::Primitive::Line { points, .. } => Some(points.len()),
            _ => None,
        });
    assert_eq!(
        outline,
        Some(32),
        "the lamp round in plan, from the project's copy"
    );
    again.get_by_label("Edit mode").click();
    again.run();
    again.get_by_label("Object").click();
    again.run();
    again.get_by_label("Test lamp");
}

#[test]
fn an_imported_asset_is_listed_in_the_next_session() {
    // In a browser, kept in its storage; on the desktop, in the app's data folder (journal/D-011).
    for (disk, capabilities) in [
        (Disk::browser(), Capabilities::default()),
        (Disk::default(), desktop()),
    ] {
        let mut first = harness_on(capabilities, Some(socket()), disk.clone());
        open_menu(&mut first, "File");
        first.get_by_label("Import assets…").click();
        first.run();
        let mut next = harness_on(capabilities, None, disk.clone());
        open_menu(&mut next, "File");
        next.get_by_label("Open the sample house").click();
        next.run();
        next.get_by_label("Edit mode").click();
        next.run();
        next.get_by_label("Object").click();
        next.run();
        next.get_by_label("Test socket");
    }
}

#[test]
fn a_directory_of_assets_is_read_at_start() {
    // Natively, a directory named in the settings, read in place: kept as its name, read again at each start.
    let disk = Disk::default();
    disk.directories.lock().unwrap().insert(
        "/home/assets".to_owned(),
        vec![(
            "lights/test-lamp.glb".to_owned(),
            box_glb(r#"{"home3d":{"label":"Test lamp","placement":"ceiling"}}"#),
        )],
    );
    let mut first = harness_on(desktop(), None, disk.clone());
    open_menu(&mut first, "File");
    first.get_by_label("Settings…").click();
    first.run();
    type_into(&mut first, "Assets directory", "/home/assets");
    first.get_by_label("Close").click();
    first.run();
    // Read on Close, this session already.
    open_menu(&mut first, "File");
    first.get_by_label("Open the sample house").click();
    first.run();
    first.get_by_label("Edit mode").click();
    first.run();
    first.get_by_label("Object").click();
    first.run();
    first.get_by_label("Test lamp");
    let mut storage = MemoryStorage::default();
    eframe::App::save(first.state_mut(), &mut storage);
    let mut next = Harness::builder()
        .with_size((1280.0, 800.0))
        .build_eframe(move |cc| {
            App::with_storage(
                cc,
                Box::new(FakePlatform {
                    capabilities: desktop(),
                    picked: None,
                    disk: disk.clone(),
                }),
                Some(&storage),
            )
        });
    next.run();
    open_menu(&mut next, "File");
    next.get_by_label("Open the sample house").click();
    next.run();
    next.get_by_label("Edit mode").click();
    next.run();
    next.get_by_label("Object").click();
    next.run();
    next.get_by_label("lights");
    next.get_by_label("Test lamp");
}

#[test]
fn replace_with_can_keep_the_size() {
    // One of ours in the exact place of one of LH3D's (a carport, a pond): its box kept, the mesh scaled onto it.
    let mut harness = furnished();
    harness.state_mut().select(Some(table().id));
    harness.run();
    harness.get_by_label("Replace with…").click();
    harness.run();
    type_into(&mut harness, "Search", "tree");
    harness.get_by_label("Broadleaf tree").click();
    harness.run();
    let replaced = ground_object(&harness, table().id);
    assert_eq!(
        replaced.asset,
        Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned()
        ))
    );
    assert_eq!(
        replaced.size,
        table().size,
        "its box kept, as asked by default"
    );
    assert_eq!(replaced.position, table().position);
}

#[test]
fn a_detailed_library_is_read_from_the_settings() {
    // Natively, the detailed exports `cargo xtask assets --detail` builds, read from a directory the settings name,
    // stand in for the assets of their names (journal/D-011, R1).
    let disk = Disk::default();
    disk.directories.lock().unwrap().insert(
        "/home3d/assets-hd".to_owned(),
        vec![(
            "garden/trees/broadleaf-tree.glb".to_owned(),
            box_glb(r#"{"home3d":{"kind":"tree","label":"Broadleaf tree"}}"#),
        )],
    );
    // The sample with a tree of ours, its 3D view's triangles counted before and after the directory is read.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.site.objects.push(h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xdd),
        name: "Broadleaf tree".to_owned(),
        asset: Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned(),
        )),
        position: glam::DVec3::new(15.0, 15.0, 0.0),
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(6.0, 6.0, 7.0),
        tilt: h3d_core::units::Angle::ZERO,
    });
    let picked = PickedFile {
        name: "garden.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(picked), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    let low = harness.state_mut().triangles_in_3d().unwrap();
    let generation = harness.state_mut().scene_generation();
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    type_into(
        &mut harness,
        "Detailed assets directory",
        "/home3d/assets-hd",
    );
    harness.get_by_label("Close").click();
    harness.run();
    // The scene built again with the detailed tree, a box of 12 triangles rather than the broadleaf's hundreds.
    let detailed = harness.state_mut().triangles_in_3d().unwrap();
    assert!(detailed < low, "{detailed} triangles, {low} before");
    // A new generation, by which the renderer uploads the scene: the same one would leave the low tree on the GPU.
    assert_ne!(harness.state_mut().scene_generation(), generation);
    let library = harness.state_mut().library().clone();
    assert!(library.detailed_export("broadleaf-tree").is_some());
    // Drawn with it: the detailed export's colour, not the low one's.
    let tree = h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xdd),
        name: String::new(),
        asset: Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned(),
        )),
        position: glam::DVec3::ZERO,
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(6.0, 6.0, 7.0),
        tilt: h3d_core::units::Angle::ZERO,
    };
    let level = h3d_core::model::Level {
        objects: vec![tree],
        ..h3d_core::model::Level::default()
    };
    let solids = h3d_core::solid::level(
        &level,
        h3d_core::Length::ZERO,
        None,
        &std::collections::BTreeMap::new(),
        &[],
        &library,
    );
    let grey = h3d_core::model::Colour::linear([0.9, 0.9, 0.9, 1.0]);
    assert_ne!(solids.parts.len(), 0);
    assert!(solids.parts.iter().all(|part| part.colour == Some(grey)));
}
