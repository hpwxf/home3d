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
    Capabilities, Delivery, Format, Inbox, KeptEntry, PickedFile, Place, Platform, SavedAt, Store,
};

mod annotations;
mod catalogue;
mod edit_mode;
mod elements;
mod exporting;
mod kept;
mod languages;
mod layers;
mod levels;
mod materials;
mod menus;
mod objects;
mod openings;
mod panel;
mod projects;
mod regions;
mod roofs;
mod saving;
mod select;
mod split_levels;
mod splits;
mod stairs;
mod status;
mod storeys;
mod underlays;
mod views;
mod walls;

/// A platform whose capabilities the test chooses, whose file picker hands over a chosen file (from `/picked`, where
/// Save may write a bundle again, as the desktop's would), and which writes into memory: the files saved, and the
/// projects kept when it acts as a browser.
#[derive(Debug)]
struct FakePlatform {
    capabilities: Capabilities,
    picked: Option<PickedFile>,
    disk: Disk,
    /// The languages the platform prefers, as a browser lists them: none, so that the UI tests read in English.
    languages: Vec<String>,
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
    /// Whether a finger pressed a field the user types into, as the app last told the page (9w).
    field_pressed: Arc<Mutex<bool>>,
    /// The formats the drawings exported were handed over in, in order (lot 6f).
    exported: Arc<Mutex<Vec<Format>>>,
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
            let why = h3d_app::platform::Failure::NotKept {
                name: name.to_owned(),
                cause: why,
            };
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
                    why: h3d_app::platform::Failure::NotRenamed {
                        name: from.to_owned(),
                        cause: format!("{to} is taken"),
                    },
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
                    why: h3d_app::platform::Failure::NotRenamed {
                        name: from.to_owned(),
                        cause: format!("{from} is not kept"),
                    },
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

    fn text_field_pressed(&self, pressed: bool) {
        *self.disk.field_pressed.lock().unwrap() = pressed;
    }

    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    fn preferred_languages(&self) -> Vec<String> {
        self.languages.clone()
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

    /// To the file the "dialog" chooses, as `save_file` does, said as exported.
    fn export_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        format: Format,
        inbox: &Inbox,
        _ctx: &egui::Context,
    ) {
        self.disk.exported.lock().unwrap().push(format);
        self.disk.saved.lock().unwrap().push(Saved {
            file: PickedFile {
                name: name.to_owned(),
                bytes,
            },
            place: Place::path(&std::path::Path::new("/chosen").join(name)),
            asked: true,
        });
        inbox.deliver(Delivery::Exported(name.to_owned()));
    }

    fn now(&self) -> Option<SavedAt> {
        Some(NOW)
    }

