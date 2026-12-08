//! The application's frame: a top bar, a side panel, and the 3D and plan views side by side (stacked when the
//! window is taller than wide, as an iPad held upright).

mod saving;

use std::collections::BTreeSet;
use std::sync::Arc;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};
use glam::Vec2;
use h3d_core::Id;
use h3d_core::plan::{Drawing, Layer, Symbols};

use crate::camera::{Orbit, PlanView, Walk};
use crate::painting::{Painting, Textures};
use crate::platform::{Inbox, PickedFile, Platform};
use crate::project::Opened;
use crate::render::{self, SceneCallback};
use crate::scene::{Scene, shown_levels};
use crate::settings::{Keyboard, Settings};
use crate::stats::{self, FrameStats};

/// Where the views look first: the origin, until a project gives them a house.
const HOME: Vec2 = Vec2::ZERO;

/// How close a click must come to an element to select it, points.
const TAP_TOLERANCE: f32 = 8.0;

/// How close a finger must come: a fingertip covers about a third of an inch, 24 points (lot 2g).
const TOUCH_TOLERANCE: f32 = 12.0;

/// The tolerance of a tap, by what tapped.
fn tap_tolerance(touch: bool) -> f32 {
    if touch {
        TOUCH_TOLERANCE
    } else {
        TAP_TOLERANCE
    }
}

/// How strongly the site shows under a storey.
const SITE_UNDER: f32 = 0.35;

/// The drawings of the level shown and of the site under it, kept until either changes.
#[derive(Debug)]
struct Plans {
    /// The project's generation, the level and the symbols' convention they were drawn for.
    key: (u64, usize, Symbols),
    level: Drawing,
    /// The site, when a storey is shown.
    site: Option<Drawing>,
}

/// The view a selection was made in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// The plan, or the element list.
    Plan,
    /// The 3D view.
    ThreeD,
}

/// The home3d application, one value for the native and the web build (journal/D-002).
#[derive(Debug)]
pub struct App {
    platform: Box<dyn Platform>,
    /// What the platform delivered (files picked or dropped, projects saved, kept or read back), waiting.
    inbox: Inbox,
    /// The project open, if any.
    opened: Option<Opened>,
    /// Saving and opening: the question asked before changes are lost, the projects a browser keeps.
    saving: saving::State,
    /// Why the last file could not be opened.
    error: Option<String>,
    /// Counts the projects opened and their changes, so that cached drawings know theirs.
    generation: u64,
    /// The generation at which the project open was opened: its textures last until another opens.
    opened_at: u64,
    /// What holds across projects: how doors and windows are drawn, which keys walk.
    settings: Settings,
    plans: Option<Plans>,
    /// The project in 3D, kept until it changes (journal/D-008).
    scene: Option<Arc<Scene>>,
    /// Whether the 3D view shows every storey, not only those up to the one chosen.
    all_storeys: bool,
    textures: Textures,
    /// The layers shown.
    layers: BTreeSet<Layer>,
    /// Whether the site shows, faded, under a storey.
    site_under: bool,
    /// The element tapped last.
    selected: Option<Id>,
    /// Where it was tapped: in 3D, hiding a plan layer leaves it, as the 3D view still shows it.
    selected_in: View,
    /// What the element list searches for.
    element_query: String,
    /// The graphics backend and adapter, or `None` without a GPU (the UI tests).
    backend: Option<String>,
    /// The 3D view's camera; `None` until the view fits it to the project, at its next frame, knowing its shape.
    orbit: Option<Orbit>,
    /// The walk camera, while the 3D view walks through the house rather than orbits it (journal/D-008).
    walk: Option<Walk>,
    plan: Option<PlanView>,
    /// The size the plan was last fitted to, while it still follows its area (the canvas settling, a rotated
    /// tablet, another level); `None` once the user moved it.
    plan_fit: Option<egui::Vec2>,
    stats: FrameStats,
    first_frame_ms: Option<f64>,
    last_frame_ms: Option<f64>,
    /// Redraw every frame, to measure frame times; otherwise egui redraws on input only.
    continuous: bool,
}

