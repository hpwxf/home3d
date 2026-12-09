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
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use h3d_app::platform::{
    Capabilities, Delivery, Inbox, KeptEntry, PickedFile, Place, Platform, SavedAt, Store,
};
use h3d_core::plan::{Layer, Primitive};

/// A platform whose capabilities the test chooses, whose file picker hands over a chosen file (from `/picked`, where
/// Save may write a bundle again, as the desktop's would), and which writes into memory: the files saved, and the
/// projects kept when it acts as a browser.
#[derive(Debug)]
struct FakePlatform {
    capabilities: Capabilities,
    picked: Option<PickedFile>,
    disk: Disk,
}

/// A file the test platform saved: what, where, and whether it asked where (a dialog).
#[derive(Debug, Clone)]
struct Saved {
    file: PickedFile,
    place: Place,
    asked: bool,
}

/// A file of a directory of assets: its path below the directory, and its bytes.
type AssetFile = (String, Vec<u8>);

/// What the test platform wrote, shared with the test to look at, and with a later app to read back.
#[derive(Debug, Clone, Default)]
struct Disk {
    /// The files saved, in order.
    saved: Arc<Mutex<Vec<Saved>>>,
    /// A browser's storage, when the platform acts as one.
    kept: Option<FakeStore>,
    /// Whether the page asks before it is closed or reloaded, as the app last set it.
    guarded: Arc<Mutex<bool>>,
    /// The assets the user imported, kept by the platform for the next session.
    assets: Arc<Mutex<Vec<PickedFile>>>,
    /// Directories of assets on the desktop, by their path: each file's path below it, and its bytes.
    directories: Arc<Mutex<BTreeMap<String, Vec<AssetFile>>>>,
}

impl Disk {
    /// A browser's: projects kept by the app itself.
    fn browser() -> Self {
        Self {
            kept: Some(FakeStore::default()),
            ..Self::default()
        }
    }

    /// The last file saved.
    fn last_saved(&self) -> Saved {
        self.saved
            .lock()
            .unwrap()
            .last()
            .cloned()
            .expect("a file saved")
    }

    /// The browser's storage.
    fn store(&self) -> &FakeStore {
        self.kept.as_ref().expect("a browser")
    }

    /// The names of the projects kept.
    fn names(&self) -> Vec<String> {
        self.store().kept.lock().unwrap().keys().cloned().collect()
    }

    /// The project kept under `name`, read back as the browser would.
    fn kept(&self, name: &str) -> h3d_core::Bundle {
        let kept = self.store().kept.lock().unwrap();
        let (bundle, model, _) = &kept[name];
        h3d_app::platform::fetched(name, bundle, model).unwrap()
    }

    /// Puts the sample house in the browser's storage under `name`, kept `saved` (none: before dates were kept).
    fn put(&self, name: &str, saved: Option<SavedAt>) {
        let bundle = h3d_core::sample::bundle();
        self.store().kept.lock().unwrap().insert(
            name.to_owned(),
            (bundle.write().unwrap(), bundle.model_json().unwrap(), saved),
        );
    }
}

/// A project as a browser keeps it: its bundle, its model, and when it was kept (none for one kept before dates were).
type KeptProject = (Vec<u8>, Vec<u8>, Option<SavedAt>);

/// The time the test store keeps at: 2026-12-09 13:45 UTC, a viewer an hour east of UTC.
const NOW: SavedAt = SavedAt::new(1_796_823_900_000, 60);

/// Answers held back, each with the inbox it goes to and the context to wake.
type Held = Vec<(Inbox, egui::Context, Delivery)>;

/// A browser's storage in memory. It writes at once; its answers come at once, or when the test releases them
/// (`hold`), as a browser's come later; it fails while told to.
#[derive(Debug, Clone, Default)]
struct FakeStore {
    kept: Arc<Mutex<BTreeMap<String, KeptProject>>>,
    held: Arc<Mutex<Option<Held>>>,
    failing: Arc<Mutex<Option<String>>>,
}

impl FakeStore {
    /// Holds the answers back from now on, until released.
    fn hold(&self) {
        *self.held.lock().unwrap() = Some(Vec::new());
    }

    /// Delivers the first answer held back, the others staying held.
    fn release_one(&self) {
        let mut held = self.held.lock().unwrap();
        let (inbox, ctx, delivery) = held.as_mut().expect("holding").remove(0);
        inbox.deliver(delivery);
        ctx.request_repaint();
    }

    /// Delivers every answer held back, and answers at once from now on.
    fn release(&self) {
        for (inbox, ctx, delivery) in self.held.lock().unwrap().take().unwrap_or_default() {
            inbox.deliver(delivery);
            ctx.request_repaint();
        }
    }

    /// Fails to keep, with `why`, from now on; `None` keeps again.
    fn fail(&self, why: Option<&str>) {
        *self.failing.lock().unwrap() = why.map(str::to_owned);
    }

    /// Answers now, as a browser's answer wakes the app, or later when holding.
    fn answer(&self, inbox: &Inbox, ctx: &egui::Context, delivery: Delivery) {
        if let Some(held) = self.held.lock().unwrap().as_mut() {
            held.push((inbox.clone(), ctx.clone(), delivery));
        } else {
            inbox.deliver(delivery);
            ctx.request_repaint();
        }
    }
}

impl FakeStore {
    /// The projects kept, as a browser lists them.
    fn listed(&self) -> Delivery {
        Delivery::Listed(
            self.kept
                .lock()
                .unwrap()
                .iter()
                .map(|(name, (_, _, saved))| KeptEntry {
                    name: name.clone(),
                    saved: *saved,
                })
                .collect(),
        )
    }
}

impl Store for FakeStore {
    fn list(&self, inbox: &Inbox, _ctx: &egui::Context) {
        inbox.deliver(self.listed());
    }

    fn keep(
        &self,
        ticket: u64,
        name: &str,
        new: bool,
        model: Vec<u8>,
        bundle: Option<Vec<u8>>,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        if let Some(why) = self.failing.lock().unwrap().clone() {
            self.answer(inbox, ctx, Delivery::NotKept { ticket, why });
            return;
        }
        let name = {
            let mut kept = self.kept.lock().unwrap();
            // A new name, as the page's script chooses it: the name, then with the first number free.
            let mut chosen = name.to_owned();
            let mut n = 2;
            while new && kept.contains_key(&chosen) {
                chosen = format!("{name} ({n})");
                n += 1;
            }
            let entry = kept.entry(chosen.clone()).or_default();
            if let Some(bundle) = bundle {
                entry.0 = bundle;
            }
            entry.1 = model;
            entry.2 = Some(NOW);
            chosen
        };
        self.answer(inbox, ctx, Delivery::Kept { ticket, name });
    }

    fn fetch(&self, name: &str, inbox: &Inbox, _ctx: &egui::Context) {
        let kept = self.kept.lock().unwrap();
        let (bundle, model, _) = &kept[name];
        inbox.deliver(Delivery::Fetched {
            name: name.to_owned(),
            bundle: bundle.clone(),
            model: model.clone(),
        });
    }

    fn forget(&self, names: &[String], inbox: &Inbox, ctx: &egui::Context) {
        let mut kept = self.kept.lock().unwrap();
        for name in names {
            kept.remove(name);
        }
        drop(kept);
        self.list(inbox, ctx);
    }

    fn rename(&self, ticket: u64, from: &str, to: &str, inbox: &Inbox, ctx: &egui::Context) {
        let delivery = {
            let mut kept = self.kept.lock().unwrap();
            if kept.contains_key(to) {
                Delivery::NotRenamed {
                    ticket,
                    from: from.to_owned(),
                    why: format!("{to} is taken"),
                }
            } else if let Some(project) = kept.remove(from) {
                kept.insert(to.to_owned(), project);
                Delivery::Renamed {
                    ticket,
                    from: from.to_owned(),
                    to: to.to_owned(),
                }
            } else {
                Delivery::NotRenamed {
                    ticket,
                    from: from.to_owned(),
                    why: format!("{from} is not kept"),
                }
            }
        };
        self.answer(inbox, ctx, delivery);
        // The list after the answer, as the page's script sends it.
        let listed = self.listed();
        self.answer(inbox, ctx, listed);
    }
}

impl Platform for FakePlatform {
    fn name(&self) -> &'static str {
        "fake"
    }

    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    /// As a browser does: the file's name first, while it is read; then its bytes, or, for an empty file, the
    /// browser's refusal to read it.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context) {
        if let Some(file) = &self.picked {
            inbox.deliver(Delivery::Reading(file.name.clone()));
            if file.bytes.is_empty() {
                inbox.refuse(&file.name, "NotReadableError");
                ctx.request_repaint();
                return;
            }
            let place = self
                .capabilities
                .file_system
                .then(|| {
                    h3d_app::platform::saved_here(&std::path::Path::new("/picked").join(&file.name))
                })
                .flatten();
            inbox.deliver(Delivery::File(file.clone(), place));
            ctx.request_repaint();
        }
    }

    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
        h3d_app::platform::read_dropped_now(&file, inbox, ctx);
    }

    /// To `place`, else to the file the "dialog" chooses: the name proposed, in `/chosen`.
    fn save_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        place: Option<&Place>,
        inbox: &Inbox,
        _ctx: &egui::Context,
    ) {
        let asked = place.is_none();
        let place = place
            .cloned()
            .unwrap_or_else(|| Place::path(&std::path::Path::new("/chosen").join(name)));
        self.disk.saved.lock().unwrap().push(Saved {
            file: PickedFile {
                name: name.to_owned(),
                bytes,
            },
            place: place.clone(),
            asked,
        });
        inbox.deliver(Delivery::Saved {
            name: name.to_owned(),
            place: Some(place),
        });
    }

    fn store(&self) -> Option<&dyn Store> {
        self.disk.kept.as_ref().map(|store| store as &dyn Store)
    }

    fn guard_unload(&self, on: bool) {
        *self.disk.guarded.lock().unwrap() = on;
    }

    fn keep_asset(&self, file: &PickedFile, _inbox: &Inbox, _ctx: &egui::Context) {
        self.disk.assets.lock().unwrap().push(file.clone());
    }

    fn kept_assets(
        &self,
        directory: Option<&str>,
        detailed: Option<&str>,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        let read = |path: Option<&str>| {
            path.and_then(|path| self.disk.directories.lock().unwrap().get(path).cloned())
                .unwrap_or_default()
        };
        inbox.deliver(Delivery::Assets {
            kept: self.disk.assets.lock().unwrap().clone(),
            directory: read(directory),
            detailed: read(detailed),
        });
        ctx.request_repaint();
    }
}

/// The desktop's capabilities: projects are files.
fn desktop() -> Capabilities {
    Capabilities {
        file_system: true,
        ..Capabilities::default()
    }
}

fn harness_on(
    capabilities: Capabilities,
    picked: Option<PickedFile>,
    disk: Disk,
) -> Harness<'static, App> {
    // Opening a project takes a frame per step, shown (lot 4m).
    let mut harness = Harness::builder()
        .with_size((1280.0, 800.0))
        .with_max_steps(16)
        .build_eframe(move |cc| {
            App::new(
                cc,
                Box::new(FakePlatform {
                    capabilities,
                    picked: picked.clone(),
                    disk: disk.clone(),
                }),
            )
        });
    harness.run();
    harness
}

fn harness_picking(
    capabilities: Capabilities,
    picked: Option<PickedFile>,
) -> Harness<'static, App> {
    harness_on(capabilities, picked, Disk::default())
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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
fn the_sample_house_is_in_the_file_menu() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    // The project's name.
    assert_eq!(harness.query_all_by_label("Sample house").count(), 1);
    // The level shown: the ground floor first, then the one chosen.
    harness.get_by_label("Level: Ground floor");
    show_level(&mut harness, "First floor");
    harness.get_by_label("Level: First floor");
    assert!(harness.query_by_label_contains("No project yet").is_none());
}

#[test]
fn the_3d_view_draws_the_sample_house() {
    let mut harness = harness(Capabilities::default());
    assert_eq!(harness.state_mut().triangles_in_3d(), None);
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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
    // Every storey, from the ground floor.
    show_level(&mut harness, "Ground floor");
    open_menu(&mut harness, "View");
    harness.get_by_label("Every storey in 3D").click();
    harness.run();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(triangles(0..3)));
}

#[test]
fn the_element_list_finds_an_identifier_and_selects_it() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    let house = h3d_core::sample::house();
    let wall = house.storeys[0].level.walls[2].id.short();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // Every element of the level listed; the search keeps the one whose identifier holds the text.
    assert!(harness.query_all_by_label_contains("Wall ").count() > 1);
    harness.get_by_label("Find").focus();
    harness.get_by_label("Find").type_text(&wall);
    harness.run();
    // The rows' labels, not their boxes'.
    let found: Vec<_> = harness
        .query_all_by_label_contains("Wall ")
        .filter(|node| node.accesskit_node().role() != egui::accesskit::Role::CheckBox)
        .filter(|node| {
            !node
                .accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with("Delete "))
        })
        .collect();
    assert_eq!(found.len(), 1, "one wall left");
    found[0].click();
    harness.run();
    harness.get_by_label(&format!("Id: {wall}"));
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
    harness.get_by_label("Level: Ground floor");
    open_menu(&mut harness, "File");
    harness.get_by_label("Import report…").click();
    harness.run();
    harness.get_by_label("Wall joins: 4 of 4 corners within 1 cm of LH3D's");
}

#[test]
fn a_door_flips_from_the_selection_panel() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    // The convention is a setting, across projects.
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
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
    open_menu(&mut harness, "File");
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
        screen.center().y,
    )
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
fn walking_stands_on_the_chosen_storey_and_steps_with_the_keys() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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

/// The sample's front door, selected on the ground floor shown.
fn sample_door_selected(harness: &mut Harness<'_, App>) -> h3d_core::Id {
    open_menu(harness, "File");
    harness.get_by_label("Open the sample house").click();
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
    // Tall enough for the diagnostics' window to hold every line.
    harness.set_size(egui::vec2(1280.0, 1600.0));
    sample_door_selected(&mut harness);
    open_menu(&mut harness, "View");
    harness.get_by_label("Diagnostics…").click();
    harness.run();
    let scene = |harness: &Harness<'_, App>| {
        harness
            .get_by_label_contains("3D scene: built in ")
            .accesskit_node()
            .value()
            .unwrap_or_default()
    };
    // Built when the project opened; an edit derives the solids again, not the textures (journal/D-009).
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

/// The sample's door and window as corrected by hand: the door's hinges flipped, the window made to slide.
fn correct_the_sample(harness: &mut Harness<'_, App>) {
    sample_door_selected(harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    let window = h3d_core::sample::house().storeys[0]
        .level
        .openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Window)
        .unwrap()
        .id;
    harness.state_mut().select(Some(window));
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Sliding").click();
    harness.run();
}

/// Whether the door and window are as `correct_the_sample` leaves them.
fn corrected(bundle: &h3d_core::Bundle) -> bool {
    let openings = &bundle.project.storeys[0].level.openings;
    let door = openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Door);
    let window = openings
        .iter()
        .find(|o| o.filling.kind == h3d_core::model::FillingKind::Window);
    door.unwrap().filling.leaf.hinges == h3d_core::model::HingeEnd::End
        && window.unwrap().filling.sliding
}

/// The door of the sample's ground floor.
fn sample_door() -> h3d_core::Id {
    h3d_core::sample::house().storeys[0].level.openings[0].id
}

/// How the sample's door hangs in `bundle`.
fn hinges(bundle: &h3d_core::Bundle) -> h3d_core::model::HingeEnd {
    bundle.project.storeys[0].level.openings[0]
        .filling
        .leaf
        .hinges
}

/// The label telling where the project is kept or saved, among the project panel's.
fn status(harness: &Harness<'_, App>) -> String {
    [
        "Saved in this browser",
        "Saving in this browser",
        "Not saved in this browser",
        "Changes not saved",
    ]
    .iter()
    .find_map(|start| {
        harness.query_by_label_contains(start).and_then(|node| {
            node.accesskit_node()
                .label()
                .or(node.accesskit_node().value())
        })
    })
    .unwrap_or_default()
}

#[test]
fn a_saved_project_opens_as_it_was() {
    // On the desktop: Save as, then the file opened again.
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), None, disk.clone());
    correct_the_sample(&mut harness);
    harness.get_by_label("Changes not saved");
    open_menu(&mut harness, "File");
    harness.get_by_label("Save as…").click();
    harness.run();
    let saved = disk.last_saved();
    assert_eq!(saved.file.name, "Sample house.h3d");
    assert!(corrected(
        &h3d_core::Bundle::read(&saved.file.bytes).unwrap()
    ));
    // Saved: Save has nothing to do until the next edit.
    open_menu(&mut harness, "File");
    assert!(harness.get_by_label("Save").accesskit_node().is_disabled());
    let mut again = harness_picking(desktop(), Some(saved.file));
    open_menu(&mut again, "File");
    again.get_by_label("Open…").click();
    again.run();
    again.state_mut().select(Some(sample_door()));
    again.run();
    again.get_by_label("Hinges: end side");
    // In a browser: kept when saved, opened again from the list in another session.
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    correct_the_sample(&mut harness);
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert!(corrected(&disk.kept("Sample house")));
    let mut again = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut again, "File");
    again.get_by_label("In this browser").click();
    again.run();
    // The project kept, listed in File's In this browser.
    again
        .query_all_by_label("Sample house")
        .last()
        .unwrap()
        .click();
    again.run();
    again.state_mut().select(Some(sample_door()));
    again.run();
    again.get_by_label("Hinges: end side");
}

