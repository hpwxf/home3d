//! The application driven headless by `egui_kittest`: no GPU, a platform whose capabilities the test chooses
//! (journal/D-002, R3). The 3D view is absent without a GPU; everything else is the real UI.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::io::Write as _;

use eframe::egui;
use eframe::egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, Inbox, PickedFile, Platform};

/// A platform whose capabilities the test chooses, and whose file picker hands over a chosen file.
#[derive(Debug)]
struct FakePlatform {
    capabilities: Capabilities,
    picked: Option<PickedFile>,
}

impl Platform for FakePlatform {
    fn name(&self) -> &'static str {
        "fake"
    }

    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context) {
        if let Some(file) = &self.picked {
            inbox.push(file.clone());
            ctx.request_repaint();
        }
    }

    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
        h3d_app::platform::read_dropped_now(&file, inbox, ctx);
    }
}

fn harness_picking(
    capabilities: Capabilities,
    picked: Option<PickedFile>,
) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size((1280.0, 800.0))
        .build_eframe(move |cc| {
            App::new(
                cc,
                Box::new(FakePlatform {
                    capabilities,
                    picked: picked.clone(),
                }),
            )
        });
    harness.run();
    harness
}

fn harness(capabilities: Capabilities) -> Harness<'static, App> {
    harness_picking(capabilities, None)
}

/// The importer's invented project, as a `.lhzd`.
fn fixture_lhzd() -> PickedFile {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("project.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(include_bytes!("../../h3d-lh3d/tests/fixtures/house.xml"))
        .unwrap();
    PickedFile {
        name: "house.lhzd".to_owned(),
        bytes: zip.finish().unwrap().into_inner(),
    }
}

#[test]
fn the_top_bar_names_the_version_and_the_platform() {
    let harness = harness(Capabilities::default());
    harness.get_by_label("home3d");
    harness.get_by_label(&format!("v{}", h3d_core::version()));
    harness.get_by_label("fake");
}

#[test]
fn without_a_gpu_the_3d_view_says_so() {
    let harness = harness(Capabilities::default());
    harness.get_by_label_contains("needs a GPU");
}

#[test]
fn diagnostics_list_the_platform_capabilities() {
    let mut harness = harness(Capabilities {
        file_system: true,
        external_tools: false,
        multiple_windows: true,
    });
    assert!(
        harness.query_by_label("Files: yes").is_none(),
        "diagnostics start folded"
    );
    harness.get_by_label("Diagnostics").click();
    harness.run();
    harness.get_by_label("Files: yes");
    harness.get_by_label("External tools: no");
    harness.get_by_label("Several windows: yes");
}

#[test]
fn reset_views_is_a_button() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Reset views").click();
    harness.run();
    harness.get_by_label_contains("No project yet");
}

#[test]
fn the_sample_house_is_one_click_away() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
    harness.run();
    // The button, and now the project's name.
    assert_eq!(harness.query_all_by_label("Sample house").count(), 2);
    // The storey selector: the ground floor shown first, then the one clicked.
    let selected = |harness: &Harness<'_, App>, label: &str| {
        harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(selected(&harness, "Ground floor") && !selected(&harness, "Site"));
    harness.get_by_label("First floor").click();
    harness.run();
    assert!(selected(&harness, "First floor") && !selected(&harness, "Ground floor"));
    assert!(harness.query_by_label_contains("No project yet").is_none());
}

#[test]
fn a_live_home_3d_project_opens_with_its_report() {
    let mut harness = harness_picking(Capabilities::default(), Some(fixture_lhzd()));
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("house");
    harness.get_by_label("Ground floor");
    harness.get_by_label("Import report").click();
    harness.run();
    harness.get_by_label("Wall joins: 4 of 4 corners within 1 cm of LH3D's");
}

/// A dropped file whose bytes cannot be read: a file evicted from iCloud, or one the app may not read.
#[derive(Debug)]
struct Unreadable;

impl egui::DroppedFile for Unreadable {
    fn path(&self) -> &std::path::Path {
        std::path::Path::new("house.h3d")
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("permission denied".to_owned())
    }
}

#[test]
fn an_unreadable_file_says_why() {
    let mut harness = harness(Capabilities::default());
    harness
        .input_mut()
        .dropped_files
        .push(std::sync::Arc::new(Unreadable));
    harness.run();
    harness.get_by_label_contains("house.h3d: cannot be read: permission denied");
}

#[test]
fn a_file_that_is_no_project_says_why() {
    let picked = PickedFile {
        name: "notes.txt".to_owned(),
        bytes: b"hello".to_vec(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label_contains("notes.txt: not a project");
}
