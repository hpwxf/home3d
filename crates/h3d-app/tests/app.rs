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
use h3d_core::plan::{Layer, Primitive};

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
fn diagnostics_measure_the_3d_scene() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
    harness.run();
    harness.get_by_label("Diagnostics").click();
    harness.run();
    // How long the scene took to build, what it holds, and its memory, for the iPad's measurements (lot 3i).
    let bundle = h3d_core::sample::bundle();
    let triangles: usize = h3d_core::solid::project(&bundle.project, &bundle.files)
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
    harness.get_by_label("Sample house").click();
    harness.run();
    // The site's underlay draws under the ground floor: decoded once on screen.
    harness.get_by_label("Diagnostics").click();
    harness.run();
    harness.get_by_label_contains("Underlays: 1 read, GPU limit");
    harness.get_by_label_contains("16×16 px, on the GPU 16×16");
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
fn the_3d_view_draws_the_sample_house() {
    let mut harness = harness(Capabilities::default());
    assert_eq!(harness.state_mut().triangles_in_3d(), None);
    harness.get_by_label("Sample house").click();
    harness.run();
    let bundle = h3d_core::sample::bundle();
    let solids = h3d_core::solid::project(&bundle.project, &bundle.files);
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
    harness.get_by_label("First floor").click();
    harness.run();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(triangles(0..3)));
    // Every storey, from the ground floor.
    harness.get_by_label("Ground floor").click();
    harness.get_by_label("Every storey in 3D").click();
    harness.run();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(triangles(0..3)));
}

#[test]
fn the_element_list_finds_an_identifier_and_selects_it() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
    harness.run();
    let house = h3d_core::sample::house();
    let wall = house.storeys[0].level.walls[2].id.short();
    harness.get_by_label("Elements").click();
    harness.run();
    // Every element of the level listed; the search keeps the one whose identifier holds the text.
    assert!(harness.query_all_by_label_contains("Wall ").count() > 1);
    harness.get_by_label("Find").focus();
    harness.get_by_label("Find").type_text(&wall);
    harness.run();
    let found: Vec<_> = harness.query_all_by_label_contains("Wall ").collect();
    assert_eq!(found.len(), 1, "one wall left");
    found[0].click();
    harness.run();
    harness.get_by_label(&format!("Id: {wall}"));
}

#[test]
fn a_file_named_at_start_opens() {
    let mut harness = Harness::builder()
        .with_size((1280.0, 800.0))
        .build_eframe(|cc| {
            App::new(
                cc,
                Box::new(FakePlatform {
                    capabilities: Capabilities::default(),
                    picked: None,
                }),
            )
            .with_file(fixture_lhzd())
        });
    harness.run();
    harness.get_by_label("Import report");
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

#[test]
fn a_door_flips_from_the_selection_panel() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
    harness.run();
    let door = h3d_core::sample::house().storeys[0]
        .level
        .openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Door)
        .unwrap()
        .id;
    // Where the door's arc is centred, in the drawing painted.
    let hinge = |harness: &mut Harness<'_, App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Arc { centre, .. } if item.element == Some(door) => Some(*centre),
                _ => None,
            })
            .unwrap()
    };
    harness.state_mut().select(Some(door));
    harness.run();
    let before = hinge(&mut harness);
    harness.get_by_label(&format!("Id: {}", door.short()));
    harness.get_by_label("Copy id").click();
    harness.step();
    assert!(
        harness
            .output()
            .platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText(door.short())),
        "the identifier copied"
    );
    harness.get_by_label("Hinges: start side");
    harness.get_by_label("Opens to: left face");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    let flipped = hinge(&mut harness);
    assert!(
        flipped.distance(before) > 0.5,
        "drawn again: {before} {flipped}"
    );
    harness.get_by_label("Flip side").click();
    harness.run();
    harness.get_by_label("Opens to: right face");
    assert!(hinge(&mut harness).distance(flipped) > 0.1);
    // Two leaves: two arcs.
    harness.get_by_label("2 leaves").click();
    harness.run();
    harness.get_by_label("Leaves: 2");
    let arcs = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .filter(|item| {
            item.element == Some(door) && matches!(item.primitive, Primitive::Arc { .. })
        })
        .count();
    assert_eq!(arcs, 2);
}

