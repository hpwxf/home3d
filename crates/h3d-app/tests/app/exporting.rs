//! File > Export drawing… (journal/D-014, lot 6f): a sheet of the level shown, a section placed in the plan
//! or an elevation, previewed, written as SVG everywhere and as PDF where the platform writes one.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, Format};

use super::{Disk, harness_on, open_menu, sample_door_selected, tap_model};

/// The sample open on its ground floor, on a platform of `capabilities`, the export window open.
fn exporting(capabilities: Capabilities, disk: &Disk) -> Harness<'static, App> {
    let mut harness = harness_on(capabilities, None, disk.clone());
    crate::open_sample(&mut harness);
    open_menu(&mut harness, "File");
    harness.get_by_label("Export drawing…").click();
    harness.run();
    harness
}

fn click(harness: &mut Harness<'static, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// A file name's extension, as written.
fn extension(name: &str) -> Option<&str> {
    std::path::Path::new(name).extension()?.to_str()
}

fn desktop_with_pdf() -> Capabilities {
    Capabilities {
        file_system: true,
        pdf: true,
        ..Capabilities::default()
    }
}

#[test]
fn export_drawing_saves_a_pdf_of_the_level_shown() {
    let disk = Disk::default();
    let mut harness = exporting(desktop_with_pdf(), &disk);
    click(&mut harness, "PDF");
    click(&mut harness, "Export the drawing…");
    assert_eq!(disk.exported.lock().unwrap().last(), Some(&Format::Pdf));
    let saved = disk.last_saved();
    assert_eq!(
        extension(&saved.file.name),
        Some("pdf"),
        "{}",
        saved.file.name
    );
    assert!(saved.file.bytes.starts_with(b"%PDF-"));
    // Said, and the project not taken for saved.
    assert!(harness.query_by_label_contains("Exported").is_some());
}

#[test]
fn a_platform_without_pdf_offers_svg_only() {
    let disk = Disk::default();
    let mut harness = exporting(Capabilities::default(), &disk);
    assert!(harness.query_by_label("PDF").is_none());
    click(&mut harness, "Export the drawing…");
    let saved = disk.last_saved();
    assert_eq!(
        extension(&saved.file.name),
        Some("svg"),
        "{}",
        saved.file.name
    );
    let svg = String::from_utf8(saved.file.bytes).unwrap();
    assert!(
        svg.starts_with("<svg") && svg.contains(">Level: Ground floor<"),
        "{svg}"
    );
}

#[test]
fn a_section_line_placed_in_the_plan_is_offered_for_export() {
    let disk = Disk::default();
    let mut harness = exporting(desktop_with_pdf(), &disk);
    click(&mut harness, "Place a section line");
    // West to east across the house, looking north: from inside its west wall to inside its east one, the plan
    // showing no more of it beside the window.
    tap_model(&mut harness, [0.5, 3.0]);
    tap_model(&mut harness, [8.5, 3.0]);
    assert!(harness.query_by_label("Section A").is_some(), "offered");
    click(&mut harness, "Section A");
    click(&mut harness, "Export the drawing…");
    let svg = String::from_utf8(disk.last_saved().file.bytes).unwrap();
    assert!(
        svg.contains(">Section A<") && svg.contains(">+2.70<"),
        "{svg}"
    );
}

#[test]
fn a_view_too_large_says_so_in_the_export_window() {
    let disk = Disk::default();
    let mut harness = exporting(desktop_with_pdf(), &disk);
    click(&mut harness, "1:20");
    click(&mut harness, "A4");
    assert!(harness.query_by_label_contains("the view needs").is_some());
    // Nothing to write meanwhile.
    assert!(
        harness
            .query_by_label("Export the drawing…")
            .is_none_or(|button| button.accesskit_node().is_disabled())
    );
}

#[test]
fn an_elevation_square_to_the_wall_selected() {
    let disk = Disk::default();
    let mut harness = exporting(desktop_with_pdf(), &disk);
    click(&mut harness, "South elevation");
    click(&mut harness, "Export the drawing…");
    let svg = String::from_utf8(disk.last_saved().file.bytes).unwrap();
    assert!(svg.contains(">South elevation<"), "{svg}");
    // The sample's east wall selected: the elevation square to it, titled by the point it faces.
    super::tap_model(&mut harness, [9.0, 1.0]);
    click(&mut harness, "Elevation square to the wall");
    click(&mut harness, "Export the drawing…");
    let svg = String::from_utf8(disk.last_saved().file.bytes).unwrap();
    assert!(svg.contains(">East elevation<"), "{svg}");
}

#[test]
fn closing_the_export_window_stops_placing() {
    let disk = Disk::default();
    let mut harness = exporting(desktop_with_pdf(), &disk);
    click(&mut harness, "Place a section line");
    click(&mut harness, "Close window");
    // A tap in the plan selects again, the sample's east wall; nothing was placed.
    tap_model(&mut harness, [9.0, 1.0]);
    assert_eq!(harness.state().selection().len(), 1);
    open_menu(&mut harness, "File");
    click(&mut harness, "Export drawing…");
    assert!(harness.query_by_label("Section A").is_none());
}

#[test]
fn an_export_follows_the_edits_and_leaves_the_project_unsaved() {
    let disk = Disk::default();
    let mut harness = exporting(desktop_with_pdf(), &disk);
    click(&mut harness, "Export the drawing…");
    let before = disk.last_saved().file.bytes;
    // The door's hinges flipped, the window closed over the plan meanwhile: the sheet made again when it reopens.
    click(&mut harness, "Close window");
    sample_door_selected(&mut harness);
    click(&mut harness, "Flip hinges");
    open_menu(&mut harness, "File");
    click(&mut harness, "Export drawing…");
    click(&mut harness, "Export the drawing…");
    let after = disk.last_saved().file.bytes;
    assert_ne!(before, after, "the door's symbol flipped on the sheet");
    // Exported, the project still has its changes to save.
    open_menu(&mut harness, "File");
    assert!(!harness.get_by_label("Save").accesskit_node().is_disabled());
}

#[test]
fn the_roof_plan_is_offered_for_export() {
    // Lot 11k: the tops of every level's roofs from above, north shown as a plan's, the file named after it.
    let disk = Disk::default();
    let mut harness = exporting(desktop_with_pdf(), &disk);
    click(&mut harness, "Roof plan");
    click(&mut harness, "Export the drawing…");
    let saved = disk.last_saved();
    assert!(
        saved.file.name.ends_with(" - Roof plan.svg"),
        "{}",
        saved.file.name
    );
    let svg = String::from_utf8(saved.file.bytes).unwrap();
    assert!(
        svg.contains(">Roof plan<")
            && svg.contains(">N<")
            && !svg.contains(">Level:")
            && svg.contains("stroke-width=\"0.18\""),
        "{svg}"
    );
}