impl App {
    /// Builds the app on `platform`, installing the 3D renderer when eframe runs on `wgpu`, with the settings eframe
    /// kept from the last session.
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Box<dyn Platform>) -> Self {
        Self::with_storage(cc, platform, cc.storage)
    }

    /// Builds the app as [`App::new`] does, the settings read from `storage`: eframe's, or a test's.
    #[must_use]
    pub fn with_storage(
        cc: &eframe::CreationContext<'_>,
        platform: Box<dyn Platform>,
        storage: Option<&dyn eframe::Storage>,
    ) -> Self {
        let backend = cc.wgpu_render_state.as_ref().map(|state| {
            render::install(state);
            let info = state.adapter.get_info();
            if info.name.is_empty() {
                format!("{:?}", info.backend)
            } else {
                format!("{:?} — {}", info.backend, info.name)
            }
        });
        let mut app = Self {
            platform,
            inbox: Inbox::default(),
            opened: None,
            saving: saving::State::default(),
            error: None,
            generation: 0,
            opened_at: 0,
            settings: Settings::default(),
            plans: None,
            scene: None,
            all_storeys: false,
            textures: Textures::new(cc.wgpu_render_state.clone()),
            // Identifiers shown on demand: they crowd the plan.
            layers: Layer::ALL
                .into_iter()
                .filter(|&layer| layer != Layer::Identifiers)
                .collect(),
            site_under: true,
            selected: None,
            selected_in: View::Plan,
            element_query: String::new(),
            backend,
            orbit: None,
            walk: None,
            plan: None,
            plan_fit: Some(egui::Vec2::ZERO),
            stats: FrameStats::default(),
            first_frame_ms: None,
            last_frame_ms: None,
            continuous: false,
        };
        if let Some(storage) = storage {
            app.restore_settings(storage);
        }
        if let Some(store) = app.platform.store() {
            store.list(&app.inbox, &cc.egui_ctx);
        }
        app
    }

    /// Opens `file` at the first frame, as if it were picked: the file named on the native app's command line, which
    /// Save writes again when it is a bundle (`place`).
    #[must_use]
    pub fn with_file(self, file: PickedFile, place: Option<crate::platform::Place>) -> Self {
        self.inbox
            .deliver(crate::platform::Delivery::File(file, place));
        self
    }

    /// The settings, as the settings panel shows them.
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings
    }

    fn time_frame(&mut self) {
        self.textures.new_frame();
        let now = stats::since_start_ms();
        if self.first_frame_ms.is_none() {
            self.first_frame_ms = Some(now);
        }
        if let Some(last) = self.last_frame_ms {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a frame lasts milliseconds, far inside f32"
            )]
            self.stats.push((now - last) as f32);
        }
        self.last_frame_ms = Some(now);
    }

    fn top_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("home3d");
            ui.label(format!("v{}", h3d_core::version()));
            ui.separator();
            ui.label(self.platform.name());
            if let Some(backend) = &self.backend {
                ui.separator();
                ui.label(backend);
            }
        });
    }

    fn open(&mut self, opened: Opened) {
        self.opened = Some(opened);
        self.error = None;
        self.generation += 1;
        self.opened_at = self.generation;
        self.plans = None;
        self.textures.clear();
        self.selected = None;
        self.refit();
        self.orbit = None;
        self.walk = None;
    }

    /// The project in 3D, derived again when the project changed.
    fn scene(&mut self) -> Option<&Arc<Scene>> {
        let opened = self.opened.as_ref()?;
        if self
            .scene
            .as_ref()
            .is_none_or(|scene| scene.generation != self.generation)
        {
            // The textures depend on the materials alone, which no edit changes (journal/D-new-editing).
            let kept = self.scene.take().map(|scene| Arc::clone(&scene.textures));
            self.scene = Some(Arc::new(Scene::with(
                &opened.bundle,
                self.generation,
                kept,
                self.opened_at,
            )));
        }
        self.scene.as_ref()
    }

    /// The levels the 3D view shows, as indices into the project's levels.
    fn shown_levels(&self) -> Vec<usize> {
        self.opened.as_ref().map_or_else(Vec::new, |opened| {
            // Walking, every storey: the one above is the ceiling, those further up are out of sight.
            shown_levels(
                opened.level,
                opened.bundle.project.levels().count(),
                self.all_storeys || self.walk.is_some(),
            )
        })
    }

    /// The triangles the 3D view hands the GPU for the levels it shows; `None` without a project.
    pub fn triangles_in_3d(&mut self) -> Option<usize> {
        let shown = self.shown_levels();
        self.scene().map(|scene| scene.triangles(&shown))
    }

    /// Fits the plan to what it shows at the next frame, and until the user moves it.
    fn refit(&mut self) {
        self.plan = None;
        self.plan_fit = Some(egui::Vec2::ZERO);
    }

    /// The drawings of the level shown, drawn again when the project or the level changed.
    fn plans(&mut self) -> Option<&Plans> {
        let opened = self.opened.as_ref()?;
        let key = (self.generation, opened.level, self.settings.symbols);
        if self.plans.as_ref().is_none_or(|plans| plans.key != key) {
            self.plans = Some(Plans {
                key,
                level: h3d_core::plan::drawing(opened.shown(), self.settings.symbols),
                site: (opened.level > 0).then(|| {
                    h3d_core::plan::drawing(&opened.bundle.project.site, self.settings.symbols)
                }),
            });
        }
        self.plans.as_ref()
    }

    fn project_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Project");
        ui.horizontal(|ui| {
            if ui.button("Open…").clicked() {
                self.platform.pick_file(&self.inbox, ui.ctx());
            }
            if ui.button("Sample house").clicked() {
                self.request_open(Opened::sample(), ui.ctx());
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        let Some(opened) = &mut self.opened else {
            ui.label("No project yet: open a .h3d or a Live Home 3D .lhzd, or drop one here.");
            self.kept_panel(ui);
            return;
        };
        ui.strong(opened.bundle.project.name.clone());
        self.saving_panel(ui);
        self.history_buttons(ui);
        let Some(opened) = &mut self.opened else {
            return;
        };
        let before = opened.level;
        for (index, name) in opened.level_names().into_iter().enumerate() {
            ui.selectable_value(&mut opened.level, index, name);
        }
        if opened.level != before {
            self.selected = None;
            self.refit();
            // Walking, onto the chosen storey's floor, where it stood in plan.
            let floor = self.walk_floor();
            if let Some(walk) = &mut self.walk {
                walk.eye.z = floor + Walk::EYE_HEIGHT;
            }
        }
        let Some(opened) = &self.opened else { return };
        if let Some(report) = &opened.report {
            egui::CollapsingHeader::new("Import report").show(ui, |ui| {
                for line in report {
                    ui.label(line);
                }
            });
        }
        self.kept_panel(ui);
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            self.project_panel(ui);
            self.selection_panel(ui);
            ui.separator();
            self.elements_panel(ui);
            self.layers_panel(ui);
            ui.separator();
            self.view_panel(ui);
            ui.separator();
            egui::CollapsingHeader::new("Settings").show(ui, |ui| self.settings.ui(ui));
        });
    }

    /// The elements of the level shown, found by identifier or name: a click selects one (journal/D-008), for finding
    /// an element and, later, giving elements properties.
    fn elements_panel(&mut self, ui: &mut egui::Ui) {
        /// The most rows listed at once: the search narrows the rest.
        const ROWS: usize = 200;
        let Some(opened) = &self.opened else { return };
        let (query, selected) = (&mut self.element_query, &mut self.selected);
        egui::CollapsingHeader::new("Elements").show(ui, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Find");
                ui.add(
                    egui::TextEdit::singleline(query)
                        .hint_text("identifier or name")
                        .desired_width(140.0),
                )
                .labelled_by(label.id);
            });
            // Built only while the list is open.
            let found: Vec<_> = opened
                .elements()
                .into_iter()
                .filter(|e| e.matches(query))
                .collect();
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .id_salt("elements")
                .show(ui, |ui| {
                    for element in found.iter().take(ROWS) {
                        let text = format!(
                            "{} {} {}",
                            element.kind.name(),
                            element.name,
                            element.id.short()
                        );
                        if ui
                            .selectable_label(*selected == Some(element.id), text)
                            .clicked()
                        {
                            *selected = Some(element.id);
                        }
                    }
                    if found.len() > ROWS {
                        ui.label(format!("{} more: narrow the search", found.len() - ROWS));
                    }
                });
        });
        ui.separator();
    }

    fn selection_panel(&mut self, ui: &mut egui::Ui) {
        let (Some(opened), Some(id)) = (&mut self.opened, self.selected) else {
            return;
        };
        let Some((title, lines)) = opened.describe(id) else {
            return;
        };
        ui.separator();
        ui.heading(title);
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(format!("Id: {}", id.short())).selectable(true));
            // A browser lets a page write the clipboard only over HTTPS or on localhost.
            if ui.button("Copy id").clicked() {
                self.platform.copy_text(&id.short(), ui.ctx());
            }
        });
        for line in lines {
            ui.label(line);
        }
        // A door's or window's leaves, read from LH3D's symbol where it shows them (journal/D-005, R2): corrected by
        // hand, as an edit (journal/D-new-editing).
        if let Some(opening) = opened.door_or_window(id) {
            let mut opening = opening.clone();
            let filling = &mut opening.filling;
            let before = (filling.leaf, filling.leaves, filling.sliding);
            ui.horizontal(|ui| {
                // Two leaves hang from both jambs, and sliding ones have no hinges: nothing to flip.
                if filling.leaves != 2 && !filling.sliding && ui.button("Flip hinges").clicked() {
                    filling.leaf.flip_hinges();
                }
                if !filling.sliding && ui.button("Flip side").clicked() {
                    filling.leaf.flip_side();
                }
            });
            ui.horizontal(|ui| {
                for count in 1..=h3d_core::model::MAX_LEAVES {
                    let label = if count == 1 {
                        "1 leaf".to_owned()
                    } else {
                        format!("{count} leaves")
                    };
                    ui.radio_value(&mut filling.leaves, count, label);
                }
                ui.checkbox(&mut filling.sliding, "Sliding");
            });
            if (filling.leaf, filling.leaves, filling.sliding) != before {
                match opened.put_opening(opening) {
                    Ok(()) => self.changed(ui.ctx()),
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
    }

    /// After an edit, an undo or a redo: the project drawn again and described again at once; a selection whose
    /// element is gone forgotten, an earlier refusal's message cleared.
    fn changed(&mut self, ctx: &egui::Context) {
        self.generation += 1;
        // An edit refused before is no longer the news.
        self.error = None;
        self.saving.notice = None;
        if let Some(opened) = &mut self.opened {
            opened.unsaved = true;
        }
        // A browser keeps every edit (the user's choice, journal/D-002).
        self.keep(ctx);
        if let (Some(opened), Some(id)) = (&self.opened, self.selected)
            && !opened.holds(id)
        {
            self.selected = None;
        }
        ctx.request_repaint();
    }

    /// Takes back the last edit, if any.
    fn undo(&mut self, ctx: &egui::Context) {
        if self.opened.as_mut().is_some_and(Opened::undo) {
            self.changed(ctx);
        }
    }

    /// Applies again the last edit taken back, if any.
    fn redo(&mut self, ctx: &egui::Context) {
        if self.opened.as_mut().is_some_and(Opened::redo) {
            self.changed(ctx);
        }
    }

    /// Undo and Redo, buttons for the iPad, which has no keys, each saying what it would do.
    fn history_buttons(&mut self, ui: &mut egui::Ui) {
        let Some(opened) = &self.opened else { return };
        let (undo, redo) = (
            opened.history.undo_name().map(str::to_owned),
            opened.history.redo_name().map(str::to_owned),
        );
        ui.horizontal(|ui| {
            let button = ui
                .add_enabled(undo.is_some(), egui::Button::new("Undo"))
                .on_hover_text(undo.map_or_else(String::new, |name| format!("Undo: {name}")));
            if button.clicked() {
                self.undo(ui.ctx());
            }
            let button = ui
                .add_enabled(redo.is_some(), egui::Button::new("Redo"))
                .on_hover_text(redo.map_or_else(String::new, |name| format!("Redo: {name}")));
            if button.clicked() {
                self.redo(ui.ctx());
            }
        });
    }

    /// The keyboard's undo (⌘Z or Ctrl+Z) and redo (⇧⌘Z or Ctrl+Shift+Z, Ctrl+Y), unless a text field has the keys:
    /// its own undo is then the one meant.
    fn history_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        if ctx.text_edit_focused() {
            return;
        }
        let redo = [
            KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z),
            KeyboardShortcut::new(Modifiers::CTRL, Key::Y),
        ];
        let undo = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
        // The longer shortcut first: ⇧⌘Z would also match ⌘Z.
        if ctx.input_mut(|input| redo.iter().any(|shortcut| input.consume_shortcut(shortcut))) {
            self.redo(ctx);
        } else if ctx.input_mut(|input| input.consume_shortcut(&undo)) {
            self.undo(ctx);
        }
    }

    /// Selects the element `id`, of any level, as a tap on it in the plan does (or a click in the element list);
    /// `None` clears the selection.
    pub fn select(&mut self, id: Option<Id>) {
        self.selected = id;
        self.selected_in = View::Plan;
    }

    /// Selects the element `id` as a tap on it in the 3D view does: hiding a plan layer then leaves it selected.
    pub fn select_in_3d(&mut self, id: Option<Id>) {
        self.selected = id;
        self.selected_in = View::ThreeD;
    }

    /// The drawing of the level shown, as it is painted; `None` without a project.
    pub fn plan(&mut self) -> Option<&Drawing> {
        self.plans().map(|plans| &plans.level)
    }

    fn layers_panel(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Layers")
            .default_open(true)
            .show(ui, |ui| {
                for layer in Layer::ALL {
                    let mut shown = self.layers.contains(&layer);
                    if ui.checkbox(&mut shown, layer.name()).changed() {
                        if shown {
                            self.layers.insert(layer);
                        } else {
                            self.layers.remove(&layer);
                            self.forget_hidden_selection();
                        }
                    }
                }
                ui.checkbox(&mut self.site_under, "Site under storeys");
            });
    }

    /// Forgets a selection made in the plan when the level shown drew it and draws nothing of it any more: its layer
    /// was hidden. A selection made in 3D stays, the 3D view showing it still; so does one the level shown does not
    /// draw (the site under a storey does not count: only the 3D view selects there).
    fn forget_hidden_selection(&mut self) {
        let (Some(id), Some(plans)) = (self.selected, &self.plans) else {
            return;
        };
        if self.selected_in == View::ThreeD {
            return;
        }
        // An identifier is no way to see or tap its element.
        let mut drawn = plans
            .level
            .items
            .iter()
            .filter(|item| item.element == Some(id) && item.layer != Layer::Identifiers)
            .peekable();
        if drawn.peek().is_some() && !drawn.any(|item| self.layers.contains(&item.layer)) {
            self.selected = None;
        }
    }

    fn view_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("View");
        if ui.button("Reset views").clicked() {
            self.orbit = None;
            self.walk = None;
            self.refit();
        }
        ui.horizontal(|ui| {
            if ui.radio(self.walk.is_none(), "Orbit").clicked() {
                self.walk = None;
            }
            if ui.radio(self.walk.is_some(), "Walk").clicked() && self.walk.is_none() {
                self.walk = Some(self.walk_in());
            }
        });
        ui.add_enabled(
            self.walk.is_none(),
            egui::Checkbox::new(&mut self.all_storeys, "Every storey in 3D"),
        );
        ui.separator();
        egui::CollapsingHeader::new("Diagnostics").show(ui, |ui| {
            if let Some(first) = self.first_frame_ms {
                ui.label(format!("First frame: {first:.0} ms"));
            }
            let mean = self.stats.mean();
            ui.label(format!(
                "Frame: {mean:.1} ms mean, {:.1} ms p95 ({:.0} fps)",
                self.stats.p95(),
                if mean > 0.0 { 1000.0 / mean } else { 0.0 }
            ));
            // Frame times mean something only while redrawing continuously: start them afresh on each switch.
            if ui
                .checkbox(&mut self.continuous, "Redraw continuously")
                .changed()
            {
                self.stats = FrameStats::default();
                self.last_frame_ms = None;
            }
            // The 3D scene (lot 3i): how long it took to build, what it holds, its memory.
            if let Some(scene) = self.scene() {
                let report = scene.report;
                #[expect(clippy::cast_precision_loss, reason = "megabytes for a person to read")]
                let megabytes = |bytes: usize| bytes as f64 / 1e6;
                let textures = if report.textures_kept {
                    "textures kept".to_owned()
                } else {
                    format!("textures {:.0}", report.textures_ms)
                };
                ui.label(format!(
                    "3D scene: built in {:.0} ms (solids {:.0}, {textures}, packing {:.0}), {} triangles",
                    report.solids_ms + report.textures_ms + report.packing_ms,
                    report.solids_ms,
                    report.packing_ms,
                    report.triangles
                ));
                ui.label(format!(
                    "  GPU {:.1} MB (buffers {:.1}, textures {:.1}); CPU {:.1} MB (solids {:.1}, buffers {:.1}, textures {:.1})",
                    megabytes(report.gpu_bytes()),
                    megabytes(report.buffer_bytes),
                    megabytes(report.gpu_texture_bytes),
                    megabytes(report.cpu_bytes()),
                    megabytes(report.solids_bytes),
                    megabytes(report.buffer_bytes),
                    megabytes(report.texture_bytes),
                ));
            }
            // The underlays as the GPU holds them (lot 2g): their size, the GPU's limit, how long each took.
            let limit = ui.input(|input| input.max_texture_side);
            ui.label(format!(
                "Underlays: {} read, GPU limit {limit} px",
                self.textures.report.len()
            ));
            for decoded in &self.textures.report {
                let Some(([w, h], [uw, uh])) = decoded.sizes else {
                    ui.label(format!("  {}: cannot be decoded", decoded.file));
                    continue;
                };
                let mipmaps = decoded
                    .mipmaps_milliseconds
                    .map_or_else(String::new, |ms| format!(", mipmaps {ms:.0} ms"));
                ui.label(format!(
                    "  {w}×{h} px, on the GPU {uw}×{uh}, decoded {:.0} ms{mipmaps}",
                    decoded.milliseconds
                ));
            }
            let capabilities = self.platform.capabilities();
            let yes_no = |value: bool| if value { "yes" } else { "no" };
            ui.label(format!("Files: {}", yes_no(capabilities.file_system)));
            ui.label(format!(
                "External tools: {}",
                yes_no(capabilities.external_tools)
            ));
            ui.label(format!(
                "Several windows: {}",
                yes_no(capabilities.multiple_windows)
            ));
        });
    }

    /// The chosen level's floor, metres: its storey's elevation, zero for the site.
    fn walk_floor(&self) -> f32 {
        let floor = self.opened.as_ref().map_or(0.0, |opened| {
            opened
                .level
                .checked_sub(1)
                .and_then(|storey| opened.bundle.project.storeys.get(storey))
                .map_or(0.0, |storey| storey.elevation.in_metres())
        });
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a storey's height in metres, far inside f32"
        )]
        let floor = floor as f32;
        floor
    }

    /// The walk camera standing on the chosen level's floor, where the orbit looks, facing the way it faces.
    fn walk_in(&self) -> Walk {
        let orbit = self
            .orbit
            .clone()
            .unwrap_or_else(|| Orbit::looking_at(HOME));
        Walk::standing(
            orbit.target.truncate(),
            self.walk_floor(),
            orbit.yaw + std::f32::consts::PI,
        )
    }

    /// Where the walk camera's eye stands, metres, while the 3D view walks; for the tests, which have no GPU to
    /// look through.
    #[must_use]
    pub fn walking_eye(&self) -> Option<[f32; 3]> {
        self.walk.as_ref().map(|walk| walk.eye.to_array())
    }

    fn view_3d(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let aspect = rect.width() / rect.height().max(1.0);
        let bounds = self.scene().and_then(|scene| scene.bounds);
        let orbit = self.orbit.get_or_insert_with(|| {
            bounds.map_or_else(
                || Orbit::looking_at(HOME),
                |(low, high)| Orbit::fitting(low, high, aspect),
            )
        });
        let response = ui.interact(rect, ui.scope_id().with("3d"), Sense::click_and_drag());
        let view_projection = if let Some(walk) = &mut self.walk {
            walk_about(ui, &response, walk, self.settings.keyboard);
            walk.view_projection(aspect)
        } else {
            orbit_about(ui, &response, rect, orbit);
            orbit.view_projection(aspect)
        };
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let offset = pos - rect.center();
            let ndc = Vec2::new(
                offset.x / rect.width() * 2.0,
                -offset.y / rect.height() * 2.0,
            );
            let (origin, direction) = crate::camera::ray(view_projection, ndc);
            let shown = self.shown_levels();
            let picked = self
                .scene()
                .and_then(|scene| scene.pick(&shown, origin.as_dvec3(), direction.as_dvec3()));
            self.select_in_3d(picked);
        }
        let painter = ui.painter_at(rect);
        // Under the scene, which covers it, for a view without a GPU.
        let [r, g, b] = render::BACKGROUND;
        painter.rect_filled(rect, 0.0, Color32::from_rgb(r, g, b));
        if self.backend.is_some() {
            let shown = self.shown_levels();
            let callback = SceneCallback {
                view_projection,
                rect,
                scene: self.scene().cloned(),
                shown,
                selected: self.selected,
            };
            painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
                rect, callback,
            ));
        } else {
            // A label rather than painted text: screen readers and the UI tests see it; not selectable, so that a tap
            // goes through it to the view.
            ui.put(
                Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 24.0)),
                egui::Label::new("The 3D view needs a GPU.").selectable(false),
            );
        }
        view_title(&painter, rect, "3D");
    }

    fn view_plan(&mut self, ui: &egui::Ui, rect: Rect) {
        if rect.width() < 50.0 {
            return;
        }
        let bounds = self.plans().and_then(|plans| plans.level.bounds());
        let size = rect.size();
        if let Some(fitted) = self.plan_fit
            && (fitted - size).length() > 1.0
        {
            self.plan = Some(match bounds {
                Some((low, high)) => {
                    PlanView::fitting(low.as_vec2(), high.as_vec2(), to_glam(size))
                }
                None => PlanView::new(HOME, rect.width()),
            });
            self.plan_fit = Some(size);
        }
        let mut plan = self
            .plan
            .take()
            .unwrap_or_else(|| PlanView::new(HOME, rect.width()));
        let before = plan.clone();
        let response = ui.interact(rect, ui.scope_id().with("plan"), Sense::click_and_drag());
        navigate(ui, &response, rect, &mut plan);
        if plan != before {
            self.plan_fit = None;
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let point = plan.to_model(to_glam(pos - rect.center())).as_dvec2();
            let touch = ui.input(|input| {
                input.any_touches()
                    || input
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::Touch { .. }))
            });
            let tolerance = f64::from(tap_tolerance(touch) / plan.scale);
            let layers = &self.layers;
            self.selected = self.plans.as_ref().and_then(|plans| {
                plans
                    .level
                    .hit(point, tolerance, |layer| layers.contains(&layer))
            });
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(250, 250, 246));
        grid(&painter, rect, &plan);
        if let (Some(opened), Some(plans)) = (&self.opened, &self.plans) {
            let files = &opened.bundle.files;
            let mut painting = Painting {
                painter: &painter,
                rect,
                view: &plan,
                layers: &self.layers,
                selected: self.selected,
                opacity: SITE_UNDER,
            };
            if self.site_under
                && let Some(site) = &plans.site
            {
                painting.paint(site, files, &mut self.textures);
            }
            painting.opacity = 1.0;
            painting.paint(&plans.level, files, &mut self.textures);
            north_arrow(&painter, rect, opened.bundle.project.north.in_radians());
        }
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, Color32::GRAY),
            StrokeKind::Inside,
        );
        view_title(&painter, rect, "Plan");
        self.plan = Some(plan);
    }
}

