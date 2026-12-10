//! Annotations (lot 9q): free measurements made by the Measure tool, a room's name typed, free texts placed and
//! edited.

use eframe::egui;
use egui_kittest::kittest::Queryable as _;
use glam::DVec2;
use h3d_core::plan::{Family, Primitive};

use crate::{drag_in_plan, editing_the_sample, ground_level, select_room, tap_model, type_into};

/// Whether `a` and `b` lie within `tolerance` metres of each other in plan.
fn near(a: DVec2, b: [f64; 2], tolerance: f64) -> bool {
    a.distance(DVec2::from(b)) <= tolerance
}

#[test]
fn the_measurement_tool_places_one() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Measure");
    harness.run();
    let before = ground_level(&harness).measurements.len();
    // Two taps inside the living room give its ends; nothing is put until the third gives its offset.
    tap_model(&mut harness, [1.5, 2.0]);
    tap_model(&mut harness, [4.0, 2.0]);
    assert_eq!(ground_level(&harness).measurements.len(), before);
    tap_model(&mut harness, [2.5, 3.0]);
    let level = ground_level(&harness);
    assert_eq!(level.measurements.len(), before + 1);
    let made = level.measurements.last().unwrap().clone();
    assert!(near(made.start.truncate(), [1.5, 2.0], 0.02), "{made:?}");
    assert!(near(made.end.truncate(), [4.0, 2.0], 0.02), "{made:?}");
    assert!((made.offset.in_metres() - 1.0).abs() < 0.02, "{made:?}");
    assert_eq!(made.bindings, [None, None], "free");
    assert_eq!(harness.state().selected(), Some(made.id));
    // Drawn with its value, its own.
    let values: Vec<String> = harness
        .state_mut()
        .plan()
        .unwrap()
        .on(Family::Dimensions)
        .filter(|item| item.element == Some(made.id))
        .filter_map(|item| match &item.primitive {
            Primitive::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(values, ["2.50"]);
    // One edit, undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness).measurements.len(), before);
    // Its offset typed instead of a third tap.
    tap_model(&mut harness, [1.5, 5.0]);
    tap_model(&mut harness, [4.0, 5.0]);
    type_into(&mut harness, "Next offset (m)", "-0.6");
    let made = ground_level(&harness).measurements.last().unwrap().clone();
    assert_eq!(ground_level(&harness).measurements.len(), before + 1);
    assert!((made.offset.in_metres() + 0.6).abs() < 1e-9, "{made:?}");
    assert!(near(made.end.truncate(), [4.0, 5.0], 0.02), "{made:?}");
    // Selected, its offset typed in its own field, then deleted.
    type_into(&mut harness, "Offset (m)", "0.4");
    let changed = ground_level(&harness).measurements.last().unwrap().clone();
    assert!((changed.offset.in_metres() - 0.4).abs() < 1e-9);
    assert_eq!(changed.start, made.start);
    // With Select, its line dragged follows the pointer, its ends staying.
    harness.get_by_label("Select").click();
    harness.run();
    drag_in_plan(&mut harness, [2.75, 5.4], [2.75, 6.1]);
    let dragged = ground_level(&harness).measurements.last().unwrap().clone();
    assert!(
        (dragged.offset.in_metres() - 1.1).abs() < 0.02,
        "{dragged:?}"
    );
    assert_eq!((dragged.start, dragged.end), (made.start, made.end));
    assert_eq!(harness.state().selected(), Some(made.id));
    harness.get_by_label("Delete").click();
    harness.run();
    assert_eq!(ground_level(&harness).measurements.len(), before);
}

#[test]
fn a_room_s_name_typed_is_drawn_in_plan() {
    let mut harness = editing_the_sample();
    select_room(&mut harness, "Kitchen");
    let kitchen = harness.state().selected().unwrap();
    type_into(&mut harness, "Room name", "Pantry");
    let room = |harness: &egui_kittest::Harness<'static, h3d_app::App>| {
        ground_level(harness)
            .rooms
            .into_iter()
            .find(|room| room.id == kitchen)
            .unwrap()
    };
    assert_eq!(room(&harness).name, "Pantry");
    // The plan draws it over the room's area, as its label's first line.
    let label = |harness: &mut egui_kittest::Harness<'static, h3d_app::App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .on(Family::Rooms)
            .filter(|item| item.element == Some(kitchen))
            .find_map(|item| match &item.primitive {
                Primitive::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .unwrap()
    };
    assert!(
        label(&mut harness).starts_with("Pantry\n"),
        "{}",
        label(&mut harness)
    );
    // One edit, undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(room(&harness).name, "Kitchen");
    // Emptied, the room is labelled by its area alone.
    harness.get_by_label("Room name").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.key_press(egui::Key::Backspace);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(room(&harness).name, "");
    assert!(
        label(&mut harness).ends_with("m²"),
        "{}",
        label(&mut harness)
    );
    assert!(!label(&mut harness).contains('\n'));
}

#[test]
fn a_text_is_placed_and_edited() {
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Text");
    harness.run();
    tap_model(&mut harness, [2.0, 4.0]);
    let texts = ground_level(&harness).texts;
    assert_eq!(texts.len(), 1);
    let text = texts[0].clone();
    assert!(near(text.position, [2.0, 4.0], 0.02), "{text:?}");
    assert_ne!(text.content.trim(), "");
    assert_eq!(
        harness.state().selected(),
        Some(text.id),
        "selected, to edit"
    );
    // The side panel edits what it says, its size and its angle, each an edit.
    type_into(&mut harness, "Content", "  Boiler ");
    type_into(&mut harness, "Size (m)", "0.5");
    type_into(&mut harness, "Angle (°)", "90");
    let edited = ground_level(&harness).texts[0].clone();
    assert_eq!(edited.content, "Boiler");
    assert!((edited.size.in_metres() - 0.5).abs() < 1e-9);
    assert!((edited.rotation.in_degrees() - 90.0).abs() < 1e-9);
    assert_eq!(edited.position, text.position);
    // Drawn in the plan as typed.
    let drawn: Vec<String> = harness
        .state_mut()
        .plan()
        .unwrap()
        .on(Family::Texts)
        .filter_map(|item| match &item.primitive {
            Primitive::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(drawn, ["Boiler"]);
    // One Undo takes back the angle alone.
    harness.get_by_label("Undo").click();
    harness.run();
    let undone = ground_level(&harness).texts[0].clone();
    assert!(undone.rotation.in_degrees().abs() < 1e-9);
    assert!((undone.size.in_metres() - 0.5).abs() < 1e-9);
    assert_eq!(undone.content, "Boiler");
    // Emptied, the text is refused by the core, which says why; it keeps what it said.
    harness.get_by_label("Content").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.key_press(egui::Key::Backspace);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(ground_level(&harness).texts[0].content, "Boiler");
    harness.get_by_label_contains("a text needs something to say");
    // With Select, a tap on its letters selects it, a drag moves it.
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(None);
    harness.run();
    tap_model(&mut harness, [2.0, 4.0]);
    assert_eq!(harness.state().selected(), Some(text.id));
    drag_in_plan(&mut harness, [2.0, 4.0], [3.0, 4.5]);
    let moved = ground_level(&harness).texts[0].clone();
    assert!(near(moved.position, [3.0, 4.5], 0.02), "{moved:?}");
    // Deleted, as any element.
    harness.get_by_label("Delete").click();
    harness.run();
    assert_eq!(ground_level(&harness).texts, Vec::new());
}

#[test]
fn a_measurement_s_line_follows_a_drag_by_as_much_and_elsewhere_the_drag_pans() {
    // Lot 9q's review: the sample's measurement along the south wall, its line 0.8 m out, its extension lines running
    // from the wall's corners. A drag starting a few centimetres off its line moves the line by the drag, not onto the
    // pointer; a drag on an extension line, by the wall's corner, pans.
    let mut harness = editing_the_sample();
    let id = ground_level(&harness).measurements[0].id;
    let offset = |harness: &egui_kittest::Harness<'static, h3d_app::App>| {
        ground_level(harness).measurements[0].offset.in_metres()
    };
    drag_in_plan(&mut harness, [0.02, -0.1], [0.02, -0.15]);
    assert!(
        (offset(&harness) + 0.8).abs() < 1e-9,
        "{}",
        offset(&harness)
    );
    drag_in_plan(&mut harness, [4.5, -0.77], [4.5, -0.97]);
    assert!(
        (offset(&harness) + 1.0).abs() < 0.01,
        "{}",
        offset(&harness)
    );
    assert_eq!(harness.state().selected(), Some(id));
    let bound = ground_level(&harness).measurements[0].bindings;
    assert!(bound.iter().all(Option::is_some), "its ends stay bound");
}

#[test]
fn a_measurement_s_end_follows_a_drag_and_is_freed() {
    // The user's check of 2b: a measurement's points could not be moved once made. Selected, its ends are handles.
    let mut harness = editing_the_sample();
    let measurement = ground_level(&harness).measurements[0].clone();
    harness.state_mut().select(Some(measurement.id));
    harness.run();
    drag_in_plan(&mut harness, [9.0, 0.0], [6.0, 0.0]);
    let moved = ground_level(&harness).measurements[0].clone();
    assert!(
        (moved.end.x - 6.0).abs() < 0.05 && moved.end.y.abs() <= 0.15,
        "{moved:?}"
    );
    assert_eq!(moved.start, measurement.start, "the other end stays");
    assert_eq!(moved.offset, measurement.offset);
    assert_eq!(moved.bindings[0], measurement.bindings[0]);
    assert_eq!(moved.bindings[1], None, "no longer the wall's corner: free");
    assert_eq!(harness.state().selected(), Some(measurement.id));
    // One edit, undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness).measurements[0], measurement);
}
