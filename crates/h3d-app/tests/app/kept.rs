//! The projects a browser keeps: autosave, the Manage window.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;

use crate::{
    Disk, NOW, autosave, fixture_lhzd, harness_on, hinges, open_menu, sample_door,
    sample_door_selected, type_into,
};

/// The label telling where the project is kept or saved, among the project panel's.
fn status(harness: &Harness<'_, App>) -> String {
    [
        "Saved in this browser",
        "Saving in this browser",
        "Not saved in this browser",
        "Changes not saved",
    ]
    .iter()
    .find_map(|start| {
        harness.query_by_label_contains(start).and_then(|node| {
            node.accesskit_node()
                .label()
                .or(node.accesskit_node().value())
        })
    })
    .unwrap_or_default()
}

#[test]
fn an_edit_is_saved_by_itself_where_files_are_the_browser_s_with_autosave_on() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    // The sample is not kept until it is edited.
    assert_eq!(disk.names(), Vec::<String>::new());
    harness.get_by_label("Saved in this browser once edited");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Saved in this browser as Sample house");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    // And each edit after: the undo too.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::Start
    );
}

#[test]
fn a_late_answer_keeps_each_project_under_its_own_name() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), Some(fixture_lhzd()), disk.clone());
    autosave(&mut harness);
    disk.store().hold();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // The sample opened before the import's answer comes; then edited, its own keeping asked.
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    // A later edit keeps the sample under its own name, never over the house.
    harness.get_by_label("Flip side").click();
    harness.run();
    assert!(
        disk.kept("house")
            .project
            .levels()
            .any(|level| !level.walls.is_empty())
    );
    let sample = disk.kept("Sample house");
    assert_eq!(hinges(&sample), h3d_core::model::HingeEnd::End);
    assert_eq!(
        sample.project.storeys[0].level.openings[0]
            .filling
            .leaf
            .opens,
        h3d_core::model::WallFace::Right
    );
}

#[test]
fn edits_during_the_first_keeping_are_kept_once_it_answers() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    disk.store().hold();
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Flip side").click();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    let opens = disk.kept("Sample house").project.storeys[0].level.openings[0]
        .filling
        .leaf
        .opens;
    assert_eq!(opens, h3d_core::model::WallFace::Right);
}

#[test]
fn kept_is_said_only_once_every_edit_is() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().hold();
    harness.get_by_label("Flip side").click();
    harness.run();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().release_one();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
}

#[test]
fn a_failed_keeping_is_said_and_tried_again() {
    let disk = Disk::browser();
    disk.store().fail(Some("QuotaExceededError"));
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Not saved in this browser");
    harness.get_by_label_contains("QuotaExceededError");
    // Not kept: opening another project asks first, offering an export.
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
    harness.get_by_label("Export first");
    harness.get_by_label("Cancel").click();
    harness.run();
    // The storage back: Save again keeps it, under its name.
    disk.store().fail(None);
    harness.get_by_label("Save again").click();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    // Failing after a first keeping: the next edit tries again, under the same name.
    disk.store().fail(Some("QuotaExceededError"));
    harness.get_by_label("Flip side").click();
    harness.run();
    assert_eq!(status(&harness), "Not saved in this browser");
    disk.store().fail(None);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert_eq!(disk.names(), ["Sample house"]);
}

/// The checkbox labelled `name`: a project's in the Manage window, its name also the side panel's heading.
fn checkbox<'h>(harness: &'h Harness<'_, App>, name: &'h str) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label(name)
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::CheckBox)
        .unwrap()
}

/// Opens File's In this browser > Manage….
fn manage(harness: &mut Harness<'_, App>) {
    open_menu(harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness.get_by_label("Manage…").click();
    harness.run();
}

#[test]
fn a_browser_keeps_a_project_only_when_saved_or_with_autosave_on() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    assert!(!harness.state().settings().autosave, "off by default");
    sample_door_selected(&mut harness);
    harness.get_by_label("Not saved in this browser yet");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    // Not kept by the edit: its changes would be lost, the page's close or reload asked about too.
    assert_eq!(disk.names(), Vec::<String>::new());
    assert_eq!(status(&harness), "Changes not saved");
    assert!(*disk.guarded.lock().unwrap());
    // Saved: kept, with the date and time.
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert!(!*disk.guarded.lock().unwrap());
    harness.get_by_label("Last saved 2026-12-09 14:45");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    // The next edit stays unsaved, and is asked about before another project opens.
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Changes not saved");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
    harness.get_by_label("Export first");
    harness.get_by_label("Cancel").click();
    harness.run();
    // Autosave turned on keeps the changes waiting at once, then every edit.
    autosave(&mut harness);
    assert!(harness.state().settings().autosave);
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::Start
    );
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
}

#[test]
fn an_edit_made_while_a_save_is_under_way_stays_unsaved() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().hold();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    harness.get_by_label("Flip side").click();
    harness.run();
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Changes not saved");
}