/// Turns, pans and zooms the orbit with a drag (a right or middle one pans), two fingers, a wheel.
fn orbit_about(ui: &egui::Ui, response: &egui::Response, rect: Rect, orbit: &mut Orbit) {
    if !(response.hovered() || response.dragged()) {
        return;
    }
    let (multi_touch, zoom, scroll) = ui.input(|input| {
        (
            input.multi_touch(),
            input.zoom_delta(),
            input.smooth_scroll_delta(),
        )
    });
    if let Some(touch) = multi_touch {
        orbit.zoom(touch.zoom_delta);
        orbit.pan(to_glam(touch.translation_delta), rect.height());
    } else {
        if response.dragged_by(egui::PointerButton::Primary) {
            orbit.rotate(to_glam(response.drag_delta()));
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            orbit.pan(to_glam(response.drag_delta()), rect.height());
        }
        orbit.zoom(zoom * (scroll.y * 0.002).exp());
    }
}

/// How fast the walk camera goes with the keys, metres per second.
const WALK_SPEED: f32 = 2.0;

/// How far two fingers or a wheel move the walk camera, metres per point.
const WALK_PER_POINT: f32 = 0.02;

/// Walks through the house: a drag looks round; the arrow keys or WASD step, unless a text field has the keys or
/// ⌘ or Ctrl is held (⌘Z undoes, where Z walks on an AZERTY keyboard); two fingers step (up ahead, sideways aside), as a pinch or a wheel does ahead (journal/D-008, R1).
fn walk_about(ui: &egui::Ui, response: &egui::Response, walk: &mut Walk, keyboard: Keyboard) {
    let typing = ui.ctx().egui_wants_keyboard_input();
    let [ahead_keys, back_keys, left_keys, right_keys] = keyboard.walking_keys();
    let (ahead, aside, dt) = ui.input(|input| {
        let shortcut = input.modifiers.command || input.modifiers.ctrl;
        let key = |keys: [egui::Key; 2]| !shortcut && keys.iter().any(|&k| input.key_down(k));
        let axis = |plus, minus| f32::from(u8::from(key(plus))) - f32::from(u8::from(key(minus)));
        (
            axis(ahead_keys, back_keys),
            axis(right_keys, left_keys),
            input.stable_dt.min(0.1),
        )
    });
    if !typing && (ahead != 0.0 || aside != 0.0) {
        walk.step(ahead * WALK_SPEED * dt, aside * WALK_SPEED * dt);
        ui.ctx().request_repaint();
    }
    if !(response.hovered() || response.dragged()) {
        return;
    }
    let (multi_touch, zoom, scroll) = ui.input(|input| {
        (
            input.multi_touch(),
            input.zoom_delta(),
            input.smooth_scroll_delta(),
        )
    });
    if let Some(touch) = multi_touch {
        walk.slide(
            to_glam(touch.translation_delta),
            touch.zoom_delta,
            WALK_PER_POINT,
        );
    } else {
        if response.dragged() {
            walk.look(to_glam(response.drag_delta()));
        }
        walk.step(scroll.y * WALK_PER_POINT + (zoom - 1.0) * 2.0, 0.0);
    }
}

