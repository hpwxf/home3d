//! The views: the 3D view, the plan beside it or alone, their divider, the diagnostics.

use eframe::egui;
use eframe::egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;

use crate::{
    close_menus, drawing_walls, editing_the_sample, fixture_lhzd, ground_wall, ground_walls,
    harness, harness_picking, open_menu, show_level, tap, tap_model,
};

#[test]
fn the_top_bar_names_the_version_and_the_platform() {
    let harness = harness(Capabilities::default());
    harness.get_by_label("home3d");
    harness.get_by_label(&format!("v{}", h3d_app::VERSION));
    assert_eq!(
        h3d_app::VERSION,
        format!("{} {}", h3d_core::version(), env!("H3D_BUILD_ID")).trim_end(),
        "the version, then the build identifier when built from a checkout"
    );
    harness.get_by_label("fake");
}

#[test]
fn the_name_in_the_top_bar_opens_the_repository_in_a_new_tab() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("home3d").click();
    harness.step();
    assert!(
        harness
            .output()
            .platform_output
            .commands
            .contains(&egui::OutputCommand::OpenUrl(egui::OpenUrl::new_tab(
                "https://github.com/hpwxf/home3d"
            ))),
        "a new tab, so that the browser keeps the app and its unsaved changes"
    );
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
        pdf: false,
    });
    assert!(
        harness.query_by_label("Files: yes").is_none(),
        "the diagnostics in a window, closed until opened"
    );
    open_menu(&mut harness, "View");
    harness.get_by_label("Diagnostics…").click();
    harness.run();
    harness.get_by_label("Files: yes");
    harness.get_by_label("External tools: no");
    harness.get_by_label("Several windows: yes");
}

#[test]
fn diagnostics_measure_the_3d_scene() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    open_menu(&mut harness, "View");
    harness.get_by_label("Diagnostics…").click();
    harness.run();
    // How long the scene took to build, what it holds, and its memory, for the iPad's measurements (lot 3i).
    let bundle = h3d_core::sample::bundle();
    let triangles: usize =
        h3d_core::solid::project(&bundle.project, &bundle.files, h3d_app::library::embedded())
            .iter()
            .map(h3d_core::solid::Solids::triangles)
            .sum();
    harness.get_by_label_contains("3D scene: built in ");
    harness.get_by_label_contains(&format!(", {triangles} triangles"));
    harness.get_by_label_contains("MB (buffers ");
    harness.get_by_label_contains("CPU ");
}

#[test]
fn diagnostics_show_the_underlays_decoded() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    // The site's underlay draws under the ground floor: decoded once on screen.
    open_menu(&mut harness, "View");
    harness.get_by_label("Diagnostics…").click();
    harness.run();
    harness.get_by_label_contains("Underlays: 1 read, GPU limit");
    harness.get_by_label_contains("16×16 px, on the GPU 16×16");
}

#[test]
fn reset_views_is_a_button() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "View");
    harness.get_by_label("Reset views").click();
    harness.run();
    harness.get_by_label_contains("No project yet");
}

#[test]
fn the_3d_view_draws_the_sample_house() {
    let mut harness = harness(Capabilities::default());
    assert_eq!(harness.state_mut().triangles_in_3d(), None);
    crate::open_sample(&mut harness);
    let bundle = h3d_core::sample::bundle();
    let solids =
        h3d_core::solid::project(&bundle.project, &bundle.files, h3d_app::library::embedded());
    let triangles = |levels: std::ops::Range<usize>| -> usize {
        solids[levels]
            .iter()
            .map(h3d_core::solid::Solids::triangles)
            .sum()
    };
    // The ground floor: the site and the ground floor's walls and slab.
    let ground = harness.state_mut().triangles_in_3d().unwrap();
    assert!(triangles(1..2) > 0);
    assert_eq!(ground, triangles(0..2));
    // The first floor: the storeys under it too.
    show_level(&mut harness, "First floor");
    harness.run();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(triangles(0..3)));
    // Every storey, from the ground floor: the first floor's eye in 3D opened (lot 9y).
    show_level(&mut harness, "Ground floor");
    crate::toggle_eye(&mut harness, "First floor in 3D");
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(triangles(0..3)));
}