#[test]
fn save_writes_where_the_bundle_was_read_and_never_over_an_lh3d_file() {
    let disk = Disk::default();
    let bundle = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: h3d_core::sample::bundle().write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(bundle), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let saved = disk.last_saved();
    assert_eq!(
        saved.place,
        Place::path(std::path::Path::new("/picked/house.h3d"))
    );
    assert!(
        !saved.asked,
        "written again where it was read, without a dialog"
    );
    // An LH3D project, edited: Save asks where the first time, never writing over the `.lhzd`; then writes there.
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), Some(fixture_lhzd()), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    let door = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .find_map(|item| {
            matches!(item.primitive, Primitive::Arc { .. })
                .then_some(item.element)
                .flatten()
        })
        .expect("a door on the fixture's ground floor");
    harness.state_mut().select(Some(door));
    harness.run();
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let first = disk.last_saved();
    assert!(first.asked);
    assert_eq!(
        first.place,
        Place::path(std::path::Path::new("/chosen/house.h3d"))
    );
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let again = disk.last_saved();
    assert!(!again.asked);
    assert_eq!(again.place, first.place);
}

#[test]
fn an_edit_is_saved_by_itself_where_files_are_the_browser_s_with_autosave_on() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    // The sample is not kept until it is edited.
    assert_eq!(disk.names(), Vec::<String>::new());
    harness.get_by_label("Saved in this browser once edited");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Saved in this browser as Sample house");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    // And each edit after: the undo too.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::Start
    );
}

#[test]
fn an_imported_project_saves_as_a_bundle() {
    // In a browser with autosave on: kept at once, under a name no project kept has.
    let disk = Disk::browser();
    for _ in 0..2 {
        let mut harness = harness_on(Capabilities::default(), Some(fixture_lhzd()), disk.clone());
        autosave(&mut harness);
        open_menu(&mut harness, "File");
        harness.get_by_label("Open…").click();
        harness.run();
    }
    assert_eq!(disk.names(), ["house", "house (2)"]);
    let bundle = disk.kept("house");
    assert!(bundle.project.levels().any(|level| !level.walls.is_empty()));
    // On the desktop: Save as writes a bundle; Save has nothing to write over.
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), Some(fixture_lhzd()), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "File");
    assert!(harness.get_by_label("Save").accesskit_node().is_disabled());
    open_menu(&mut harness, "File");
    harness.get_by_label("Save as…").click();
    harness.run();
    let saved = disk.last_saved();
    assert_eq!(saved.file.name, "house.h3d");
    assert_eq!(
        h3d_core::Bundle::read(&saved.file.bytes).unwrap().project,
        bundle.project
    );
}

#[test]
fn a_late_answer_keeps_each_project_under_its_own_name() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), Some(fixture_lhzd()), disk.clone());
    autosave(&mut harness);
    disk.store().hold();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // The sample opened before the import's answer comes; then edited, its own keeping asked.
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    // A later edit keeps the sample under its own name, never over the house.
    harness.get_by_label("Flip side").click();
    harness.run();
    assert!(
        disk.kept("house")
            .project
            .levels()
            .any(|level| !level.walls.is_empty())
    );
    let sample = disk.kept("Sample house");
    assert_eq!(hinges(&sample), h3d_core::model::HingeEnd::End);
    assert_eq!(
        sample.project.storeys[0].level.openings[0]
            .filling
            .leaf
            .opens,
        h3d_core::model::WallFace::Right
    );
}

#[test]
fn edits_during_the_first_keeping_are_kept_once_it_answers() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    disk.store().hold();
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Flip side").click();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    let opens = disk.kept("Sample house").project.storeys[0].level.openings[0]
        .filling
        .leaf
        .opens;
    assert_eq!(opens, h3d_core::model::WallFace::Right);
}

#[test]
fn kept_is_said_only_once_every_edit_is() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().hold();
    harness.get_by_label("Flip side").click();
    harness.run();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().release_one();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
}

#[test]
fn a_failed_keeping_is_said_and_tried_again() {
    let disk = Disk::browser();
    disk.store().fail(Some("QuotaExceededError"));
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Not saved in this browser");
    harness.get_by_label_contains("QuotaExceededError");
    // Not kept: opening another project asks first, offering an export.
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
    harness.get_by_label("Export first");
    harness.get_by_label("Cancel").click();
    harness.run();
    // The storage back: Save again keeps it, under its name.
    disk.store().fail(None);
    harness.get_by_label("Save again").click();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    // Failing after a first keeping: the next edit tries again, under the same name.
    disk.store().fail(Some("QuotaExceededError"));
    harness.get_by_label("Flip side").click();
    harness.run();
    assert_eq!(status(&harness), "Not saved in this browser");
    disk.store().fail(None);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert_eq!(disk.names(), ["Sample house"]);
}

/// Turns autosave on, from File's In this browser.
fn autosave(harness: &mut Harness<'_, App>) {
    open_menu(harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness.get_by_label("Autosave").click();
    harness.run();
    close_menus(harness);
}

/// The checkbox labelled `name`: a project's in the Manage window, its name also the side panel's heading.
fn checkbox<'h>(harness: &'h Harness<'_, App>, name: &'h str) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label(name)
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::CheckBox)
        .unwrap()
}

/// Opens File's In this browser > Manage….
fn manage(harness: &mut Harness<'_, App>) {
    open_menu(harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness.get_by_label("Manage…").click();
    harness.run();
}

#[test]
fn a_browser_keeps_a_project_only_when_saved_or_with_autosave_on() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    assert!(!harness.state().settings().autosave, "off by default");
    sample_door_selected(&mut harness);
    harness.get_by_label("Not saved in this browser yet");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    // Not kept by the edit: its changes would be lost, the page's close or reload asked about too.
    assert_eq!(disk.names(), Vec::<String>::new());
    assert_eq!(status(&harness), "Changes not saved");
    assert!(*disk.guarded.lock().unwrap());
    // Saved: kept, with the date and time.
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert!(!*disk.guarded.lock().unwrap());
    harness.get_by_label("Last saved 2026-12-09 14:45");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    // The next edit stays unsaved, and is asked about before another project opens.
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Changes not saved");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
    harness.get_by_label("Export first");
    harness.get_by_label("Cancel").click();
    harness.run();
    // Autosave turned on keeps the changes waiting at once, then every edit.
    autosave(&mut harness);
    assert!(harness.state().settings().autosave);
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::Start
    );
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
}

#[test]
fn an_edit_made_while_a_save_is_under_way_stays_unsaved() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    disk.store().hold();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    harness.get_by_label("Flip side").click();
    harness.run();
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Changes not saved");
}

#[test]
fn save_first_keeps_in_the_browser_then_opens_the_other_project() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save first").click();
    harness.run();
    assert_eq!(
        hinges(&disk.kept("Sample house")),
        h3d_core::model::HingeEnd::End
    );
    assert!(harness.query_by_label("Save the changes?").is_none());
    // The other project open: the sample afresh, not kept yet.
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
    harness.get_by_label("Not saved in this browser yet");
}

#[test]
fn the_projects_kept_show_when_they_were_saved() {
    let disk = Disk::browser();
    disk.put("Attic", Some(NOW));
    disk.put("Before dates", None);
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness.get_by_label("Attic");
    harness.get_by_label("2026-12-09 14:45");
    harness.get_by_label("Before dates");
    assert_eq!(harness.query_all_by_label("2026-12-09 14:45").count(), 1);
    // Managed: the one kept before dates says so.
    manage(&mut harness);
    harness.get_by_label("date unknown");
    // Opened, a project kept is named as it is kept, whatever its model said.
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness
        .get_all_by_label("Attic")
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    harness.run();
    assert_eq!(harness.state().project().unwrap().name, "Attic");
}

#[test]
fn several_projects_kept_are_removed_at_once_once_confirmed() {
    let disk = Disk::browser();
    for name in ["Attic", "Barn", "Cellar"] {
        disk.put(name, Some(NOW));
    }
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    manage(&mut harness);
    harness.get_by_label("Attic").click();
    harness.run();
    harness.get_by_label("Cellar").click();
    harness.run();
    harness.get_by_label("Delete the selected…").click();
    harness.run();
    harness.get_by_label("Delete 2 projects?");
    harness.get_by_label("Cancel").click();
    harness.run();
    assert_eq!(disk.names(), ["Attic", "Barn", "Cellar"]);
    harness.get_by_label("Delete the selected…").click();
    harness.run();
    harness.get_by_label("Delete projects").click();
    harness.run();
    assert_eq!(disk.names(), ["Barn"]);
    // Nothing chosen any more: nothing to delete.
    assert!(
        harness
            .get_by_label("Delete the selected…")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_project_kept_is_renamed_never_onto_a_name_taken() {
    let disk = Disk::browser();
    for name in ["Attic", "Barn"] {
        disk.put(name, Some(NOW));
    }
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    manage(&mut harness);
    harness.get_all_by_label("Rename…").next().unwrap().click();
    harness.run();
    // Enter renames, as the Rename button does.
    type_into(&mut harness, "New name", "Barn");
    harness.get_by_label_contains("already taken");
    assert_eq!(disk.names(), ["Attic", "Barn"]);
    // The Rename button, as Enter does.
    harness.get_by_label("New name").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("New name").type_text("Loft");
    harness.run();
    harness.get_by_label("Rename").click();
    harness.run();
    assert_eq!(disk.names(), ["Barn", "Loft"]);
}

#[test]
fn the_project_open_follows_its_new_name_or_its_removal() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    manage(&mut harness);
    harness.get_by_label("Rename…").click();
    harness.run();
    // Enter renames, as the Rename button does.
    type_into(&mut harness, "New name", "Our house");
    assert_eq!(status(&harness), "Saved in this browser as Our house");
    // The project's own name too: its heading, its export.
    assert_eq!(harness.state().project().unwrap().name, "Our house");
    open_menu(&mut harness, "File");
    harness.get_by_label("Export…").click();
    harness.run();
    assert_eq!(disk.last_saved().file.name, "Our house.h3d");
    // Saved again: under its new name, the old one gone.
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(disk.names(), ["Our house"]);
    // Opened again in another session, under its new name.
    let mut again = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut again, "File");
    again.get_by_label("In this browser").click();
    again.run();
    again
        .get_all_by_label("Our house")
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    again.run();
    assert_eq!(again.state().project().unwrap().name, "Our house");
    // Removed while open: its changes are no longer anywhere, and asked about before it closes.
    manage(&mut harness);
    checkbox(&harness, "Our house").click();
    harness.run();
    harness.get_by_label("Delete the selected…").click();
    harness.run();
    harness.get_by_label("Delete project").click();
    harness.run();
    assert_eq!(disk.names(), Vec::<String>::new());
    assert_eq!(status(&harness), "Changes not saved");
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
}

