//! The project's layers (lot 9za, journal/D-new-layers): added, named and chosen in the Storeys window, what is
//! drawn landing on the layer chosen, an element's layer set in the side panel, each layer shown or hidden in plan
//! and in 3D by its eyes.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;
use h3d_core::Id;

use crate::{ground_level, ground_walls, harness, open_menu, tap_model, type_into};

/// The sample open, the Storeys window open, a layer added there and named Electricity: chosen, its identifier.
fn with_electricity() -> (Harness<'static, App>, Id) {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    crate::open_storeys(&mut harness);
    harness.get_by_label("Add a layer").click();
    harness.run();
    type_into(&mut harness, "Layer name", "Electricity");
    let project = harness.state().project().unwrap();
    let names: Vec<&str> = project.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Main", "Electricity"]);
    let id = project.layers[1].id;
    (harness, id)
}

/// The layer the ground floor's element `id` is on.
fn layer_of(harness: &Harness<'static, App>, id: Id) -> Option<Id> {
    let project = harness.state().project().unwrap();
    project.layer_of(&project.storeys[0].level, id)
}

#[test]
fn a_new_element_lands_on_the_layer_chosen() {
    let (mut harness, electricity) = with_electricity();
    harness.get_by_label("Close window").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    crate::choose(&mut harness, "Wall");
    let before = ground_walls(&harness).len();
    for at in [[1.0, 2.0], [3.0, 2.0], [3.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let new = walls[before].id;
    assert_eq!(layer_of(&harness, new), Some(electricity));
    // One edit: undone, the wall goes, and no entry is left.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before);
    assert!(ground_level(&harness).layer_of.is_empty());
}

#[test]
fn a_layer_hidden_leaves_the_plan_and_the_3d_view() {
    let (mut harness, electricity) = with_electricity();
    // The east wall put on Electricity from the side panel, the Storeys window closed: its list names the layers too.
    harness.get_by_label("Close window").click();
    harness.run();
    let east = ground_walls(&harness)[1].id;
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Layer").click();
    harness.run();
    harness.get_by_label("Electricity").click();
    harness.run();
    assert_eq!(layer_of(&harness, east), Some(electricity));
    let drawn = |harness: &mut Harness<'static, App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .items
            .iter()
            .any(|item| item.element == Some(east))
    };
    assert!(drawn(&mut harness));
    let whole = harness.state_mut().triangles_in_3d().unwrap();
    crate::open_storeys(&mut harness);
    // Hidden in plan: not drawn, nor tapped; the 3D view as it was.
    harness.get_by_label("Layer Electricity in plan").click();
    harness.run();
    assert!(!drawn(&mut harness));
    // Nor its share of the walls' merged outline, tied to no element (the review of 9za): nothing east of x = 9.05.
    let east_most = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .filter(|item| item.family == h3d_core::plan::Family::Walls)
        .flat_map(|item| item.primitive.points())
        .map(|point| point.x)
        .fold(f64::MIN, f64::max);
    assert!(east_most < 9.05, "{east_most}");
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(whole));
    // The window closed, out of the plan's way, a tap on the wall takes nothing of it.
    harness.get_by_label("Close window").click();
    harness.run();
    harness.state_mut().select(None);
    harness.run();
    tap_model(&mut harness, [9.0, 3.5]);
    assert_ne!(harness.state().selected(), Some(east));
    crate::open_storeys(&mut harness);
    // Hidden in 3D: fewer triangles; shown again, as many as before.
    harness.get_by_label("Layer Electricity in 3D").click();
    harness.run();
    assert!(harness.state_mut().triangles_in_3d().unwrap() < whole);
    harness.get_by_label("Layer Electricity in 3D").click();
    harness.run();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(whole));
    assert_eq!(
        harness
            .get_by_label("Layer Electricity in plan")
            .accesskit_node()
            .toggled(),
        Some(eframe::egui::accesskit::Toggled::False)
    );
}

