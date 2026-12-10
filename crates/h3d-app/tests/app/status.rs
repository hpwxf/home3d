//! The status bar.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::{Disk, desktop, ground_wall, harness, harness_on, open_menu, select_room, tap_model};

#[test]
fn the_status_bar_says_what_the_tool_does() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label_contains("Open a project");
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label_contains("Edit mode to change it");
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness.get_by_label_contains("select a wall or a room to Split it");
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    harness.get_by_label_contains("Split and Merge with… act on the wall selected");
    harness.get_by_label("Split").click();
    harness.run();
    harness.get_by_label_contains("Split: tap the selected wall where to cut it");
    harness.key_press(egui::Key::Escape);
    harness.run();
    // A room selected: what Split and Merge with… would do with it.
    select_room(&mut harness, "Living room");
    harness.get_by_label_contains("Split and Merge with… act on the room");
    harness.get_by_label("Split").click();
    harness.run();
    harness.get_by_label_contains("Split: tap the room's edge where the cut begins");
    tap_model(&mut harness, [0.2, 4.0]);
    harness.get_by_label_contains("inside the room to bend the cut");
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    harness.get_by_label_contains("Merge with…: tap a room touching");
    // The Wall tool, before and during a chain; nothing selected, the selection's title no tool's name.
    harness.state_mut().select(None);
    harness.run();
    harness.get_by_label("Wall").click();
    harness.run();
    harness.get_by_label_contains("Wall: tap where the wall starts");
    tap_model(&mut harness, [1.0, 2.0]);
    harness.get_by_label_contains("Wall: tap where it ends");
    harness.get_by_label("Door").click();
    harness.run();
    harness.get_by_label_contains("Door: tap a wall to place a door there");
    harness.get_by_label("Room").click();
    harness.run();
    harness.get_by_label_contains("Room: tap in a space walls enclose");
    harness.get_by_label("Slab opening").click();
    harness.run();
    harness.get_by_label_contains("Slab opening: tap its corners");
    tap_model(&mut harness, [1.0, 1.0]);
    harness.get_by_label_contains("Slab opening: tap the next corner");
    harness.key_press(egui::Key::Escape);
    harness.run();
    for (tool, says) in [
        (
            "Window",
            "Window: tap a wall, or a roof's slope, to place a window there",
        ),
        ("Opening", "Opening: tap a wall to place an opening there"),
        (
            "Slab",
            "Slab: tap inside the walls to lay the storey's floor slab",
        ),
    ] {
        harness.get_by_label(tool).click();
        harness.run();
        harness.get_by_label_contains(says);
    }
}

/// Whether the widget labelled `label` lies in the status bar, along the window's bottom.
fn in_the_status_bar(harness: &Harness<'_, App>, label: &str) -> bool {
    let bottom = harness.ctx.content_rect().bottom();
    harness.get_by_label_contains(label).rect().top() > bottom - 30.0
}

#[test]
fn the_status_bar_carries_the_news() {
    // A report: the cleanup's, before what the tool does, until the next edit.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[0].level.walls[0].end.x += 0.01;
    let file = PickedFile {
        name: "jittered.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls").click();
    harness.run();
    assert!(in_the_status_bar(&harness, "Cleaned up: 1 wall end joined"));
    assert!(in_the_status_bar(&harness, "Edit mode to change it"));
    let news = harness.get_by_label_contains("Cleaned up").rect();
    let hint = harness
        .get_by_label_contains("Edit mode to change it")
        .rect();
    assert!(news.right() <= hint.left(), "{news:?} {hint:?}");
    // Narrow, the news is cut short; tapped, it shows whole in a window of its own.
    harness.set_size(egui::vec2(480.0, 800.0));
    harness.run();
    let news = harness.get_by_label_contains("Cleaned up").rect();
    assert!(news.right() < 480.0 * 0.6 + 16.0, "{news:?}");
    harness.get_by_label_contains("Cleaned up").click();
    harness.run();
    harness.get_by_label("Message");
    assert_eq!(harness.query_all_by_label_contains("Cleaned up").count(), 2);
    harness.set_size(egui::vec2(1280.0, 800.0));
    harness.run();
    // Gone with the next edit, its window too.
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(harness.query_by_label_contains("Cleaned up").is_none());
    assert!(harness.query_by_label("Message").is_none());
    harness.get_by_label("Redo").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls").click();
    harness.run();
    assert!(in_the_status_bar(&harness, "The walls are clean already"));
    // A refusal: why, there too; choosing another tool forgets it.
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.0, 3.0]);
    assert!(in_the_status_bar(&harness, "not on the selected wall"));
    harness.get_by_label("Door").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("not on the selected wall")
            .is_none()
    );
    // Another project opened: the news of this one goes.
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls").click();
    harness.run();
    harness.get_by_label("The walls are clean already");
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label_contains("without saving").click();
    harness.run();
    assert!(
        harness
            .query_by_label("The walls are clean already")
            .is_none()
    );
}
