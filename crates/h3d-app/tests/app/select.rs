//! The Select tool: taps selecting in the plan and in 3D, drags moving, the history of a drag.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;

use crate::{
    close_menus, drag_in_plan, editing_the_sample, ground_walls, harness, open_menu, plan_centre,
    sample_door, sample_door_selected, show_level, tap,
};

/// A tap at `pos`, by a finger when `touch`: the touch events come with the pointer's, as a browser sends them.
fn tap_by(harness: &mut Harness<'static, App>, pos: egui::Pos2, touch: bool) {
    for (pressed, phase) in [
        (true, egui::TouchPhase::Start),
        (false, egui::TouchPhase::End),
    ] {
        if touch {
            harness.input_mut().events.push(egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase,
                pos,
                force: None,
            });
        }
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(pos));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
        harness.run();
    }
}

/// The middle of the 3D view: the left half of what the side panel leaves, the window being wider than high.
fn view_3d_centre(harness: &Harness<'static, App>) -> egui::Pos2 {
    let screen = harness.ctx.content_rect();
    egui::pos2(248.0 + (screen.width() - 248.0) / 4.0, screen.center().y)
}

#[test]
fn a_tap_in_3d_selects_what_the_plan_selects() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    // The 3D view fits the house: its middle shows an element of it, the selection the plan's panel describes.
    let centre = view_3d_centre(&harness);
    tap(&mut harness, centre);
    let label = harness
        .query_by_label_contains("Id: ")
        .expect("a tap in the middle of the house selects")
        .accesskit_node()
        .value()
        .unwrap();
    let short = label.trim_start_matches("Id: ").to_owned();
    let house = h3d_core::sample::house();
    assert!(
        house
            .levels()
            .flat_map(h3d_core::model::Level::ids)
            .any(|id| id.short() == short),
        "{short} is an element of the house"
    );
    // The plan's selection is the same: a tap in the plan replaces it, a tap on nothing in 3D clears it.
    let plan = plan_centre(&harness);
    tap(&mut harness, plan);
    harness.get_by_label("Living room");
    let corner = harness.ctx.content_rect().left_top() + egui::vec2(260.0, 60.0);
    tap(&mut harness, corner);
    assert!(harness.query_by_label_contains("Id: ").is_none());
}

/// Where a point of the model shows in the 3D view, as the app fits its orbit to the sample when it opens: the view
/// the left half of what the side panel and the top bar leave.
fn in_3d_view(harness: &Harness<'static, App>, point: glam::Vec3) -> egui::Pos2 {
    let screen = harness.ctx.content_rect();
    let rect = egui::Rect::from_min_max(
        egui::pos2(248.0, 24.0),
        // Above the status bar, 24 points high.
        egui::pos2(
            248.0 + (screen.width() - 248.0) / 2.0,
            screen.bottom() - 24.0,
        ),
    );
    let bundle = h3d_core::sample::bundle();
    let (low, high) =
        h3d_core::solid::project(&bundle.project, &bundle.files, h3d_app::library::embedded())
            .iter()
            .filter_map(h3d_core::solid::Solids::bounds)
            .reduce(|(l, h), (a, b)| (l.min(a), h.max(b)))
            .unwrap();
    let aspect = rect.width() / rect.height();
    let orbit = h3d_app::camera::Orbit::fitting(low.as_vec3(), high.as_vec3(), aspect);
    let ndc = orbit.view_projection(aspect).project_point3(point);
    rect.center() + egui::vec2(ndc.x * rect.width() / 2.0, -ndc.y * rect.height() / 2.0)
}

#[test]
fn a_tap_in_3d_on_a_room_s_floor_selects_the_room() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let house = h3d_core::sample::house();
    let storey = &house.storeys[0];
    let room = storey
        .level
        .rooms
        .iter()
        .find(|room| room.name == "Living room")
        .unwrap();
    let points = room.outline.points();
    #[expect(clippy::cast_precision_loss, reason = "a handful of points")]
    let middle = points.iter().sum::<glam::DVec2>() / points.len() as f64;
    let floor = middle
        .extend(storey.elevation.in_metres() + 0.005)
        .as_vec3();
    let pos = in_3d_view(&harness, floor);
    tap(&mut harness, pos);
    harness.get_by_label("Living room");
}

