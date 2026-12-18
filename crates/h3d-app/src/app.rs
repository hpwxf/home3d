//! The application's frame: a menu bar (journal/D-010), a side panel, and the 3D and plan views side by side
//! (stacked when the window is taller than wide, as an iPad held upright).

mod annotations;
mod catalogue;
mod editing;
mod elements;
mod exporting;
mod eye;
mod kept;
mod levels;
mod loading;
mod materials;
mod menus;
mod objects;
mod openings;
mod regions;
mod roofs;
mod saving;
mod shown;
mod side;
mod split_levels;
mod splits;
mod stairs;
mod status;
mod storeys;
mod typing;
mod underlays;
mod views;

use std::collections::BTreeSet;
use std::sync::Arc;
use typing::TypedFields as _;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};
use glam::Vec2;
use h3d_core::Id;
use h3d_core::plan::{Drawing, Family, Symbols};
use h3d_l10n::t;

use crate::camera::{Orbit, PlanView, Walk};
use crate::painting::{Painting, Textures};
use crate::platform::{Inbox, PickedFile, Platform};
use crate::project::Opened;
use crate::render::{self, SceneCallback};
use crate::scene::Scene;
use crate::settings::{HiddenInPlan, Keyboard, Language, Settings};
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

/// How strongly the storey below's walls show under the storey shown, in the edit mode (journal/D-009,
/// R13): fainter than the site, its walls a grey the storey's own dark walls stand out from.
const STOREY_BELOW: f32 = 0.3;

/// How strongly the storey below's underlays show while an underlay is being placed (journal/D-009, R23),
/// times their own opacity: enough to pick a point on them through the one placed.
const STOREY_BELOW_UNDERLAYS: f32 = 0.7;

/// How far, metres, a tap in the 3D view may meet the model from a roof's top and still be on that roof: its
/// thickness, the tap meeting an eaves' underside or edge.
const ON_THE_ROOF: f64 = 0.5;

/// How far, metres, a tap in the 3D view reaches for the wall an object placed against a wall goes on: the point met
/// lies on the wall's face, a few centimetres from its axis.
const PLACED_IN_3D: f64 = 0.3;

/// What the plans were drawn for: the project opened and the versions of the level shown, the site, the other
/// storeys the plan draws faded (each by its index) and the level under the one shown, whose stairs' voids it dashes
/// (`None` for the site); the level; the symbols' convention; the hidden elements' look; the library's version; the
/// layers hidden in plan (journal/D-013), in order.
type PlansKey = (
    (u64, u64, u64, Vec<(usize, u64)>, Option<u64>),
    usize,
    Symbols,
    HiddenInPlan,
    u64,
    Vec<Id>,
);

/// The drawings of the level shown, of the site and of the other storeys the plan draws faded, kept until one of them
/// changes.
#[derive(Debug)]
struct Plans {
    /// The project opened, the level's, the site's and the other storeys' versions, the level, the symbols'
    /// convention, the hidden elements' look and the library's version they were drawn for.
    key: PlansKey,
    level: Drawing,
    /// The site, when a storey is shown: drawn under it when its eye in plan is open, and read for the site's objects
    /// and underlays meanwhile.
    site: Option<Drawing>,
    /// The other storeys whose eye in plan is open, each with its index in the project's levels, upwards (lot 9y).
    storeys: Vec<(usize, Drawing)>,
    /// How long they took to draw, milliseconds: after an edit, the plan's redraw (lot 4l).
    drawn_ms: f64,
}

impl Plans {
    /// The storey of index `index` drawn faded, if the plan draws it.
    fn storey(&self, index: usize) -> Option<&Drawing> {
        self.storeys
            .iter()
            .find(|(at, _)| *at == index)
            .map(|(_, drawing)| drawing)
    }
}

/// What a cleanup of the walls changed, in a sentence: each count with its noun, those of nothing left out.
fn cleaned(report: h3d_core::cleanup::CleanUp) -> String {
    let parts: Vec<String> = [
        (report.joined, "joined"),
        (report.aligned, "aligned"),
        (report.merged, "merged"),
        (report.removed, "removed"),
        (report.slid, "slid"),
    ]
    .into_iter()
    .filter(|&(count, _)| count > 0)
    .map(|(count, what)| t!("cleanup-part", count = count, what = what))
    .collect();
    t!("cleanup-done", parts = parts.join(&t!("list-comma")))
}

/// The status bar's height, one line whatever it says: the views above it keep their size (points).
const STATUS_HEIGHT: f32 = 24.0;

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
    /// The edit mode in the plan, and the drag under way in it (journal/D-009).
    editing: editing::Editing,
    /// A project being opened, shown step by step (lot 4m).
    loading: Option<loading::Loading>,
    /// The windows the menu bar opens (lot 4n).
    windows: menus::Windows,
    /// File > Export drawing…'s choices and the section lines placed this session (lot 6f).
    exporting: exporting::Exporting,
    /// What the menus take of the input (journal/D-010).
    taken: MenuInput,
    /// Where the plan view was drawn last, for a point of the model to be found on screen.
    plan_rect: Option<Rect>,
    /// Which views are shown, and how they share the room (lot 4v).
    views: views::Views,
    /// The side panel unfolded, or folded to its triangle, its room left to the views (lot 9f).
    side: side::Side,
    /// Why the last file could not be opened.
    error: Option<String>,
    /// Counts the projects opened and their changes, so that cached drawings know theirs.
    generation: u64,
    /// The generation at which the project open was opened: its textures last until another opens.
    opened_at: u64,
    /// Each level's version, in the project's levels' order: what an edit changed is derived again, the rest kept.
    versions: Vec<u64>,
    /// What holds across projects: how doors and windows are drawn, which keys walk.
    settings: Settings,
    /// The language packs the app may speak, built in or added (journal/D-017).
    languages: h3d_l10n::Catalogue,
    plans: Option<Plans>,
    /// The roof plan (lot 11k), and the generation it was drawn for.
    roof_plan_drawn: Option<(u64, Drawing)>,
    /// The project in 3D, kept until it changes (journal/D-008).
    scene: Option<Arc<Scene>>,
    /// The levels each view draws besides the level shown, by their eyes in the Storeys window (lot 9y).
    shown: shown::Shown,
    textures: Textures,
    /// The drawing's families the plan shows (View > Plan content).
    families: BTreeSet<Family>,
    /// The element tapped last: the selection's last, whose fields, handles and tools the panels show.
    selected: Option<Id>,
    /// The rest of the selection, in the order added, before `selected` (journal/D-009, R18): empty but
    /// for a shift or command tap, Select several in the edit mode, a rectangle, or several picked in the element list.
    also_selected: Vec<Id>,
    /// The elements of the selection tapped in the 3D view: hiding a plan family leaves them, as the 3D view still
    /// shows them; each its own, in a set picked in both views.
    picked_in_3d: BTreeSet<Id>,
    /// What the element list searches for.
    element_query: String,
    /// The element list's order (lot 4o).
    element_order: elements::ElementOrder,
    /// The element the list last scrolled to, to scroll again only when the selection changes.
    elements_scrolled: Option<Id>,
    /// The selection the element list's folded nodes last opened for: they open once for a selection, and stay
    /// folded when folded over it (the review of its tree).
    elements_reached: Option<Id>,
    /// The element or the category whose deletion the list asks to confirm, its bin tapped once.
    elements_confirm: Option<elements::Confirming>,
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
    /// The level the plan is framed for, and each other level's framing as the user left it, put back when it is
    /// shown again (lot 9i); a level left while its plan still followed its area is fitted again.
    framed: Option<h3d_core::edit::LevelRef>,
    frames: std::collections::HashMap<h3d_core::edit::LevelRef, PlanView>,
    /// The Storeys window's name being typed (lot 9i).
    storeys: storeys::State,
    stats: FrameStats,
    first_frame_ms: Option<f64>,
    last_frame_ms: Option<f64>,
    /// Redraw every frame, to measure frame times; otherwise egui redraws on input only.
    continuous: bool,
    /// What the frame times measure, as the diagnostics name it: another view, level or camera starts them afresh.
    measuring: String,
    /// Our assets as the views and the catalogue see them: the embedded ones, those imported this session, the
    /// project's copies (journal/D-011).
    library: h3d_core::library::Library,
    /// The assets imported from the disk this session.
    imported: h3d_core::library::Library,
    /// What the library was last assembled for: whether a project was open, and its ticket; `None` to assemble it
    /// again.
    library_for: Option<(bool, u64)>,
    /// How many times the library was assembled: the plan is drawn again when it changes.
    library_version: u64,
    /// The catalogue's window and what it chose.
    catalogue: catalogue::Catalogue,
    /// The directory of assets the settings name (natively), read in place at each start; empty for none.
    asset_directory: String,
    /// The directory of assets last read, to read again once the settings name another.
    asset_directory_read: String,
    /// The directory of detailed assets the settings name (natively), `cargo xtask assets --detail`'s output, read in
    /// place at each start; empty for none (journal/D-011, R1).
    detailed_directory: String,
    /// The directory of detailed assets last read.
    detailed_directory_read: String,
    /// The detailed assets read from it, standing in for the low ones of their names.
    detailed: h3d_core::library::Library,
    /// The materials' picker: the surface it sets (lot 9k).
    picker: materials::Picker,
    /// What the platform's picker was last asked for, a picture for an underlay or a material; the next file it
    /// delivers answers it, a cancel or another file asked for or dropped forgetting it.
    asked: Option<Asked>,
}

