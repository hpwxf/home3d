//! Saving: Save and Save as, the question before changes are lost, the settings kept.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile, Place};
use h3d_core::plan::Primitive;

use crate::{
    Disk, FakePlatform, MemoryStorage, autosave, desktop, fixture_lhzd, harness, harness_on,
    harness_picking, hinges, open_menu, sample_door, sample_door_selected,
};

/// The sample's door and window as corrected by hand: the door's hinges flipped, the window made to slide.
fn correct_the_sample(harness: &mut Harness<'_, App>) {
    sample_door_selected(harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    let window = h3d_core::sample::house().storeys[0]
        .level
        .openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Window)
        .unwrap()
        .id;
    harness.state_mut().select(Some(window));
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Sliding").click();
    harness.run();
}

/// Whether the door and window are as `correct_the_sample` leaves them.
fn corrected(bundle: &h3d_core::Bundle) -> bool {
    let openings = &bundle.project.storeys[0].level.openings;
    let door = openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Door);
    let window = openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Window);
    door.unwrap().filling.leaf.hinges == h3d_core::model::HingeEnd::End
        && window.unwrap().filling.sliding
}

#[test]
fn a_saved_project_opens_as_it_was() {
    // On the desktop: Save as, then the file opened again.
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), None, disk.clone());
    correct_the_sample(&mut harness);
    harness.get_by_label("Changes not saved");
    open_menu(&mut harness, "File");
    harness.get_by_label("Save as…").click();
    harness.run();
    let saved = disk.last_saved();
    assert_eq!(saved.file.name, "Sample house.h3d");
    assert!(corrected(
        &h3d_core::Bundle::read(&saved.file.bytes).unwrap()
    ));
    // Saved: Save has nothing to do until the next edit.
    open_menu(&mut harness, "File");
    assert!(harness.get_by_label("Save").accesskit_node().is_disabled());
    let mut again = harness_picking(desktop(), Some(saved.file));
    open_menu(&mut again, "File");
    again.get_by_label("Open…").click();
    again.run();
    again.state_mut().select(Some(sample_door()));
    again.run();
    again.get_by_label("Hinges: end side");
    // In a browser: kept when saved, opened again from the list in another session.
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    correct_the_sample(&mut harness);
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert!(corrected(&disk.kept("Sample house")));
    let mut again = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut again, "File");
    again.get_by_label("In this browser").click();
    again.run();
    // The project kept, listed in File's In this browser.
    again
        .query_all_by_label("Sample house")
        .last()
        .unwrap()
        .click();
    again.run();
    again.state_mut().select(Some(sample_door()));
    again.run();
    again.get_by_label("Hinges: end side");
}

#[test]
fn save_writes_where_the_bundle_was_read_and_never_over_an_lh3d_file() {
    let disk = Disk::default();
    let bundle = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: h3d_core::sample::bundle().write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(bundle), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let saved = disk.last_saved();
    assert_eq!(
        saved.place,
        Place::path(std::path::Path::new("/picked/house.h3d"))
    );
    assert!(
        !saved.asked,
        "written again where it was read, without a dialog"
    );
    // An LH3D project, edited: Save asks where the first time, never writing over the `.lhzd`; then writes there.
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), Some(fixture_lhzd()), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    let door = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .find_map(|item| {
            matches!(item.primitive, Primitive::Arc { .. })
                .then_some(item.element)
                .flatten()
        })
        .expect("a door on the fixture's ground floor");
    harness.state_mut().select(Some(door));
    harness.run();
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let first = disk.last_saved();
    assert!(first.asked);
    assert_eq!(
        first.place,
        Place::path(std::path::Path::new("/chosen/house.h3d"))
    );
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let again = disk.last_saved();
    assert!(!again.asked);
    assert_eq!(again.place, first.place);
}

#[test]
fn an_imported_project_saves_as_a_bundle() {
    // In a browser with autosave on: kept at once, under a name no project kept has.
    let disk = Disk::browser();
    for _ in 0..2 {
        let mut harness = harness_on(Capabilities::default(), Some(fixture_lhzd()), disk.clone());
        autosave(&mut harness);
        open_menu(&mut harness, "File");
        harness.get_by_label("Open…").click();
        harness.run();
    }
    assert_eq!(disk.names(), ["house", "house (2)"]);
    let bundle = disk.kept("house");
    assert!(bundle.project.levels().any(|level| !level.walls.is_empty()));
    // On the desktop: Save as writes a bundle; Save has nothing to write over.
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), Some(fixture_lhzd()), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "File");
    assert!(harness.get_by_label("Save").accesskit_node().is_disabled());
    open_menu(&mut harness, "File");
    harness.get_by_label("Save as…").click();
    harness.run();
    let saved = disk.last_saved();
    assert_eq!(saved.file.name, "house.h3d");
    assert_eq!(
        h3d_core::Bundle::read(&saved.file.bytes).unwrap().project,
        bundle.project
    );
}