#[test]
fn a_finger_selects_a_wall_from_further_than_a_mouse() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let wall_at = |harness: &mut Harness<'static, App>, pos, touch| {
        tap_by(harness, pos, touch);
        harness.query_by_label("Wall").is_some()
    };
    // From the plan's centre, in a room, leftwards: the first point where a click selects a wall.
    let centre = plan_centre(&harness);
    let reach = (0..400)
        .map(|step| centre - egui::vec2(f32::from(u16::try_from(step).unwrap()), 0.0))
        .find(|&pos| wall_at(&mut harness, pos, false))
        .expect("a wall left of the centre");
    // 3 points back into the room: beyond a click's reach, within a finger's.
    let beyond = reach + egui::vec2(3.0, 0.0);
    assert!(!wall_at(&mut harness, beyond, false));
    assert!(wall_at(&mut harness, beyond, true));
}

#[test]
fn a_tap_on_the_plan_selects_and_describes() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let centre = plan_centre(&harness);
    tap(&mut harness, centre);
    // The plan fits the ground floor: its middle is in the living room.
    harness.get_by_label("Room");
    harness.get_by_label("Living room");
    harness.get_by_label_contains("Area: ");
}

#[test]
fn hidden_layers_are_not_selected() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Rooms").click();
    harness.run();
    // The menu closed first: a tap that closes it selects nothing.
    close_menus(&mut harness);
    let centre = plan_centre(&harness);
    tap(&mut harness, centre);
    assert!(harness.query_by_label_contains("Area: ").is_none());
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Rooms").click();
    harness.run();
    close_menus(&mut harness);
    tap(&mut harness, centre);
    harness.get_by_label_contains("Area: ");
    // Hidden again, the room is no longer drawn: neither selected nor described.
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Rooms").click();
    harness.run();
    assert!(harness.query_by_label_contains("Area: ").is_none());
}

#[test]
fn the_keyboard_undoes_and_redoes_but_not_in_a_text_field() {
    let mut harness = harness(Capabilities::default());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    harness.get_by_label("Hinges: start side");
    harness.key_press_modifiers(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::Z,
    );
    harness.run();
    harness.get_by_label("Hinges: end side");
    // Ctrl+Z is ⌘Z's on Linux and Windows, where egui's integration makes Ctrl the command key; kittest sends the
    // keys as they are. Ctrl+Y redoes everywhere.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    harness.get_by_label("Hinges: start side");
    harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Y);
    harness.run();
    harness.get_by_label("Hinges: end side");
    // The element list's search has the keys: ⌘Z is its own.
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    harness
        .get_by_role(egui::accesskit::Role::TextInput)
        .click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    harness.get_by_label("Hinges: end side");
}

#[test]
fn hiding_a_layer_keeps_a_selection_made_in_3d() {
    // Made in 3D, the selection stays when its layer is hidden in plan, the 3D view showing it still: on the storey
    // shown, or on another.
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let id = format!("Id: {}", sample_door().short());
    for storey in ["Ground floor", "First floor"] {
        show_level(&mut harness, storey);
        harness.state_mut().select_in_3d(Some(sample_door()));
        harness.run();
        open_menu(&mut harness, "View");
        harness.get_by_label("Layers").click();
        harness.run();
        harness.get_by_label("Doors and windows").click();
        harness.run();
        harness.get_by_label(&id);
        open_menu(&mut harness, "View");
        harness.get_by_label("Layers").click();
        harness.run();
        harness.get_by_label("Doors and windows").click();
        harness.run();
    }
    // Made in the plan, it goes with its layer.
    show_level(&mut harness, "Ground floor");
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Doors and windows").click();
    harness.run();
    assert!(harness.query_by_label(&id).is_none());
}