/// What a picture was asked of the platform's picker for (lots 9j and 9k).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// An underlay of the level shown (Import underlay…), or a new picture for the underlay named (Replace picture…,
    /// lot 9z).
    Underlay(Option<Id>),
    /// A material's texture (the Materials window's New from a picture…).
    Material,
}

/// Whether an element is hidden, and how (journal/D-005, R11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hidden {
    /// Drawn.
    Shown,
    /// Marked hidden itself.
    Marked,
    /// Hidden with what holds it: an opening with its wall, a roof window with its roof. It carries no mark of its
    /// own, and shows again with it.
    WithHost,
    /// Never hidden: a storey's floor slab, no element of a level, whose marks are its elements' (journal/D-009,
    /// R27).
    Never,
}

/// What the menus take of the input, seen as each frame begins (journal/D-010).
#[derive(Debug, Default, Clone, Copy)]
struct MenuInput {
    /// Whether the press under way began while a menu was open: it closes the menu, and does nothing in the views (a
    /// tap elsewhere being the only way to close a menu by touch).
    press: bool,
    /// Whether a menu or the settings window was open as the frame began: the keys are theirs, not the views' nor the
    /// tools'.
    keys: bool,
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
            editing: editing::Editing::default(),
            loading: None,
            windows: menus::Windows::default(),
            exporting: exporting::Exporting::default(),
            taken: MenuInput::default(),
            plan_rect: None,
            views: views::Views::default(),
            side: side::Side::default(),
            error: None,
            generation: 0,
            opened_at: 0,
            versions: Vec::new(),
            settings: Settings::default(),
            languages: h3d_l10n::Catalogue::built_in(),
            plans: None,
            roof_plan_drawn: None,
            scene: None,
            shown: shown::Shown::default(),
            textures: Textures::new(cc.wgpu_render_state.clone()),
            // Identifiers shown on demand: they crowd the plan.
            families: Family::ALL
                .into_iter()
                .filter(|&family| family != Family::Identifiers)
                .collect(),
            selected: None,
            also_selected: Vec::new(),
            picked_in_3d: BTreeSet::new(),
            element_query: String::new(),
            element_order: elements::ElementOrder::ByCategory,
            elements_scrolled: None,
            elements_reached: None,
            elements_confirm: None,
            backend,
            orbit: None,
            walk: None,
            plan: None,
            plan_fit: Some(egui::Vec2::ZERO),
            framed: None,
            frames: std::collections::HashMap::new(),
            storeys: storeys::State::default(),
            stats: FrameStats::default(),
            first_frame_ms: None,
            last_frame_ms: None,
            continuous: false,
            measuring: String::new(),
            library: crate::library::embedded().clone(),
            imported: h3d_core::library::Library::default(),
            library_for: None,
            library_version: 0,
            catalogue: catalogue::Catalogue::default(),
            asset_directory: String::new(),
            asset_directory_read: String::new(),
            detailed_directory: String::new(),
            detailed_directory_read: String::new(),
            detailed: h3d_core::library::Library::default(),
            picker: materials::Picker::default(),
            asked: None,
        };
        if let Some(storage) = storage {
            app.restore_settings(storage);
        }
        // Before any text is formatted: the first frame already speaks the user's language.
        app.apply_language(&cc.egui_ctx);
        // Our assets imported in earlier sessions, and the settings' directory of them (journal/D-011).
        app.read_assets(&cc.egui_ctx);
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

    /// The files of the project open (its bundle's), if any.
    #[must_use]
    pub fn files(&self) -> Option<&std::collections::BTreeMap<String, Vec<u8>>> {
        self.opened.as_ref().map(|opened| &opened.bundle.files)
    }

    /// Our assets as the views draw them: the project's copies, the embedded, the imported, and natively the detailed
    /// ones standing in (journal/D-011).
    pub fn library(&mut self) -> &h3d_core::library::Library {
        self.keep_library();
        &self.library
    }

    /// The project open, if any.
    #[must_use]
    pub fn project(&self) -> Option<&h3d_core::Project> {
        self.opened.as_ref().map(|opened| &opened.bundle.project)
    }

    /// Where the model's point `point` (plan metres) lies on screen in the plan view as last drawn: for tests to
    /// tap and drag on what the model holds.
    #[must_use]
    pub fn plan_to_screen(&self, point: [f64; 2]) -> Option<egui::Pos2> {
        let (plan, rect) = (self.plan.as_ref()?, self.plan_rect?);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "plan coordinates of a house, far inside f32"
        )]
        let offset = plan.to_screen(Vec2::new(point[0] as f32, point[1] as f32));
        Some(rect.center() + egui::vec2(offset.x, offset.y))
    }

    /// What the diagnostics' frame times measure: the views shown, the level shown, the 3D view's camera and, orbiting,
    /// whether every storey is drawn.
    fn measured(&self) -> String {
        let mut parts = vec![self.views_named()];
        if let Some(opened) = &self.opened {
            parts.push(
                opened
                    .level_names()
                    .get(opened.level)
                    .cloned()
                    .unwrap_or_default(),
            );
        }
        if self.three_d_shown() {
            let every = self.shown_levels().len()
                == self
                    .opened
                    .as_ref()
                    .map_or(0, |o| o.bundle.project.levels().count());
            parts.push(match (&self.walk, every) {
                (Some(_), _) => t!("diagnostics-walk"),
                (None, true) => t!("diagnostics-orbit-every"),
                (None, false) => t!("diagnostics-orbit"),
            });
        }
        parts.join(&t!("list-comma"))
    }

    /// The settings, as the settings panel shows them.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The language Automatic resolves to: the platform's preferred languages negotiated among the packs.
    pub(crate) fn automatic_language(&self) -> &h3d_l10n::LanguageIdentifier {
        let preferred = self.platform.preferred_languages();
        self.languages
            .negotiate(&h3d_l10n::parse_tags(preferred.iter().map(String::as_str)))
    }

    /// Installs the language the settings ask for on this thread, the UI's, where the text is formatted
    /// (journal/D-017); a language chosen whose pack is gone reads in English.
    /// Its number fields and the plan's drawings follow: their decimal separator is the language's.
    fn apply_language(&mut self, ctx: &egui::Context) {
        let language = match &self.settings.language {
            Language::Automatic => self.automatic_language().clone(),
            Language::Chosen(language) => language.clone(),
        };
        h3d_l10n::install(self.languages.localizer(&[language]));
        typing::install_number_format(ctx);
        self.platform
            .language_shown(&h3d_l10n::language().to_string());
        self.plans = None;
        self.exporting.forget_preview();
    }

    fn time_frame(&mut self) {
        // Frame times are a view's: another view, level or camera starts them afresh.
        let measured = self.measured();
        if measured != self.measuring {
            self.stats = FrameStats::default();
            self.last_frame_ms = None;
            self.measuring = measured;
        }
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

    fn open(&mut self, opened: Opened) {
        self.editing.forget_gesture();
        self.versions = vec![0; opened.bundle.project.levels().count()];
        self.opened = Some(opened);
        self.exporting.forget_project();
        self.generation += 1;
        self.opened_at = self.generation;
        self.plans = None;
        self.textures.clear();
        self.select(None);
        self.plan = None;
        self.framed = None;
        self.frames.clear();
        self.refit();
        self.orbit = None;
        self.walk = None;
        // The eyes chose among the levels and layers of the project that was open.
        self.shown = shown::Shown::default();
    }

    /// The project in 3D: built when a project opens, its changed levels built again after an edit, kept as it was
    /// while a drag goes on, which the plan follows alone (journal/D-009).
    fn scene(&mut self) -> Option<&Arc<Scene>> {
        let opened = self.opened.as_ref()?;
        let dragging = opened.history.dragging();
        let fresh = |scene: &Scene| {
            scene.textures.opened == self.opened_at && scene.library == self.library_version
        };
        if self.loading.is_some() && !self.scene.as_ref().is_some_and(|scene| fresh(scene)) {
            // Built at the opening's own step, once it is shown (lot 4m), not by whichever view asks first.
            return None;
        }
        // What a layer hidden in 3D leaves out, every level's (journal/D-013).
        let hidden: std::collections::HashSet<Id> = {
            let layers = self.shown.layers_hidden(shown::View::ThreeD);
            let project = &opened.bundle.project;
            project
                .levels()
                .flat_map(|level| shown::on_hidden_layers(project, level, layers))
                .collect()
        };
        match &self.scene {
            Some(scene)
                if fresh(scene)
                    && scene.hidden == hidden
                    && (scene.versions == self.versions || dragging) => {}
            Some(scene) if fresh(scene) && scene.versions.len() == self.versions.len() => {
                let changed: Vec<usize> = (0..self.versions.len())
                    .filter(|&index| scene.versions[index] != self.versions[index])
                    .collect();
                let rebuilt = scene.rebuilt(
                    &opened.bundle,
                    (&self.library, self.library_version),
                    self.generation,
                    (&changed, &hidden),
                    self.versions.clone(),
                );
                self.scene = Some(Arc::new(rebuilt));
            }
            _ => {
                // The textures depend on the materials alone, which no edit changes.
                let kept = self.scene.take().map(|scene| Arc::clone(&scene.textures));
                let mut scene = Scene::with(
                    &opened.bundle,
                    (&self.library, self.library_version),
                    self.generation,
                    kept,
                    self.opened_at,
                    &hidden,
                );
                scene.versions.clone_from(&self.versions);
                self.scene = Some(Arc::new(scene));
            }
        }
        self.scene.as_ref()
    }

    /// The levels the 3D view shows, as indices into the project's levels.
    fn shown_levels(&self) -> Vec<usize> {
        self.opened.as_ref().map_or_else(Vec::new, |opened| {
            // Walking, every storey: the one above is the ceiling, those further up are out of sight.
            if self.walk.is_some() {
                return (0..opened.bundle.project.levels().count()).collect();
            }
            self.shown
                .levels(shown::View::ThreeD, &opened.bundle.project, opened.level)
        })
    }

    /// The triangles the 3D view hands the GPU for the levels it shows; `None` without a project, or while one is
    /// opening (lot 4m).
    pub fn triangles_in_3d(&mut self) -> Option<usize> {
        let shown = self.shown_levels();
        self.scene().map(|scene| scene.triangles(&shown))
    }

    /// Whether the 3D scene of the project open is built, without building it.
    #[must_use]
    pub fn scene_built(&self) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|scene| scene.textures.opened == self.opened_at)
    }

    /// Whether a drag is under way: an edit not recorded yet.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.opened
            .as_ref()
            .is_some_and(|opened| opened.history.dragging())
    }

    /// The project's generation the 3D scene was built for, building it if need be (`None` without a project, or while
    /// one is opening, lot 4m): it stays while a drag goes on, the plan alone following (journal/D-009).
    pub fn scene_generation(&mut self) -> Option<u64> {
        self.scene().map(|scene| scene.generation)
    }

    /// Fits the plan to what it shows at the next frame, and until the user moves it.
    fn refit(&mut self) {
        self.plan = None;
        self.plan_fit = Some(egui::Vec2::ZERO);
    }

    /// What a level that draws nothing is fitted to (lot 9i): the nearest storey under it that draws something, else
    /// the site, rather than the origin; a site that draws nothing, the lowest storey that does, where a project
    /// begun from scratch has its walls, since a project opens on its site.
    fn bounds_under(&self) -> Option<(glam::DVec2, glam::DVec2)> {
        let opened = self.opened.as_ref()?;
        let project = &opened.bundle.project;
        let storeys = project.storeys.iter().map(|storey| &storey.level);
        let under: Vec<&h3d_core::model::Level> = if opened.level == 0 {
            storeys.collect()
        } else {
            storeys
                .take(opened.level - 1)
                .rev()
                .chain(std::iter::once(&project.site))
                .collect()
        };
        under.into_iter().find_map(|level| {
            h3d_core::plan::drawing_in(level, self.settings.symbols, &self.library).bounds()
        })
    }

    /// Frames the plan for the level shown, when another was framed last (shown from a menu, or by an edit of the
    /// storeys or its undo, lot 9i): the last level's framing kept, unless it still followed its area; the level's own
    /// put back, else the plan fitted to what it draws (its underlays when it draws nothing else), else, a level that
    /// draws nothing, left where it was rather than sent back to the origin.
    fn frame_level(&mut self) {
        // The roof plan is every level's: its framing kept as the level shown changes.
        if self.roof_plan_shown() {
            return;
        }
        let Some(opened) = &self.opened else { return };
        let shown = h3d_core::edit::LevelRef::at(&opened.bundle.project, opened.level);
        if shown == self.framed {
            return;
        }
        if let Some(last) = std::mem::replace(&mut self.framed, shown) {
            match (&self.plan, self.plan_fit) {
                (Some(plan), None) => {
                    self.frames.insert(last, plan.clone());
                }
                _ => {
                    self.frames.remove(&last);
                }
            }
        }
        if let Some(plan) = shown.and_then(|level| self.frames.get(&level)).cloned() {
            self.plan = Some(plan);
            self.plan_fit = None;
        } else if self.plan.is_none()
            || self
                .plans()
                .and_then(|plans| plans.level.bounds())
                .is_some()
        {
            self.refit();
        } else {
            // Nothing to fit: the plan stays, no longer following its area.
            self.plan_fit = None;
        }
    }

    /// The drawings of the level shown, drawn again when the project or the level changed.
    fn plans(&mut self) -> Option<&Plans> {
        // The library of the project shown, whose round assets the plan draws as circles.
        self.keep_library();
        let opened = self.opened.as_ref()?;
        let version = |index: usize| self.versions.get(index).copied().unwrap_or_default();
        // The other storeys drawn faded (lot 9y); the site is drawn under any storey, painted or not as its eye says.
        let others: Vec<usize> = self
            .shown
            .levels(shown::View::Plan, &opened.bundle.project, opened.level)
            .into_iter()
            .filter(|&index| index > 0 && index != opened.level)
            .collect();
        // The level under the one shown: its stairs open voids the plan dashes.
        let under = opened.level.checked_sub(1);
        let key = (
            (
                self.opened_at,
                version(opened.level),
                version(0),
                others
                    .iter()
                    .map(|&index| (index, version(index)))
                    .collect(),
                under.map(version),
            ),
            opened.level,
            self.settings.symbols,
            self.settings.hidden_in_plan,
            self.library_version,
            {
                let mut hidden: Vec<Id> = self
                    .shown
                    .layers_hidden(shown::View::Plan)
                    .iter()
                    .copied()
                    .collect();
                hidden.sort();
                hidden
            },
        );
        if self.plans.as_ref().is_none_or(|plans| plans.key != key) {
            let began = stats::since_start_ms();
            let symbols = self.settings.symbols;
            // Hidden elements gone from the plan, as set: not drawn, so not tapped either.
            let gone = self.settings.hidden_in_plan == HiddenInPlan::Gone;
            let layers_hidden = self.shown.layers_hidden(shown::View::Plan);
            let project = &opened.bundle.project;
            let drawing = |level: &h3d_core::model::Level| {
                // A layer hidden in plan: its elements neither drawn nor tapped, nor in the walls' outline
                // (journal/D-013).
                let off = shown::on_hidden_layers(project, level, layers_hidden);
                let kept = (!off.is_empty()).then(|| shown::without(level, &off));
                let level = kept.as_ref().unwrap_or(level);
                let mut drawing = h3d_core::plan::drawing_in(level, symbols, &self.library);
                if gone {
                    let hidden = level.hidden_ids();
                    drawing
                        .items
                        .retain(|item| item.element.is_none_or(|id| !hidden.contains(&id)));
                }
                // What a kept roof holds on a hidden layer (a window).
                if !off.is_empty() {
                    drawing
                        .items
                        .retain(|item| item.element.is_none_or(|id| !off.contains(&id)));
                }
                drawing
            };
            let mut level = drawing(opened.shown());
            if let Some(under) = under.and_then(|index| opened.bundle.project.levels().nth(index)) {
                h3d_core::plan::stair_voids(&mut level, under);
            }
            let site = (opened.level > 0).then(|| drawing(&opened.bundle.project.site));
            // The level's redraw measured alone: the other storeys' are drawn as their eyes or their versions change.
            let drawn_ms = stats::since_start_ms() - began;
            let storeys = others
                .iter()
                .filter_map(|&index| {
                    let storey = opened.bundle.project.storeys.get(index - 1)?;
                    Some((index, drawing(&storey.level)))
                })
                .collect();
            self.plans = Some(Plans {
                key,
                level,
                site,
                storeys,
                drawn_ms,
            });
        }
        self.plans.as_ref()
    }

    /// Shows the level `index`: the selection and any gesture forgotten, the plan fitted to it; walking, onto its
    /// floor, where the walk stood in plan.
    fn show_level(&mut self, index: usize) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        if opened.level == index {
            return;
        }
        opened.level = index;
        self.select(None);
        // A gesture or a chain of walls belongs to the level it started on.
        self.editing.forget_gesture();
        // The plan framed for it when next drawn (`frame_level`).
        let floor = self.walk_floor();
        if let Some(walk) = &mut self.walk {
            walk.eye.z = floor + Walk::EYE_HEIGHT;
        }
    }

    /// After an edit, an undo or a redo of `levels`: those levels drawn and built in 3D again, described again at
    /// once; a selection whose element is gone forgotten, an earlier refusal's message cleared.
    fn changed(&mut self, ctx: &egui::Context, levels: &[h3d_core::edit::LevelRef]) {
        self.redraw(levels);
        self.editing.after_edit();
        // Another level shown, the storey shown gone (lot 9i): a gesture belongs to the level it started on.
        if let Some(opened) = &self.opened
            && h3d_core::edit::LevelRef::at(&opened.bundle.project, opened.level) != self.framed
        {
            self.editing.forget_gesture();
        }
        // Walking, on the floor of the storey shown, raised, lowered or another one (lot 9i).
        let floor = self.walk_floor();
        if let Some(walk) = &mut self.walk {
            walk.eye.z = floor + Walk::EYE_HEIGHT;
        }
        // An edit refused before is no longer the news.
        self.error = None;
        self.saving.notice = None;
        if let Some(opened) = &mut self.opened {
            opened.unsaved = true;
            opened.revision += 1;
        }
        // A browser keeps every edit with autosave on; else when the user saves (journal/D-002).
        if self.settings.autosave {
            self.keep(ctx);
        }
        // What the edit or the undo took is no longer selected; the rest stays (journal/D-009, R18).
        if let Some(opened) = &self.opened {
            let held: Vec<Id> = self
                .selection()
                .into_iter()
                .filter(|&id| opened.holds(id))
                .collect();
            self.keep_selected(|id| held.contains(&id));
        }
        ctx.request_repaint();
    }

    /// A wall's thickness, heights and length, typed or dragged (metres, as the panel shows them): each an edit, a
    /// drag one edit; a length moves the wall's end.
    fn wall_values(&mut self, ui: &mut egui::Ui, id: Id) {
        use h3d_core::edit::{AxisEnd, Edit, Element, LevelRef};
        use h3d_core::units::Length;
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let (Some(level), Some(wall)) = (
            LevelRef::holding(project, id),
            project.levels().find_map(|level| level.wall(id)).cloned(),
        ) else {
            return;
        };
        let mut names = vec![
            t!("wall-values-thickness"),
            t!("wall-values-start-height"),
            t!("wall-values-end-height"),
            t!("wall-values-length"),
        ];
        let mut values: Vec<f64> = [
            wall.thickness,
            wall.height_start,
            wall.height_end,
            wall.length(),
        ]
        .map(Length::in_metres)
        .to_vec();
        // A gable's wall: its apex's height too, last, so that the rows above stay put (journal/D-005, R24).
        if let Some(apex) = wall.apex_within() {
            names.push(t!("wall-values-apex-height"));
            values.push(apex.height.in_metres());
        }
        let touched = length_fields(ui, ("wall values", id), &names, &values, 0.001);
        // Up to the roof over it (journal/D-009, R-new-bind): its top the roof's underside; greyed where none is.
        let index = project
            .levels()
            .position(|held| held.wall(id).is_some())
            .unwrap_or_default();
        let over = h3d_core::roofing::RoofsOver::at(project, index);
        let roof = wall.roof.or_else(|| over.over(&wall));
        let mut rises = wall.roof.is_some();
        let checkbox = ui
            .add_enabled(
                roof.is_some(),
                egui::Checkbox::new(&mut rises, t!("wall-up-to-roof")),
            )
            .on_hover_text(t!("wall-up-to-roof-hint"))
            .on_disabled_hover_text(t!("wall-up-to-roof-none"));
        if checkbox.changed() {
            let edit = Edit::RiseToRoof {
                level,
                wall: id,
                roof: if rises { roof } else { None },
            };
            if let Some(opened) = &mut self.opened {
                match opened.apply(&edit) {
                    Ok(levels) => self.changed(ui.ctx(), &levels),
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            return;
        }
        let Some(touched) = touched else {
            return;
        };
        let metres = Length::metres(touched.value);
        let edit = if touched.index == 3 {
            Edit::MoveWallEnd {
                level,
                wall: id,
                end: AxisEnd::End,
                to: wall.start + wall.direction() * metres.in_metres(),
            }
        } else {
            let mut changed = wall.clone();
            match touched.index {
                0 => changed.thickness = metres,
                1 => changed.height_start = metres,
                2 => changed.height_end = metres,
                _ => {
                    if let Some(apex) = &mut changed.apex {
                        apex.height = metres;
                    }
                }
            }
            Edit::Put {
                level,
                element: Element::Wall(Box::new(changed)),
            }
        };
        self.field_edit(ui.ctx(), &edit, touched);
    }

    /// An edit from a field: applied once when typed; while the field is dragged, one edit, a step refused keeping
    /// the last that held, the drag recorded all the same when it ends.
    fn field_edit(&mut self, ctx: &egui::Context, edit: &h3d_core::edit::Edit, touched: Touched) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        if !(touched.dragging || touched.stopped) {
            match opened.apply(edit) {
                Ok(levels) => self.changed(ctx, &levels),
                Err(error) => self.error = Some(error.to_string()),
            }
            return;
        }
        let step = opened.history.drag(&mut opened.bundle.project, edit);
        let refused = step
            .as_ref()
            .err()
            .map(|error| crate::said::edit_error(error, &[]));
        let ended = touched
            .stopped
            .then(|| opened.history.end_drag(&opened.bundle.project))
            .flatten();
        match (ended, step) {
            (Some(levels), _) => self.changed(ctx, &levels),
            (None, Ok(levels)) => self.redraw(&levels),
            (None, Err(_)) => {}
        }
        if refused.is_some() {
            self.error = refused;
        }
    }

    /// Cleans up the walls of every level, as one edit (journal/D-009): what it changed said first, from a
    /// copy; nothing recorded when they are clean.
    fn clean_up(&mut self, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let project = &opened.bundle.project;
        let levels: Vec<_> = (0..=project.storeys.len())
            .filter_map(|index| h3d_core::edit::LevelRef::at(project, index))
            .collect();
        let mut copy = project.clone();
        let report = std::iter::once(&mut copy.site)
            .chain(copy.storeys.iter_mut().map(|storey| &mut storey.level))
            .map(h3d_core::cleanup::clean_up)
            .fold(
                h3d_core::cleanup::CleanUp::default(),
                h3d_core::cleanup::CleanUp::and,
            );
        if report.is_empty() {
            self.saving.notice = Some(t!("cleanup-clean-already"));
            return;
        }
        match opened.apply(&h3d_core::edit::Edit::CleanUpWalls { levels }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.saving.notice = Some(cleaned(report));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The storey below the level shown, if it is a storey with one below it.
    fn storey_under(&self) -> Option<&h3d_core::model::Storey> {
        let opened = self.opened.as_ref()?;
        opened
            .bundle
            .project
            .storeys
            .get(opened.level.checked_sub(2)?)
    }

    /// Lines the walls of the storey shown up on those of the storey below, as one edit (journal/D-009,
    /// R13): the Edit menu's.
    fn align_with_below(&mut self, ctx: &egui::Context) {
        self.align(None, ctx);
    }

    /// Lines the wall selected up on the wall of the storey below under it, as one edit (journal/D-009,
    /// R13): the edit mode panel's, the wall chosen, within a wall's thickness or so.
    fn align_wall_with_below(&mut self, ctx: &egui::Context) {
        if let Some(wall) = self.selected {
            self.align(Some(wall), ctx);
        }
    }

    /// Lines the storey shown's walls, or its wall `wall` alone, up on the storey below, as one edit: how many walls
    /// moved said first, from a copy; nothing recorded when they are lined up already; or why not.
    fn align(&mut self, wall: Option<Id>, ctx: &egui::Context) {
        use h3d_core::align::{WallAligned, squared_with_below, wall_with_below};
        use h3d_core::edit::Edit;
        let Some(below) = self.storey_under().map(|storey| storey.level.clone()) else {
            return;
        };
        let Some(opened) = &mut self.opened else {
            return;
        };
        let Some(storey) = opened.bundle.project.storeys.get(opened.level - 1) else {
            return;
        };
        let (id, mut copy) = (storey.id, storey.level.clone());
        // Whether some walls could not be squared: lined up only, or left as they were (D-009).
        let (moved, edit, already, unsquared) = match wall {
            None => {
                let aligned = squared_with_below(&mut copy, &below);
                (
                    Some(aligned.moved),
                    Edit::AlignWithBelow { storey: id },
                    t!("align-walls-already"),
                    !aligned.squared,
                )
            }
            Some(wall) => (
                match wall_with_below(&mut copy, &below, wall) {
                    WallAligned::Moved(moved) => Some(moved),
                    WallAligned::NothingBelow | WallAligned::Refused => None,
                },
                Edit::AlignWallWithBelow { storey: id, wall },
                t!("align-wall-already"),
                false,
            ),
        };
        if moved == Some(0) {
            self.saving.notice = Some(if unsquared {
                t!("align-not-squared")
            } else {
                already
            });
            return;
        }
        // Refused, the edit says why.
        match opened.apply(&edit) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                if let Some(moved) = moved {
                    let unsquared = if unsquared { "yes" } else { "no" };
                    self.saving.notice =
                        Some(t!("align-done", count = moved, unsquared = unsquared));
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Whether the element `id` is hidden, and how.
    fn hidden_state(&self, id: Id) -> Hidden {
        let Some(opened) = &self.opened else {
            return Hidden::Shown;
        };
        if opened.floor_slab(id).is_some() {
            return Hidden::Never;
        }
        let Some(level) = opened
            .bundle
            .project
            .levels()
            .find(|level| level.ids().any(|held| held == id))
        else {
            return Hidden::Shown;
        };
        if level.hidden.contains(&id) {
            Hidden::Marked
        } else if level.hidden_ids().contains(&id) {
            Hidden::WithHost
        } else {
            Hidden::Shown
        }
    }

    /// Hides the element `id`, or shows it again, as an edit (journal/D-005, R11).
    fn set_hidden(&mut self, id: Id, hidden: bool, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let Some(level) = h3d_core::edit::LevelRef::holding(&opened.bundle.project, id) else {
            return;
        };
        match opened.apply(&h3d_core::edit::Edit::SetHidden { level, id, hidden }) {
            Ok(levels) => self.changed(ctx, &levels),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Marks the elements `ids` hidden, or shown again, each on the level holding it, as one edit (lot 9y); or says
    /// why not.
    fn set_hidden_several(&mut self, ids: &[Id], hidden: bool, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let elements: Vec<(h3d_core::edit::LevelRef, Id)> = ids
            .iter()
            .filter_map(|&id| {
                let level = h3d_core::edit::LevelRef::holding(&opened.bundle.project, id)?;
                Some((level, id))
            })
            .collect();
        if elements.is_empty() {
            return;
        }
        match opened.apply(&h3d_core::edit::Edit::SetHiddenSeveral { elements, hidden }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                if hidden {
                    self.forget_hidden_selection();
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Removes the elements selected, with what goes with them (a wall's openings), as one edit.
    fn delete(&mut self, ctx: &egui::Context) {
        let selection = self.selection();
        // The set gone, selecting several goes with it: one finger pans again.
        if !selection.is_empty() {
            self.editing.picking = editing::Picking::One;
        }
        match selection[..] {
            [] => {}
            [id] => self.remove(id, ctx),
            _ => self.remove_several(&selection, ctx),
        }
    }

    /// Removes the elements `ids`, each with what goes with it, as one edit undone at once; or says why not. A storey's
    /// identifier among them removes its floor slab in the same edit (journal/D-009, R27); none the project
    /// holds, nothing changes.
    fn remove_several(&mut self, ids: &[Id], ctx: &egui::Context) {
        use h3d_core::edit::LevelRef;
        let Some(opened) = &mut self.opened else {
            return;
        };
        let elements: Vec<(LevelRef, Id)> = ids
            .iter()
            .filter_map(|&id| {
                let level = LevelRef::holding(&opened.bundle.project, id)
                    .or_else(|| opened.floor_slab(id).map(|_| LevelRef::Storey(id)))?;
                Some((level, id))
            })
            .collect();
        if elements.is_empty() {
            return;
        }
        match opened.apply(&h3d_core::edit::Edit::RemoveSeveral { elements }) {
            Ok(levels) => self.changed(ctx, &levels),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Removes the element `id`, with what goes with it, as an edit; or says why not. A storey's identifier removes
    /// its floor slab (journal/D-009, R27).
    fn remove(&mut self, id: Id, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        if opened.floor_slab(id).is_some() {
            self.remove_several(&[id], ctx);
            return;
        }
        let Some(level) = h3d_core::edit::LevelRef::holding(&opened.bundle.project, id) else {
            return;
        };
        match opened.apply(&h3d_core::edit::Edit::Remove { level, id }) {
            Ok(levels) => self.changed(ctx, &levels),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Marks `levels` changed: their plan and their solids are derived again, the other levels' kept
    /// (journal/D-009); a leak marked is forgotten.
    fn redraw(&mut self, levels: &[h3d_core::edit::LevelRef]) {
        self.generation += 1;
        // Where the walls leaked was found among walls that may have moved.
        self.editing.regions.forget_leak();
        let Some(opened) = &self.opened else { return };
        let count = opened.bundle.project.levels().count();
        if self.versions.len() != count {
            // A storey added or removed (lot 9i): every level at a version none had, drawn and built again.
            self.versions = vec![self.generation; count];
            return;
        }
        for &level in levels {
            if let Some(version) = opened
                .index_of(level)
                .and_then(|index| self.versions.get_mut(index))
            {
                *version += 1;
            }
        }
    }

    /// A tap in the 3D view with the Object or Window tool, meeting the model at `point` (metres, its height from the
    /// site's ground): the object chosen placed there, laid on the roof met; a window on the roof met, else on the
    /// wall there (the user's check of 9t).
    fn place_in_3d(&mut self, point: glam::DVec3, ctx: &egui::Context) {
        if self.editing.tool() == editing::Tool::Object {
            self.place_object(point.truncate(), PLACED_IN_3D, Some(point.z), ctx);
        // The roof first: under its eaves, the point met may lie within a wall's reach in plan. A wall met falls
        // to `place_opening`, which asks the roof again only to say why none takes it.
        } else if !self.place_roof_window(point.truncate(), Some(point.z), ctx) {
            let window = h3d_core::model::FillingKind::Window;
            self.place_opening(window, point.truncate(), PLACED_IN_3D, Some(point.z), ctx);
        }
    }

    /// Takes back the last edit, if any: a drag under way is recorded first, and so taken back.
    fn undo(&mut self, ctx: &egui::Context) {
        // The last wall of a chain taken back, the chain goes on from its start (lot 9n).
        // A drag under way is what the undo takes back, its steps no change of revision: the chain then ends.
        let chain = self.editing.chain_undone(
            self.opened
                .as_ref()
                .filter(|opened| !opened.history.dragging())
                .map(|opened| opened.revision),
        );
        self.editing.forget_gesture();
        if let Some(levels) = self.opened.as_mut().and_then(Opened::undo) {
            self.changed(ctx, &levels);
            if let (Some(chain), Some(opened)) = (chain, &self.opened) {
                self.editing.go_on(chain, opened.revision);
            }
        }
    }

    /// Applies again the last edit taken back, if any.
    fn redo(&mut self, ctx: &egui::Context) {
        self.editing.forget_gesture();
        if let Some(levels) = self.opened.as_mut().and_then(Opened::redo) {
            self.changed(ctx, &levels);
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
                .add_enabled(undo.is_some(), egui::Button::new(t!("history-undo")))
                .on_hover_text(
                    undo.map_or_else(String::new, |name| t!("history-undo-named", edit = name)),
                );
            if button.clicked() {
                self.undo(ui.ctx());
            }
            let button = ui
                .add_enabled(redo.is_some(), egui::Button::new(t!("history-redo")))
                .on_hover_text(
                    redo.map_or_else(String::new, |name| t!("history-redo-named", edit = name)),
                );
            if button.clicked() {
                self.redo(ui.ctx());
            }
        });
    }

    /// What the menus take of this frame's input, seen as it begins, before the menus close: the keys while one is
    /// open or the settings window is, and a press that begins then, which only closes it.
    fn take_menu_input(&mut self, ctx: &egui::Context) {
        let menu = egui::Popup::is_any_open(ctx);
        self.taken.keys = menu || self.settings_open();
        if ctx.input(|input| input.pointer.any_pressed()) {
            self.taken.press = menu;
        }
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
        if self.taken.keys {
            return;
        }
        if !self.editing.has_the_keys()
            && ctx
                .input(|input| input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace))
        {
            self.delete(ctx);
            return;
        }
        // The longer shortcut first: ⇧⌘Z would also match ⌘Z.
        if ctx.input_mut(|input| redo.iter().any(|shortcut| input.consume_shortcut(shortcut))) {
            self.redo(ctx);
        } else if ctx.input_mut(|input| input.consume_shortcut(&undo)) {
            self.undo(ctx);
        } else if let Some(id) = self.selected
            && self.also_selected.is_empty()
            && ctx.input_mut(|input| {
                input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::D))
            })
        {
            // The usual Duplicate (journal/D-009): doors, windows and openings, objects at 4j.
            self.duplicate(id, ctx);
        }
    }

    /// Whether the plan draws the storey below's walls under the storey shown: on a storey with one below it, while
    /// its eye in plan is open (journal/D-009, R13; lot 9y).
    pub fn storey_below_drawn(&mut self) -> bool {
        let below = self
            .opened
            .as_ref()
            .and_then(|opened| opened.level.checked_sub(1));
        self.plans()
            .is_some_and(|plans| below.is_some_and(|below| plans.storey(below).is_some()))
    }

    /// The levels the plan draws faded with the one shown, as indices into the project's levels, upwards.
    pub fn levels_in_plan(&mut self) -> Vec<usize> {
        let site = self.site_in_plan();
        self.plans().map_or_else(Vec::new, |plans| {
            let site = (site && plans.site.is_some()).then_some(0);
            site.into_iter()
                .chain(plans.storeys.iter().map(|(index, _)| *index))
                .collect()
        })
    }

    /// Whether the plan draws the site under the storey shown: a storey shown, the site's eye in plan open.
    fn site_in_plan(&self) -> bool {
        self.opened.as_ref().is_some_and(|opened| {
            opened.level > 0
                && self
                    .shown
                    .draws(shown::View::Plan, &opened.bundle.project, opened.level, 0)
        })
    }

    /// Whether the edit mode draws the storey below and snaps to it: the mode on, the storey below's eye in plan
    /// open (journal/D-009, R13; lot 9y).
    pub(super) fn below_shown(&self) -> bool {
        self.editing.on
            && self.opened.as_ref().is_some_and(|opened| {
                opened.level > 1
                    && self.shown.draws(
                        shown::View::Plan,
                        &opened.bundle.project,
                        opened.level,
                        opened.level - 1,
                    )
            })
    }

    /// The levels the 3D view draws, as indices into the project's levels, upwards.
    #[must_use]
    pub fn levels_in_3d(&self) -> Vec<usize> {
        self.shown_levels()
    }

    /// The element selected last, of any level, if any: the one the panels show when one alone is selected.
    #[must_use]
    pub fn selected(&self) -> Option<Id> {
        self.selected
    }

    /// The elements selected, in the order they were added, the last [`App::selected`]; one at most but for
    /// several picked at once (journal/D-009, R18).
    #[must_use]
    pub fn selection(&self) -> Vec<Id> {
        self.also_selected
            .iter()
            .copied()
            .chain(self.selected)
            .collect()
    }

    /// Whether more than one element is selected: the panels then show the set, not one element's fields.
    pub(super) fn several_selected(&self) -> bool {
        !self.also_selected.is_empty()
    }

    /// Selects the element `id` alone, of any level, as a tap on it in the plan does (or a click in the element
    /// list); `None` clears the selection.
    pub fn select(&mut self, id: Option<Id>) {
        // A roof's corner chosen goes with its roof's selection (lot 11d).
        if self
            .editing
            .roofs
            .corner
            .is_some_and(|(roof, _)| Some(roof) != id)
        {
            self.editing.roofs.corner = None;
        }
        // A roof selected anew shows its first sloped side (lot 11e).
        if self.selected != id {
            self.editing.roofs.forget_side();
        }
        self.selected = id;
        self.also_selected.clear();
        self.picked_in_3d.clear();
    }

    /// Adds the element `id` to the selection, last, or takes it out if it is in it already, as a shift or command
    /// tap does (journal/D-009, R18).
    pub fn toggle_selected(&mut self, id: Id) {
        if self.selected == Some(id) {
            self.selected = self.also_selected.pop();
        } else if let Some(at) = self.also_selected.iter().position(|&held| held == id) {
            self.also_selected.remove(at);
        } else {
            self.also_selected.extend(self.selected);
            self.selected = Some(id);
        }
    }

    /// Adds the elements `ids` to the selection, in their order, those already in it left where they are.
    pub(super) fn add_to_selection(&mut self, ids: &[Id]) {
        for &id in ids {
            if !self.selection().contains(&id) {
                self.toggle_selected(id);
            }
        }
    }

    /// Keeps of the selection the elements `keep` accepts, in their order; the last kept is the one the panels show.
    fn keep_selected(&mut self, keep: impl Fn(Id) -> bool) {
        let mut kept = self.selection();
        kept.retain(|&id| keep(id));
        self.picked_in_3d.retain(|id| kept.contains(id));
        self.selected = kept.pop();
        self.also_selected = kept;
    }

    /// Selects the element `id` as a tap on it in the 3D view does: hiding a plan family then leaves it selected.
    pub fn select_in_3d(&mut self, id: Option<Id>) {
        self.select(id);
        self.picked_in_3d.extend(id);
    }

    /// The drawing the plan's pane paints: the level shown's, or the roof plan when chosen (lot 11k); `None` without a
    /// project.
    pub fn plan(&mut self) -> Option<&Drawing> {
        if self.roof_plan_shown() {
            return self.roof_plan();
        }
        self.plans().map(|plans| &plans.level)
    }

    /// The plan's families, each shown or hidden: hidden, a family is neither drawn nor tapped, and what the plan
    /// selected on it is forgotten. In the View menu's Plan content.
    pub(super) fn families_ui(&mut self, ui: &mut egui::Ui) {
        for family in Family::ALL {
            let mut shown = self.families.contains(&family);
            if ui.checkbox(&mut shown, family_name(family)).changed() {
                if shown {
                    self.families.insert(family);
                } else {
                    self.families.remove(&family);
                    self.forget_hidden_selection();
                }
            }
        }
    }

    /// A tap in the plan at `point`, within `tolerance`, outside an edit tool: the element of the level shown under
    /// it, else a site's object drawn under the storey shown, else nothing, selected; with `adding` (a shift or
    /// command tap, Select several in the edit mode), the element added to the selection or taken out of it. The plan
    /// shown at `scale` points a metre: a text too small to be drawn there is not taken (lot 9q).
    fn select_in_plan(&mut self, point: glam::DVec2, tolerance: f64, scale: f64, adding: bool) {
        // On a roof selected, a tap near a side's edge shows that side, the roof kept (lot 11e).
        if !adding && self.roof_side_tap(point, tolerance) {
            return;
        }
        // An opening's gap first: what the plan draws over it (a slab opening) would take it (lot 9o); a roof's inside
        // last, where nothing else is (lot 11e).
        let hit = self
            .element_at(point, tolerance, scale)
            .or_else(|| {
                self.site_object_at(point, tolerance)
                    .map(|object| object.id)
            })
            .or_else(|| self.roof_inside(point));
        match hit {
            Some(id) if adding => {
                self.toggle_selected(id);
                // Taken in the plan now, or taken out.
                self.picked_in_3d.remove(&id);
            }
            // A tap on nothing clears the selection, several or not: the way out for a finger.
            _ => self.select(hit),
        }
        if let Some(id) = hit {
            self.material_tapped_in_plan(id, point);
        }
    }

    /// Forgets a selection made in the plan when the plan drew it and draws nothing of it any more: its family was
    /// hidden, or the site no longer drawn under the storey for one of the site's objects; each element of the
    /// selection alike. What was tapped in 3D stays, the 3D view showing it still; so does what the plan never drew.
    pub(super) fn forget_hidden_selection(&mut self) {
        if self.plans.is_none() {
            return;
        }
        let gone: Vec<Id> = self
            .selection()
            .into_iter()
            .filter(|&id| !self.picked_in_3d.contains(&id) && self.hidden_from_plan(id))
            .collect();
        self.keep_selected(|id| !gone.contains(&id));
    }

    /// Whether the plan drew the element `id` and draws nothing of it any more, its family hidden or the site no
    /// longer under the storey.
    fn hidden_from_plan(&self, id: Id) -> bool {
        let Some(plans) = &self.plans else {
            return false;
        };
        // On a layer hidden in plan, of the level shown or of the site drawn under it (journal/D-013).
        if let Some(opened) = &self.opened {
            let project = &opened.bundle.project;
            let hidden = self.shown.layers_hidden(shown::View::Plan);
            let off = |level: &h3d_core::model::Level| {
                level.ids().any(|held| held == id)
                    && shown::on_hidden_layers(project, level, hidden).contains(&id)
            };
            if off(opened.shown()) || (opened.level > 0 && off(&project.site)) {
                return true;
            }
        }
        let site_object = plans.site.is_some()
            && self.opened.as_ref().is_some_and(|opened| {
                opened.level > 0
                    && opened
                        .bundle
                        .project
                        .site
                        .objects
                        .iter()
                        .any(|o| o.id == id)
            });
        if site_object && !self.site_in_plan() {
            return true;
        }
        let drawing = match &plans.site {
            Some(site) if site_object => site,
            _ => &plans.level,
        };
        // An identifier is no way to see or tap its element.
        let mut drawn = drawing
            .items
            .iter()
            .filter(|item| item.element == Some(id) && item.family != Family::Identifiers)
            .peekable();
        drawn.peek().is_some() && !drawn.any(|item| self.families.contains(&item.family))
    }

    /// The diagnostics: frame times, the 3D scene, the underlays on the GPU, the platform's capabilities. In a window
    /// of the View menu.
    pub(super) fn diagnostics_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(first) = self.first_frame_ms {
            ui.label(t!("diagnostics-first-frame", ms = format!("{first:.0}")));
        }
        let mean = self.stats.mean();
        ui.label(t!(
            "diagnostics-frame",
            mean = h3d_l10n::number(f64::from(mean), 1),
            p95 = h3d_l10n::number(f64::from(self.stats.p95()), 1),
            fps = format!("{:.0}", if mean > 0.0 { 1000.0 / mean } else { 0.0 })
        ));
        // What the frame times measure: the views, the level, the camera (lot 4l).
        ui.label(t!("diagnostics-measured", what = self.measured()));
        if let Some(plans) = &self.plans {
            ui.label(t!(
                "diagnostics-plan-drawn",
                ms = h3d_l10n::number(plans.drawn_ms, 1)
            ));
        }
        // Frame times mean something only while redrawing continuously: start them afresh on each switch.
        if ui
            .checkbox(&mut self.continuous, t!("diagnostics-continuous"))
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
                t!("diagnostics-textures-kept")
            } else {
                t!(
                    "diagnostics-textures",
                    ms = format!("{:.0}", report.textures_ms)
                )
            };
            let mb = |bytes: usize| h3d_l10n::number(megabytes(bytes), 1);
            ui.label(t!(
                "diagnostics-scene",
                ms = format!(
                    "{:.0}",
                    report.solids_ms + report.textures_ms + report.packing_ms
                ),
                solids = format!("{:.0}", report.solids_ms),
                textures = textures,
                packing = format!("{:.0}", report.packing_ms),
                triangles = report.triangles
            ));
            ui.label(t!(
                "diagnostics-memory",
                gpu = mb(report.gpu_bytes()),
                gpu_buffers = mb(report.buffer_bytes),
                gpu_textures = mb(report.gpu_texture_bytes),
                cpu = mb(report.cpu_bytes()),
                solids = mb(report.solids_bytes),
                buffers = mb(report.buffer_bytes),
                cpu_textures = mb(report.texture_bytes)
            ));
        }
        // The underlays as the GPU holds them (lot 2g): their size, the GPU's limit, how long each took.
        let limit = ui.input(|input| input.max_texture_side);
        ui.label(t!(
            "diagnostics-underlays",
            count = self.textures.report.len(),
            limit = limit
        ));
        for decoded in &self.textures.report {
            let Some(([w, h], [uw, uh])) = decoded.sizes else {
                ui.label(t!(
                    "diagnostics-underlay-undecoded",
                    file = decoded.file.as_str()
                ));
                continue;
            };
            let mipmaps = decoded.mipmaps_milliseconds.map_or_else(String::new, |ms| {
                t!("diagnostics-mipmaps", ms = format!("{ms:.0}"))
            });
            ui.label(t!(
                "diagnostics-underlay",
                size = format!("{w}×{h}"),
                gpu = format!("{uw}×{uh}"),
                ms = format!("{:.0}", decoded.milliseconds),
                mipmaps = mipmaps
            ));
        }
        let capabilities = self.platform.capabilities();
        let yes_no = |value: bool| if value { "yes" } else { "no" };
        for (what, value) in [
            ("files", capabilities.file_system),
            ("pdf", capabilities.pdf),
            ("tools", capabilities.external_tools),
            ("windows", capabilities.multiple_windows),
        ] {
            ui.label(t!(
                "diagnostics-capability",
                what = what,
                value = yes_no(value)
            ));
        }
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
            if !self.taken.keys {
                walk_about(ui, &response, walk, self.settings.keyboard);
            }
            walk.view_projection(aspect)
        } else {
            orbit_about(ui, &response, rect, orbit);
            orbit.view_projection(aspect)
        };
        if response.clicked()
            && !self.taken.press
            && let Some(pos) = response.interact_pointer_pos()
        {
            let offset = pos - rect.center();
            let ndc = Vec2::new(
                offset.x / rect.width() * 2.0,
                -offset.y / rect.height() * 2.0,
            );
            let (origin, direction) = crate::camera::ray(view_projection, ndc);
            let shown = self.shown_levels();
            // The Object and Window tools place where the tap meets the model, in plan (lot 9t: a solar panel or a
            // window on a roof's slope, on the roof met), as a tap in the plan does; nothing selected.
            let placing = (self.editing.on
                && matches!(
                    self.editing.tool(),
                    editing::Tool::Object
                        | editing::Tool::Opening(h3d_core::model::FillingKind::Window)
                ))
            .then(|| {
                self.scene().and_then(|scene| {
                    scene.pick_point(&shown, origin.as_dvec3(), direction.as_dvec3())
                })
            })
            .flatten();
            let met = if let Some(point) = placing {
                self.place_in_3d(point, ui.ctx());
                None
            } else {
                // Select narrowed to a kind passes by the parts of the others (lot 9y).
                let narrowed = self.narrowed_to();
                self.scene().and_then(|scene| {
                    scene.pick_part(&shown, (origin.as_dvec3(), direction.as_dvec3()), |id| {
                        narrowed
                            .as_ref()
                            .is_none_or(|ids| id.is_some_and(|id| ids.contains(&id)))
                    })
                })
            };
            let picked = met.and_then(|(_, element, _, _)| element);
            match picked {
                _ if placing.is_some() => {}
                // A shift or command tap, or Select several, adds to the selection or takes out, as in the plan.
                Some(id) if adding(ui) || self.editing.several() => {
                    self.toggle_selected(id);
                    if self.selection().contains(&id) {
                        self.picked_in_3d.insert(id);
                    } else {
                        self.picked_in_3d.remove(&id);
                    }
                }
                _ => self.select_in_3d(picked),
            }
            // The face met, for the materials' picker (lot 9k).
            if let Some((level, element, slot, point)) = met {
                self.material_tapped_in_3d(level, element, slot);
                // A roof's side met shows that side (lot 11e), and the segment of it met (lot 11g).
                if let Some(h3d_core::model::MaterialSlot::RoofSide { roof, side, .. }) = slot
                    && self.selected == Some(roof)
                {
                    self.show_side_met(roof, side, point);
                }
            }
        }
        let painter = ui.painter_at(rect);
        // Under the scene, which covers it, for a view without a GPU.
        let [r, g, b] = render::BACKGROUND;
        painter.rect_filled(rect, 0.0, Color32::from_rgb(r, g, b));
        if self.backend.is_some() {
            let shown = self.shown_levels();
            let segment = self.segment_in_3d();
            let callback = SceneCallback {
                view_projection,
                rect,
                scene: self.scene().cloned(),
                shown,
                selected: self.selection(),
                segment,
            };
            painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
                rect, callback,
            ));
        } else {
            // A label rather than painted text: screen readers and the UI tests see it; not selectable, so that a tap
            // goes through it to the view.
            ui.put(
                Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 24.0)),
                egui::Label::new(t!("view-needs-gpu")).selectable(false),
            );
        }
        view_title(&painter, rect, &t!("view-title-3d"));
    }

    /// The plan's drawings painted: what lies under the level shown, faded, then the level itself, the north arrow.
    fn paint_plan(&mut self, painter: &egui::Painter, rect: Rect, plan: &PlanView) {
        if let (Some(opened), Some(plans)) = (&self.opened, &self.plans) {
            let files = &opened.bundle.files;
            let site_hidden = opened.bundle.project.site.hidden_ids();
            let selection = self.selection();
            let mut painting = Painting {
                painter,
                rect,
                view: plan,
                families: &self.families,
                selected: &selection,
                opacity: SITE_UNDER,
                hidden: &site_hidden,
                walls_see_through: self.editing.on && self.settings.walls_see_through,
                print: false,
            };
            // Placing an underlay, the storey below's seen through beside its walls, the site's under the lowest
            // storey (lot 9j).
            self.editing.underlays.beneath_painted = self.underlays_beneath_shown()
                && underlays::paint_beneath(&painting, plans, opened, files, &mut self.textures);
            let under = Under {
                site: self.site_in_plan(),
                underlays: !self.editing.underlays.beneath_painted,
            };
            paint_under(&painting, plans, opened, under, &mut self.textures);
            let level_hidden = opened.shown().hidden_ids();
            painting.opacity = 1.0;
            painting.hidden = &level_hidden;
            painting.paint(&plans.level, files, &mut self.textures);
            north_arrow(painter, rect, opened.bundle.project.north.in_radians());
        }
    }

    /// The roof plan painted (lot 11k): every roof's lines at full strength, whatever the plan content's families, the
    /// north arrow.
    fn paint_roof_plan(&mut self, painter: &egui::Painter, rect: Rect, plan: &PlanView) {
        self.roof_plan();
        let (Some(opened), Some((_, drawing))) = (&self.opened, &self.roof_plan_drawn) else {
            return;
        };
        let selection = self.selection();
        let families = BTreeSet::from([Family::Roofs]);
        Painting {
            painter,
            rect,
            view: plan,
            families: &families,
            selected: &selection,
            opacity: 1.0,
            hidden: &BTreeSet::new(),
            walls_see_through: false,
            print: false,
        }
        .paint(drawing, &opened.bundle.files, &mut self.textures);
        north_arrow(painter, rect, opened.bundle.project.north.in_radians());
    }

    fn view_plan(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if rect.width() < 50.0 {
            // Not drawn: no point of the model is found on screen.
            self.plan_rect = None;
            return;
        }
        self.frame_level();
        let roof_plan = self.roof_plan_shown();
        let bounds = if roof_plan {
            self.roof_plan().and_then(Drawing::bounds)
        } else {
            self.plans().and_then(|plans| plans.level.bounds())
        }
        .or_else(|| self.bounds_under());
        let size = rect.size();
        if let Some(fitted) = self.plan_fit
            && (fitted - size).length() > 1.0
        {
            self.plan = Some(match bounds {
                Some((low, high)) => {
                    // Clear of the edit mode's panel, folded or not: the plan never moves for it.
                    PlanView::fitting_below(
                        low.as_vec2(),
                        high.as_vec2(),
                        to_glam(size),
                        editing::tools_band(ui, size.x),
                    )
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
        // The roof plan is for reading: a drag pans it.
        let drag_pans = roof_plan || self.edit_drag(ui, &response, rect, &plan);
        navigate(ui, &response, rect, &mut plan, drag_pans);
        if plan != before {
            self.plan_fit = None;
        }
        if response.clicked()
            && !self.taken.press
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
            if self.export_tap(point) || roof_plan {
                // A section line's point, placed for the export window (lot 6f); in the roof plan, nothing tapped.
            } else if !self.edit_tap(point, tolerance, ui.ctx()) {
                let adding = adding(ui) || self.editing.several();
                self.select_in_plan(point, tolerance, f64::from(plan.scale), adding);
            }
        }
        let hovered = response
            .hover_pos()
            .map(|pos| plan.to_model(to_glam(pos - rect.center())).as_dvec2());
        let reach = f64::from(tap_tolerance(ui.input(egui::InputState::any_touches)) / plan.scale);
        if !roof_plan {
            self.edit_hover(ui, hovered, reach);
        }

        // Drawn again after the drag's step of this frame: the plan under the handles, not one step behind.
        self.plans();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(250, 250, 246));
        grid(&painter, rect, &plan);
        if roof_plan {
            self.paint_roof_plan(&painter, rect, &plan);
        } else {
            self.paint_plan(&painter, rect, &plan);
        }
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, Color32::GRAY),
            StrokeKind::Inside,
        );
        if !roof_plan {
            self.refresh_segment_shown();
            self.paint_edit(&painter, rect, &plan);
        }
        self.paint_section_lines(&painter, rect, &plan);
        let title = if roof_plan {
            t!("view-title-roof-plan")
        } else {
            t!("view-title-plan")
        };
        view_title(&painter, rect, &title);
        self.plan = Some(plan);
        self.plan_rect = Some(rect);
        if !roof_plan {
            self.edit_panel(ui, rect);
        }
    }
}

/// What the plan paints faded with the level shown, besides the other storeys it draws.
#[derive(Debug, Clone, Copy)]
struct Under {
    /// The site, under a storey: its eye in plan open.
    site: bool,
    /// The other storeys' underlays, with the underlays' family: not while an underlay is placed, the storey below's
    /// then painted more strongly (journal/D-009, R23).
    underlays: bool,
}

/// What the plan paints faded with the level shown, under it (lot 9y): the site, as `under` says; then every other
/// storey whose eye in plan is open, its underlays first, as `under` says, then its walls, to line the level's up on
/// (journal/D-009, R13), its hidden elements greyed (or gone with its drawing's), none selected.
fn paint_under(
    painting: &Painting<'_>,
    plans: &Plans,
    opened: &crate::project::Opened,
    under: Under,
    textures: &mut Textures,
) {
    let files = &opened.bundle.files;
    if under.site
        && let Some(site) = &plans.site
    {
        painting.paint(site, files, textures);
    }
    let storeys: Vec<(&Drawing, BTreeSet<Id>)> = plans
        .storeys
        .iter()
        .filter_map(|(index, drawing)| {
            let storey = opened.bundle.project.storeys.get(index - 1)?;
            Some((drawing, storey.level.hidden_ids()))
        })
        .collect();
    let mut families = vec![Family::Walls];
    if under.underlays && painting.families.contains(&Family::Underlays) {
        families.insert(0, Family::Underlays);
    }
    for family in families {
        let only = BTreeSet::from([family]);
        for (drawing, hidden) in &storeys {
            Painting {
                families: &only,
                selected: &[],
                opacity: STOREY_BELOW,
                hidden,
                ..*painting
            }
            .paint(drawing, files, textures);
        }
    }
}

/// Whether a tap adds to the selection rather than replacing it: shift or command held (journal/D-009,
/// R18).
fn adding(ui: &egui::Ui) -> bool {
    ui.input(|input| input.modifiers.shift || input.modifiers.command)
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

/// Pans and zooms the plan with a pinch, a wheel, and a drag when `drag_pans` (not one the edit mode moves an element
/// by).
fn navigate(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: Rect,
    plan: &mut PlanView,
    drag_pans: bool,
) {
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
        if drag_pans && response.dragged() {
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
        t!("north-letter"),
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
        t!("drop-to-open"),
        egui::FontId::proportional(24.0),
        Color32::WHITE,
    );
}

/// A family of the plan's drawing, as View > Plan content lists it, in the thread's language.
fn family_name(family: Family) -> String {
    match family {
        Family::Underlays => t!("family-underlays"),
        Family::Rooms => t!("family-rooms"),
        Family::SlabOpenings => t!("family-slab-openings"),
        Family::Stairs => t!("family-stairs"),
        Family::Walls => t!("family-walls"),
        Family::Openings => t!("family-openings"),
        Family::Objects => t!("family-objects"),
        Family::Roofs => t!("family-roofs"),
        Family::Dimensions => t!("family-dimensions"),
        Family::Texts => t!("family-texts"),
        Family::Identifiers => t!("family-identifiers"),
        Family::Beyond => t!("family-beyond"),
        Family::Cut => t!("family-cut"),
        Family::CutSlab => t!("family-cut-slab"),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.time_frame();
        typing::begin(ui.ctx());
        let settings = self.settings.clone();
        let directory_read = (
            self.asset_directory_read.clone(),
            self.detailed_directory_read.clone(),
        );
        self.take_menu_input(ui.ctx());
        // Split and Merge with… go with the selection they act on.
        self.keep_tool_fitting();
        self.receive(&ui.ctx().clone());
        self.keep_library();
        self.advance_loading(&ui.ctx().clone());
        self.history_keys(&ui.ctx().clone());
        drop_veil(ui.ctx());
        egui::Panel::top("top").show(ui, |ui| self.menu_bar(ui));
        // Along the whole window's bottom, under the side panel too.
        egui::Panel::bottom("status")
            .exact_size(STATUS_HEIGHT)
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("side")
            .exact_size(self.side_width())
            .resizable(false)
            .show(ui, |ui| self.side_panel(ui));
        let area = ui.available_rect_before_wrap();
        self.show_views(ui, area);
        self.windows(&ui.ctx().clone());
        self.catalogue_window(&ui.ctx().clone());
        self.news_window(&ui.ctx().clone());
        self.ask(&ui.ctx().clone());
        self.guard_unload();
        self.loading_overlay(&ui.ctx().clone());
        // A language chosen applies at once: the next frame speaks it.
        if self.settings.language != settings.language {
            self.apply_language(&ui.ctx().clone());
            ui.ctx().request_repaint();
        }
        if (self.settings != settings
            || (&self.asset_directory_read, &self.detailed_directory_read)
                != (&directory_read.0, &directory_read.1))
            && let Some(storage) = frame.storage_mut()
        {
            self.keep_settings(storage);
        }
        if self.continuous {
            ui.ctx().request_repaint();
        }
        if !ui.ctx().input(|input| input.pointer.any_down()) {
            self.taken.press = false;
        }
        // The page told whether a finger presses a field, for the iPad's keyboard (9w).
        self.platform.text_field_pressed(typing::pressed(ui.ctx()));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.keep_settings(storage);
    }

    /// Only the settings are kept between sessions, not egui's own state (which panels were open).
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

/// A field of [`length_fields`] the user changed: which, to what, and how.
#[derive(Debug, Clone, Copy)]
struct Touched {
    /// Its place among the fields.
    index: usize,
    /// Its value now, metres.
    value: f64,
    /// Whether it is being dragged.
    dragging: bool,
    /// Whether its drag ended this frame.
    stopped: bool,
}

/// Lengths in metres, one field each beside its name, typed or dragged: the one the user changed, if any. `values`
/// are what the element holds, shown as they are; a field takes no less than `least`.
fn length_fields(
    ui: &mut egui::Ui,
    grid: impl std::hash::Hash + std::fmt::Debug + Copy,
    names: &[String],
    values: &[f64],
    least: f64,
) -> Option<Touched> {
    let mut touched = None;
    egui::Grid::new(grid).show(ui, |ui| {
        for (index, (name, shown)) in names.iter().zip(values).enumerate() {
            let label = ui.label(name.as_str());
            let mut value = *shown;
            // One field per value and element, whatever the line it is drawn on.
            let response = ui
                .push_id((grid, index), |ui| {
                    ui.add_typed(
                        crate::app::typing::number(&mut value)
                            .speed(0.005)
                            .range(least..=100.0)
                            // Shown, an element is never edited: only what the user types or drags.
                            .clamp_existing_to_range(false)
                            // Typed, the value applies once, on Enter or when the field is left.
                            .update_while_editing(false)
                            .max_decimals(3),
                    )
                })
                .inner
                .labelled_by(label.id);
            if (value - shown).abs() > 1e-9 || response.drag_stopped() {
                touched = Some(Touched {
                    index,
                    value,
                    dragging: response.dragged(),
                    stopped: response.drag_stopped(),
                });
            }
            ui.end_row();
        }
    });
    touched
}