#[test]
fn a_window_flips_and_slides_from_the_selection_panel() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
    harness.run();
    let window = h3d_core::sample::house().storeys[0]
        .level
        .openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Window)
        .unwrap()
        .id;
    let arcs = |harness: &mut Harness<'_, App>| -> Vec<_> {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .items
            .iter()
            .filter_map(|item| match &item.primitive {
                Primitive::Arc { centre, .. } if item.element == Some(window) => Some(*centre),
                _ => None,
            })
            .collect()
    };
    harness.state_mut().select(Some(window));
    harness.run();
    let before = arcs(&mut harness);
    assert_eq!(before.len(), 1, "a window's leaf, open");
    harness.get_by_label("Flip side").click();
    harness.run();
    harness.get_by_label("Opens to: right face");
    assert!(arcs(&mut harness)[0].distance(before[0]) > 0.1);
    // Sliding: no swing, nothing to flip. (A taller window, for the panel's last row to be on screen.)
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Sliding").click();
    harness.run();
    harness.get_by_label("Leaves: 1, sliding");
    assert_eq!(arcs(&mut harness), []);
    assert!(harness.query_by_label("Flip side").is_none());
}

#[test]
fn symbols_follow_the_chosen_convention() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
    harness.run();
    // The convention is a setting, across projects.
    harness.get_by_label("Settings").click();
    harness.run();
    let chosen = |harness: &Harness<'_, App>, label: &str| {
        harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(chosen(&harness, "French symbols") && !chosen(&harness, "Live Home 3D's look"));
    // LH3D's look frames every opening across its wall; French drawing frames none.
    let frames = |harness: &mut Harness<'_, App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .on(Layer::Openings)
            .filter(|item| matches!(item.primitive, Primitive::Line { closed: true, .. }))
            .count()
    };
    assert_eq!(frames(&mut harness), 0);
    harness.get_by_label("Live Home 3D's look").click();
    harness.run();
    assert!(chosen(&harness, "Live Home 3D's look") && !chosen(&harness, "French symbols"));
    assert_ne!(frames(&mut harness), 0);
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

/// A tap at `pos`, as a finger or a mouse gives it.
fn tap(harness: &mut Harness<'static, App>, pos: egui::Pos2) {
    for pressed in [true, false] {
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

/// The middle of the plan view: the right half of what the side panel leaves, the window being wider than high.
fn plan_centre(harness: &Harness<'static, App>) -> egui::Pos2 {
    let screen = harness.ctx.content_rect();
    egui::pos2(
        screen.right() - (screen.width() - 248.0) / 4.0,
        screen.center().y + 12.0,
    )
}

/// The middle of the 3D view: the left half of what the side panel leaves, the window being wider than high.
fn view_3d_centre(harness: &Harness<'static, App>) -> egui::Pos2 {
    let screen = harness.ctx.content_rect();
    egui::pos2(
        248.0 + (screen.width() - 248.0) / 4.0,
        screen.center().y + 12.0,
    )
}

#[test]
fn a_tap_in_3d_selects_what_the_plan_selects() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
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
        egui::pos2(248.0 + (screen.width() - 248.0) / 2.0, screen.bottom()),
    );
    let bundle = h3d_core::sample::bundle();
    let (low, high) = h3d_core::solid::project(&bundle.project, &bundle.files)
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
    harness.get_by_label("Sample house").click();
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
fn walking_stands_on_the_chosen_storey_and_steps_with_the_keys() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
    harness.run();
    let house = h3d_core::sample::house();
    let eye_height = 1.6;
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
    let all: usize = h3d_core::solid::project(&bundle.project, &bundle.files)[..levels]
        .iter()
        .map(h3d_core::solid::Solids::triangles)
        .sum();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(all));
    // Another storey chosen: its floor, where it stood in plan.
    harness.get_by_label("First floor").click();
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
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("AZERTY (Z Q S D)").click();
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
    harness.get_by_label("Elements").click();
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
fn a_finger_selects_a_wall_from_further_than_a_mouse() {
    let mut harness = harness(Capabilities::default());
    harness.get_by_label("Sample house").click();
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
    harness.get_by_label("Sample house").click();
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
    harness.get_by_label("Sample house").click();
    harness.run();
    harness.get_by_label("Rooms").click();
    harness.run();
    let centre = plan_centre(&harness);
    tap(&mut harness, centre);
    assert!(harness.query_by_label_contains("Area: ").is_none());
    harness.get_by_label("Rooms").click();
    harness.run();
    tap(&mut harness, centre);
    harness.get_by_label_contains("Area: ");
    // Hidden again, the room is no longer drawn: neither selected nor described.
    harness.get_by_label("Rooms").click();
    harness.run();
    assert!(harness.query_by_label_contains("Area: ").is_none());
}