#[test]
fn dragging_a_wall_end_moves_it_and_its_join_follows() {
    // Outside the edit mode, a drag pans: nothing moves.
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let before = ground_walls(&harness);
    let south = before[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    let corner = harness.state().plan_to_screen([9.0, 0.0]).unwrap();
    drag_in_plan(&mut harness, [9.0, 0.0], [9.4, 0.5]);
    assert_eq!(ground_walls(&harness), before);
    let panned = harness.state().plan_to_screen([9.0, 0.0]).unwrap();
    assert!(
        (panned - corner).length() > 10.0,
        "the plan panned: {corner:?} {panned:?}"
    );
    // In the edit mode, the south wall selected: its end's handle drags its end, the east wall's start with it.
    let mut harness = editing_the_sample();
    harness.state_mut().select(Some(south));
    harness.run();
    drag_in_plan(&mut harness, [9.0, 0.0], [9.4, 0.5]);
    let after = ground_walls(&harness);
    assert!(
        (after[0].end - glam::DVec2::new(9.4, 0.5)).length() < 0.01,
        "{:?}",
        after[0].end
    );
    assert_eq!(after[0].start, before[0].start);
    assert_eq!(after[1].start, after[0].end, "the corner holds");
    assert_eq!(after[1].end, before[1].end);
}

#[test]
fn a_dragged_end_snaps_to_a_neighbour_s_end() {
    let mut harness = editing_the_sample();
    let partition = ground_walls(&harness)[4].clone();
    harness.state_mut().select(Some(partition.id));
    harness.run();
    // Dropped a few centimetres from the north-east corner: on it exactly.
    drag_in_plan(&mut harness, [5.7, 7.0], [8.96, 6.97]);
    assert_eq!(ground_walls(&harness)[4].end, glam::DVec2::new(9.0, 7.0));
}

#[test]
fn a_drag_is_one_step_of_history() {
    let mut harness = editing_the_sample();
    let before = ground_walls(&harness);
    harness.state_mut().select(Some(before[0].id));
    harness.run();
    drag_in_plan(&mut harness, [9.0, 0.0], [9.4, 0.5]);
    assert_ne!(ground_walls(&harness), before);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness), before);
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
}

#[test]
fn a_value_dragged_is_one_edit_recorded_even_when_a_step_is_refused() {
    let mut harness = editing_the_sample();
    // Room below the field: a value drags down as it drags left.
    harness.set_size(egui::vec2(1280.0, 2000.0));
    let before = ground_walls(&harness);
    harness.state_mut().select(Some(before[0].id));
    harness.run();
    // The south wall's length dragged far down (left and down both lower it, 5 mm a point): below its door's end,
    // refused; the last length that held stays, recorded.
    let field = harness.get_by_label("Length (m)").rect().center();
    let far = egui::pos2(4.0, field.y + 1550.0);
    harness.hover_at(field);
    harness.run();
    harness.drag_at(field);
    harness.run();
    for step in [0.25, 0.5, 0.75, 1.0] {
        harness.hover_at(field + (far - field) * step);
        harness.run();
    }
    // The last step refused (its message shown in the status bar); the drag goes on to its end.
    harness.drop_at(far);
    harness.run();
    let after = ground_walls(&harness);
    assert_ne!(after[0], before[0]);
    assert!(
        after[0].length().in_metres() >= 1.93 - 0.01,
        "the door still fits: {:?}",
        after[0]
    );
    assert!(!harness.state().dragging(), "the drag ended");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness), before);
}

#[test]
fn escape_cancels_a_drag() {
    let mut harness = editing_the_sample();
    let before = ground_walls(&harness);
    harness.state_mut().select(Some(before[0].id));
    harness.run();
    let start = harness.state().plan_to_screen([9.0, 0.0]).unwrap();
    let end = harness.state().plan_to_screen([9.4, 0.5]).unwrap();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    harness.hover_at(end);
    harness.run();
    assert_ne!(ground_walls(&harness), before);
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.drop_at(end);
    harness.run();
    assert_eq!(ground_walls(&harness), before);
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
}

#[test]
fn a_second_finger_cancels_a_drag() {
    let mut harness = editing_the_sample();
    let before = ground_walls(&harness);
    harness.state_mut().select(Some(before[0].id));
    harness.run();
    let start = harness.state().plan_to_screen([9.0, 0.0]).unwrap();
    let end = harness.state().plan_to_screen([9.4, 0.5]).unwrap();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    harness.hover_at(end);
    harness.run();
    assert_ne!(ground_walls(&harness), before);
    // Two fingers down: a pinch, which pans and zooms; the drag is dropped.
    for (finger, at) in [(0, end), (1, end + egui::vec2(60.0, 0.0))] {
        harness.input_mut().events.push(egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(finger),
            phase: egui::TouchPhase::Start,
            pos: at,
            force: None,
        });
    }
    harness.run();
    assert_eq!(ground_walls(&harness), before);
}