#[test]
fn save_first_keeps_in_the_browser_then_opens_the_other_project() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save first").click();
    harness.run();
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    assert!(harness.query_by_label("Save the changes?").is_none());
    // The other project open: the sample afresh, not kept yet.
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
    harness.get_by_label("Not saved in this browser yet");
}

#[test]
fn the_projects_kept_show_when_they_were_saved() {
    let disk = Disk::browser();
    disk.put("Attic", Some(NOW));
    disk.put("Before dates", None);
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness.get_by_label("Attic");
    harness.get_by_label("2026-12-09 14:45");
    harness.get_by_label("Before dates");
    assert_eq!(harness.query_all_by_label("2026-12-09 14:45").count(), 1);
    // Managed: the one kept before dates says so.
    manage(&mut harness);
    harness.get_by_label("date unknown");
    // Opened, a project kept is named as it is kept, whatever its model said.
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness
        .get_all_by_label("Attic")
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    harness.run();
    assert_eq!(harness.state().project().unwrap().name, "Attic");
}

#[test]
fn several_projects_kept_are_removed_at_once_once_confirmed() {
    let disk = Disk::browser();
    for name in ["Attic", "Barn", "Cellar"] {
        disk.put(name, Some(NOW));
    }
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    manage(&mut harness);
    harness.get_by_label("Attic").click();
    harness.run();
    harness.get_by_label("Cellar").click();
    harness.run();
    harness.get_by_label("Delete the selected…").click();
    harness.run();
    harness.get_by_label("Delete 2 projects?");
    harness.get_by_label("Cancel").click();
    harness.run();
    assert_eq!(disk.names(), ["Attic", "Barn", "Cellar"]);
    harness.get_by_label("Delete the selected…").click();
    harness.run();
    harness.get_by_label("Delete projects").click();
    harness.run();
    assert_eq!(disk.names(), ["Barn"]);
    // Nothing chosen any more: nothing to delete.
    assert!(
        harness
            .get_by_label("Delete the selected…")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_project_kept_is_renamed_never_onto_a_name_taken() {
    let disk = Disk::browser();
    for name in ["Attic", "Barn"] {
        disk.put(name, Some(NOW));
    }
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    manage(&mut harness);
    harness.get_all_by_label("Rename…").next().unwrap().click();
    harness.run();
    // Enter renames, as the Rename button does.
    type_into(&mut harness, "New name", "Barn");
    harness.get_by_label_contains("already taken");
    assert_eq!(disk.names(), ["Attic", "Barn"]);
    // The Rename button, as Enter does.
    harness.get_by_label("New name").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("New name").type_text("Loft");
    harness.run();
    harness.get_by_label("Rename").click();
    harness.run();
    assert_eq!(disk.names(), ["Barn", "Loft"]);
}

#[test]
fn the_project_open_follows_its_new_name_or_its_removal() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    manage(&mut harness);
    harness.get_by_label("Rename…").click();
    harness.run();
    // Enter renames, as the Rename button does.
    type_into(&mut harness, "New name", "Our house");
    assert_eq!(status(&harness), "Saved in this browser as Our house");
    // The project's own name too: its heading, its export.
    assert_eq!(harness.state().project().unwrap().name, "Our house");
    open_menu(&mut harness, "File");
    harness.get_by_label("Export…").click();
    harness.run();
    assert_eq!(disk.last_saved().file.name, "Our house.h3d");
    // Saved again: under its new name, the old one gone.
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(disk.names(), ["Our house"]);
    // Opened again in another session, under its new name.
    let mut again = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut again, "File");
    again.get_by_label("In this browser").click();
    again.run();
    again
        .get_all_by_label("Our house")
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    again.run();
    assert_eq!(again.state().project().unwrap().name, "Our house");
    // Removed while open: its changes are no longer anywhere, and asked about before it closes.
    manage(&mut harness);
    checkbox(&harness, "Our house").click();
    harness.run();
    harness.get_by_label("Delete the selected…").click();
    harness.run();
    harness.get_by_label("Delete project").click();
    harness.run();
    assert_eq!(disk.names(), Vec::<String>::new());
    assert_eq!(status(&harness), "Changes not saved");
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
}

