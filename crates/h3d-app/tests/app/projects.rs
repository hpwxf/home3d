//! Projects opened: a file named, picked or dropped, the sample, what opening shows.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::{
    Disk, FakePlatform, close_menus, desktop, fixture_lhzd, harness, harness_on, harness_picking,
    open_menu, sample_door_selected, show_level,
};

#[test]
fn the_sample_house_is_in_the_file_menu() {
    let mut harness = harness(Capabilities::default());
    crate::open_sample(&mut harness);
    // The project's name.
    assert_eq!(harness.query_all_by_label("Sample house").count(), 1);
    // The level shown: the ground floor first, then the one chosen.
    harness.get_by_label("Level: Ground floor");
    show_level(&mut harness, "First floor");
    harness.get_by_label("Level: First floor");
    assert!(harness.query_by_label_contains("No project yet").is_none());
}

#[test]
fn a_file_named_at_start_opens() {
    // Opening a project takes a frame per step, shown (lot 4m).
    let mut harness = Harness::builder()
        .with_size((1280.0, 800.0))
        .with_max_steps(16)
        .build_eframe(|cc| {
            App::new(
                cc,
                Box::new(FakePlatform {
                    capabilities: Capabilities::default(),
                    picked: None,
                    disk: Disk::default(),
                    languages: Vec::new(),
                }),
            )
            .with_file(fixture_lhzd(), None)
        });
    harness.run();
    assert!(has_report(&mut harness));
    assert!(harness.query_by_label_contains("No project yet").is_none());
}

#[test]
fn a_live_home_3d_project_opens_with_its_report() {
    let mut harness = harness_picking(Capabilities::default(), Some(fixture_lhzd()));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("house");
    // Opened on its site.
    harness.get_by_label("Level: Site");
    open_menu(&mut harness, "File");
    harness.get_by_label("Import report…").click();
    harness.run();
    harness.get_by_label("Wall joins: 4 of 4 corners within 1 cm of LH3D's");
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label_contains("notes.txt: not a project");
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    assert!(has_report(&mut harness));
    for (index, name) in names.iter().enumerate() {
        show_level(&mut harness, name);
        assert!(
            harness.query_by_label(&format!("Level: {name}")).is_some(),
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
    show_level(&mut harness, &names[0]);
    let solids = h3d_core::solid::project(
        &opened.bundle.project,
        &opened.bundle.files,
        h3d_app::library::embedded(),
    );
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

#[test]
fn opening_a_file_shows_where_it_stands() {
    let mut harness = harness_picking(Capabilities::default(), Some(fixture_lhzd()));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    // Each step shown before it runs: the file's name, what is being done, how long it has taken.
    // Each step with what is there when it shows: the project, its 3D scene.
    let mut seen: Vec<(String, bool, bool)> = Vec::new();
    for _ in 0..12 {
        harness.step();
        if harness.query_by_label("Opening house.lhzd").is_none() {
            continue;
        }
        // A label's text is its node's value.
        let timed = harness.query_all_by_label_contains(" s").any(|node| {
            node.accesskit_node()
                .value()
                .and_then(|text| text.strip_suffix(" s").map(|n| n.parse::<f64>().is_ok()))
                .unwrap_or(false)
        });
        assert!(timed, "the time taken, in seconds");
        let open = harness.state().project().is_some();
        let built = harness.state().scene_built();
        for doing in ["Importing from Live Home 3D…", "Building the 3D view…"] {
            if harness.query_by_label(doing).is_some()
                && seen.last().is_none_or(|(last, ..)| last != doing)
            {
                seen.push((doing.to_owned(), open, built));
            }
        }
    }
    let expected = [
        ("Importing from Live Home 3D…".to_owned(), false, false),
        ("Building the 3D view…".to_owned(), true, false),
    ];
    assert_eq!(
        seen, expected,
        "each step shown in its turn, before its work"
    );
    assert!(
        harness.query_by_label("Opening house.lhzd").is_none(),
        "gone once open"
    );
    assert!(harness.state().scene_built());
}

#[test]
fn an_opening_that_asks_first_leaves_the_question_alone() {
    let mut harness = harness_on(desktop(), Some(fixture_lhzd()), Disk::default());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    let mut asked = false;
    for _ in 0..12 {
        harness.step();
        let asking = harness.query_by_label("Save the changes?").is_some();
        let opening = harness.query_by_label("Opening house.lhzd").is_some();
        assert!(!(asking && opening), "one dialog at a time");
        assert!(
            harness.query_by_label("Building the 3D view…").is_none(),
            "nothing built before the answer"
        );
        asked |= asking;
    }
    assert!(asked);
    // The sample still there, its scene too.
    assert_eq!(harness.state().project().map(|p| p.storeys.len()), Some(2));
    harness
        .get_by_label("Open the other project without saving")
        .click();
    harness.run();
    // The invented project has one storey, the sample two.
    assert_eq!(
        harness.state().project().map(|p| p.storeys.len()),
        Some(1),
        "the import open"
    );
    assert!(harness.state().scene_built());
}

#[test]
fn a_file_the_browser_cannot_read_ends_the_opening() {
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: Vec::new(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    assert!(harness.query_by_label("Opening house.h3d").is_none());
    harness.get_by_label_contains("house.h3d: cannot be read: NotReadableError");
}

/// A file dropped on the app, read at once.
#[derive(Debug)]
pub(crate) struct Dropped(pub(crate) &'static str, pub(crate) Vec<u8>);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        std::path::Path::new(self.0)
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(self.1.clone())
    }
}

#[test]
fn of_files_dropped_together_the_last_project_opens_and_the_others_are_refused() {
    let mut harness = harness(Capabilities::default());
    let house = fixture_lhzd();
    for dropped in [
        Dropped("house.lhzd", house.bytes),
        Dropped("notes.txt", b"hello".to_vec()),
    ] {
        harness
            .input_mut()
            .dropped_files
            .push(std::sync::Arc::new(dropped));
    }
    harness.run();
    assert_eq!(
        harness.state().project().map(|p| p.storeys.len()),
        Some(1),
        "the import open"
    );
    harness.get_by_label_contains("notes.txt: not a project");
}

/// Whether the File menu offers the import's report.
fn has_report(harness: &mut Harness<'_, App>) -> bool {
    open_menu(harness, "File");
    let has = harness.query_by_label("Import report…").is_some();
    close_menus(harness);
    has
}

#[test]
fn a_project_whose_site_draws_nothing_opens_on_it_fitted_to_its_lowest_storey() {
    // Begun with File > New, its walls drawn on its storey: opened again on its empty site, the house in view.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.site = h3d_core::model::Level::default();
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Level: Site");
    let plan = harness.state().view_rects()[1].unwrap();
    for corner in [[0.0, 0.0], [9.0, 7.0]] {
        let at = harness.state().plan_to_screen(corner).unwrap();
        assert!(plan.contains(at), "{corner:?} at {at:?} out of {plan:?}");
    }
}
