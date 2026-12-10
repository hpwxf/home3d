//! The Select tool: taps selecting in the plan and in 3D, drags moving, the history of a drag.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;

use crate::{
    close_menus, drag_in_plan, editing_the_sample, ground_level, ground_walls, harness, open_menu,
    plan_centre, sample_door, sample_door_selected, show_level, tap,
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
pub(crate) fn in_3d_view(harness: &Harness<'static, App>, point: glam::Vec3) -> egui::Pos2 {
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
fn hidden_families_are_not_selected() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    crate::toggle_family(&mut harness, "Rooms");
    // The menu closed first: a tap that closes it selects nothing.
    close_menus(&mut harness);
    let centre = plan_centre(&harness);
    tap(&mut harness, centre);
    assert!(harness.query_by_label_contains("Area: ").is_none());
    crate::toggle_family(&mut harness, "Rooms");
    close_menus(&mut harness);
    tap(&mut harness, centre);
    harness.get_by_label_contains("Area: ");
    // Hidden again, the room is no longer drawn: neither selected nor described.
    crate::toggle_family(&mut harness, "Rooms");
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
fn hiding_a_family_keeps_a_selection_made_in_3d() {
    // Made in 3D, the selection stays when its family is hidden in plan, the 3D view showing it still: on the storey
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
        crate::toggle_family(&mut harness, "Doors and windows");
        harness.get_by_label(&id);
        crate::toggle_family(&mut harness, "Doors and windows");
    }
    // Made in the plan, it goes with its family.
    show_level(&mut harness, "Ground floor");
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    crate::toggle_family(&mut harness, "Doors and windows");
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

/// A tap in the plan at the model's point `at`, shift held, as a keyboard gives it.
fn shift_tap_model(harness: &mut Harness<'static, App>, at: [f64; 2]) {
    let pos = harness.state().plan_to_screen(at).unwrap();
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    for pressed in [true, false] {
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(pos));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::SHIFT,
        });
        harness.run();
    }
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

#[test]
fn a_shift_tap_adds_to_the_selection() {
    let mut harness = editing_the_sample();
    let walls = ground_walls(&harness);
    let (south, east) = (walls[0].id, walls[1].id);
    // The east wall away from its window, then the south wall away from its door, shift held.
    crate::tap_model(&mut harness, [9.0, 5.5]);
    shift_tap_model(&mut harness, [3.5, 0.0]);
    assert_eq!(harness.state().selection(), [east, south]);
    // The side panel shows the set: its count, and Delete.
    harness.get_by_label("2 elements");
    // A shift tap on one of them takes it out; again, it comes back, last.
    shift_tap_model(&mut harness, [9.0, 5.5]);
    assert_eq!(harness.state().selection(), [south]);
    shift_tap_model(&mut harness, [9.0, 5.5]);
    assert_eq!(harness.state().selection(), [south, east]);
    // Delete removes both, as one edit: one undo gives both back.
    let before = harness.state().project().unwrap().clone();
    harness.get_by_label("Delete").click();
    harness.run();
    let level = ground_level(&harness);
    assert!(level.wall(south).is_none() && level.wall(east).is_none());
    assert_eq!(harness.state().selection(), []);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &before);
    // A plain tap selects one alone again.
    crate::tap_model(&mut harness, [3.5, 0.0]);
    assert_eq!(harness.state().selection(), [south]);
}

#[test]
fn several_adds_by_taps_for_a_finger() {
    // The iPad has no shift: Select tapped again selects several, taps adding; a tap on nothing clears.
    let mut harness = editing_the_sample();
    let walls = ground_walls(&harness);
    let (south, east) = (walls[0].id, walls[1].id);
    harness.get_by_label("Select").click();
    harness.run();
    crate::tap_model(&mut harness, [9.0, 5.5]);
    crate::tap_model(&mut harness, [3.5, 0.0]);
    assert_eq!(harness.state().selection(), [east, south]);
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(ground_level(&harness).wall(south).is_none());
    assert!(ground_level(&harness).wall(east).is_none());
    harness.get_by_label("Undo").click();
    harness.run();
    crate::tap_model(&mut harness, [9.0, 5.5]);
    crate::tap_model(&mut harness, [-1.0, 4.0]);
    assert_eq!(harness.state().selection(), []);
}

#[test]
fn a_rectangle_selects_what_it_holds() {
    let mut harness = editing_the_sample();
    let level = ground_level(&harness);
    let (east, window) = (level.walls[1].id, level.openings[1].id);
    // Select several, a drag from outside the house draws a rectangle round the east wall and its window's leaf: they
    // are selected, not the rooms nor the measurement, which reach beyond; nothing moves.
    harness.get_by_label("Select").click();
    harness.run();
    drag_in_plan(&mut harness, [9.6, 7.5], [7.5, -0.5]);
    assert_eq!(harness.state().selection(), [east, window]);
    assert_eq!(ground_level(&harness), level);
    // Delete removes them as one edit, undone at once.
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(ground_level(&harness).wall(east).is_none());
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness), level);
}