#[test]
fn a_room_s_inside_pans_in_the_edit_mode() {
    let mut harness = editing_the_sample();
    let before = harness.state().project().unwrap().clone();
    let inside = harness.state().plan_to_screen([2.5, 3.5]).unwrap();
    drag_in_plan(&mut harness, [2.5, 3.5], [3.5, 4.5]);
    assert_eq!(harness.state().project().unwrap(), &before);
    assert!((harness.state().plan_to_screen([2.5, 3.5]).unwrap() - inside).length() > 10.0);
}

#[test]
fn walls_openings_and_objects_are_dragged_whole() {
    let mut harness = editing_the_sample();
    // The partition by its middle: moved whole, along the south wall's axis it stands on.
    drag_in_plan(&mut harness, [5.7, 3.5], [6.0, 3.5]);
    let partition = &ground_walls(&harness)[4];
    assert!(
        (partition.start - glam::DVec2::new(6.0, 0.0)).length() < 0.01,
        "{partition:?}"
    );
    assert!((partition.end.x - 6.0).abs() < 0.01, "{partition:?}");
    // The door by its leaf (open at right angles from its hinge at 1 m, into the living room), along its wall, the
    // drag across it ignored.
    let door = harness.state().project().unwrap().storeys[0].level.openings[0].position;
    drag_in_plan(&mut harness, [1.0, 0.6], [2.0, 0.9]);
    let moved = harness.state().project().unwrap().storeys[0].level.openings[0].position;
    assert!(
        (moved - door - h3d_core::Length::metres(1.0))
            .in_metres()
            .abs()
            < 0.01,
        "{moved:?}"
    );
    // The car, on the site.
    show_level(&mut harness, "Site");
    harness.run();
    let car = harness.state().project().unwrap().site.objects[0].position;
    drag_in_plan(&mut harness, [car.x, car.y], [car.x + 1.0, car.y + 0.5]);
    let moved = harness.state().project().unwrap().site.objects[0].position;
    assert!(
        (moved - car - glam::DVec3::new(1.0, 0.5, 0.0)).length() < 0.01,
        "{moved:?}"
    );
}

#[test]
fn the_delete_keys_remove_the_selection_but_not_while_typing() {
    let mut harness = editing_the_sample();
    // Tall enough for the element list's search to be on screen below the selection.
    harness.set_size(egui::vec2(1280.0, 1600.0));
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .wall(south)
            .is_none()
    );
    harness.get_by_label("Undo").click();
    harness.run();
    harness.state_mut().select(Some(south));
    harness.run();
    harness.key_press(egui::Key::Backspace);
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .wall(south)
            .is_none()
    );
    harness.get_by_label("Undo").click();
    harness.run();
    // In the element list's search, Backspace is the text's.
    harness.state_mut().select(Some(south));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    harness
        .get_by_role(egui::accesskit::Role::TextInput)
        .click();
    harness.run();
    harness.key_press(egui::Key::Backspace);
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .wall(south)
            .is_some()
    );
}

#[test]
fn an_undo_during_a_drag_takes_it_back() {
    let mut harness = editing_the_sample();
    let before = ground_walls(&harness);
    harness.state_mut().select(Some(before[0].id));
    harness.run();
    let start = harness.state().plan_to_screen([9.0, 0.0]).unwrap();
    let end = harness.state().plan_to_screen([9.4, 0.5]).unwrap();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    harness.hover_at(end);
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    // The pointer still down and moving: nothing is dragged again.
    harness.hover_at(end + egui::vec2(20.0, 20.0));
    harness.run();
    harness.drop_at(end + egui::vec2(20.0, 20.0));
    harness.run();
    assert_eq!(ground_walls(&harness), before);
    assert!(!harness.get_by_label("Redo").accesskit_node().is_disabled());
}