#[test]
fn the_project_open_cannot_be_deleted_while_it_is_being_saved() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    disk.store().hold();
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    manage(&mut harness);
    // Being saved: neither chosen nor renamed, nor taken by Select all.
    assert!(
        checkbox(&harness, "Sample house")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .get_by_label("Rename…")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Select all").click();
    harness.run();
    assert!(
        harness
            .get_by_label("Delete the selected…")
            .accesskit_node()
            .is_disabled()
    );
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Sample house");
    assert!(
        !checkbox(&harness, "Sample house")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn saves_asked_during_a_renaming_go_under_the_new_name() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    sample_door_selected(&mut harness);
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    autosave(&mut harness);
    disk.store().hold();
    manage(&mut harness);
    harness.get_by_label("Rename…").click();
    harness.run();
    type_into(&mut harness, "New name", "Our house");
    // The renaming under way: the row waits for it.
    assert!(
        harness
            .get_by_label("Rename")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Flip hinges").click();
    harness.run();
    assert_eq!(status(&harness), "Saving in this browser…");
    disk.store().release();
    harness.run();
    assert_eq!(status(&harness), "Saved in this browser as Our house");
    assert_eq!(disk.names(), ["Our house"]);
    assert_eq!(
        hinges(&disk.kept("Our house")),
        h3d_core::model::HingeEnd::End
    );
}

#[test]
fn a_name_taken_meanwhile_is_refused_by_the_store() {
    let disk = Disk::browser();
    disk.put("Attic", Some(NOW));
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    // Another tab keeps a Loft after this one listed the projects.
    disk.put("Loft", Some(NOW));
    manage(&mut harness);
    harness.get_by_label("Rename…").click();
    harness.run();
    type_into(&mut harness, "New name", "Loft");
    assert!(harness.query_all_by_label_contains("Loft is taken").count() > 0);
    assert_eq!(disk.names(), ["Attic", "Loft"]);
}

#[test]
fn opening_another_file_asks_before_losing_changes() {
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save the changes?");
    harness.get_by_label("Cancel").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: end side");
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness
        .get_by_label("Open the other project without saving")
        .click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
    // Saved first, then opened.
    harness.get_by_label("Flip hinges").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Save first").click();
    harness.run();
    assert_eq!(
        hinges(&h3d_core::Bundle::read(&disk.last_saved().file.bytes).unwrap()),
        h3d_core::model::HingeEnd::End
    );
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
}

#[test]
fn closing_with_changes_asks_and_quits_once_saved() {
    use egui::{ViewportCommand, ViewportEvent, ViewportId};
    let closed = |harness: &Harness<'_, App>, command: &ViewportCommand| {
        harness
            .output()
            .viewport_output
            .get(&ViewportId::ROOT)
            .is_some_and(|output| output.commands.contains(command))
    };
    let disk = Disk::default();
    let mut harness = harness_on(desktop(), None, disk.clone());
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    harness.step();
    assert!(
        closed(&harness, &ViewportCommand::CancelClose),
        "the close held back"
    );
    harness.run();
    harness.get_by_label("Quit without saving");
    harness.get_by_label("Save first").click();
    harness.step();
    harness.step();
    assert!(
        closed(&harness, &ViewportCommand::Close),
        "closed once saved"
    );
    assert_eq!(
        hinges(&h3d_core::Bundle::read(&disk.last_saved().file.bytes).unwrap()),
        h3d_core::model::HingeEnd::End
    );
}

/// eframe's storage, in memory: what a browser's `localStorage` or the desktop's file holds between sessions.
#[derive(Debug, Default, Clone)]
struct MemoryStorage(BTreeMap<String, String>);

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

#[test]
fn the_settings_are_kept_between_sessions() {
    let mut first = harness_on(Capabilities::default(), None, Disk::browser());
    open_menu(&mut first, "File");
    first.get_by_label("Settings…").click();
    first.run();
    first.get_by_label("AZERTY (Z Q S D)").click();
    first.run();
    first.get_by_label("Close").click();
    first.run();
    autosave(&mut first);
    let mut storage = MemoryStorage::default();
    eframe::App::save(first.state_mut(), &mut storage);
    // Settings kept before autosave was: read without it, off.
    let mut older = storage.clone();
    // The settings' key, beside the directory of assets' (lot 5k).
    let key = older
        .0
        .keys()
        .find(|key| *key == "home3d settings")
        .unwrap()
        .clone();
    let kept = older.0[&key].clone();
    let without = kept.replace(",autosave:true", "");
    assert_ne!(without, kept, "autosave kept: {kept}");
    older.0.insert(key, without);
    let before = Harness::builder().build_eframe(move |cc| {
        App::with_storage(
            cc,
            Box::new(FakePlatform {
                capabilities: Capabilities::default(),
                picked: None,
                disk: Disk::default(),
            }),
            Some(&older),
        )
    });
    assert_eq!(
        before.state().settings().keyboard,
        h3d_app::settings::Keyboard::Azerty
    );
    assert!(!before.state().settings().autosave);
    // The next session starts with them, as eframe hands its storage to the app it builds.
    let next = Harness::builder().build_eframe(move |cc| {
        App::with_storage(
            cc,
            Box::new(FakePlatform {
                capabilities: Capabilities::default(),
                picked: None,
                disk: Disk::default(),
            }),
            Some(&storage),
        )
    });
    assert_eq!(
        next.state().settings().keyboard,
        h3d_app::settings::Keyboard::Azerty
    );
    assert!(next.state().settings().autosave);
    let fresh = harness(Capabilities::default());
    assert_eq!(
        fresh.state().settings().keyboard,
        h3d_app::settings::Keyboard::Qwerty
    );
}

#[test]
fn a_door_selected_in_3d_on_another_storey_flips_its_hinges() {
    // The first floor shown; the ground floor's door selected, as a tap in 3D on the storey below selects it.
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    show_level(&mut harness, "First floor");
    harness.run();
    harness.state_mut().select_in_3d(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: start side");
    harness.get_by_label("Flip hinges").click();
    harness.run();
    harness.get_by_label("Hinges: end side");
    // An edit of the ground floor, undone as any other.
    harness.get_by_label("Undo").click();
    harness.run();
    harness.get_by_label("Hinges: start side");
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

/// A drag in the plan from the model's point `from` to `to`, through a few steps, as a mouse makes it.
fn drag_in_plan(harness: &mut Harness<'static, App>, from: [f64; 2], to: [f64; 2]) {
    let start = harness.state().plan_to_screen(from).unwrap();
    let end = harness.state().plan_to_screen(to).unwrap();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    for step in [0.25, 0.5, 0.75, 1.0] {
        harness.hover_at(start + (end - start) * step);
        harness.run();
    }
    harness.drop_at(end);
    harness.run();
}

/// The ground floor's walls of the project open.
fn ground_walls(harness: &Harness<'static, App>) -> Vec<h3d_core::model::Wall> {
    harness.state().project().unwrap().storeys[0]
        .level
        .walls
        .clone()
}

/// The sample open on its ground floor, in the edit mode.
fn editing_the_sample() -> Harness<'static, App> {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness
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
fn typing_a_wall_s_thickness_sets_it() {
    let mut harness = editing_the_sample();
    // Tall enough for the selection panel's values to be on screen.
    harness.set_size(egui::vec2(1280.0, 1400.0));
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    // Focused, as a tap on it or the keyboard focuses it: it becomes a text field (still a spin button to
    // accessibility), its value selected.
    harness.get_by_label("Thickness (m)").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    // Key by key, as a person types: the value applies once, on Enter.
    for key in ["0", ".", "3"] {
        harness.get_by_label("Thickness (m)").type_text(key);
        harness.run();
    }
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!((ground_walls(&harness)[0].thickness.in_metres() - 0.3).abs() < 1e-9);
    // One edit: one undo gives the thickness back.
    harness.get_by_label("Undo").click();
    harness.run();
    assert!((ground_walls(&harness)[0].thickness.in_metres() - 0.25).abs() < 1e-9);
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
}

#[test]
fn deleting_a_wall_takes_its_openings() {
    let mut harness = editing_the_sample();
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    let level = &harness.state().project().unwrap().storeys[0].level;
    assert!(level.wall(south).is_none());
    assert!(level.openings.iter().all(|opening| opening.wall != south));
    // The selection gone with it; one undo gives both back.
    assert!(
        harness
            .query_by_label(&format!("Id: {}", south.short()))
            .is_none()
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(
        harness.state().project().unwrap(),
        &h3d_core::sample::house()
    );
}

#[test]
fn showing_a_wall_never_edits_it() {
    // A wall far longer than a value's range shows as it is: selecting it records nothing.
    let mut bundle = h3d_core::sample::bundle();
    let mut long = bundle.project.site.walls[0].clone();
    long.id = h3d_core::Id::from_u128(0x10a6);
    long.start = glam::DVec2::new(-20.0, -20.0);
    long.end = glam::DVec2::new(100.0, -20.0);
    bundle.project.site.walls.push(long.clone());
    let file = PickedFile {
        name: "long.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    harness.set_size(egui::vec2(1280.0, 1400.0));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select_in_3d(Some(long.id));
    harness.run();
    assert!(harness.get_by_label("Undo").accesskit_node().is_disabled());
    assert_eq!(
        harness.state().project().unwrap().site.walls.last(),
        Some(&long)
    );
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

#[test]
fn cleaning_up_the_walls_reports_and_undoes_at_once() {
    // The sample's south wall overshooting its corner by a centimetre, as LH3D leaves walls.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[0].level.walls[0].end.x += 0.01;
    let jittered = bundle.project.clone();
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
    harness.get_by_label("Cleaned up: 1 wall end joined");
    assert_eq!(ground_walls(&harness)[0].end, glam::DVec2::new(9.0, 0.0));
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &jittered);
    // Clean, it says so and records nothing.
    harness.get_by_label("Redo").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls").click();
    harness.run();
    harness.get_by_label("The walls are clean already");
    assert_eq!(
        harness.state().project().unwrap().storeys[0].level.walls[0].end,
        glam::DVec2::new(9.0, 0.0)
    );
}

#[test]
fn aligning_with_the_storey_below_reports_and_undoes_at_once() {
    // The sample's first floor's east wall 2 cm east of the ground floor's, as LH3D leaves walls.
    let mut bundle = h3d_core::sample::bundle();
    for end in [0, 1] {
        let wall = &mut bundle.project.storeys[1].level.walls[1];
        if end == 0 {
            wall.start.x += 0.02;
        } else {
            wall.end.x += 0.02;
        }
    }
    let off = bundle.project.clone();
    let file = PickedFile {
        name: "off.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // The ground floor has nothing below it.
    open_menu(&mut harness, "Edit");
    assert!(
        harness
            .get_by_label("Align with the storey below")
            .accesskit_node()
            .is_disabled()
    );
    show_level(&mut harness, "First floor");
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Align with the storey below").click();
    harness.run();
    harness.get_by_label("Aligned with the storey below: 1 wall moved");
    let east = &harness.state().project().unwrap().storeys[1].level.walls[1];
    assert!((east.start.x - 9.0).abs() < 1e-9 && (east.end.x - 9.0).abs() < 1e-9);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &off);
    // Aligned, it says so and records nothing.
    harness.get_by_label("Redo").click();
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Align with the storey below").click();
    harness.run();
    harness.get_by_label("The walls are aligned with the storey below already");
}

#[test]
fn a_wall_selected_upstairs_lines_up_on_the_storey_below_from_the_panel() {
    // The sample's first floor's east wall 20 cm inside the ground floor's: beyond the storey's reach.
    let mut bundle = h3d_core::sample::bundle();
    let east = bundle.project.storeys[1].level.walls[1].id;
    for wall in &mut bundle.project.storeys[1].level.walls {
        for end in [&mut wall.start, &mut wall.end] {
            if (end.x - 9.0).abs() < 1e-9 {
                end.x = 8.8;
            }
        }
    }
    // A wall standing free in the middle of the first floor, over nothing like it.
    let mut free = bundle.project.storeys[1].level.walls[0].clone();
    (free.id, free.start, free.end) = (
        h3d_core::Id::from_u128(9999),
        glam::DVec2::new(2.0, 3.5),
        glam::DVec2::new(4.0, 3.5),
    );
    bundle.project.storeys[1].level.walls.push(free);
    let off = bundle.project.clone();
    let file = PickedFile {
        name: "off.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(file), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    // Absent without a wall selected, and on the ground floor, which has nothing below it.
    assert!(harness.query_by_label("Align with below").is_none());
    let ground_wall = ground_walls(&harness)[1].id;
    harness.state_mut().select(Some(ground_wall));
    harness.run();
    assert!(harness.query_by_label("Align with below").is_none());
    show_level(&mut harness, "First floor");
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Align with below").click();
    harness.run();
    harness.get_by_label("Aligned with the storey below: 3 walls moved");
    let walls = &harness.state().project().unwrap().storeys[1].level.walls;
    assert!((walls[1].start.x - 9.0).abs() < 1e-9 && (walls[1].end.x - 9.0).abs() < 1e-9);
    // Its neighbours stretched to it.
    assert!((walls[0].end.x - 9.0).abs() < 1e-9 && (walls[2].start.x - 9.0).abs() < 1e-9);
    // Lined up, it says so and records nothing.
    harness.get_by_label("Align with below").click();
    harness.run();
    harness.get_by_label("The wall is aligned with the storey below already");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state().project().unwrap(), &off);
    // Over nothing it could line up on: refused, saying why.
    harness
        .state_mut()
        .select(Some(h3d_core::Id::from_u128(9999)));
    harness.run();
    harness.get_by_label("Align with below").click();
    harness.run();
    harness.get_by_label_contains("no wall of the storey below lies under this one");
    assert_eq!(harness.state().project().unwrap(), &off);
    // A room selected: absent.
    let room = harness.state().project().unwrap().storeys[1].level.rooms[0].id;
    harness.state_mut().select(Some(room));
    harness.run();
    assert!(harness.query_by_label("Align with below").is_none());
}

#[test]
fn a_wall_drawn_upstairs_snaps_to_the_storey_below() {
    let mut harness = drawing_walls();
    // The ground floor has none below it.
    assert!(!harness.state_mut().storey_below_drawn());
    show_level(&mut harness, "First floor");
    assert!(harness.state_mut().storey_below_drawn());
    let upper = |harness: &Harness<'static, App>| {
        harness.state().project().unwrap().storeys[1]
            .level
            .walls
            .clone()
    };
    let before = upper(&harness).len();
    // From near the foot of the ground floor's partition, at x = 5.7, which the first floor lacks: onto its end
    // rather than along the first floor's south wall.
    for at in [[5.72, 0.02], [5.0, 3.0], [5.0, 3.0]] {
        tap_model(&mut harness, at);
    }
    let walls = upper(&harness);
    assert_eq!(walls.len(), before + 1);
    assert!(
        (walls[before].start - glam::DVec2::new(5.7, 0.0)).length() < 1e-9,
        "{:?}",
        walls[before].start
    );
    // Left out from View > Layers: neither drawn nor snapped to. Near the partition's head, at (5.7, 7), the first
    // floor's own north wall taken instead.
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness
        .get_by_label("Storey below in the edit mode")
        .click();
    harness.run();
    close_menus(&mut harness);
    assert!(!harness.state_mut().storey_below_drawn());
    for at in [[5.72, 6.98], [5.0, 4.0], [5.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    let walls = upper(&harness);
    assert_eq!(walls.len(), before + 2);
    assert!(
        (walls[before + 1].start - glam::DVec2::new(5.72, 7.0)).length() < 1e-3,
        "{:?}",
        walls[before + 1].start
    );
    // Outside the edit mode, not drawn either.
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(!harness.state_mut().storey_below_drawn());
}

/// A tap in the plan at the model's point `at`.
fn tap_model(harness: &mut Harness<'static, App>, at: [f64; 2]) {
    let pos = harness.state().plan_to_screen(at).unwrap();
    tap(harness, pos);
}

/// The sample in the edit mode, the Wall tool chosen.
fn drawing_walls() -> Harness<'static, App> {
    let mut harness = editing_the_sample();
    harness.get_by_label("Wall").click();
    harness.run();
    harness
}

#[test]
fn a_chain_of_taps_draws_joined_walls() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    // In the living room: an L of two walls, ended by a tap on its last point.
    for at in [[1.0, 2.0], [3.0, 2.0], [3.0, 4.0], [3.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    let (first, second) = (&walls[before], &walls[before + 1]);
    assert!((first.start - glam::DVec2::new(1.0, 2.0)).length() < 0.01);
    assert_eq!(first.end, second.start, "joined");
    assert!((second.end - glam::DVec2::new(3.0, 4.0)).length() < 0.01);
    assert_eq!(
        first.thickness,
        h3d_core::Length::metres(0.2),
        "the tool's thickness"
    );
    // Mitred at their shared end: their footprints share both corners there.
    let footprints = h3d_core::plan::footprints(&walls);
    let (a, b) = (&footprints[before], &footprints[before + 1]);
    assert!(
        (a.end.left - b.start.left).length() < 1e-9
            && (a.end.right - b.start.right).length() < 1e-9
    );
    // The chain ended: the next tap starts another.
    tap_model(&mut harness, [1.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 2);
    // Undo takes back the last wall drawn, one at a time.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before + 1);
}

#[test]
fn a_wall_ending_on_another_s_face_joins_it_in_a_t() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    // From the living room down to the south wall's inner face, a few centimetres off it: snapped onto it.
    for at in [[2.0, 3.0], [2.0, 0.14], [2.0, 0.14]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let new = &walls[before];
    assert!(
        new.end.y <= 0.125 + 1e-9,
        "on the face or the axis: {:?}",
        new.end
    );
    // A T: the new wall's footprint stops at the south wall's face.
    let footprint = &h3d_core::plan::footprints(&walls)[before];
    assert!(
        (footprint.end.left.y - 0.125).abs() < 1e-6 && (footprint.end.right.y - 0.125).abs() < 1e-6,
        "{footprint:?}"
    );
}

#[test]
fn a_typed_length_sets_the_wall_being_drawn() {
    // On a keyboard: the pointer aiming east in the plan, the length typed there, Enter.
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    let east = harness.state().plan_to_screen([2.3, 2.0]).unwrap();
    harness.hover_at(east);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("2.55".to_owned()));
    harness.run();
    // Backspace is the length's, not a Delete of the selection.
    harness.key_press(egui::Key::Backspace);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let new = &walls[before];
    assert!((new.length().in_metres() - 2.5).abs() < 1e-9, "{new:?}");
    assert!(new.direction().dot(glam::DVec2::X) > 0.999, "{new:?}");
}

#[test]
fn a_finger_aims_then_types_the_length_and_the_angle() {
    // On the iPad: no hover; a drag aims, the side panel's fields take the numbers.
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    drag_in_plan(&mut harness, [1.5, 2.5], [3.0, 2.0]);
    // The aim shown: 2 m east.
    let shown = harness
        .get_by_label("Length (m)")
        .accesskit_node()
        .value()
        .unwrap_or_default();
    assert!(shown.starts_with("2.0"), "{shown}");
    let type_in = |harness: &mut Harness<'static, App>, field: &str, text: &str| {
        harness.get_by_label(field).focus();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.get_by_label(field).type_text(text);
        harness.key_press(egui::Key::Enter);
        harness.run();
    };
    type_in(&mut harness, "Length (m)", "1.5");
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    // The first point a tap's, through the screen's f32 points.
    assert!(
        (walls[before].end - glam::DVec2::new(2.5, 2.0)).length() < 1e-5,
        "{:?}",
        walls[before]
    );
    // An angle typed aims the next wall: 90°, north.
    type_in(&mut harness, "Angle (°)", "90");
    type_in(&mut harness, "Length (m)", "2");
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 2);
    assert!(
        (walls[before + 1].end - glam::DVec2::new(2.5, 4.0)).length() < 1e-5,
        "{:?}",
        walls[before + 1]
    );
}

#[test]
fn showing_the_wall_being_drawn_draws_nothing() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let before = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    // Aimed far out of the house, and close to the last point: only shown.
    for at in [[400.0, 2.0], [1.001, 2.0]] {
        let pos = harness.state().plan_to_screen(at).unwrap();
        harness.hover_at(pos);
        harness.run();
    }
    assert_eq!(ground_walls(&harness).len(), before);
}

#[test]
fn the_chain_ends_with_escape_another_level_tool_or_an_undo() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    let starts_afresh = |harness: &mut Harness<'static, App>| {
        let count = ground_walls(harness).len();
        tap_model(harness, [2.0, 5.0]);
        assert_eq!(
            ground_walls(harness).len(),
            count,
            "a tap starts a chain, draws nothing"
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
    };
    tap_model(&mut harness, [1.0, 2.0]);
    harness.key_press(egui::Key::Escape);
    harness.run();
    starts_afresh(&mut harness);
    // Another tool, and back.
    tap_model(&mut harness, [1.0, 2.0]);
    harness.get_by_label("Select").click();
    harness.run();
    harness.get_by_label("Wall").click();
    harness.run();
    starts_afresh(&mut harness);
    // An undo: the wall drawn goes, and its chain with it.
    tap_model(&mut harness, [1.0, 2.0]);
    tap_model(&mut harness, [3.0, 2.0]);
    assert_eq!(ground_walls(&harness).len(), before + 1);
    harness.get_by_label("Undo").click();
    harness.run();
    starts_afresh(&mut harness);
    // Another level: a chain of the ground floor draws nothing on it once the first floor shows.
    tap_model(&mut harness, [1.0, 2.0]);
    show_level(&mut harness, "First floor");
    harness.run();
    tap_model(&mut harness, [3.0, 2.0]);
    show_level(&mut harness, "Ground floor");
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before);
    let upper = harness.state().project().unwrap().storeys[1]
        .level
        .walls
        .len();
    assert_eq!(
        upper,
        h3d_core::sample::house().storeys[1].level.walls.len()
    );
}

#[test]
fn a_wall_drawn_takes_the_tool_s_values_and_steps() {
    let mut harness = drawing_walls();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    for (field, value) in [("Wall thickness (m)", "0.3"), ("Wall height (m)", "3")] {
        harness.get_by_label(field).focus();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.get_by_label(field).type_text(value);
        harness.key_press(egui::Key::Enter);
        harness.run();
    }
    let before = ground_walls(&harness).len();
    // A tap 31° from the last point, 2.003 m away: on 30°, 2 m.
    let from = glam::DVec2::new(1.0, 2.0);
    let at = from + glam::DVec2::from_angle(31f64.to_radians()) * 2.003;
    tap_model(&mut harness, from.into());
    tap_model(&mut harness, at.into());
    let walls = ground_walls(&harness);
    let new = &walls[before];
    assert_eq!(new.thickness, h3d_core::Length::metres(0.3));
    assert_eq!(
        (new.height_start, new.height_end),
        (h3d_core::Length::metres(3.0), h3d_core::Length::metres(3.0))
    );
    let expected = from + glam::DVec2::from_angle(30f64.to_radians()) * 2.0;
    assert!(
        (new.end - expected).length() < 1e-6,
        "{:?} {expected:?}",
        new.end
    );
}

#[test]
fn a_chain_of_one_wall_does_not_close_over_itself() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    for at in [[1.0, 2.0], [3.0, 2.0], [1.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_walls(&harness).len(), before + 1);
    // Ended: the next tap starts a chain.
    tap_model(&mut harness, [2.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 1);
}

#[test]
fn a_closed_chain_joins_its_last_wall_to_its_first() {
    let mut harness = drawing_walls();
    let before = ground_walls(&harness).len();
    for at in [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 4);
    assert_eq!(walls[before + 3].end, walls[before].start, "closed");
    // Closed, the chain ended: a tap starts nothing joined to it.
    tap_model(&mut harness, [2.0, 5.0]);
    assert_eq!(ground_walls(&harness).len(), before + 4);
}

#[test]
fn drawing_a_wall_a_drag_aims_it_rather_than_pans() {
    let mut harness = drawing_walls();
    tap_model(&mut harness, [1.0, 2.0]);
    let start = harness.state().plan_to_screen([1.0, 2.0]).unwrap();
    drag_in_plan(&mut harness, [1.5, 2.5], [3.0, 2.0]);
    assert_eq!(
        harness.state().plan_to_screen([1.0, 2.0]).unwrap(),
        start,
        "the plan stays"
    );
    // Aimed: the side panel shows the wall the drag aims, 2 m east; a tap where the finger lifted draws it.
    let shown = harness
        .get_by_label("Length (m)")
        .accesskit_node()
        .value()
        .unwrap_or_default();
    assert!(shown.starts_with("2.0"), "{shown}");
    tap_model(&mut harness, [3.0, 2.0]);
    let walls = ground_walls(&harness);
    assert!((walls.last().unwrap().end - glam::DVec2::new(3.0, 2.0)).length() < 0.01);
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
struct Dropped(&'static str, Vec<u8>);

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

#[test]
fn a_kept_project_chosen_while_changes_would_be_lost_asks_then_opens_shown() {
    let disk = Disk::browser();
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    autosave(&mut harness);
    sample_door_selected(&mut harness);
    harness.get_by_label("Flip hinges").click();
    harness.run();
    // Kept once, then not: its changes would be lost.
    disk.store().fail(Some("QuotaExceededError"));
    harness.get_by_label("Flip side").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    // The kept one, a button of the menu; the project's name is a heading.
    harness
        .get_all_by_label("Sample house")
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap()
        .click();
    let mut asked = false;
    for _ in 0..12 {
        harness.step();
        let asking = harness.query_by_label("Save the changes?").is_some();
        let opening = harness.query_by_label("Opening Sample house").is_some();
        assert!(!(asking && opening), "one dialog at a time");
        assert!(
            harness.query_by_label("Building the 3D view…").is_none(),
            "nothing built before the answer"
        );
        asked |= asking;
    }
    assert!(asked);
    harness
        .get_by_label("Open the other project without saving")
        .click();
    // The answer opens it, its 3D view built at a step shown.
    let mut building = false;
    for _ in 0..12 {
        harness.step();
        building |= harness.query_by_label("Building the 3D view…").is_some()
            && !harness.state().scene_built();
    }
    assert!(building);
    assert!(harness.state().scene_built());
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Hinges: end side");
}

/// The sample's window, on its east wall from 2.0 m to 3.2 m along it, its sill at 0.9 m, its head at 2.15 m.
fn sample_window() -> h3d_core::Id {
    h3d_core::sample::house().storeys[0].level.openings[1].id
}

/// The sample's ground floor's opening `id`.
fn ground_opening(
    harness: &Harness<'static, App>,
    id: h3d_core::Id,
) -> Option<h3d_core::model::Opening> {
    let level = &harness.state().project()?.storeys[0].level;
    level
        .openings
        .iter()
        .find(|opening| opening.id == id)
        .cloned()
}

/// Types `text` into the field `name` of the side panel, then Enter, each in its frame as a person types.
fn type_into(harness: &mut Harness<'static, App>, name: &str, text: &str) {
    harness.get_by_label(name).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label(name).type_text(text);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
}

#[test]
fn a_tap_on_a_wall_places_a_window() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Window").click();
    harness.run();
    let before = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    // On the north wall, which runs west from (9, 7): 5 m along it.
    tap_model(&mut harness, [4.0, 7.05]);
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    assert_eq!(level.openings.len(), before + 1);
    let window = level.openings.last().unwrap();
    assert_eq!(window.wall, level.walls[2].id);
    assert_eq!(window.filling.kind, h3d_core::model::FillingKind::Window);
    assert_eq!(
        window.filling.asset, None,
        "no mesh named: built from our kit"
    );
    let extent = window.extent().unwrap();
    assert!((extent.start.in_metres() - 4.4).abs() < 1e-4, "{extent:?}");
    assert_eq!(harness.state().selected(), Some(window.id));
    harness.get_by_label("Sill (m)");
    // Off any wall: nothing placed.
    tap_model(&mut harness, [4.0, 3.5]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        before + 1
    );
    // A door, on the partition.
    harness.get_by_label("Door").click();
    harness.run();
    tap_model(&mut harness, [5.7, 5.0]);
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    assert_eq!(
        level.openings.last().unwrap().filling.kind,
        h3d_core::model::FillingKind::Door
    );
    assert_eq!(level.openings.len(), before + 2);
}

#[test]
fn typing_a_sill_raises_the_window() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    type_into(&mut harness, "Sill (m)", "1");
    let extent = ground_opening(&harness, sample_window())
        .unwrap()
        .extent()
        .unwrap();
    assert!((extent.sill.in_metres() - 1.0).abs() < 1e-9, "{extent:?}");
    assert!(
        (extent.head.in_metres() - 2.25).abs() < 1e-9,
        "its height kept: {extent:?}"
    );
    // A width keeps its middle; a height its sill.
    type_into(&mut harness, "Width (m)", "1");
    type_into(&mut harness, "Height (m)", "1.5");
    let extent = ground_opening(&harness, sample_window())
        .unwrap()
        .extent()
        .unwrap();
    assert!((extent.start.in_metres() - 2.1).abs() < 1e-9, "{extent:?}");
    assert!((extent.width.in_metres() - 1.0).abs() < 1e-9, "{extent:?}");
    assert!((extent.head.in_metres() - 2.5).abs() < 1e-9, "{extent:?}");
    // One undo per field: the height's, its head back where the sill left it.
    harness.get_by_label("Undo").click();
    harness.run();
    let extent = ground_opening(&harness, sample_window())
        .unwrap()
        .extent()
        .unwrap();
    assert!((extent.head.in_metres() - 2.25).abs() < 1e-9, "{extent:?}");
    assert!((extent.width.in_metres() - 1.0).abs() < 1e-9, "{extent:?}");
}

#[test]
fn the_hanging_an_imported_mesh_shows_is_said_in_its_panel() {
    // A door with a mesh whose hanging the import could not read (journal/D-005, R-new-hanging): the user says the
    // mesh shows the hanging set, so that flips mirror it from then on.
    let mut bundle = h3d_core::sample::bundle();
    let door = bundle.project.storeys[0]
        .level
        .openings
        .iter_mut()
        .find(|opening| opening.id == sample_door())
        .unwrap();
    door.filling.asset = Some(h3d_core::model::AssetRef::Bundle(
        "meshes/door.glb".to_owned(),
    ));
    door.filling.mesh_hanging = None;
    bundle
        .files
        .insert("meshes/door.glb".to_owned(), b"glTF".to_vec());
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("The 3D shows this hanging").click();
    harness.run();
    let door = ground_opening(&harness, sample_door()).unwrap();
    assert_eq!(door.filling.mesh_hanging, Some(door.filling.leaf));
    assert!(
        harness
            .query_by_label("The 3D shows this hanging")
            .is_none()
    );
    // An edit, undone as any.
    harness.get_by_label("Undo").click();
    harness.run();
    let door = ground_opening(&harness, sample_door()).unwrap();
    assert_eq!(door.filling.mesh_hanging, None);
}

#[test]
fn a_placed_door_has_its_mesh() {
    // Built from the embedded door kit (journal/D-new-asset-library): no mesh named, a mesh drawn.
    let mut harness = editing_the_sample();
    harness.get_by_label("Door").click();
    harness.run();
    tap_model(&mut harness, [5.7, 5.0]);
    let project = harness.state().project().unwrap().clone();
    let door = project.storeys[0].level.openings.last().unwrap();
    assert_eq!(door.filling.kind, h3d_core::model::FillingKind::Door);
    assert_eq!(door.filling.asset, None);
    let solids = h3d_core::solid::project(
        &project,
        &std::collections::BTreeMap::new(),
        h3d_app::library::embedded(),
    );
    assert!(solids[1].of(door.id).count() > 0, "the door drawn in 3D");
}

#[test]
fn changing_the_leaves_of_an_imported_window_builds_ours() {
    // An imported window's mesh shows one leaf: two leaves are ours to build, its mesh dropped
    // (journal/D-new-asset-library); undone, it comes back.
    let mut bundle = h3d_core::sample::bundle();
    let window = bundle.project.storeys[0]
        .level
        .openings
        .iter_mut()
        .find(|opening| opening.id == sample_window())
        .unwrap();
    let mesh = h3d_core::model::AssetRef::Bundle("meshes/window.glb".to_owned());
    window.filling.asset = Some(mesh.clone());
    window.filling.mesh_hanging = Some(window.filling.leaf);
    bundle
        .files
        .insert("meshes/window.glb".to_owned(), b"glTF".to_vec());
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    harness.get_by_label("2 leaves").click();
    harness.run();
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_eq!(window.filling.leaves, 2);
    assert_eq!(window.filling.asset, None, "ours to build");
    assert_eq!(window.filling.mesh_hanging, None);
    assert_eq!(window.filling.fitted, None);
    harness.get_by_label("Undo").click();
    harness.run();
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_eq!(window.filling.asset, Some(mesh));
}

#[test]
fn a_project_kept_in_the_browser_opens_after_its_mesh_comes_back() {
    // An imported window made ours drops its mesh from the model, and an undo names it again: the browser's keeping
    // must still hold it, or the project no longer opens there (journal/D-new-asset-library).
    let mut bundle = h3d_core::sample::bundle();
    let window = bundle.project.storeys[0]
        .level
        .openings
        .iter_mut()
        .find(|opening| opening.id == sample_window())
        .unwrap();
    let mesh = h3d_core::model::AssetRef::Bundle("meshes/window.glb".to_owned());
    window.filling.asset = Some(mesh.clone());
    bundle
        .files
        .insert("meshes/window.glb".to_owned(), b"glTF".to_vec());
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let disk = Disk::browser();
    let mut first = harness_on(Capabilities::default(), Some(picked), disk.clone());
    open_menu(&mut first, "File");
    first.get_by_label("Open…").click();
    first.run();
    open_menu(&mut first, "File");
    first.get_by_label("Save").click();
    first.run();
    // Opened again from the browser's list in another session, its files not yet kept by this one.
    let mut harness = harness_on(Capabilities::default(), None, disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness
        .query_all_by_label("Sample house")
        .last()
        .unwrap()
        .click();
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    harness.get_by_label("2 leaves").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    harness.get_by_label("Undo").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Save").click();
    harness.run();
    let kept = disk.kept("Sample house");
    let window = kept.project.storeys[0]
        .level
        .openings
        .iter()
        .find(|opening| opening.id == sample_window())
        .unwrap();
    assert_eq!(window.filling.asset, Some(mesh));
}

#[test]
fn a_duplicated_window_keeps_its_mesh_and_its_leaves() {
    let mut bundle = h3d_core::sample::bundle();
    let window = &mut bundle.project.storeys[0].level.openings[1];
    window.filling.asset = Some(h3d_core::model::AssetRef::Library("door".to_owned()));
    window.filling.leaves = 2;
    let picked = PickedFile {
        name: "house.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    harness.get_by_label("Duplicate").click();
    harness.run();
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    let copy = level.openings.last().unwrap();
    let window = ground_opening(&harness, sample_window()).unwrap();
    assert_ne!(copy.id, window.id);
    assert_eq!(copy.filling, window.filling, "its mesh and its leaves");
    // Beside it, 10 cm apart.
    assert!((copy.extent().unwrap().start.in_metres() - 3.3).abs() < 1e-9);
    assert_eq!(harness.state().selected(), Some(copy.id));
}

#[test]
fn an_opening_dragged_snaps_to_its_neighbour() {
    let mut harness = editing_the_sample();
    // A second window on the east wall, from 4.5 m to 5.7 m along it.
    harness.get_by_label("Window").click();
    harness.run();
    tap_model(&mut harness, [9.0, 5.1]);
    let added = harness.state().selected().unwrap();
    harness.get_by_label("Select").click();
    harness.run();
    // Dragged down to start 3.25 m along: within reach of the first window's last side, at 3.2 m.
    drag_in_plan(&mut harness, [9.0, 5.1], [9.0, 3.85]);
    let extent = ground_opening(&harness, added).unwrap().extent().unwrap();
    assert!((extent.start.in_metres() - 3.2).abs() < 1e-9, "{extent:?}");
}

#[test]
fn an_opening_tool_s_drag_pans_and_moves_no_wall() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Door").click();
    harness.run();
    let walls = ground_walls(&harness);
    let before = harness.state().plan_to_screen([0.0, 3.5]).unwrap();
    drag_in_plan(&mut harness, [0.0, 3.5], [0.6, 3.5]);
    assert_eq!(ground_walls(&harness), walls);
    let after = harness.state().plan_to_screen([0.0, 3.5]).unwrap();
    assert!(
        (after - before).length() > 10.0,
        "panned: {before:?} {after:?}"
    );
}

#[test]
fn an_opening_placed_cuts_into_no_other_wall() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Window").click();
    harness.run();
    // At the north-east corner: on the east wall, up to the north wall's inner face (7 - 0.125).
    tap_model(&mut harness, [8.99, 6.97]);
    let window = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .last()
        .unwrap()
        .clone();
    let extent = window.extent().unwrap();
    assert!(
        ((extent.start + extent.width).in_metres() - 6.875).abs() < 1e-9,
        "{extent:?}"
    );
    // On the north wall, where the partition stands on it (3.25 to 3.35 m along it): beside it.
    tap_model(&mut harness, [5.7, 7.0]);
    let window = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .last()
        .unwrap()
        .clone();
    let extent = window.extent().unwrap();
    let (first, last) = (
        extent.start.in_metres(),
        (extent.start + extent.width).in_metres(),
    );
    assert!(last <= 3.25 + 1e-9 || first >= 3.35 - 1e-9, "{extent:?}");
    // On the sample's window: refused, saying why.
    let count = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    tap_model(&mut harness, [9.0, 2.6]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        count
    );
    harness.get_by_label_contains("overlap another opening");
}

#[test]
fn hidden_walls_take_no_opening() {
    let mut harness = editing_the_sample();
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Walls").click();
    harness.run();
    harness.get_by_label("Door").click();
    harness.run();
    let count = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        count
    );
    harness.get_by_label_contains("tap on a wall");
}

#[test]
fn command_d_duplicates_the_selected_window() {
    let mut harness = editing_the_sample();
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    let count = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::D);
    harness.run();
    let level = harness.state().project().unwrap().storeys[0].level.clone();
    assert_eq!(level.openings.len(), count + 1);
    assert_eq!(
        harness.state().selected(),
        Some(level.openings.last().unwrap().id)
    );
}