#[test]
fn walking_stands_on_the_chosen_storey_and_steps_with_the_keys() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    let house = h3d_core::sample::house();
    let eye_height = 1.6;
    open_menu(&mut harness, "View");
    harness.get_by_label("Walk").click();
    harness.run();
    let eye = harness.state().walking_eye().unwrap();
    let ground = house.storeys[0].elevation.in_metres();
    assert!(
        (f64::from(eye[2]) - ground - eye_height).abs() < 1e-4,
        "{eye:?}"
    );
    // Every storey shows: the one above is the ceiling.
    let levels = house.levels().count();
    let bundle = h3d_core::sample::bundle();
    let all: usize =
        h3d_core::solid::project(&bundle.project, &bundle.files, h3d_app::library::embedded())
            [..levels]
            .iter()
            .map(h3d_core::solid::Solids::triangles)
            .sum();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(all));
    // Another storey chosen: its floor, where it stood in plan.
    show_level(&mut harness, "First floor");
    harness.run();
    let upstairs = harness.state().walking_eye().unwrap();
    let first = house.storeys[1].elevation.in_metres();
    assert!(
        (f64::from(upstairs[2]) - first - eye_height).abs() < 1e-4,
        "{upstairs:?}"
    );
    assert_eq!(upstairs[..2], eye[..2]);
    // The up arrow held: ahead, on the floor.
    harness.key_down(egui::Key::ArrowUp);
    for _ in 0..10 {
        harness.step();
    }
    harness.key_up(egui::Key::ArrowUp);
    harness.run();
    let walked = harness.state().walking_eye().unwrap();
    assert!(walked[..2] != upstairs[..2], "the eye moved");
    assert!((walked[2] - upstairs[2]).abs() < 1e-6, "on the floor");
    // On an AZERTY keyboard, Z walks ahead; W does not.
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    harness.get_by_label("AZERTY (Z Q S D)").click();
    harness.run();
    harness.get_by_label("Close").click();
    harness.run();
    let hold = |harness: &mut Harness<'static, App>, key| {
        let before = harness.state().walking_eye().unwrap();
        harness.key_down(key);
        for _ in 0..10 {
            harness.step();
        }
        harness.key_up(key);
        harness.run();
        let after = harness.state().walking_eye().unwrap();
        glam::Vec3::from(after).distance(glam::Vec3::from(before)) > 1e-3
    };
    assert!(hold(&mut harness, egui::Key::Z));
    assert!(!hold(&mut harness, egui::Key::W));
    let walked = harness.state().walking_eye().unwrap();
    // Typing in the element list's search, the arrows stay in the text.
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    harness.get_by_label("Find").focus();
    harness.run();
    harness.key_down(egui::Key::ArrowUp);
    for _ in 0..10 {
        harness.step();
    }
    harness.key_up(egui::Key::ArrowUp);
    harness.run();
    assert_eq!(harness.state().walking_eye().unwrap(), walked);
}

#[test]
fn the_3d_view_waits_for_the_drag_to_end() {
    let mut harness = editing_the_sample();
    let walls = ground_walls(&harness);
    harness.state_mut().select(Some(walls[0].id));
    harness.run();
    let built = harness.state_mut().scene_generation();
    let start = harness.state().plan_to_screen([9.0, 0.0]).unwrap();
    let end = harness.state().plan_to_screen([9.4, 0.5]).unwrap();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    harness.hover_at(end);
    harness.run();
    assert_ne!(ground_walls(&harness), walls, "the plan follows");
    assert_eq!(
        harness.state_mut().scene_generation(),
        built,
        "the 3D view waits"
    );
    harness.drop_at(end);
    harness.run();
    assert_ne!(
        harness.state_mut().scene_generation(),
        built,
        "built again once the drag ends"
    );
}

#[test]
fn an_opened_project_is_framed_in_3d() {
    let mut harness = harness_picking(Capabilities::default(), Some(fixture_lhzd()));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Walk").click();
    harness.run();
    // The walk starts where the orbit looks: the middle of what is drawn (the house, its garden's trees), not the
    // frame's origin.
    let eye = harness.state().walking_eye().unwrap();
    let project = harness.state().project().unwrap();
    let points: Vec<glam::DVec2> = project
        .levels()
        .flat_map(|level| level.walls.iter())
        .flat_map(|wall| [wall.start, wall.end])
        .chain(
            project
                .levels()
                .flat_map(|level| &level.objects)
                .map(|object| object.position.truncate()),
        )
        .collect();
    let low = points.iter().copied().reduce(glam::DVec2::min).unwrap();
    let high = points.iter().copied().reduce(glam::DVec2::max).unwrap();
    let middle = (low + high) / 2.0;
    let eye = glam::DVec2::new(f64::from(eye[0]), f64::from(eye[1]));
    assert!(
        (eye - middle).abs().max_element() < 0.25 * (high - low).max_element(),
        "{eye:?}, the house from {low:?} to {high:?}"
    );
}