/// The user's project, when `projects/` holds one (never committed, `AGENTS.md`): it opens, and its levels draw,
/// their underlays decoded.
#[test]
fn the_user_project_opens_and_every_level_draws() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects");
    let Some(path) = std::fs::read_dir(dir).ok().and_then(|entries| {
        entries
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|e| e == "lhzd"))
    }) else {
        eprintln!("skipped: no project in projects/");
        return;
    };
    let picked = PickedFile {
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        bytes: std::fs::read(&path).unwrap(),
    };
    let expectations = path.with_file_name("expectations.toml");
    let Ok(text) = std::fs::read_to_string(&expectations) else {
        eprintln!("skipped: no projects/expectations.toml");
        return;
    };
    let expected: toml::Table = text.parse().unwrap();
    let storeys = usize::try_from(expected["storeys"].as_integer().unwrap()).unwrap();
    // What the app opens, read here too for its levels' names, which stay out of the repository.
    let opened = h3d_app::project::Opened::read(&picked.name, &picked.bytes).unwrap();
    let names = opened.level_names();
    assert_eq!(names.len(), storeys + 1, "the site and every storey");
    for (file, bytes) in &opened.bundle.files {
        if std::path::Path::new(file)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("jpg"))
        {
            assert!(image::load_from_memory(bytes).is_ok(), "{file} decodes");
        }
    }
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Import report");
    for (index, name) in names.iter().enumerate() {
        harness.get_by_label(name).click();
        harness.run();
        assert_eq!(
            harness.get_by_label(name).accesskit_node().toggled(),
            Some(Toggled::True),
            "level {index} shown"
        );
        let level = if index == 0 {
            &opened.bundle.project.site
        } else {
            &opened.bundle.project.storeys[index - 1].level
        };
        assert!(
            !h3d_core::plan::drawing(level, h3d_core::plan::Symbols::French)
                .items
                .is_empty(),
            "level {index} draws something"
        );
    }
    // In 3D, from the site, every level with its meshes: as many triangles as the core derives (journal/D-008).
    harness.get_by_label(&names[0]).click();
    harness.run();
    let solids = h3d_core::solid::project(&opened.bundle.project, &opened.bundle.files);
    let triangles: usize = solids.iter().map(h3d_core::solid::Solids::triangles).sum();
    let meshes = opened
        .bundle
        .project
        .levels()
        .flat_map(|level| &level.objects)
        .filter(|object| object.asset.is_some())
        .count();
    assert!(meshes > 0, "the project's objects have meshes");
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(triangles));
}

/// The sample's front door, selected on the ground floor shown.
fn sample_door_selected(harness: &mut Harness<'_, App>) -> h3d_core::Id {
    harness.get_by_label("Sample house").click();
    harness.run();
    let door = h3d_core::sample::house().storeys[0]
        .level
        .openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Door)
        .unwrap()
        .id;
    harness.state_mut().select(Some(door));
    harness.run();
    door
}

#[test]
fn undo_takes_back_a_flipped_hinge() {
    let mut harness = harness(Capabilities::default());
    let door = sample_door_selected(&mut harness);
    let drawn = harness.state_mut().plan().unwrap().clone();
    // Nothing to undo yet.
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    assert_ne!(harness.state_mut().plan().unwrap(), &drawn);
    harness.get_by_label("Undo").click();
    harness.run();
    // The door hangs as before, drawn as before, still selected.
    harness.get_by_label("Hinges: start side");
    assert_eq!(harness.state_mut().plan().unwrap(), &drawn);
    harness.get_by_label(&format!("Id: {}", door.short()));
    harness.get_by_label("Redo").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    assert!(harness.get_by_label("Redo").accesskit_node().is_disabled());
}

#[test]
fn a_flipped_hinge_keeps_the_textures() {
    let mut harness = harness(Capabilities::default());
    // Tall enough for the side panel to show the diagnostics below the selection.
    harness.set_size(egui::vec2(1280.0, 1600.0));
    sample_door_selected(&mut harness);
    harness.get_by_label("Diagnostics").click();
    harness.run();
    let scene = |harness: &Harness<'_, App>| {
        harness
            .get_by_label_contains("3D scene: built in ")
            .accesskit_node()
            .value()
            .unwrap_or_default()
    };
    // Built when the project opened; an edit derives the solids again, not the textures (journal/D-new-editing).
    assert!(
        !scene(&harness).contains("textures kept"),
        "{}",
        scene(&harness)
    );
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert!(
        scene(&harness).contains("textures kept"),
        "{}",
        scene(&harness)
    );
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
    harness.get_by_label("Elements").click();
    harness.run();
    harness
        .get_by_role(egui::accesskit::Role::TextInput)
        .click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    harness.get_by_label("Hinges: end side");
}