/// The sample's ground floor.
fn ground_level(harness: &Harness<'static, App>) -> h3d_core::model::Level {
    harness.state().project().unwrap().storeys[0].level.clone()
}

/// Whether `polygon` has a corner at `at`, within a nanometre.
fn has_corner(polygon: &h3d_core::geometry::Polygon, at: [f64; 2]) -> bool {
    polygon
        .points()
        .iter()
        .any(|p| p.distance(glam::DVec2::from(at)) < 1e-9)
}

#[test]
fn a_tap_inside_walls_makes_the_room_again_along_their_faces() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Room").click();
    harness.run();
    let living = ground_level(&harness).rooms[0].clone();
    tap_model(&mut harness, [1.0, 1.0]);
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 2, "made again, not added");
    let room = &level.rooms[0];
    assert_eq!((room.id, &room.name), (living.id, &living.name));
    // Down to the walls' inner faces, from the 0.2 m the sample drew.
    assert!(
        has_corner(&room.outline, [0.125, 0.125]) && has_corner(&room.outline, [5.65, 6.875]),
        "{:?}",
        room.outline
    );
    assert_eq!(harness.state().selected(), Some(living.id));
    // In a wall, closing nothing: nothing, and why.
    tap_model(&mut harness, [4.0, 0.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 2);
    harness.get_by_label_contains("tap inside walls");
}