    /// The real writer, where the test's capabilities say the platform writes PDF.
    fn write_pdf(&self, sheet: &h3d_core::sheet::Sheet) -> Option<Result<Vec<u8>, String>> {
        self.capabilities
            .pdf
            .then(|| h3d_print::pdf::write(sheet).map_err(|error| error.to_string()))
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
                    languages: Vec::new(),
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
    zip.write_all(include_bytes!("../../../h3d-lh3d/tests/fixtures/house.xml"))
        .unwrap();
    PickedFile {
        name: "house.lhzd".to_owned(),
        bytes: zip.finish().unwrap().into_inner(),
    }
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

/// The middle of the plan view: the right half of what the side panel leaves, the window being wider than high.
fn plan_centre(harness: &Harness<'static, App>) -> egui::Pos2 {
    let screen = harness.ctx.content_rect();
    egui::pos2(
        screen.right() - (screen.width() - 248.0) / 4.0,
        screen.center().y,
    )
}

/// Opens the sample house from the File menu, then shows its ground floor, a project opening on its site; unless the
/// question before changes are lost waits for an answer.
fn open_sample(harness: &mut Harness<'_, App>) {
    open_demo(harness, "A sample house");
    if harness.query_by_label("Save the changes?").is_none() {
        show_level(harness, "Ground floor");
    }
}

/// The sample's front door, selected on the ground floor shown.
fn sample_door_selected(harness: &mut Harness<'_, App>) -> h3d_core::Id {
    open_sample(harness);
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

/// Turns autosave on, from File's In this browser.
fn autosave(harness: &mut Harness<'_, App>) {
    open_menu(harness, "File");
    harness.get_by_label("In this browser").click();
    harness.run();
    harness.get_by_label("Autosave").click();
    harness.run();
    close_menus(harness);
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
    open_sample(&mut harness);
    harness.get_by_label("Edit mode").click();
    harness.run();
    harness
}

/// A tap in the plan at the model's point `at`.
fn tap_model(harness: &mut Harness<'static, App>, at: [f64; 2]) {
    let pos = harness.state().plan_to_screen(at).unwrap();
    tap(harness, pos);
}

/// The sample in the edit mode, the Wall tool chosen.
fn drawing_walls() -> Harness<'static, App> {
    let mut harness = editing_the_sample();
    choose(&mut harness, "Wall");
    harness.run();
    harness
}

/// The sample's window, on its east wall from 2.0 m to 3.2 m along it, its sill at 0.9 m, its head at 2.15 m.
fn sample_window() -> h3d_core::Id {
    h3d_core::sample::house().storeys[0].level.openings[1].id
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

/// The sample's ground floor.
fn ground_level(harness: &Harness<'static, App>) -> h3d_core::model::Level {
    harness.state().project().unwrap().storeys[0].level.clone()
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

/// Opens the demo `name` from File > Demos.
fn open_demo(harness: &mut Harness<'_, App>, name: &str) {
    open_menu(harness, "File");
    harness.get_by_label("Demos").click();
    harness.run();
    harness.get_by_label(name).click();
    harness.run();
}

/// Closes the menu open, as a tap outside it would.
fn close_menus(harness: &mut Harness<'_, App>) {
    egui::Popup::close_all(&harness.ctx);
    harness.run();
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

/// The tool adding `kind` chosen in the edit mode's panel: Add, unless chosen already, then the kind (lot 9y).
fn choose(harness: &mut Harness<'_, App>, kind: &str) {
    if !chosen_tool(harness, "Add") {
        harness.get_by_label("Add").click();
        harness.run();
    }
    harness.get_by_label(kind).click();
    harness.run();
}

/// Shows or hides the plan's family `name` from View > Plan content, the menu closed after.
fn toggle_family(harness: &mut Harness<'_, App>, name: &str) {
    open_menu(harness, "View");
    harness.get_by_label("Plan content").click();
    harness.run();
    harness.get_by_label(name).click();
    harness.run();
    close_menus(harness);
}

/// Shows or hides a level in a view by its eye in the Storeys window ("Site in plan"), opened from View for it, then
/// closed (lot 9y).
fn toggle_eye(harness: &mut Harness<'_, App>, name: &str) {
    open_storeys(harness);
    harness.get_by_label(name).click();
    harness.run();
    // Its own close button: another window may be open beside it.
    let follow = harness.get_by_label("Follow the level shown").rect();
    harness
        .query_all_by_label("Close window")
        .filter(|close| close.rect().top() < follow.top())
        .min_by(|a, b| {
            let off = |rect: egui::Rect| (rect.center().x - follow.right()).abs();
            off(a.rect()).total_cmp(&off(b.rect()))
        })
        .expect("the Storeys window's close button")
        .click();
    harness.run();
}

/// The Storeys window opened from View, if it is not open already (lot 9y).
fn open_storeys(harness: &mut Harness<'_, App>) {
    if harness.query_by_label("Follow the level shown").is_none() {
        open_menu(harness, "View");
        harness.get_by_label("Storeys…").click();
        harness.run();
        close_menus(harness);
    }
}

/// Whether the tool named `label` is the one chosen.
fn chosen_tool(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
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
        tilt: h3d_core::units::Angle::ZERO,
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
    show_level(&mut harness, "Ground floor");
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

/// A `.glb` of a box 0.08 m wide, 0.04 m deep and 0.08 m high, from the origin, its scene describing it with
/// `extras` (journal/D-011): an asset as Blender exports one, by hand.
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
