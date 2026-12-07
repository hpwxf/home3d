//! The application driven headless by `egui_kittest`: no GPU, a platform whose capabilities the test chooses
//! (journal/D-002, R3). The 3D view is absent without a GPU; everything else is the real UI.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use h3d_app::App;
use h3d_app::platform::{Capabilities, Platform};

#[derive(Debug)]
struct FakePlatform(Capabilities);

impl Platform for FakePlatform {
    fn name(&self) -> &'static str {
        "fake"
    }

    fn capabilities(&self) -> Capabilities {
        self.0
    }
}

fn harness(capabilities: Capabilities) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size((1280.0, 800.0))
        .build_eframe(|cc| App::new(cc, Box::new(FakePlatform(capabilities))));
    harness.run();
    harness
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
    harness.get_by_label("No project yet.");
}