#[test]
fn a_room_drawn_corner_by_corner_closes_on_its_first() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Room").click();
    harness.run();
    harness.get_by_label("Draw corners").click();
    harness.run();
    // Two corners then the first: too few, nothing made.
    for at in [[1.0, 1.0], [3.0, 1.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_level(&harness).rooms.len(), 2);
    assert!(
        harness.query_by_label_contains("cross").is_none(),
        "ended, not refused"
    );
    // Clockwise, as a hand may go: kept counter-clockwise.
    for at in [[1.0, 1.0], [1.0, 3.0], [3.0, 3.0], [3.0, 1.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 3);
    let room = level.rooms.last().unwrap();
    assert_eq!(room.outline.points().len(), 4);
    assert!(
        (room.outline.signed_area() - 4.0).abs() < 1e-6,
        "counter-clockwise: {:?}",
        room.outline
    );
    assert_eq!(harness.state().selected(), Some(room.id));
}

#[test]
fn escape_ends_a_region_being_drawn() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Slab opening").click();
    harness.run();
    for at in [[2.0, 2.0], [3.0, 2.0], [3.0, 3.0]] {
        tap_model(&mut harness, at);
    }
    harness.key_press(egui::Key::Escape);
    harness.run();
    // Ended: a tap on the first corner starts afresh, closing nothing.
    tap_model(&mut harness, [2.0, 2.0]);
    assert_eq!(ground_level(&harness).slab_openings, Vec::new());
}

#[test]
fn a_slab_opening_is_drawn_corner_by_corner() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Slab opening").click();
    harness.run();
    for at in [[2.0, 2.0], [3.0, 2.0], [3.0, 3.0], [2.0, 3.0], [2.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    let level = ground_level(&harness);
    assert_eq!(level.slab_openings.len(), 1);
    assert!((level.slab_openings[0].outline.area() - 1.0).abs() < 1e-6);
    // The slab opened by it, in 3D.
    let slab = |project: &h3d_core::model::Project| -> f64 {
        h3d_core::solid::project(
            project,
            &std::collections::BTreeMap::new(),
            h3d_app::library::embedded(),
        )[1]
        .parts
        .iter()
        .filter(|part| part.surface == h3d_core::solid::Surface::Slab)
        .map(|part| part.mesh.volume())
        .sum()
    };
    let opened = slab(&h3d_core::sample::house()) - slab(harness.state().project().unwrap());
    assert!((opened - 0.2).abs() < 1e-4, "{opened}");
}

#[test]
fn a_room_s_corner_snaps_to_a_wall_corner() {
    let mut harness = editing_the_sample();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    // Its corner at (0.125, 0.2), dragged near the walls' inner corner.
    drag_in_plan(&mut harness, [0.125, 0.2], [0.13, 0.13]);
    let room = ground_level(&harness).rooms[0].clone();
    assert!(
        has_corner(&room.outline, [0.125, 0.125]),
        "{:?}",
        room.outline
    );
}

#[test]
fn the_floor_tool_fills_along_the_walls_and_moves_the_floor_s_corners() {
    let mut harness = editing_the_sample();
    harness.get_by_label("Floor").click();
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(
        has_corner(&outline, [-0.125, -0.125]) && has_corner(&outline, [9.125, 7.125]),
        "{outline:?}"
    );
    // Its corner dragged out: the slab follows, one edit.
    drag_in_plan(&mut harness, [9.125, 7.125], [9.6, 7.6]);
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(!has_corner(&outline, [9.125, 7.125]), "{outline:?}");
    assert!(
        outline
            .points()
            .iter()
            .any(|p| p.distance(glam::DVec2::new(9.6, 7.6)) < 0.05),
        "{outline:?}"
    );
    harness.get_by_label("Undo").click();
    harness.run();
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(has_corner(&outline, [9.125, 7.125]));
}

/// The sample in the edit mode, the Room tool chosen and drawing corners.
fn drawing_rooms() -> Harness<'static, App> {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    harness.get_by_label("Room").click();
    harness.run();
    harness.get_by_label("Draw corners").click();
    harness.run();
    harness
}

#[test]
fn a_room_being_drawn_ends_with_another_tool_another_edit_or_its_last_corner() {
    let mut harness = drawing_rooms();
    let three = [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0]];
    let closes_nothing = |harness: &mut Harness<'static, App>| {
        let rooms = ground_level(harness).rooms.len();
        tap_model(harness, [1.0, 1.0]);
        assert_eq!(
            ground_level(harness).rooms.len(),
            rooms,
            "the outline had ended"
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
    };
    // Another tool, and back.
    for at in three {
        tap_model(&mut harness, at);
    }
    harness.get_by_label("Select").click();
    harness.run();
    harness.get_by_label("Room").click();
    harness.run();
    closes_nothing(&mut harness);
    // Another edit: the sample's door deleted from its panel.
    for at in three {
        tap_model(&mut harness, at);
    }
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    closes_nothing(&mut harness);
    // A tap on its last corner.
    for at in three {
        tap_model(&mut harness, at);
    }
    tap_model(&mut harness, [3.0, 3.0]);
    closes_nothing(&mut harness);
}

#[test]
fn backspace_takes_back_a_corner_and_deletes_nothing() {
    let mut harness = drawing_rooms();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    for at in [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [5.0, 5.0]] {
        tap_model(&mut harness, at);
    }
    harness.key_press(egui::Key::Backspace);
    harness.run();
    assert!(
        ground_level(&harness)
            .rooms
            .iter()
            .any(|room| room.id == living),
        "still there"
    );
    for at in [[1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let room = ground_level(&harness).rooms.last().unwrap().clone();
    assert_eq!(room.outline.points().len(), 4, "{:?}", room.outline);
    assert!(!has_corner(&room.outline, [5.0, 5.0]));
}

#[test]
fn an_outline_whose_sides_cross_is_refused_and_kept() {
    let mut harness = drawing_rooms();
    let rooms = ground_level(&harness).rooms.len();
    // A bow tie.
    for at in [[1.0, 1.0], [3.0, 3.0], [3.0, 1.0], [1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_level(&harness).rooms.len(), rooms);
    harness.get_by_label_contains("its sides cross");
    // Kept: two corners taken back, two others, and it closes.
    for _ in 0..2 {
        harness.key_press(egui::Key::Backspace);
        harness.run();
    }
    for at in [[1.0, 3.0], [1.0, 1.0]] {
        tap_model(&mut harness, at);
    }
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), rooms + 1);
    assert!(level.rooms.last().unwrap().outline.is_simple());
}

#[test]
fn a_floor_s_corner_snaps_to_a_wall_s_outer_corner_and_keeps_the_selection() {
    let mut harness = editing_the_sample();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    harness.get_by_label("Floor").click();
    harness.run();
    // The sample's slab from (0, 0) to (9, 7): its corner near the walls' outer corner, at 0.125 m out.
    drag_in_plan(&mut harness, [9.0, 7.0], [9.12, 7.13]);
    let outline = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(has_corner(&outline, [9.125, 7.125]), "{outline:?}");
    assert_eq!(harness.state().selected(), Some(sample_door()));
    // A tap on a corner, filling nothing: the corner stays where it was dragged.
    tap_model(&mut harness, [9.125, 7.125]);
    let again = harness.state().project().unwrap().storeys[0]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert_eq!(again, outline);
}

#[test]
fn an_upper_floor_fills_over_the_walls_below_too() {
    let mut harness = editing_the_sample();
    show_level(&mut harness, "First floor");
    harness.run();
    // The first floor's east wall deleted: the ground floor's still bears the slab.
    let east = harness.state().project().unwrap().storeys[1].level.walls[1].id;
    harness.state_mut().select(Some(east));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    harness.get_by_label("Floor").click();
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    let outline = harness.state().project().unwrap().storeys[1]
        .floor
        .clone()
        .unwrap()
        .outline;
    assert!(
        has_corner(&outline, [-0.125, -0.125]) && has_corner(&outline, [9.125, 7.125]),
        "{outline:?}"
    );
    // The site has none.
    show_level(&mut harness, "Site");
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    harness.get_by_label_contains("the site has no floor slab");
}

/// Opens the menu bar's menu `name`, to click one of its items next.
fn open_menu(harness: &mut Harness<'_, App>, name: &str) {
    // A menu open takes the click that would open another: closed first, as a tap outside it would.
    if egui::Popup::is_any_open(&harness.ctx) {
        egui::Popup::close_all(&harness.ctx);
        harness.run();
    }
    harness.get_by_label(name).click();
    harness.run();
}

/// Closes the menu open, as a tap outside it would.
fn close_menus(harness: &mut Harness<'_, App>) {
    egui::Popup::close_all(&harness.ctx);
    harness.run();
}

/// Whether the File menu offers the import's report.
fn has_report(harness: &mut Harness<'_, App>) -> bool {
    open_menu(harness, "File");
    let has = harness.query_by_label("Import report…").is_some();
    close_menus(harness);
    has
}

/// Shows the level `name`, from the menu bar's Level menu.
fn show_level(harness: &mut Harness<'_, App>, name: &str) {
    if egui::Popup::is_any_open(&harness.ctx) {
        close_menus(harness);
    }
    harness.get_by_label_contains("Level: ").click();
    harness.run();
    harness.get_by_label(name).click();
    harness.run();
}

#[test]
fn the_menu_bar_holds_the_project_s_actions() {
    let mut harness = harness(Capabilities::default());
    // Not in the side panel any more.
    assert!(harness.query_by_label("Open…").is_none());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…");
    harness.get_by_label("Settings…");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    assert!(harness.state().project().is_some());
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Clean up walls");
    // The selection's edits: a window duplicated, a wall deleted with its openings.
    harness.state_mut().select(Some(sample_window()));
    harness.run();
    let openings = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Duplicate the selection").click();
    harness.run();
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        openings + 1
    );
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    open_menu(&mut harness, "Edit");
    harness.get_by_label("Delete the selection").click();
    harness.run();
    assert!(ground_walls(&harness).iter().all(|wall| wall.id != south));
    // Two layers in a row: the Layers submenu stays open.
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Rooms").click();
    harness.run();
    harness.get_by_label("Dimensions").click();
    harness.run();
    for layer in ["Rooms", "Dimensions"] {
        assert_eq!(
            harness.get_by_label(layer).accesskit_node().toggled(),
            Some(Toggled::False)
        );
    }
    open_menu(&mut harness, "View");
    for item in [
        "Reset views",
        "Walk",
        "Every storey in 3D",
        "Layers",
        "Elements…",
        "Diagnostics…",
    ] {
        harness.get_by_label(item);
    }
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.state_mut().select(Some(sample_door()));
    harness.run();
    show_level(&mut harness, "First floor");
    harness.get_by_label("Level: First floor");
    assert_eq!(
        harness.state().selected(),
        None,
        "a level's selection stays with it"
    );
    // Undo and Redo stay at hand, a tap away.
    harness.get_by_label("Undo");
    harness.get_by_label("Redo");
}

#[test]
fn the_settings_open_in_a_window_and_are_kept() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    harness.get_by_label("Live Home 3D's look").click();
    harness.run();
    harness.get_by_label("Close").click();
    harness.run();
    assert!(
        harness.query_by_label("Live Home 3D's look").is_none(),
        "closed"
    );
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    let chosen = harness
        .get_by_label("Live Home 3D's look")
        .accesskit_node()
        .toggled();
    assert_eq!(chosen, Some(Toggled::True));
}

#[test]
fn a_tap_that_closes_a_menu_does_nothing_else() {
    let mut harness = drawing_walls();
    let walls = ground_walls(&harness).len();
    open_menu(&mut harness, "View");
    // The closing tap starts no chain; the next two, on one point, start one and end it.
    for at in [[2.0, 2.0], [3.0, 2.0], [3.0, 2.0]] {
        tap_model(&mut harness, at);
    }
    assert_eq!(ground_walls(&harness).len(), walls);
    // Outside the edit mode, it selects nothing.
    harness.get_by_label("Edit mode").click();
    harness.run();
    open_menu(&mut harness, "View");
    let centre = plan_centre(&harness);
    tap(&mut harness, centre);
    assert_eq!(harness.state().selected(), None);
}

#[test]
fn the_keys_are_a_menu_s_or_the_settings_while_open() {
    let mut harness = drawing_walls();
    let walls = ground_walls(&harness).len();
    tap_model(&mut harness, [1.0, 2.0]);
    // Escape closing a menu leaves the chain under way.
    open_menu(&mut harness, "View");
    harness.key_press(egui::Key::Escape);
    harness.run();
    tap_model(&mut harness, [3.0, 2.0]);
    assert_eq!(ground_walls(&harness).len(), walls + 1);
    // Backspace with the settings open deletes no selection.
    harness.key_press(egui::Key::Escape);
    harness.run();
    let south = ground_walls(&harness)[0].id;
    harness.state_mut().select(Some(south));
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    harness.key_press(egui::Key::Backspace);
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == south));
}

/// The sample's ground floor's wall `index`.
fn ground_wall(index: usize) -> h3d_core::Id {
    h3d_core::sample::house().storeys[0].level.walls[index].id
}

/// Hides or shows the selected element from the selection panel.
fn toggle_hidden(harness: &mut Harness<'_, App>, id: h3d_core::Id, button: &str) {
    harness.state_mut().select(Some(id));
    harness.run();
    harness.get_by_label(button).click();
    harness.run();
}

#[test]
fn hiding_an_element_takes_it_out_of_the_3d_view() {
    let mut harness = editing_the_sample();
    let all = harness.state_mut().triangles_in_3d().unwrap();
    toggle_hidden(&mut harness, ground_wall(0), "Hide");
    let fewer = harness.state_mut().triangles_in_3d().unwrap();
    assert!(fewer < all, "{fewer} of {all}");
    // Saved with the project, an edit undone as any.
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .hidden
            .contains(&ground_wall(0))
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(all));
    toggle_hidden(&mut harness, ground_wall(0), "Hide");
    toggle_hidden(&mut harness, ground_wall(0), "Show");
    assert_eq!(harness.state_mut().triangles_in_3d(), Some(all));
}

#[test]
fn a_hidden_element_is_greyed_or_gone_in_plan_as_set() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    toggle_hidden(&mut harness, ground_wall(2), "Hide");
    harness.state_mut().select(None);
    harness.run();
    // Greyed, the default: still selectable in plan.
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(harness.state().selected(), Some(ground_wall(2)));
    harness.state_mut().select(None);
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    harness.get_by_label("Gone from the plan").click();
    harness.run();
    harness.get_by_label("Close").click();
    harness.run();
    // Gone: a tap there selects nothing of it; a hidden wall's door goes with it.
    tap_model(&mut harness, [4.0, 7.0]);
    assert_ne!(harness.state().selected(), Some(ground_wall(2)));
    let door_drawn = |harness: &mut Harness<'static, App>| {
        harness
            .state_mut()
            .plan()
            .unwrap()
            .items
            .iter()
            .any(|item| item.element == Some(sample_door()))
    };
    assert!(door_drawn(&mut harness));
    toggle_hidden(&mut harness, ground_wall(0), "Hide");
    assert!(!door_drawn(&mut harness));
    // Nothing to place a door on there.
    harness.get_by_label("Door").click();
    harness.run();
    let openings = harness.state().project().unwrap().storeys[0]
        .level
        .openings
        .len();
    tap_model(&mut harness, [7.0, 0.0]);
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .openings
            .len(),
        openings
    );
    harness.get_by_label_contains("this wall is hidden");
    let drawn = harness
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .any(|item| item.element == Some(ground_wall(2)));
    assert!(!drawn, "not drawn");
}