/// Whether the view button labelled `label`, on the menu bar, is the one chosen.
fn views_chosen(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_views_are_chosen_from_the_menu_bar() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    let [three_d, plan] = harness.state().view_rects();
    let (three_d, plan) = (three_d.unwrap(), plan.unwrap());
    assert!(views_chosen(&harness, "3D and plan"));
    // The plan alone: the whole width the 3D view had too.
    harness.get_by_label("Plan view").click();
    harness.run();
    assert!(views_chosen(&harness, "Plan view") && !views_chosen(&harness, "3D and plan"));
    let [none, whole] = harness.state().view_rects();
    assert!(none.is_none());
    let whole = whole.unwrap();
    assert!(
        (whole.width() - (three_d.width() + plan.width())).abs() < 2.0,
        "{whole:?}"
    );
    harness.get_by_label("Edit mode");
    // The 3D view alone: no plan, nor its edit mode's panel.
    harness.get_by_label("3D view").click();
    harness.run();
    let [alone, none] = harness.state().view_rects();
    assert!(none.is_none() && harness.state().plan_to_screen([0.0, 0.0]).is_none());
    assert!((alone.unwrap().width() - whole.width()).abs() < 1.0);
    assert!(harness.query_by_label("Edit mode").is_none());
    // Both again, as they were.
    harness.get_by_label("3D and plan").click();
    harness.run();
    assert_eq!(harness.state().view_rects(), [Some(three_d), Some(plan)]);
}

#[test]
fn the_divider_between_the_views_moves_and_stops_short() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    let drag = |harness: &mut Harness<'static, App>, by: f32| {
        let [three_d, _] = harness.state().view_rects();
        let start = three_d.unwrap().right_center();
        harness.hover_at(start);
        harness.run();
        harness.drag_at(start);
        harness.run();
        for step in [0.25, 0.5, 0.75, 1.0] {
            harness.hover_at(start + egui::vec2(by * step, 0.0));
            harness.run();
        }
        harness.drop_at(start + egui::vec2(by, 0.0));
        harness.run();
    };
    let [three_d, plan] = harness.state().view_rects().map(Option::unwrap);
    drag(&mut harness, 200.0);
    let [wider, narrower] = harness.state().view_rects().map(Option::unwrap);
    assert!(
        (wider.width() - (three_d.width() + 200.0)).abs() < 2.0,
        "{wider:?}"
    );
    assert!(
        (narrower.width() - (plan.width() - 200.0)).abs() < 2.0,
        "{narrower:?}"
    );
    // Far past the plan: the plan keeps 15 % of the room at least.
    drag(&mut harness, 2000.0);
    let [_, least] = harness.state().view_rects().map(Option::unwrap);
    let room = three_d.width() + plan.width();
    assert!(
        least.width() >= room * 0.15 - 1.0 && least.width() < room * 0.2,
        "{least:?}"
    );
}

#[test]
fn hiding_the_plan_ends_its_gesture() {
    // A chain of walls under way, then the plan hidden: the keys are no longer the chain's, Delete deletes.
    let mut harness = drawing_walls();
    let walls = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    harness.get_by_label("3D view").click();
    harness.run();
    harness.state_mut().select(Some(ground_wall(1)));
    harness.run();
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert_eq!(ground_walls(&harness).len(), walls - 1);
    // With the 3D view alone, the status bar speaks of it.
    harness.get_by_label_contains("3D view: drag to turn");
}