#[test]
fn the_project_open_cannot_be_deleted_while_it_is_being_saved() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    disk.store().hold();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    manage(&mut harness);
    // Being saved: neither chosen nor renamed, nor taken by Select all.
    assert!(
        checkbox(&harness, "Sample house")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .get_by_label("Rename…")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Select all").click();
    harness.run();
    assert!(
        harness
            .get_by_label("Delete the selected…")
            .accesskit_node()
            .is_disabled()
    );
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert!(
        !checkbox(&harness, "Sample house")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn saves_asked_during_a_renaming_go_under_the_new_name() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    autosave(&mut harness);
    disk.store().hold();
    manage(&mut harness);
    harness.get_by_label("Rename…").click();
    harness.run();
    type_into(&mut harness, "New name", "Our house");
    // The renaming under way: the row waits for it.
    assert!(
        harness
            .get_by_label("Rename")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Our house");
    assert_eq!(disk.names(), ["Our house"]);
    assert_eq!(
        hinges(&disk.kept("Our house")),
        h3d_core::model::HingeEnd::End
    );
}

#[test]
fn a_name_taken_meanwhile_is_refused_by_the_store() {
    let disk = Disk::browser();
    disk.put("Attic", Some(NOW));
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    // Another tab keeps a Loft after this one listed the projects.
    disk.put("Loft", Some(NOW));
    manage(&mut harness);
    harness.get_by_label("Rename…").click();
    harness.run();
    type_into(&mut harness, "New name", "Loft");
    assert!(harness.query_all_by_label_contains("Loft is taken").count() > 0);
    assert_eq!(disk.names(), ["Attic", "Loft"]);
}

#[test]
fn a_kept_project_chosen_while_changes_would_be_lost_asks_then_opens_shown() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    // Kept once, then not: its changes would be lost.
    disk.store().fail(Some("QuotaExceededError"));
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    // The kept one, a button of the menu; the project's name is a heading.
    harness
        .get_all_by_label("Sample house")
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    let mut asked = false;
    for _ in 0..12 {
        harness.step();
        let asking = harness.query_by_label("Save the changes?").is_some();
        let opening = harness.query_by_label("Opening Sample house").is_some();
        assert!(!(asking && opening), "one dialog at a time");
        assert!(
            harness.query_by_label("Building the 3D view…").is_none(),
            "nothing built before the answer"
        );
        asked |= asking;
    }
    assert!(asked);
    harness
        .get_by_label("Open the other project without saving")
        .click();
    // The answer opens it, its 3D view built at a step shown.
    let mut building = false;
    for _ in 0..12 {
        harness.step();
        building |= harness.query_by_label("Building the 3D view…").is_some()
            && !harness.state().scene_built();
    }
    assert!(building);
    assert!(harness.state().scene_built());
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: end side");
}

#[test]
fn save_as_keeps_a_copy_under_the_name_typed_the_project_following_it() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    // A change, then Save as…: the name typed, a name taken refused, an empty one too.
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save as…").click();
    harness.run();
    type_into(&mut harness, "Name", "Sample house");
    harness.get_by_label("Sample house is already taken.");
    type_into(&mut harness, "Name", "  ");
    harness.get_by_label("A name cannot be empty.");
    type_into(&mut harness, "Name", " Variant ");
    assert!(harness.query_by_label("Save a copy").is_none(), "closed");
    // The copy kept with the change, the project open following it; the one it was copied from as last saved.
    assert_eq!(disk.names(), ["Sample house", "Variant"]);
    assert_eq!(status(&harness), "Saved in this browser as Variant");
    assert_eq!(harness.state().project().unwrap().name, "Variant");
    assert_eq!(
        hinges(&disk.kept("Variant")),
        h3d_core::model::HingeEnd::Start
    );
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    // The next save goes to the copy.
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(
        hinges(&disk.kept("Variant")),
        h3d_core::model::HingeEnd::End
    );
    assert_eq!(disk.names(), ["Sample house", "Variant"]);
    // Cancelled, nothing kept.
    open_menu(&mut harness, "File");
    harness.get_by_label("Save as…").click();
    harness.run();
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(harness.query_by_label("Save a copy").is_none());
    assert_eq!(disk.names(), ["Sample house", "Variant"]);
}

#[test]
fn save_as_names_only_the_project_it_was_asked_for() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save as…").click();
    harness.run();
    harness.get_by_label("Save a copy");
    // Another project dropped meanwhile opens: the name asked was the sample's, which is no longer open.
    let mut other = h3d_core::sample::bundle();
    "Other".clone_into(&mut other.project.name);
    harness
        .input_mut()
        .dropped_files
        .push(std::sync::Arc::new(crate::projects::Dropped(
            "other.h3d",
            other.write().unwrap(),
        )));
    for _ in 0..4 {
        harness.run();
    }
    assert_eq!(harness.state().project().unwrap().name, "Other");
    assert!(harness.query_by_label("Save a copy").is_none(), "closed");
    assert_eq!(disk.names(), Vec::<String>::new());
}

#[test]
fn save_as_waits_while_a_save_is_under_way() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().hold();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    // The answer about the first name could come after the copy's: Save as… greyed until it does.
    open_menu(&mut harness, "File");
    assert!(
        harness
            .get_by_label("Save as…")
            .accesskit_node()
            .is_disabled()
    );
    disk.store().release();
    harness.run();
    open_menu(&mut harness, "File");
    assert!(
        !harness
            .get_by_label("Save as…")
            .accesskit_node()
            .is_disabled()
    );
}