#[test]
fn the_elements_list_sorts_by_category_or_by_the_mark() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let north = ground_wall(2).short();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // A row's box hides its element.
    let shown = format!("Shown: Wall {north}");
    assert_eq!(
        harness.get_by_label(&shown).accesskit_node().toggled(),
        Some(Toggled::True)
    );
    harness.get_by_label(&shown).click();
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .hidden
            .contains(&ground_wall(2))
    );
    assert_eq!(
        harness.get_by_label(&shown).accesskit_node().toggled(),
        Some(Toggled::False)
    );
    harness.get_by_label_contains(&format!("{north} (hidden)"));
    // The south wall hidden: its door with it, its box not to tick.
    harness
        .get_by_label(&format!("Shown: Wall {}", ground_wall(0).short()))
        .click();
    harness.run();
    let door = sample_door().short();
    let door_box = format!("Shown: Door {door}");
    let row = harness.get_by_label(&door_box);
    assert!(row.accesskit_node().is_disabled());
    assert_eq!(row.accesskit_node().toggled(), Some(Toggled::False));
    harness.get_by_label_contains(&format!("{door} (hidden with its host)"));
    harness
        .get_by_label(&format!("Shown: Wall {}", ground_wall(0).short()))
        .click();
    harness.run();
    // By category, walls first, in their order; hidden first, the north wall above the others.
    let top = |harness: &Harness<'_, App>| {
        harness
            .query_all_by_label_contains("Shown: ")
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .and_then(|node| node.accesskit_node().label())
            .unwrap()
    };
    assert_eq!(
        top(&harness),
        format!("Shown: Wall {}", ground_wall(0).short())
    );
    harness.get_by_label("Hidden first").click();
    harness.run();
    assert_eq!(top(&harness), shown);
    harness.get_by_label("By category").click();
    harness.run();
    assert_eq!(
        top(&harness),
        format!("Shown: Wall {}", ground_wall(0).short())
    );
    // A window hidden alone, its wall shown: their group first.
    harness.get_by_label(&shown).click();
    harness.run();
    let window = format!("Shown: Window {}", sample_window().short());
    harness.get_by_label(&window).click();
    harness.run();
    harness.get_by_label("Hidden first").click();
    harness.run();
    assert_eq!(
        top(&harness),
        format!("Shown: Wall {}", ground_wall(1).short())
    );
}

/// The rows of the Elements window: each label with its rectangle, top first.
fn element_rows(harness: &Harness<'_, App>) -> Vec<(String, egui::Rect)> {
    let mut rows: Vec<(String, egui::Rect)> = harness
        .query_all_by_label_contains(" ")
        .filter(|node| node.accesskit_node().role() != egui::accesskit::Role::CheckBox)
        .filter_map(|node| {
            let label = node.accesskit_node().label()?;
            let kind = ["Wall ", "Door ", "Window ", "Room ", "Dimension "];
            kind.iter()
                .any(|kind| label.starts_with(kind))
                .then(|| (label, node.rect()))
        })
        .collect();
    rows.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    rows
}

#[test]
fn the_elements_list_shows_openings_under_their_wall() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    let rows = element_rows(&harness);
    let at = |short: String| {
        rows.iter()
            .position(|(label, _)| label.contains(&short))
            .unwrap()
    };
    let (south, east, door) = (
        at(ground_wall(0).short()),
        at(ground_wall(1).short()),
        at(sample_door().short()),
    );
    // The door right under the south wall, indented; the east wall after them.
    assert_eq!(door, south + 1, "{rows:#?}");
    assert!(
        rows[door].1.left() > rows[south].1.left() + 4.0,
        "{rows:#?}"
    );
    assert!(east > door);
}

/// The Elements window's list, as the window shows it: from under its order's choice, 360 points tall.
fn list_area(harness: &Harness<'_, App>) -> (f32, f32) {
    let top = harness.get_by_label("Hidden first").rect().bottom();
    (top, top + 362.0)
}

/// Whether the row of the element `id` shows whole in the Elements window's list.
fn row_in_view(harness: &Harness<'_, App>, id: h3d_core::Id) -> bool {
    let (top, bottom) = list_area(harness);
    element_rows(harness)
        .into_iter()
        .find(|(label, _)| label.contains(&id.short()))
        .is_some_and(|(_, rect)| rect.top() >= top && rect.bottom() <= bottom)
}

/// The sample with `count` more walls on its ground floor, identified from `0xa11_0000`, as a file to open.
fn many_walls(count: u128) -> PickedFile {
    let mut bundle = h3d_core::sample::bundle();
    let template = bundle.project.storeys[0].level.walls[0].clone();
    for n in 0..count {
        let mut wall = template.clone();
        wall.id = h3d_core::Id::from_u128(0xa11_0000 + n);
        #[expect(clippy::cast_precision_loss, reason = "a small count")]
        let y = 10.0 + n as f64;
        (wall.start, wall.end) = (glam::DVec2::new(0.0, y), glam::DVec2::new(3.0, y));
        bundle.project.storeys[0].level.walls.push(wall);
    }
    PickedFile {
        name: "many.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    }
}

#[test]
fn the_selected_element_is_shown_in_the_list() {
    // A ground floor of many walls: the last past the list's 200 rows.
    let last = h3d_core::Id::from_u128(0xa11_0000 + 249);
    let mut harness = harness_picking(Capabilities::default(), Some(many_walls(250)));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // Selected first, then the window opened: scrolled to.
    harness.state_mut().select(Some(last));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    harness.run();
    assert!(row_in_view(&harness, last));
    // Rows left out, said before the selection's and after it.
    assert_eq!(
        harness
            .query_all_by_label_contains("more: narrow the search")
            .count(),
        2
    );
    // Scrolled away by hand, then the window opened again: back to it.
    let (top, _) = list_area(&harness);
    let over = egui::pos2(harness.get_by_label("Find").rect().center().x, top + 100.0);
    harness.hover_at(over);
    harness.run();
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 100_000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(!row_in_view(&harness, last), "scrolled away");
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    harness.run();
    assert!(row_in_view(&harness, last));
    // Scrolled away again, the selection cleared, then chosen again: back to it.
    harness.hover_at(over);
    harness.run();
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 100_000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    harness.state_mut().select(None);
    harness.run();
    harness.state_mut().select(Some(last));
    harness.run();
    harness.run();
    assert!(row_in_view(&harness, last));
}

#[test]
fn the_list_finds_a_child_under_its_host_and_deletes_once_sure() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // A door looked for: listed under its wall, the window not; the selection listed all the same.
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    harness.get_by_label("Find").focus();
    harness.get_by_label("Find").type_text("Door");
    harness.run();
    let rows: Vec<String> = element_rows(&harness)
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows[0].contains(&ground_wall(0).short()) && rows[1].contains(&sample_door().short()));
    assert!(rows[2].contains(&ground_wall(2).short()), "{rows:?}");
    harness.get_by_label("Find").focus();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.key_press(egui::Key::Backspace);
    harness.run();
    // The bin asks first; another tap forgets it.
    let north = ground_wall(2);
    let bin = format!("Delete Wall {}", north.short());
    harness.get_by_label(&bin).click();
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
    harness.get_by_label("Hidden first").click();
    harness.run();
    assert!(harness.query_by_label("Sure ?").is_none());
    harness.get_by_label(&bin).click();
    harness.run();
    harness.get_by_label("Sure ?").click();
    harness.run();
    assert!(ground_walls(&harness).iter().all(|wall| wall.id != north));
    // Undone as any deletion.
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
}

#[test]
fn a_row_clicked_in_the_list_stays_where_it_is() {
    let mut harness = harness_picking(Capabilities::default(), Some(many_walls(60)));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // The lowest row shown whole, clicked: selected where it is, the list not scrolled.
    let (top, bottom) = list_area(&harness);
    let (label, before) = element_rows(&harness)
        .into_iter()
        .filter(|(_, rect)| rect.top() >= top && rect.bottom() <= bottom)
        .max_by(|a, b| a.1.top().total_cmp(&b.1.top()))
        .unwrap();
    harness.get_by_label(&label).click();
    harness.run();
    harness.run();
    let after = element_rows(&harness)
        .into_iter()
        .find(|(other, _)| *other == label)
        .unwrap()
        .1;
    assert!(
        (after.top() - before.top()).abs() < 0.5,
        "{before:?} then {after:?}"
    );
    assert!(harness.state().selected().is_some());
}

#[test]
fn a_bin_tapped_twice_in_place_deletes_nothing() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // Every row's bin at the same right edge.
    let bins: Vec<egui::Rect> = harness
        .query_all_by_label_contains("Delete ")
        .map(|node| node.rect())
        .collect();
    assert!(
        bins.len() > 5
            && bins
                .iter()
                .all(|rect| (rect.right() - bins[0].right()).abs() < 0.5),
        "{bins:?}"
    );
    let north = ground_wall(2);
    let bin = format!("Delete Wall {}", north.short());
    let centre = harness.get_by_label(&bin).rect().center();
    // A second tap where the bin was: forgotten, not confirmed.
    harness.get_by_label(&bin).click();
    harness.run();
    harness.get_by_label("Sure ?");
    // Pressed on the window, egui repaints until released: one frame pressed, then released.
    for pressed in [true, false] {
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(centre));
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: centre,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
        harness.step();
    }
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
    assert!(harness.query_by_label("Sure ?").is_none());
    // Escape forgets it too.
    harness.get_by_label(&bin).click();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Sure ?").is_none());
    // Its element deleted elsewhere, then back by an undo: no "Sure ?" with it.
    harness.get_by_label(&bin).click();
    harness.run();
    harness.state_mut().select(Some(north));
    harness.run();
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(ground_walls(&harness).iter().all(|wall| wall.id != north));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();
    assert!(ground_walls(&harness).iter().any(|wall| wall.id == north));
    assert!(harness.query_by_label("Sure ?").is_none());
}

#[test]
fn a_roof_window_has_no_bin_in_the_list() {
    let mut bundle = h3d_core::sample::bundle();
    let roof = &mut bundle.project.storeys[1].level.roofs[0];
    let window = h3d_core::model::RoofWindow {
        id: h3d_core::Id::from_u128(0xf1_0001),
        name: "Skylight".to_owned(),
        outline: vec![
            glam::DVec3::new(2.0, 1.0, 3.0),
            glam::DVec3::new(3.0, 1.0, 3.0),
            glam::DVec3::new(3.0, 2.0, 3.5),
        ],
        asset: None,
    };
    let (roof_id, window_id) = (roof.id, window.id);
    roof.windows.push(window);
    let picked = PickedFile {
        name: "skylight.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    show_level(&mut harness, "First floor");
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    // Under its roof; the roof deletable, the window not alone.
    let rows = element_rows_with(&harness, &["Roof ", "Roof window "]);
    let at = |id: h3d_core::Id| {
        rows.iter()
            .position(|(label, _)| label.contains(&id.short()))
            .unwrap()
    };
    assert_eq!(at(window_id), at(roof_id) + 1, "{rows:#?}");
    harness.get_by_label_contains(&format!("Delete Roof {}", roof_id.short()));
    assert!(
        harness
            .query_by_label(&format!("Delete Roof window {}", window_id.short()))
            .is_none()
    );
}

/// The rows of the Elements window whose label starts with one of `kinds`, top first.
fn element_rows_with(harness: &Harness<'_, App>, kinds: &[&str]) -> Vec<(String, egui::Rect)> {
    let mut rows: Vec<(String, egui::Rect)> = harness
        .query_all_by_label_contains(" ")
        .filter(|node| node.accesskit_node().role() != egui::accesskit::Role::CheckBox)
        .filter_map(|node| {
            let label = node.accesskit_node().label()?;
            kinds
                .iter()
                .any(|kind| label.starts_with(kind))
                .then(|| (label, node.rect()))
        })
        .collect();
    rows.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    rows
}

#[test]
fn the_split_tool_cuts_a_wall_where_tapped() {
    let mut harness = editing_the_sample();
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    let before = ground_walls(&harness).len();
    // On the north wall, which runs west from (9, 7): cut 5 m along it, at x = 4, the tap 3 mm off taken to the
    // centimetre.
    tap_model(&mut harness, [4.003, 7.02]);
    let walls = ground_walls(&harness);
    assert_eq!(walls.len(), before + 1);
    let north = walls.iter().find(|wall| wall.id == ground_wall(2)).unwrap();
    assert!(
        north.end.distance(glam::DVec2::new(4.0, 7.0)) < 1e-6,
        "{north:?}"
    );
    let new = walls
        .iter()
        .find(|wall| wall.start.distance(glam::DVec2::new(4.0, 7.0)) < 1e-6)
        .unwrap();
    assert!(new.end.distance(glam::DVec2::new(0.0, 7.0)) < 1e-9);
    // One undo puts it back whole.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), before);
}

#[test]
fn a_room_is_cut_from_a_wall_s_end_to_the_opposite_wall() {
    let mut harness = drawing_walls();
    // A wall stopping short, from the west wall 2 m into the living room, then the room filled around it.
    for at in [[0.0, 4.0], [2.0, 4.0], [2.0, 4.0]] {
        tap_model(&mut harness, at);
    }
    harness.get_by_label("Room").click();
    harness.run();
    tap_model(&mut harness, [1.0, 1.0]);
    let rooms = ground_level(&harness).rooms.len();
    // From the wall's end to the partition, across: two rooms.
    select_room(&mut harness, "Living room");
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [2.15, 4.0]);
    assert_eq!(
        ground_level(&harness).rooms.len(),
        rooms,
        "a cut begun, nothing cut yet"
    );
    tap_model(&mut harness, [5.6, 4.0]);
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), rooms + 1);
    assert!(chosen_tool(&harness, "Select"), "cut: back to Select");
    let living = level
        .rooms
        .iter()
        .find(|room| room.name == "Living room")
        .unwrap();
    let other = level
        .rooms
        .iter()
        .find(|room| room.name.is_empty())
        .unwrap();
    // Split along y = 4: the living room keeps the larger part.
    assert!(living.outline.area() > other.outline.area());
    assert!(
        other.outline.points().iter().all(|p| p.y >= 4.0 - 1e-6)
            || other.outline.points().iter().all(|p| p.y <= 4.0 + 1e-6)
    );
}

#[test]
fn merge_with_joins_the_room_tapped() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].clone();
    // The living room cut in two, across.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    tap_model(&mut harness, [5.6, 4.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
    // Selected, Merge with…, then the other part tapped.
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    harness.get_by_label_contains("tap a room touching");
    let other = ground_level(&harness)
        .rooms
        .iter()
        .find(|r| r.name.is_empty())
        .unwrap()
        .outline
        .clone();
    let inside = other
        .points()
        .iter()
        .fold(glam::DVec2::ZERO, |sum, p| sum + *p)
        / 4.0;
    tap_model(&mut harness, inside.into());
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 2);
    let merged = level
        .rooms
        .iter()
        .find(|room| room.id == living.id)
        .unwrap();
    assert!(chosen_tool(&harness, "Select"), "merged: back to Select");
    assert!(
        (merged.outline.area() - living.outline.area()).abs() < 1e-6,
        "{:?}",
        merged.outline
    );
    // Asked, then Escape: the next tap selects, merges nothing.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 2);
    assert_ne!(harness.state().selected(), Some(living.id));
    // The living room cut from its south edge at x = 2 to its west edge at y = 4 (clear of the tools over the plan):
    // its south-western corner, the rest of the living room between, too far from the kitchen, refused, saying why.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [2.0, 0.2]);
    tap_model(&mut harness, [0.125, 4.0]);
    let west = ground_level(&harness)
        .rooms
        .iter()
        .find(|r| r.name.is_empty())
        .unwrap()
        .id;
    harness.state_mut().select(Some(west));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [7.0, 3.0]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
    harness.get_by_label_contains("face each other across a wall at most");
    // The kitchen, across the partition from the living room: merged, the floor under the partition.
    harness.state_mut().select(Some(living.id));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [7.0, 3.0]);
    let level = ground_level(&harness);
    assert_eq!(level.rooms.len(), 2);
    assert!(level.rooms.iter().any(|r| r.id == living.id));
    assert!(level.rooms.iter().all(|r| r.name != "Kitchen"));
}

#[test]
fn a_tap_near_a_room_s_edge_begins_its_cut_and_a_hidden_wall_is_not_cut() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    let (walls, rooms) = (
        ground_walls(&harness).len(),
        ground_level(&harness).rooms.len(),
    );
    // A centimetre into the west wall, by the living room's edge (x = 0.125): the room's cut begins.
    tap_model(&mut harness, [0.115, 3.0]);
    assert_eq!(ground_walls(&harness).len(), walls, "no wall cut");
    tap_model(&mut harness, [5.6, 3.0]);
    assert_eq!(ground_level(&harness).rooms.len(), rooms + 1);
    // Hidden, the north wall selected is not to be cut: Split stays greyed.
    toggle_hidden(&mut harness, ground_wall(2), "Hide");
    assert!(harness.get_by_label("Split").accesskit_node().is_disabled());
    assert_eq!(ground_walls(&harness).len(), walls);
}

#[test]
fn a_merge_asked_for_goes_with_its_selection() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].id;
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    tap_model(&mut harness, [5.6, 4.0]);
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    // Another element selected: the merge forgotten; a tap on the other part selects it.
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    tap_model(&mut harness, [3.0, 5.5]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
}

