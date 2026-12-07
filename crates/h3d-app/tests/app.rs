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