#[test]
fn opening_another_file_asks_before_losing_changes() {
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
    harness.get_by_label("Cancel").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: end side");
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness
        .get_by_label("Open the other project without saving")
        .click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
    // Saved first, then opened.
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save first").click();
    harness.run();
    assert_eq!(
        hinges(&h3d_core::Bundle::read(&disk.last_saved().file.bytes).unwrap()),
        h3d_core::model::HingeEnd::End
    );
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
}

#[test]
fn file_new_asks_before_losing_changes() {
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), None, disk.clone());
    let name = |harness: &Harness<'_, App>| harness.state().project().unwrap().name.clone();
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("New").click();
    harness.run();
    harness.get_by_label("Save the changes?");
    harness.get_by_label("Cancel").click();
    harness.run();
    assert_eq!(name(&harness), "Sample house");
    open_menu(&mut harness, "File");
    harness.get_by_label("New").click();
    harness.run();
    harness
        .get_by_label("Begin a new project without saving")
        .click();
    harness.run();
    // The site and one storey, shown, empty.
    let project = harness.state().project().unwrap().clone();
    assert_eq!(project.name, "New project");
    assert_eq!(project.storeys.len(), 1);
    assert_eq!(project.storeys[0].level, h3d_core::model::Level::default());
    assert_eq!(project.site, h3d_core::model::Level::default());
    // Its storey named by its rank from the ground (lot 12e).
    harness.get_by_label("Level: L+0");
    // Nothing changed since: New asks nothing.
    open_menu(&mut harness, "File");
    harness.get_by_label("New").click();
    harness.run();
    assert!(harness.query_by_label("Save the changes?").is_none());
    // Saved first, then begun.
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("New").click();
    harness.run();
    harness.get_by_label("Save first").click();
    harness.run();
    assert_eq!(
        hinges(&h3d_core::Bundle::read(&disk.last_saved().file.bytes).unwrap()),
        h3d_core::model::HingeEnd::End
    );
    assert_eq!(name(&harness), "New project");
}

#[test]
fn closing_with_changes_asks_and_quits_once_saved() {
    use egui::{ViewportCommand, ViewportEvent, ViewportId};
    let closed = |harness: &Harness<'_, App>, command: &ViewportCommand| {
        harness
            .output()
            .viewport_output
            .get(&ViewportId::ROOT)
            .is_some_and(|output| output.commands.contains(command))
    };
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    harness.step();
    assert!(
        closed(&harness, &ViewportCommand::CancelClose),
        "the close held back"
    );
    harness.run();
    harness.get_by_label("Quit without saving");
    harness.get_by_label("Save first").click();
    harness.step();
    harness.step();
    assert!(
        closed(&harness, &ViewportCommand::Close),
        "closed once saved"
    );
    assert_eq!(
        hinges(&h3d_core::Bundle::read(&disk.last_saved().file.bytes).unwrap()),
        h3d_core::model::HingeEnd::End
    );
}

#[test]
fn the_settings_are_kept_between_sessions() {
    let mut first = harness_on(Capabilities::default(), None, Disk::browser());
    open_menu(&mut first, "File");
    first.get_by_label("Settings…").click();
    first.run();
    first.get_by_label("AZERTY (Z Q S D)").click();
    first.run();
    first.get_by_label("Close").click();
    first.run();
    autosave(&mut first);
    let mut storage = MemoryStorage::default();
    eframe::App::save(first.state_mut(), &mut storage);
    // Settings kept before autosave was: read without it, off.
    let mut older = storage.clone();
    // The settings' key, beside the directory of assets' (lot 5k).
    let key = older
        .0
        .keys()
        .find(|key| *key == "home3d settings")
        .unwrap()
        .clone();
    let kept = older.0[&key].clone();
    let without = kept.replace(",autosave:true", "");
    assert_ne!(without, kept, "autosave kept: {kept}");
    older.0.insert(key, without);
    let before = Harness::builder().build_eframe(move |cc| {
        App::with_storage(
            cc,
            Box::new(FakePlatform {
                capabilities: Capabilities::default(),
                picked: None,
                disk: Disk::default(),
                languages: Vec::new(),
            }),
            Some(&older),
        )
    });
    assert_eq!(
        before.state().settings().keyboard,
        h3d_app::settings::Keyboard::Azerty
    );
    assert!(!before.state().settings().autosave);
    // The next session starts with them, as eframe hands its storage to the app it builds.
    let next = Harness::builder().build_eframe(move |cc| {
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
    });
    assert_eq!(
        next.state().settings().keyboard,
        h3d_app::settings::Keyboard::Azerty
    );
    assert!(next.state().settings().autosave);
    let fresh = harness(Capabilities::default());
    assert_eq!(
        fresh.state().settings().keyboard,
        h3d_app::settings::Keyboard::Qwerty
    );
}