#[test]
fn hidden_rooms_are_neither_cut_nor_merged() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let living = ground_level(&harness).rooms[0].id;
    // The living room cut in two, then its new part hidden: Merge with… finds no room there.
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    tap_model(&mut harness, [5.6, 4.0]);
    let part = ground_level(&harness)
        .rooms
        .iter()
        .find(|r| r.name.is_empty())
        .unwrap()
        .id;
    harness.get_by_label("Select").click();
    harness.run();
    toggle_hidden(&mut harness, part, "Hide");
    harness.state_mut().select(Some(living));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [3.0, 5.5]);
    assert_eq!(ground_level(&harness).rooms.len(), 3);
    harness.get_by_label_contains("no other room there");
    // Hidden, the living room takes no cut: Split stays greyed.
    harness.key_press(egui::Key::Escape);
    harness.run();
    toggle_hidden(&mut harness, living, "Hide");
    assert!(harness.get_by_label("Split").accesskit_node().is_disabled());
    assert!(
        harness
            .get_by_label("Merge with…")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_tap_on_the_selected_wall_s_far_half_cuts_it() {
    // A low window, the plan small, the house clear of the tools floating over its top-left corner.
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1400.0, 600.0));
    harness.run();
    harness.state_mut().select(Some(ground_wall(3)));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    let walls = ground_walls(&harness).len();
    // On the west wall's outer half (its axis at x = 0, the living room's edge at 0.125 the other side).
    tap_model(&mut harness, [-0.08, 3.0]);
    assert_eq!(ground_walls(&harness).len(), walls + 1, "the wall cut");
}

/// Selects the ground floor's room named `name`.
fn select_room(harness: &mut Harness<'static, App>, name: &str) {
    let id = ground_level(harness)
        .rooms
        .iter()
        .find(|room| room.name == name)
        .unwrap()
        .id;
    harness.state_mut().select(Some(id));
    harness.run();
}

/// Whether the tool named `label` is the one chosen.
fn chosen_tool(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_edit_mode_unfolds_its_tools_in_two_groups() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    // Folded, the edit mode's header is no tool among others, and shows none.
    let header = harness.get_by_label("Edit mode");
    assert_eq!(
        header.accesskit_node().role(),
        egui::accesskit::Role::DisclosureTriangle
    );
    assert_eq!(header.accesskit_node().data().is_expanded(), Some(false));
    for tool in ["Select", "Split", "Merge with…", "Add", "Wall", "Floor"] {
        assert!(harness.query_by_label(tool).is_none(), "{tool}");
    }
    // Unfolded, sideways, floating over the plan, which does not move, in two rows beside the header: Select, Split
    // and Merge with…; then Add's tools.
    harness.set_size(egui::vec2(1600.0, 800.0));
    harness.run();
    let corner = harness.state().plan_to_screen([0.0, 0.0]).unwrap();
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert_eq!(
        harness
            .get_by_label("Edit mode")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    assert_eq!(harness.state().plan_to_screen([0.0, 0.0]).unwrap(), corner);
    let rect = |label: &str| harness.get_by_label(label).rect();
    let row = |labels: &[&str]| {
        for pair in labels.windows(2) {
            assert!(rect(pair[1]).left() > rect(pair[0]).right(), "{pair:?}");
            assert!(
                (rect(pair[1]).top() - rect(pair[0]).top()).abs() < 1.0,
                "{pair:?}"
            );
        }
    };
    row(&["Edit mode", "Select", "Split", "Merge with…"]);
    row(&[
        "Add",
        "Wall",
        "Door",
        "Window",
        "Opening",
        "Room",
        "Slab opening",
        "Floor",
    ]);
    assert!(rect("Add").top() >= rect("Select").bottom() - 0.5);
    assert!((rect("Add").left() - rect("Select").left()).abs() < 1.0);
    // Two rows high: nothing under the header but the second row.
    assert!(rect("Floor").bottom() - rect("Edit mode").top() < 3.0 * rect("Select").height());
    assert!(chosen_tool(&harness, "Select"));
    // Fitted, the house clear of the panel.
    let north = harness.state().plan_to_screen([5.0, 7.0]).unwrap();
    assert!(north.y > rect("Floor").bottom(), "{north:?}");
    // Two taps between its tools with the Wall tool draw nothing: the panel takes them.
    let between = |a: &str, b: &str| {
        egui::pos2(
            f32::midpoint(rect(a).right(), rect(b).left()),
            rect(a).center().y,
        )
    };
    let (first, second) = (between("Split", "Merge with…"), between("Wall", "Door"));
    harness.get_by_label("Wall").click();
    harness.run();
    let walls = ground_walls(&harness).len();
    tap(&mut harness, first);
    tap(&mut harness, second);
    assert_eq!(ground_walls(&harness).len(), walls);
    harness.get_by_label("Select").click();
    harness.run();
    harness.set_size(egui::vec2(1280.0, 800.0));
    harness.run();
    let walls = ground_walls(&harness).len();
    // Folded again, the edit mode is off: a tap selects.
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(harness.query_by_label("Wall").is_none());
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(ground_walls(&harness).len(), walls);
    assert_eq!(harness.state().selected(), Some(ground_wall(2)));
}

#[test]
fn split_and_merge_wait_for_a_wall_or_a_room_selected() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let greyed = |harness: &Harness<'_, App>, label: &str| {
        harness.get_by_label(label).accesskit_node().is_disabled()
    };
    // Nothing selected, a door selected: both greyed.
    assert!(greyed(&harness, "Split") && greyed(&harness, "Merge with…"));
    let door = ground_level(&harness).openings[0].id;
    harness.state_mut().select(Some(door));
    harness.run();
    assert!(greyed(&harness, "Split") && greyed(&harness, "Merge with…"));
    // A room: both.
    select_room(&mut harness, "Living room");
    assert!(!greyed(&harness, "Split") && !greyed(&harness, "Merge with…"));
    // A wall: both; Split then cuts that wall and no other.
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    assert!(!greyed(&harness, "Split") && !greyed(&harness, "Merge with…"));
    harness.get_by_label("Split").click();
    harness.run();
    let walls = ground_walls(&harness).len();
    tap_model(&mut harness, [0.0, 3.0]);
    assert_eq!(
        ground_walls(&harness).len(),
        walls,
        "the west wall, not selected"
    );
    harness.get_by_label_contains("not on the selected wall");
    assert!(chosen_tool(&harness, "Split"));
    tap_model(&mut harness, [4.0, 7.0]);
    assert_eq!(ground_walls(&harness).len(), walls + 1);
    // Done, back to Select, the wall still selected.
    assert!(chosen_tool(&harness, "Select"));
    assert_eq!(harness.state().selected(), Some(ground_wall(2)));
    // Chosen, then the selection no longer a wall nor a room: back to Select.
    harness.get_by_label("Split").click();
    harness.run();
    harness.state_mut().select(Some(door));
    harness.run();
    assert!(chosen_tool(&harness, "Select"));
    // Chosen, then Escape: back to Select.
    select_room(&mut harness, "Living room");
    harness.get_by_label("Merge with…").click();
    harness.run();
    assert!(chosen_tool(&harness, "Merge with…"));
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(chosen_tool(&harness, "Select"));
}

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
        ("Window", "Window: tap a wall to place a window there"),
        ("Opening", "Opening: tap a wall to place an opening there"),
        (
            "Floor",
            "Floor: tap inside the walls to fill the storey's floor",
        ),
    ] {
        harness.get_by_label(tool).click();
        harness.run();
        harness.get_by_label_contains(says);
    }
}

#[test]
fn a_cut_under_way_goes_with_its_room_and_escape_ends_it_first() {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let rooms = ground_level(&harness).rooms.len();
    select_room(&mut harness, "Living room");
    harness.get_by_label("Split").click();
    harness.run();
    // Escape during a cut ends the cut, Split kept; a second, back to Select.
    tap_model(&mut harness, [0.2, 4.0]);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(chosen_tool(&harness, "Split"));
    tap_model(&mut harness, [5.6, 4.0]);
    assert_eq!(
        ground_level(&harness).rooms.len(),
        rooms,
        "a new cut begun, none ended"
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(chosen_tool(&harness, "Select"));
    // Another room selected while a cut is drawn: the cut ends, and the next tap on the first room's edge begins one.
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [0.2, 4.0]);
    select_room(&mut harness, "Kitchen");
    select_room(&mut harness, "Living room");
    tap_model(&mut harness, [5.6, 4.0]);
    assert_eq!(
        ground_level(&harness).rooms.len(),
        rooms,
        "the cut ended with its selection"
    );
}

#[test]
fn split_stays_greyed_for_a_wall_the_plan_does_not_show() {
    let mut harness = editing_the_sample();
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Walls").click();
    harness.run();
    close_menus(&mut harness);
    // Selected as the 3D view selects, the Walls layer off in the plan.
    harness.state_mut().select(Some(ground_wall(2)));
    harness.run();
    assert!(harness.get_by_label("Split").accesskit_node().is_disabled());
}

#[test]
fn a_narrow_plan_keeps_the_tools_over_it() {
    // The views stacked, the plan 180 points wide: every tool within the plan, its name
    // on one line, Add's tools on two lines.
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(420.0, 900.0));
    harness.run();
    let [_, plan] = harness.state().view_rects();
    let plan = plan.unwrap();
    let rect = |label: &str| harness.get_by_label(label).rect();
    let line = rect("Select").height();
    for tool in [
        "Select",
        "Split",
        "Merge with…",
        "Add",
        "Wall",
        "Door",
        "Window",
        "Opening",
        "Room",
        "Slab opening",
        "Floor",
    ] {
        assert!(
            plan.contains_rect(rect(tool)),
            "{tool}: {:?} in {plan:?}",
            rect(tool)
        );
        assert!(
            rect(tool).height() <= line + 0.5,
            "{tool}: {:?}",
            rect(tool)
        );
    }
    assert!(rect("Room").top() >= rect("Wall").bottom() - 0.5);
    assert!(
        rect("Room").left() >= rect("Wall").left() - 0.5,
        "{:?} {:?} {:?}",
        rect("Add"),
        rect("Wall"),
        rect("Room")
    );
    // The house clear of the panel, the plan its whole width.
    let (west, east) = (
        harness.state().plan_to_screen([0.0, 7.0]).unwrap(),
        harness.state().plan_to_screen([9.0, 7.0]).unwrap(),
    );
    assert!(east.x - west.x > 100.0, "{west:?} {east:?}");
    assert!(west.y > rect("Floor").bottom(), "{west:?}");
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(harness.query_by_label("Wall").is_none(), "folded");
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

/// Whether the view button labelled `label`, on the menu bar, is the one chosen.
fn views_chosen(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_views_are_chosen_from_the_menu_bar() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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

/// The table added to the sample's ground floor for the furniture's tests: 1.6 by 0.9 m, its middle at (3, 3), 0.4 m
/// above the floor, turned by nothing, drawn by a mesh of the library.
fn table() -> h3d_core::model::Object {
    h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xf0_0001),
        name: "Table".to_owned(),
        asset: Some(h3d_core::model::AssetRef::Library("door".to_owned())),
        position: glam::DVec3::new(3.0, 3.0, 0.4),
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(1.6, 0.9, 0.75),
    }
}

/// The sample with [`table`] on its ground floor, open, in the edit mode.
fn furnished() -> Harness<'static, App> {
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[0].level.objects.push(table());
    let picked = PickedFile {
        name: "furnished.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness
}

/// The ground floor's object `id`.
fn ground_object(harness: &Harness<'static, App>, id: h3d_core::Id) -> h3d_core::model::Object {
    ground_level(harness)
        .objects
        .into_iter()
        .find(|object| object.id == id)
        .unwrap()
}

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

#[test]
fn merge_with_joins_a_wall_in_line() {
    let mut harness = editing_the_sample();
    // The north wall, from (9, 7) to (0, 7), cut at x = 4, then its two parts merged again.
    let north = ground_wall(2);
    harness.state_mut().select(Some(north));
    harness.run();
    harness.get_by_label("Split").click();
    harness.run();
    tap_model(&mut harness, [4.0, 7.0]);
    let walls = ground_walls(&harness).len();
    harness.get_by_label("Merge with…").click();
    harness.run();
    harness.get_by_label_contains("tap a wall in line with the selected one");
    // The south wall, parallel and 7 m away: refused even forced, saying why, the tool kept.
    tap_model(&mut harness, [4.5, 0.0]);
    harness.get_by_label_contains("too far apart or too askew");
    assert_eq!(ground_walls(&harness).len(), walls);
    tap_model(&mut harness, [2.0, 7.0]);
    let after = ground_walls(&harness);
    assert_eq!(after.len(), walls - 1);
    let merged = after.iter().find(|wall| wall.id == north).unwrap();
    assert!(
        merged.end.distance(glam::DVec2::new(0.0, 7.0)) < 1e-9,
        "{merged:?}"
    );
    assert!(chosen_tool(&harness, "Select"));
    // One undo: the two parts again.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_walls(&harness).len(), walls);
}

#[test]
fn a_merge_of_walls_out_of_line_asks_to_be_forced() {
    // The sample's north wall, from (9, 7) to (0, 7), drawn as two walls: to (4, 7), then on to (0, 7.05), 5 cm off.
    let mut bundle = h3d_core::sample::bundle();
    let walls = &mut bundle.project.storeys[0].level.walls;
    let north = walls[2].id;
    let mut west = walls[2].clone();
    west.id = h3d_core::Id::from_u128(0xd3_0001);
    (west.start, west.end) = (glam::DVec2::new(4.0, 7.0), glam::DVec2::new(0.0, 7.05));
    walls[2].end = glam::DVec2::new(4.0, 7.0);
    walls.push(west.clone());
    let picked = PickedFile {
        name: "skewed.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    let count = ground_walls(&harness).len();
    harness.state_mut().select(Some(north));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [2.0, 7.03]);
    // Not merged: why, and Merge with… now Force merge.
    assert_eq!(ground_walls(&harness).len(), count);
    harness.get_by_label_contains("tap Force merge to merge them anyway");
    harness.get_by_label("Force merge").click();
    harness.run();
    let after = ground_walls(&harness);
    assert_eq!(after.len(), count - 1);
    let merged = after.iter().find(|wall| wall.id == north).unwrap();
    assert!(merged.end.distance(west.end) < 1e-9, "{merged:?}");
    assert!(harness.query_by_label("Force merge").is_none());
    // Asked again, then another tap in the plan: the confirmation forgotten.
    harness.get_by_label("Undo").click();
    harness.run();
    harness.state_mut().select(Some(north));
    harness.run();
    harness.get_by_label("Merge with…").click();
    harness.run();
    tap_model(&mut harness, [2.0, 7.03]);
    harness.get_by_label("Force merge");
    tap_model(&mut harness, [4.5, 0.0]);
    assert!(harness.query_by_label("Force merge").is_none());
    // The south wall, 7 m away, is not offered: too far even forced.
    harness.get_by_label_contains("too far apart or too askew");
    // Asked, then Escape, another tool, or another selection: forgotten each time.
    let ask = |harness: &mut Harness<'static, App>| {
        harness.state_mut().select(Some(north));
        harness.run();
        harness.get_by_label("Merge with…").click();
        harness.run();
        tap_model(harness, [2.0, 7.03]);
        harness.get_by_label("Force merge");
    };
    ask(&mut harness);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Force merge").is_none(), "Escape");
    ask(&mut harness);
    harness.get_by_label("Door").click();
    harness.run();
    assert!(
        harness.query_by_label("Force merge").is_none(),
        "another tool"
    );
    ask(&mut harness);
    harness.state_mut().select(Some(ground_wall(0)));
    harness.run();
    assert!(
        harness.query_by_label("Force merge").is_none(),
        "another selection"
    );
}

#[test]
fn the_diagnostics_name_the_view_measured() {
    let mut harness = harness(Capabilities::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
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
    open_menu(&mut harness, "View");
    harness.get_by_label("Every storey in 3D").click();
    harness.run();
    close_menus(&mut harness);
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

/// A `.glb` of a box 0.08 m wide, 0.04 m deep and 0.08 m high, from the origin, its scene describing it with
/// `extras` (journal/D-new-asset-library): an asset as Blender exports one, by hand.
fn box_glb(extras: &str) -> Vec<u8> {
    let corners: [[f32; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [0.08, 0.0, 0.0],
        [0.08, 0.08, 0.0],
        [0.0, 0.08, 0.0],
        [0.0, 0.0, 0.04],
        [0.08, 0.0, 0.04],
        [0.08, 0.08, 0.04],
        [0.0, 0.08, 0.04],
    ];
    let indices: [u32; 36] = [
        0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6, 5,
        0, 4, 7, 0, 7, 3,
    ];
    let mut binary: Vec<u8> = corners
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let positions = binary.len();
    binary.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0],"extras":{extras}}}],"nodes":[{{"mesh":0}}],
        "materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[0.9,0.9,0.9,1]}}}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[0.08,0.08,0.04]}},
        {{"bufferView":1,"componentType":5125,"count":36,"type":"SCALAR"}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{positions}}},
        {{"buffer":0,"byteOffset":{positions},"byteLength":144}}],"buffers":[{{"byteLength":{}}}]}}"#,
        binary.len()
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut glb = Vec::new();
    glb.extend(b"glTF");
    glb.extend(2_u32.to_le_bytes());
    glb.extend(
        u32::try_from(12 + 8 + json.len() + 8 + binary.len())
            .unwrap()
            .to_le_bytes(),
    );
    glb.extend(u32::try_from(json.len()).unwrap().to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(&json);
    glb.extend(u32::try_from(binary.len()).unwrap().to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(&binary);
    glb
}

/// An asset of ours not embedded, named `name`, its scene describing it with `extras`.
fn asset(name: &str, extras: &str) -> PickedFile {
    PickedFile {
        name: format!("{name}.glb"),
        bytes: box_glb(extras),
    }
}

/// A socket: on a wall's face, 0.3 m above the floor.
fn socket() -> PickedFile {
    asset(
        "test-socket",
        r#"{"home3d":{"label":"Test socket","placement":"wall","height":0.3}}"#,
    )
}

/// A zip of a stool (on the floor), a lamp (under the ceiling, round in plan) and the socket.
fn assets_zip() -> PickedFile {
    use std::io::Write as _;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (path, extras) in [
        (
            "furniture/test-stool.glb",
            r#"{"home3d":{"label":"Test stool"}}"#,
        ),
        (
            "lights/test-lamp.glb",
            r#"{"home3d":{"label":"Test lamp","placement":"ceiling","symbol":"round"}}"#,
        ),
        (
            "electrical/test-socket.glb",
            r#"{"home3d":{"label":"Test socket","placement":"wall","height":0.3}}"#,
        ),
    ] {
        zip.start_file(path, options).unwrap();
        zip.write_all(&box_glb(extras)).unwrap();
    }
    PickedFile {
        name: "assets.zip".to_owned(),
        bytes: zip.finish().unwrap().into_inner(),
    }
}

/// The sample open in the edit mode, `asset` imported through File's Import assets….
fn editing_with_an_import(asset: PickedFile, capabilities: Capabilities) -> Harness<'static, App> {
    let mut harness = harness_picking(capabilities, Some(asset));
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Import assets…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness
}