#[test]
fn shift_or_command_click_in_the_elements_list_adds_and_its_bin_deletes_them_all() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1600.0));
    let walls = ground_walls(&harness);
    let (south, east) = (walls[0].id, walls[1].id);
    harness.state_mut().select(Some(south));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    close_menus(&mut harness);
    harness
        .get_by_label_contains(&format!("Wall  {}", east.short()))
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run();
    assert_eq!(harness.state().selection(), [south, east]);
    // Each row selected has such a bin.
    let bins: Vec<_> = harness.get_all_by_label("Delete the 2 selected").collect();
    assert_eq!(bins.len(), 2);
    bins[0].click();
    harness.run();
    harness.get_by_label("Sure ?").click();
    harness.run();
    let level = ground_level(&harness);
    assert!(level.wall(south).is_none() && level.wall(east).is_none());
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(ground_level(&harness).wall(east).is_some());
}

/// A drag in the plan from the model's point `from` to `to`, shift held, as a mouse makes it.
fn shift_drag_in_plan(harness: &mut Harness<'static, App>, from: [f64; 2], to: [f64; 2]) {
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    harness.run();
    drag_in_plan(harness, from, to);
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

#[test]
fn a_shift_drag_draws_a_rectangle_and_moves_nothing() {
    let mut harness = editing_the_sample();
    let level = ground_level(&harness);
    let (east, window) = (level.walls[1].id, level.openings[1].id);
    // From the window's side of the plan to the measurement's: shift draws a rectangle, and nothing moves.
    shift_drag_in_plan(&mut harness, [7.5, -0.5], [9.6, 7.5]);
    assert_eq!(harness.state().selection(), [east, window]);
    assert_eq!(ground_level(&harness), level);
}

#[test]
fn select_tapped_again_selects_several_until_a_delete_or_leaving_the_edit_mode() {
    // At the user's check: no button of its own; Select tapped again, chosen already, says it in its name.
    let mut harness = editing_the_sample();
    assert!(harness.query_by_label("Several").is_none());
    assert!(crate::chosen_tool(&harness, "Select"));
    harness.get_by_label("Select").click();
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select several"));
    // Again, back to one at a time.
    harness.get_by_label("Select several").click();
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select"));
    // Chosen from another tool, Select selects one at a time.
    harness.get_by_label("Select").click();
    harness.run();
    crate::choose(&mut harness, "Wall");
    harness.run();
    harness.get_by_label("Select").click();
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select"));
    harness.get_by_label("Select").click();
    harness.run();
    crate::tap_model(&mut harness, [9.0, 5.5]);
    crate::tap_model(&mut harness, [3.5, 0.0]);
    // The set gone, several goes with it: one finger pans again.
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select"));
    harness.get_by_label("Select").click();
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select several"));
    // Left, the edit mode takes it with it.
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select"));
}

#[test]
fn a_tap_in_3d_adds_with_shift_or_several() {
    let mut harness = editing_the_sample();
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    // The middle of the 3D view shows an element of the house: a shift tap there adds it.
    let centre = view_3d_centre(&harness);
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    tap(&mut harness, centre);
    harness
        .input_mut()
        .events
        .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
    let picked = harness.state().selected().unwrap();
    assert_ne!(picked, south);
    assert_eq!(harness.state().selection(), [south, picked]);
    // Select several, a plain tap does as much: there again, it takes it out.
    harness.get_by_label("Select").click();
    harness.run();
    tap(&mut harness, centre);
    assert_eq!(harness.state().selection(), [south]);
}

/// The sample with a small object on the site, in the living room's corner where the plan draws it under the ground
/// floor, and a small underlay inside the living room, open in the edit mode, selecting several.
fn with_site_object_and_underlay() -> (Harness<'static, App>, h3d_core::Id, h3d_core::Id) {
    let mut bundle = h3d_core::sample::bundle();
    let (object, underlay) = (
        h3d_core::Id::from_u128(0xf0_0101),
        h3d_core::Id::from_u128(0xf0_0102),
    );
    bundle.project.site.objects.push(h3d_core::model::Object {
        id: object,
        name: "Bench".to_owned(),
        asset: None,
        position: glam::DVec3::new(2.5, 5.5, 0.0),
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(0.8, 0.4, 0.5),
        tilt: h3d_core::units::Angle::ZERO,
    });
    let image = bundle.project.site.underlays[0].image.clone();
    bundle.project.storeys[0]
        .level
        .underlays
        .push(h3d_core::model::Underlay {
            id: underlay,
            name: "Sketch".to_owned(),
            image,
            centre: glam::DVec2::new(2.5, 2.4),
            size: glam::DVec2::new(1.0, 1.0),
            rotation: h3d_core::units::Angle::ZERO,
            opacity: 0.5,
        });
    let picked = h3d_app::platform::PickedFile {
        name: "site.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = crate::harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness.get_by_label("Select").click();
    harness.run();
    (harness, object, underlay)
}

#[test]
fn a_rectangle_takes_what_a_tap_takes() {
    // A site's object drawn under the storey, as a tap takes it (D-009, R14); an underlay, which no tap selects, not.
    let (mut harness, object, underlay) = with_site_object_and_underlay();
    drag_in_plan(&mut harness, [2.0, 5.0], [3.0, 6.0]);
    assert_eq!(harness.state().selection(), [object]);
    crate::tap_model(&mut harness, [-1.0, 6.0]);
    drag_in_plan(&mut harness, [1.5, 1.5], [3.5, 3.3]);
    assert!(!harness.state().selection().contains(&underlay));
}

#[test]
fn several_kinds_are_counted_over_their_levels() {
    // A wall of the ground floor and a site's object drawn under it: both counted.
    let (mut harness, object, _) = with_site_object_and_underlay();
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.state_mut().toggle_selected(object);
    harness.run();
    harness.get_by_label("2 elements");
    harness.get_by_label("1 × Wall, 1 × Object");
}

#[test]
fn select_several_moves_no_tool_and_the_status_bar_tells_a_finger() {
    // The iPad has no hover: the status bar says how to select several. Select's name growing, the tools beside
    // it stay where they are.
    let mut harness = editing_the_sample();
    harness.get_by_label_contains("tap Select again to select several");
    let split = harness.get_by_label("Split").rect();
    harness.get_by_label("Select").click();
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select several"));
    assert_eq!(harness.get_by_label("Split").rect(), split);
}

/// The edit mode's kind `label`, not the side panel's heading of the same name ("Wall" for a wall selected).
fn kind<'h>(harness: &'h Harness<'static, App>, label: &'h str) -> egui_kittest::Node<'h> {
    harness
        .query_all_by_label(label)
        .find(|node| node.accesskit_node().role() != egui::accesskit::Role::Label)
        .unwrap()
}