/// Pans and zooms the plan with a drag, a pinch, a wheel.
fn navigate(ui: &egui::Ui, response: &egui::Response, rect: Rect, plan: &mut PlanView) {
    if !(response.hovered() || response.dragged()) {
        return;
    }
    let offset = |pos: Pos2| to_glam(pos - rect.center());
    let (multi_touch, zoom, scroll, pointer) = ui.input(|input| {
        (
            input.multi_touch(),
            input.zoom_delta(),
            input.smooth_scroll_delta(),
            input.pointer.hover_pos(),
        )
    });
    if let Some(touch) = multi_touch {
        plan.pan(to_glam(touch.translation_delta));
        plan.zoom_at(offset(touch.center_pos), touch.zoom_delta);
    } else {
        if response.dragged() {
            plan.pan(to_glam(response.drag_delta()));
        }
        plan.zoom_at(
            pointer.map_or(Vec2::ZERO, offset),
            zoom * (scroll.y * 0.002).exp(),
        );
    }
}

/// A metre grid, every fifth line darker, and the axes from the origin.
fn grid(painter: &egui::Painter, rect: Rect, plan: &PlanView) {
    let to_pos = |point: Vec2| {
        let offset = plan.to_screen(point);
        rect.center() + egui::vec2(offset.x, offset.y)
    };
    let low = plan.to_model(to_glam(rect.left_bottom() - rect.center()));
    let high = plan.to_model(to_glam(rect.right_top() - rect.center()));
    // Too dense to read when zoomed far out.
    if plan.scale < 6.0 {
        return;
    }
    let thin = Stroke::new(1.0, Color32::from_gray(236));
    let thick = Stroke::new(1.0, Color32::from_gray(215));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a few hundred metres at most"
    )]
    let (x_range, y_range) = (
        (low.x.floor() as i32)..=(high.x.ceil() as i32),
        (low.y.floor() as i32)..=(high.y.ceil() as i32),
    );
    for x in x_range {
        let stroke = if x % 5 == 0 { thick } else { thin };
        #[expect(clippy::cast_precision_loss, reason = "small integers")]
        let x = x as f32;
        painter.line_segment(
            [to_pos(Vec2::new(x, low.y)), to_pos(Vec2::new(x, high.y))],
            stroke,
        );
    }
    for y in y_range {
        let stroke = if y % 5 == 0 { thick } else { thin };
        #[expect(clippy::cast_precision_loss, reason = "small integers")]
        let y = y as f32;
        painter.line_segment(
            [to_pos(Vec2::new(low.x, y)), to_pos(Vec2::new(high.x, y))],
            stroke,
        );
    }
    painter.line_segment(
        [to_pos(Vec2::ZERO), to_pos(Vec2::X)],
        Stroke::new(2.0, Color32::from_rgb(217, 64, 51)),
    );
    painter.line_segment(
        [to_pos(Vec2::ZERO), to_pos(Vec2::Y)],
        Stroke::new(2.0, Color32::from_rgb(64, 166, 64)),
    );
}