/// The Object tool chosen, and in the catalogue the asset labelled `label`.
fn choose_in_catalogue(harness: &mut Harness<'static, App>, label: &str) {
    harness.get_by_label("Object").click();
    harness.run();
    // Searched first: a long catalogue scrolls, and a tap reaches only what is shown.
    type_into(harness, "Search", label);
    harness.get_by_label(label).click();
    harness.run();
}

#[test]
fn the_catalogue_lists_its_categories_and_searches() {
    let mut harness = editing_with_an_import(socket(), Capabilities::default());
    harness.get_by_label("Object").click();
    harness.run();
    // The embedded tree under its category, the socket imported under its own; no kit, which no one places.
    harness.get_by_label("garden / trees");
    harness.get_by_label("Broadleaf tree");
    harness.get_by_label("Imported");
    harness.get_by_label("Test socket");
    assert!(harness.query_by_label("openings").is_none());
    type_into(&mut harness, "Search", "tree");
    harness.get_by_label("Broadleaf tree");
    assert!(harness.query_by_label("Test socket").is_none());
}

#[test]
fn a_tap_places_the_chosen_object_on_the_floor() {
    let mut harness = editing_with_an_import(assets_zip(), Capabilities::default());
    let before = ground_level(&harness).objects.len();
    choose_in_catalogue(&mut harness, "Test stool");
    tap_model(&mut harness, [3.0, 3.0]);
    let level = ground_level(&harness);
    assert_eq!(level.objects.len(), before + 1);
    let stool = level.objects.last().unwrap();
    assert_eq!(
        stool.asset,
        Some(h3d_core::model::AssetRef::Library("test-stool".to_owned()))
    );
    assert!(
        stool
            .position
            .truncate()
            .distance(glam::DVec2::new(3.0, 3.0))
            < 0.05
    );
    assert_eq!(stool.position.z, 0.0);
    // Its box its mesh's bounds: 0.08 wide, 0.04 deep (glTF's z), 0.08 high (glTF's y).
    assert!(
        (stool.size - glam::DVec3::new(0.08, 0.04, 0.08)).length() < 1e-6,
        "{}",
        stool.size
    );
    assert_eq!(stool.name, "Test stool");
    assert_eq!(harness.state().selected(), Some(stool.id));
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_level(&harness).objects.len(), before);
}

#[test]
fn a_tree_goes_on_the_site_whatever_the_storey_shown() {
    let mut harness = editing_with_an_import(socket(), Capabilities::default());
    let site = harness.state().project().unwrap().site.objects.len();
    choose_in_catalogue(&mut harness, "Broadleaf tree");
    tap_model(&mut harness, [3.0, 3.0]);
    let project = harness.state().project().unwrap();
    assert_eq!(project.site.objects.len(), site + 1);
    let tree = project.site.objects.last().unwrap();
    assert_eq!(tree.position.z, 0.0);
    // Embedded: not copied into the project.
    assert!(
        !harness
            .state()
            .files()
            .unwrap()
            .contains_key("library/broadleaf-tree.glb")
    );
}

#[test]
fn a_site_object_is_selected_moved_and_deleted_from_a_storey_s_plan() {
    // The site's objects (trees, the car) are drawn under the storey shown: a tap there selects one, a drag moves it
    // and Delete removes it; dragged, it stands against the storey's walls, those the plan shows (journal/D-009,
    // R-new-siteobjects). A bush of the site, just west of the sample's house.
    let mut bundle = h3d_core::sample::bundle();
    let bush = h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xb0),
        name: "Bush".to_owned(),
        asset: None,
        position: glam::DVec3::new(-0.8, 3.5, 0.0),
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(1.0, 1.0, 1.0),
    };
    bundle.project.site.objects.push(bush.clone());
    let picked = PickedFile {
        name: "garden.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(picked), Disk::default());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    // The plan alone, the house and its west side in sight.
    harness.get_by_label("Plan view").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    let site =
        |harness: &Harness<'static, App>| harness.state().project().unwrap().site.objects.clone();
    tap_model(&mut harness, [-0.8, 3.5]);
    assert_eq!(harness.state().selected(), Some(bush.id));
    harness.get_by_label_contains("drag the object's handle to turn it");
    drag_in_plan(&mut harness, [-0.8, 3.5], [-1.8, 3.0]);
    let moved = site(&harness)
        .into_iter()
        .find(|object| object.id == bush.id)
        .unwrap();
    assert!(
        moved
            .position
            .truncate()
            .distance(glam::DVec2::new(-1.8, 3.0))
            < 0.05,
        "{moved:?}"
    );
    assert_eq!(harness.state().selected(), Some(bush.id));
    // The site no longer drawn under the storey: nothing of it to select, and the selection goes.
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Site under storeys").click();
    harness.run();
    assert_eq!(harness.state().selected(), None);
    close_menus(&mut harness);
    tap_model(&mut harness, [-1.8, 3.0]);
    assert_eq!(harness.state().selected(), None);
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    harness.get_by_label("Site under storeys").click();
    harness.run();
    close_menus(&mut harness);
    tap_model(&mut harness, [-1.8, 3.0]);
    assert_eq!(harness.state().selected(), Some(bush.id));
    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(site(&harness).iter().all(|object| object.id != bush.id));
}

#[test]
fn a_lamp_hangs_under_its_storey_s_ceiling() {
    let mut harness = editing_with_an_import(assets_zip(), Capabilities::default());
    choose_in_catalogue(&mut harness, "Test lamp");
    tap_model(&mut harness, [3.0, 3.0]);
    let project = harness.state().project().unwrap();
    let lamp = project.storeys[0].level.objects.last().unwrap();
    let height = project.storeys[0].height.in_metres();
    assert!((lamp.position.z - (height - lamp.size.z)).abs() < 1e-9);
}

#[test]
fn a_socket_placed_on_a_wall_stands_on_its_face() {
    let mut harness = editing_with_an_import(socket(), Capabilities::default());
    choose_in_catalogue(&mut harness, "Test socket");
    // Near the north wall's inner face, which runs west from (9, 7).
    tap_model(&mut harness, [4.0, 6.85]);
    let level = ground_level(&harness);
    let wall = &level.walls[2];
    let socket = level.objects.last().unwrap();
    assert_eq!(socket.position.z, 0.3, "at its height above the floor");
    let off = (socket.position.truncate() - wall.start)
        .perp_dot(wall.direction())
        .abs();
    let expected = wall.thickness.in_metres() / 2.0 + socket.size.y / 2.0;
    assert!((off - expected).abs() < 1e-9, "{off} != {expected}");
    // Its back against the face: its front, its own -y, facing the room.
    let front =
        glam::DVec2::from_angle(socket.rotation.in_radians()).rotate(glam::DVec2::new(0.0, -1.0));
    assert!(front.dot(glam::DVec2::new(0.0, -1.0)) > 0.999, "{front}");
    // Imported, not embedded: carried by the project.
    assert!(
        harness
            .state()
            .files()
            .unwrap()
            .contains_key("library/test-socket.glb")
    );
}

#[test]
fn replace_with_keeps_the_place_and_the_turn() {
    let mut harness = furnished();
    harness.state_mut().select(Some(table().id));
    harness.run();
    harness.get_by_label("Replace with…").click();
    harness.run();
    // Its size the new asset's, not kept.
    harness.get_by_label("Keep its size").click();
    harness.run();
    harness.get_by_label("Broadleaf tree").click();
    harness.run();
    let replaced = ground_object(&harness, table().id);
    assert_eq!(
        replaced.asset,
        Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned()
        ))
    );
    assert_eq!(replaced.position, table().position);
    assert_eq!(replaced.rotation, table().rotation);
    let size = h3d_app::library::embedded()
        .get("broadleaf-tree")
        .unwrap()
        .size()
        .unwrap();
    assert!((replaced.size - size).length() < 1e-9);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_object(&harness, table().id), table());
}

#[test]
fn a_project_using_an_imported_asset_opens_without_it() {
    // Saved with its copy of the lamp, opened where the lamp was never imported: listed, and round in plan.
    let mut harness = editing_with_an_import(assets_zip(), desktop());
    choose_in_catalogue(&mut harness, "Test lamp");
    tap_model(&mut harness, [3.0, 3.0]);
    let id = ground_level(&harness).objects.last().unwrap().id;
    let bytes = {
        let project = harness.state().project().unwrap().clone();
        let files = harness.state().files().unwrap().clone();
        h3d_core::Bundle { project, files }.write_pruned().unwrap()
    };
    let picked = PickedFile {
        name: "lit.h3d".to_owned(),
        bytes,
    };
    let mut again = harness_picking(desktop(), Some(picked));
    open_menu(&mut again, "File");
    again.get_by_label("Open…").click();
    again.run();
    assert!(
        again
            .state()
            .files()
            .unwrap()
            .contains_key("library/test-lamp.glb")
    );
    let outline = again
        .state_mut()
        .plan()
        .unwrap()
        .items
        .iter()
        .filter(|item| item.element == Some(id))
        .find_map(|item| match &item.primitive {
            h3d_core::plan::Primitive::Line { points, .. } => Some(points.len()),
            _ => None,
        });
    assert_eq!(
        outline,
        Some(32),
        "the lamp round in plan, from the project's copy"
    );
    again.get_by_label("Edit mode").click();
    again.run();
    again.get_by_label("Object").click();
    again.run();
    again.get_by_label("Test lamp");
}

#[test]
fn an_imported_asset_is_listed_in_the_next_session() {
    // In a browser, kept in its storage; on the desktop, in the app's data folder (journal/D-new-asset-library).
    for (disk, capabilities) in [
        (Disk::browser(), Capabilities::default()),
        (Disk::default(), desktop()),
    ] {
        let mut first = harness_on(capabilities, Some(socket()), disk.clone());
        open_menu(&mut first, "File");
        first.get_by_label("Import assets…").click();
        first.run();
        let mut next = harness_on(capabilities, None, disk.clone());
        open_menu(&mut next, "File");
        next.get_by_label("Open the sample house").click();
        next.run();
        next.get_by_label("Edit mode").click();
        next.run();
        next.get_by_label("Object").click();
        next.run();
        next.get_by_label("Test socket");
    }
}

#[test]
fn a_directory_of_assets_is_read_at_start() {
    // Natively, a directory named in the settings, read in place: kept as its name, read again at each start.
    let disk = Disk::default();
    disk.directories.lock().unwrap().insert(
        "/home/assets".to_owned(),
        vec![(
            "lights/test-lamp.glb".to_owned(),
            box_glb(r#"{"home3d":{"label":"Test lamp","placement":"ceiling"}}"#),
        )],
    );
    let mut first = harness_on(desktop(), None, disk.clone());
    open_menu(&mut first, "File");
    first.get_by_label("Settings…").click();
    first.run();
    type_into(&mut first, "Assets directory", "/home/assets");
    first.get_by_label("Close").click();
    first.run();
    // Read on Close, this session already.
    open_menu(&mut first, "File");
    first.get_by_label("Open the sample house").click();
    first.run();
    first.get_by_label("Edit mode").click();
    first.run();
    first.get_by_label("Object").click();
    first.run();
    first.get_by_label("Test lamp");
    let mut storage = MemoryStorage::default();
    eframe::App::save(first.state_mut(), &mut storage);
    let mut next = Harness::builder()
        .with_size((1280.0, 800.0))
        .build_eframe(move |cc| {
            App::with_storage(
                cc,
                Box::new(FakePlatform {
                    capabilities: desktop(),
                    picked: None,
                    disk: disk.clone(),
                }),
                Some(&storage),
            )
        });
    next.run();
    open_menu(&mut next, "File");
    next.get_by_label("Open the sample house").click();
    next.run();
    next.get_by_label("Edit mode").click();
    next.run();
    next.get_by_label("Object").click();
    next.run();
    next.get_by_label("lights");
    next.get_by_label("Test lamp");
}

#[test]
fn replace_with_can_keep_the_size() {
    // One of ours in the exact place of one of LH3D's (a carport, a pond): its box kept, the mesh scaled onto it.
    let mut harness = furnished();
    harness.state_mut().select(Some(table().id));
    harness.run();
    harness.get_by_label("Replace with…").click();
    harness.run();
    type_into(&mut harness, "Search", "tree");
    harness.get_by_label("Broadleaf tree").click();
    harness.run();
    let replaced = ground_object(&harness, table().id);
    assert_eq!(
        replaced.asset,
        Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned()
        ))
    );
    assert_eq!(
        replaced.size,
        table().size,
        "its box kept, as asked by default"
    );
    assert_eq!(replaced.position, table().position);
}

#[test]
fn a_detailed_library_is_read_from_the_settings() {
    // Natively, the detailed exports `cargo xtask assets --detail` builds, read from a directory the settings name,
    // stand in for the assets of their names (journal/D-new-asset-library, R1).
    let disk = Disk::default();
    disk.directories.lock().unwrap().insert(
        "/home3d/assets-hd".to_owned(),
        vec![(
            "garden/trees/broadleaf-tree.glb".to_owned(),
            box_glb(r#"{"home3d":{"kind":"tree","label":"Broadleaf tree"}}"#),
        )],
    );
    // The sample with a tree of ours, its 3D view's triangles counted before and after the directory is read.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.site.objects.push(h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xdd),
        name: "Broadleaf tree".to_owned(),
        asset: Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned(),
        )),
        position: glam::DVec3::new(15.0, 15.0, 0.0),
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(6.0, 6.0, 7.0),
    });
    let picked = PickedFile {
        name: "garden.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_on(desktop(), Some(picked), disk.clone());
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    let low = harness.state_mut().triangles_in_3d().unwrap();
    let generation = harness.state_mut().scene_generation();
    open_menu(&mut harness, "File");
    harness.get_by_label("Settings…").click();
    harness.run();
    type_into(
        &mut harness,
        "Detailed assets directory",
        "/home3d/assets-hd",
    );
    harness.get_by_label("Close").click();
    harness.run();
    // The scene built again with the detailed tree, a box of 12 triangles rather than the broadleaf's hundreds.
    let detailed = harness.state_mut().triangles_in_3d().unwrap();
    assert!(detailed < low, "{detailed} triangles, {low} before");
    // A new generation, by which the renderer uploads the scene: the same one would leave the low tree on the GPU.
    assert_ne!(harness.state_mut().scene_generation(), generation);
    let library = harness.state_mut().library().clone();
    assert!(library.detailed_export("broadleaf-tree").is_some());
    // Drawn with it: the detailed export's colour, not the low one's.
    let tree = h3d_core::model::Object {
        id: h3d_core::Id::from_u128(0xdd),
        name: String::new(),
        asset: Some(h3d_core::model::AssetRef::Library(
            "broadleaf-tree".to_owned(),
        )),
        position: glam::DVec3::ZERO,
        rotation: h3d_core::units::Angle::ZERO,
        size: glam::DVec3::new(6.0, 6.0, 7.0),
    };
    let level = h3d_core::model::Level {
        objects: vec![tree],
        ..h3d_core::model::Level::default()
    };
    let solids = h3d_core::solid::level(
        &level,
        h3d_core::Length::ZERO,
        None,
        &std::collections::BTreeMap::new(),
        &[],
        &library,
    );
    let grey = h3d_core::model::Colour::linear([0.9, 0.9, 0.9, 1.0]);
    assert_ne!(solids.parts.len(), 0);
    assert!(solids.parts.iter().all(|part| part.colour == Some(grey)));
}
