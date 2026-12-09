//! Furniture: dragged, turned, typed, duplicated, stood against a wall.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use h3d_app::App;

use crate::{
    close_menus, drag_in_plan, furnished, ground_level, ground_object, open_menu, table, type_into,
};

#[test]
fn an_object_dragged_keeps_its_height() {
    let mut harness = furnished();
    drag_in_plan(&mut harness, [3.0, 3.0], [4.0, 3.5]);
    let moved = ground_object(&harness, table().id);
    assert!(
        moved
            .position
            .truncate()
            .distance(glam::DVec2::new(4.0, 3.5))
            < 0.03,
        "{moved:?}"
    );
    assert_eq!(moved.position.z, 0.4);
    assert_eq!(harness.state().selected(), Some(table().id));
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_object(&harness, table().id), table());
    // Selected and zoomed out, the turning handle's reach covering its front: a drag on it still moves it.
    harness.state_mut().select(Some(table().id));
    harness.run();
    let scale = |harness: &Harness<'static, App>| {
        harness.state().plan_to_screen([1.0, 0.0]).unwrap().x
            - harness.state().plan_to_screen([0.0, 0.0]).unwrap().x
    };
    for _ in 0..20 {
        if 8.0 / scale(&harness) >= 0.45 {
            break;
        }
        let over = harness.state().plan_to_screen([3.0, 3.0]).unwrap();
        harness.hover_at(over);
        harness.run();
        harness.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -200.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
    }
    assert!(
        8.0 / scale(&harness) >= 0.45,
        "zoomed out enough: {}",
        scale(&harness)
    );
    drag_in_plan(&mut harness, [3.0, 3.4], [4.0, 3.9]);
    let moved = ground_object(&harness, table().id);
    assert_eq!(moved.rotation, table().rotation);
    assert!(
        moved
            .position
            .truncate()
            .distance(glam::DVec2::new(4.0, 3.5))
            < 0.1,
        "{moved:?}"
    );
    // The Objects layer off: no handle drawn, the status bar promising none.
    harness.get_by_label_contains("drag the object's handle to turn it");
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Objects").click();
    harness.run();
    close_menus(&mut harness);
    assert!(
        harness
            .query_by_label_contains("drag the object's handle")
            .is_none()
    );
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Objects").click();
    harness.run();
    close_menus(&mut harness);
    harness.state_mut().select(Some(table().id));
    harness.run();
    // Deleted, as any element.
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert_eq!(ground_level(&harness).objects, Vec::new());
}

#[test]
fn an_object_turned_by_its_handle_snaps_to_fifteen_degrees() {
    let mut harness = furnished();
    harness.state_mut().select(Some(table().id));
    harness.run();
    harness.get_by_label_contains("drag the object's handle to turn it");
    // The handle stands ahead of the table, 0.4 m past its front edge (y = 3.45): at (3, 3.85). Turned 37°
    // counter-clockwise about the table's middle, it snaps to 30°.
    let turned = 37f64.to_radians();
    let to = glam::DVec2::new(3.0, 3.0) + 1.2 * glam::DVec2::new(-turned.sin(), turned.cos());
    drag_in_plan(&mut harness, [3.0, 3.85], to.into());
    let object = ground_object(&harness, table().id);
    assert!(
        (object.rotation.in_radians() - 30f64.to_radians()).abs() < 1e-9,
        "{object:?}"
    );
    assert_eq!(object.position, table().position, "turned about its middle");
    // One edit, undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_object(&harness, table().id), table());
}

#[test]
fn an_object_s_angle_and_height_are_typed() {
    let mut harness = furnished();
    harness.state_mut().select(Some(table().id));
    harness.run();
    type_into(&mut harness, "Angle (°)", "100");
    type_into(&mut harness, "Height above the floor (m)", "0.75");
    let object = ground_object(&harness, table().id);
    assert!((object.rotation.in_radians() - 100f64.to_radians()).abs() < 1e-9);
    assert!((object.position.z - 0.75).abs() < 1e-9);
    assert_eq!(object.position.truncate(), table().position.truncate());
}

#[test]
fn a_duplicated_object_keeps_its_mesh() {
    let mut harness = furnished();
    harness.state_mut().select(Some(table().id));
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Duplicate the selection").click();
    harness.run();
    let objects = ground_level(&harness).objects;
    assert_eq!(objects.len(), 2);
    let copy = objects.iter().find(|o| o.id != table().id).unwrap();
    assert_eq!(
        (&copy.asset, copy.size, copy.rotation, &copy.name),
        (
            &table().asset,
            table().size,
            table().rotation,
            &table().name
        )
    );
    // Beside it, along its width, 10 cm apart, at its height.
    assert!(
        (copy.position - glam::DVec3::new(4.7, 3.0, 0.4)).length() < 1e-9,
        "{copy:?}"
    );
    assert_eq!(harness.state().selected(), Some(copy.id));
}

#[test]
fn an_object_pushed_against_a_wall_stands_on_its_face() {
    // The west wall's inner face at x = 0.125: the table dragged to 5 cm from it stands on it, its middle at
    // 0.125 + 0.8.
    let mut harness = furnished();
    drag_in_plan(&mut harness, [3.0, 3.0], [0.975, 3.0]);
    let object = ground_object(&harness, table().id);
    assert!((object.position.x - 0.925).abs() < 1e-9, "{object:?}");
    assert_eq!(object.position.z, 0.4);
}