#[test]
fn a_layer_is_removed_its_elements_going_to_the_first() {
    let (mut harness, electricity) = with_electricity();
    harness.get_by_label("Close window").click();
    harness.run();
    let east = ground_walls(&harness)[1].id;
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Layer").click();
    harness.run();
    harness.get_by_label("Electricity").click();
    harness.run();
    assert_eq!(layer_of(&harness, east), Some(electricity));
    crate::open_storeys(&mut harness);
    // Electricity chosen, removed: the wall on Main; Main alone left cannot go.
    harness.get_by_label("Remove this layer").click();
    harness.run();
    let main = harness.state().project().unwrap().layers[0].id;
    assert_eq!(layer_of(&harness, east), Some(main));
    assert!(
        harness
            .get_by_label("Remove this layer")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn the_elements_list_orders_the_level_by_layer() {
    // By layer, the level shown's elements under each layer's heading; Electricity's eye hides what it holds there.
    let (mut harness, _) = with_electricity();
    harness.get_by_label("Close window").click();
    harness.run();
    let east = ground_walls(&harness)[1].id;
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Layer").click();
    harness.run();
    harness.get_by_label("Electricity").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    crate::close_menus(&mut harness);
    harness.get_by_label("By layer").click();
    harness.run();
    // The east wall alone found: both headings in view.
    type_into(&mut harness, "Find", &east.short());
    let (main, electricity) = (
        harness.get_by_label("Shown: Main").rect(),
        harness.get_by_label("Shown: Electricity").rect(),
    );
    assert!(main.top() < electricity.top());
    harness.get_by_label("Shown: Electricity").click();
    harness.run();
    let hidden = ground_level(&harness).hidden;
    assert_eq!(hidden, std::collections::BTreeSet::from([east]));
}

/// The east wall put on Electricity from the side panel, the Storeys window closed for it, then open again.
fn east_on_electricity(harness: &mut Harness<'static, App>) -> Id {
    harness.get_by_label("Close window").click();
    harness.run();
    let east = ground_walls(harness)[1].id;
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Layer").click();
    harness.run();
    harness.get_by_label("Electricity").click();
    harness.run();
    crate::open_storeys(harness);
    east
}

#[test]
fn a_selection_on_a_layer_hidden_in_plan_is_forgotten() {
    // The review of 9za: selected in the plan, then its layer hidden there, it is no longer selected.
    let (mut harness, _) = with_electricity();
    let east = east_on_electricity(&mut harness);
    assert_eq!(harness.state().selected(), Some(east));
    harness.get_by_label("Layer Electricity in plan").click();
    harness.run();
    assert_eq!(harness.state().selected(), None);
}

#[test]
fn nothing_on_a_layer_hidden_in_plan_is_snapped_to() {
    // The review of 9za: a wall drawn to just past the east wall's inner face, that wall hidden in plan, ends where
    // tapped, not on its face.
    let (mut harness, _) = with_electricity();
    east_on_electricity(&mut harness);
    harness.get_by_label("Layer Electricity in plan").click();
    harness.run();
    harness.get_by_label("Close window").click();
    harness.run();
    harness.state_mut().select(None);
    harness.get_by_label("Edit mode").click();
    harness.run();
    crate::choose(&mut harness, "Wall");
    let before = ground_walls(&harness).len();
    for at in [[7.0, 3.5], [8.93, 3.5], [8.93, 3.5]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    assert!(
        (walls[before].end.x - 8.93).abs() < 1e-6,
        "{:?}",
        walls[before].end
    );
}

#[test]
fn a_layer_removed_leaves_no_eye_shut_behind() {
    // The review of 9za: a layer hidden, removed, and a layer added again with its identifier: shown.
    let (mut harness, _) = with_electricity();
    harness.get_by_label("Layer Electricity in plan").click();
    harness.run();
    harness.get_by_label("Remove this layer").click();
    harness.run();
    harness.get_by_label("Add a layer").click();
    harness.run();
    type_into(&mut harness, "Layer name", "Electricity");
    assert_eq!(
        harness
            .get_by_label("Layer Electricity in plan")
            .accesskit_node()
            .toggled(),
        Some(eframe::egui::accesskit::Toggled::True)
    );
}

#[test]
fn a_duplicate_keeps_its_source_s_layer() {
    // The review of 9za: an object on Electricity duplicated while Main is chosen: the copy is on Electricity.
    let (mut harness, electricity) = with_electricity();
    harness.get_by_label("Main").click();
    harness.run();
    harness.get_by_label("Close window").click();
    harness.run();
    let car = harness.state().project().unwrap().site.objects[0].id;
    crate::show_level(&mut harness, "Site");
    harness.state_mut().select(Some(car));
    harness.run();
    harness.get_by_label("Layer").click();
    harness.run();
    harness.get_by_label("Electricity").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Duplicate the selection").click();
    harness.run();
    let project = harness.state().project().unwrap();
    let copy = project.site.objects.last().unwrap().id;
    assert_ne!(copy, car);
    assert_eq!(project.layer_of(&project.site, copy), Some(electricity));
}