#[test]
fn the_plan_keeps_room_for_its_tools_and_the_divider_stacks() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    harness.set_size(egui::vec2(1000.0, 700.0));
    harness.run();
    let drag = |harness: &mut Harness<'static, App>, by: egui::Vec2| {
        let [three_d, plan] = harness.state().view_rects().map(Option::unwrap);
        let start = if plan.left() > three_d.right() - 1.0 {
            three_d.right_center()
        } else {
            three_d.center_bottom()
        };
        harness.hover_at(start);
        harness.run();
        harness.drag_at(start);
        harness.run();
        for step in [0.25, 0.5, 0.75, 1.0] {
            harness.hover_at(start + by * step);
            harness.run();
        }
        harness.drop_at(start + by);
        harness.run();
    };
    // Far right: the plan keeps 200 points, room for the edit mode's tools.
    drag(&mut harness, egui::vec2(2000.0, 0.0));
    let [_, plan] = harness.state().view_rects().map(Option::unwrap);
    assert!(plan.width() >= 200.0 - 1.0, "{plan:?}");
    // A tap on the divider moves nothing.
    let [three_d, _] = harness.state().view_rects().map(Option::unwrap);
    tap(&mut harness, three_d.right_center() + egui::vec2(3.0, 0.0));
    assert_eq!(harness.state().view_rects()[0], Some(three_d));
    // Stacked, the divider moves up and down, and the plan, short under its tools' band, still shows the house.
    harness.set_size(egui::vec2(800.0, 900.0));
    harness.run();
    drag(&mut harness, egui::vec2(0.0, -2000.0));
    let [above, _] = harness.state().view_rects().map(Option::unwrap);
    assert!(
        above.height() >= 200.0 - 1.0 && above.height() < 260.0,
        "{above:?}"
    );
    drag(&mut harness, egui::vec2(0.0, 2000.0));
    let [lower, plan] = harness.state().view_rects().map(Option::unwrap);
    assert!(
        lower.height() > above.height() + 100.0,
        "{above:?} {lower:?}"
    );
    assert!(plan.height() >= 200.0 - 1.0, "{plan:?}");
    open_menu(&mut harness, "View");
    harness.get_by_label("Reset views").click();
    harness.run();
    for corner in [[0.0, 0.0], [9.0, 7.0]] {
        let at = harness.state().plan_to_screen(corner).unwrap();
        assert!(plan.contains(at), "{corner:?} at {at:?} in {plan:?}");
    }
}

#[test]
fn the_diagnostics_name_the_view_measured() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    open_menu(&mut harness, "View");
    harness.get_by_label("Diagnostics…").click();
    harness.run();
    // What the frame times measure: the views shown, the level, the camera.
    harness.get_by_label("Measured: 3D and plan, Ground floor, orbit");
    harness.get_by_label("Plan view").click();
    harness.run();
    harness.get_by_label("Measured: plan, Ground floor");
    harness.get_by_label("3D view").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Walk").click();
    harness.run();
    close_menus(&mut harness);
    harness.get_by_label("Measured: 3D, Ground floor, walk");
    // Orbiting every storey, then the site.
    open_menu(&mut harness, "View");
    harness.get_by_label("Orbit").click();
    harness.run();
    crate::toggle_eye(&mut harness, "First floor in 3D");
    harness.get_by_label("Measured: 3D, Ground floor, orbit, every storey");
    show_level(&mut harness, "Site");
    harness.get_by_label("Measured: 3D, Site, orbit, every storey");
    // After an edit, the plan drawn again, timed.
    harness.get_by_label("3D and plan").click();
    harness.run();
    show_level(&mut harness, "Ground floor");
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    harness.key_press(egui::Key::Delete);
    harness.run();
    harness.get_by_label_contains("Plan drawn in");
}

#[test]
fn the_roof_plan_takes_the_plan_s_pane_from_the_view_menu() {
    // Lot 11k: the tops of every level's roofs from above, for reading: nothing tapped, the edit mode closed.
    let mut harness = editing_the_sample();
    open_menu(&mut harness, "View");
    harness.get_by_label("Roof plan").click();
    harness.run();
    close_menus(&mut harness);
    let plan = harness.state_mut().plan().expect("a project open").clone();
    assert!(!plan.items.is_empty(), "the sample's roof");
    assert!(
        plan.items
            .iter()
            .all(|item| { item.family == h3d_core::plan::Family::Roofs && !item.selects })
    );
    assert!(harness.query_by_label("Edit mode").is_none());
    // A tap on the sample's east wall selects nothing: the walls are not drawn.
    tap_model(&mut harness, [9.0, 1.0]);
    assert_eq!(harness.state().selection(), Vec::new());
    // Unticked, the level's plan again, its walls tapped.
    open_menu(&mut harness, "View");
    assert_eq!(
        harness
            .get_by_label("Roof plan")
            .accesskit_node()
            .data()
            .toggled(),
        Some(Toggled::True)
    );
    harness.get_by_label("Roof plan").click();
    harness.run();
    close_menus(&mut harness);
    let plan = harness.state_mut().plan().expect("a project open").clone();
    assert!(
        plan.items
            .iter()
            .any(|item| item.family == h3d_core::plan::Family::Walls)
    );
    tap_model(&mut harness, [9.0, 1.0]);
    assert_eq!(harness.state().selection().len(), 1);
}