/// An arrow to the project's north in the plan's top right corner, `north` the angle of north from the plan's `y`,
/// counter-clockwise.
fn north_arrow(painter: &egui::Painter, rect: Rect, north: f64) {
    #[expect(clippy::cast_possible_truncation, reason = "an angle")]
    let towards = Vec2::from_angle(north as f32).rotate(Vec2::Y);
    let centre = rect.right_top() + egui::vec2(-34.0, 40.0);
    let tip = centre + egui::vec2(towards.x, -towards.y) * 18.0;
    let tail = centre - egui::vec2(towards.x, -towards.y) * 14.0;
    let stroke = Stroke::new(2.0, Color32::from_gray(60));
    painter.arrow(tail, tip - tail, stroke);
    painter.text(
        tip + egui::vec2(towards.x, -towards.y) * 9.0,
        egui::Align2::CENTER_CENTER,
        "N",
        egui::FontId::proportional(13.0),
        Color32::from_gray(60),
    );
}

fn view_title(painter: &egui::Painter, rect: Rect, title: &str) {
    painter.text(
        rect.left_top() + egui::vec2(8.0, 6.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(14.0),
        Color32::DARK_GRAY,
    );
}

fn to_glam(vector: egui::Vec2) -> Vec2 {
    Vec2::new(vector.x, vector.y)
}

/// While files are dragged over the app, a veil saying what dropping them does.
fn drop_veil(ctx: &egui::Context) {
    if ctx.input(|input| input.raw.hovered_files.is_empty()) {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("drop veil"),
    ));
    let screen = ctx.content_rect();
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(160));
    painter.text(
        screen.center(),
        egui::Align2::CENTER_CENTER,
        "Drop a project to open it",
        egui::FontId::proportional(24.0),
        Color32::WHITE,
    );
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.time_frame();
        let settings = self.settings;
        self.receive(&ui.ctx().clone());
        self.history_keys(&ui.ctx().clone());
        drop_veil(ui.ctx());
        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::left("side")
            .exact_size(240.0)
            .resizable(false)
            .show(ui, |ui| self.side_panel(ui));
        let area = ui.available_rect_before_wrap();
        let (first, second) = if area.width() >= area.height() {
            area.split_left_right_at_fraction(0.5)
        } else {
            area.split_top_bottom_at_fraction(0.5)
        };
        self.view_3d(ui, first);
        self.view_plan(ui, second);
        self.ask(&ui.ctx().clone());
        if self.settings != settings
            && let Some(storage) = frame.storage_mut()
        {
            self.keep_settings(storage);
        }
        if self.continuous {
            ui.ctx().request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.keep_settings(storage);
    }

    /// Only the settings are kept between sessions, not egui's own state (which panels were open).
    fn persist_egui_memory(&self) -> bool {
        false
    }
}