/// Whether the edit mode's kind `label` is chosen.
fn kind_chosen(harness: &Harness<'static, App>, label: &str) -> bool {
    kind(harness, label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn select_narrowed_to_a_kind_takes_only_that_kind() {
    // Select chosen, a kind tapped narrows it (lot 9y): the tap in the door's gap, which takes the door (lot 9o), takes
    // its wall when narrowed to walls.
    let mut harness = editing_the_sample();
    let door = sample_door();
    let wall = ground_level(&harness).openings[0].wall;
    harness.get_by_label("Wall").click();
    harness.run();
    assert!(crate::chosen_tool(&harness, "Select"), "still Select");
    assert!(kind_chosen(&harness, "Wall"));
    crate::tap_model(&mut harness, [1.45, 0.05]);
    assert_eq!(harness.state().selected(), Some(wall));
    // Narrowed to doors: a tap in a room takes nothing; in the gap, the door.
    kind(&harness, "Door").click();
    harness.run();
    assert!(!kind_chosen(&harness, "Wall"), "one kind at a time");
    crate::tap_model(&mut harness, [2.5, 3.0]);
    assert_eq!(harness.state().selected(), None);
    crate::tap_model(&mut harness, [1.45, 0.05]);
    assert_eq!(harness.state().selected(), Some(door));
    // A rectangle over the whole storey, Select tapped again for several: its doors alone.
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(None);
    harness.run();
    drag_in_plan(&mut harness, [9.6, 7.5], [-0.4, -0.4]);
    let doors: Vec<h3d_core::Id> = ground_level(&harness)
        .openings
        .iter()
        .filter(|o| o.filling.kind == h3d_core::model::FillingKind::Door)
        .map(|o| o.id)
        .collect();
    let mut selection = harness.state().selection();
    selection.sort();
    let mut expected = doors.clone();
    expected.sort();
    assert_eq!(selection, expected);
    // Back to one at a time, then Door tapped again: Select takes every kind again.
    harness.get_by_label("Select several").click();
    harness.run();
    kind(&harness, "Door").click();
    harness.run();
    assert!(!kind_chosen(&harness, "Door"));
    crate::tap_model(&mut harness, [2.5, 3.0]);
    harness.get_by_label_contains("Area: ");
}

#[test]
fn select_narrowed_in_3d_passes_by_the_other_kinds() {
    // Narrowed to the slab (lot 9y), a tap in 3D on the living room's floor passes by the room's floor over it and
    // takes the storey's slab, by its storey's identifier.
    let mut harness = editing_the_sample();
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
    assert_eq!(harness.state().selected(), Some(room.id), "not narrowed");
    kind(&harness, "Slab").click();
    harness.run();
    tap(&mut harness, pos);
    assert_eq!(harness.state().selected(), Some(storey.id));
}
