//! The menu bar over the views and the windows it opens (lot 4n, journal/D-010): the project's actions in File,
//! the edits' in Edit, the views' in View with the storeys' window, the level shown in Level, Undo and Redo a tap away;
//! the settings in a window of their own; the side panel kept for the project's state, the tool's settings and the
//! selection.

use eframe::egui;
use h3d_l10n::t;

use super::App;
use crate::project::Opened;
use crate::settings::Language;

/// A window the menus open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Window {
    /// The settings, a modal window.
    Settings,
    /// The level's elements, to find one.
    Elements,
    /// The diagnostics: frame times, the 3D scene, the platform's capabilities.
    Diagnostics,
    /// What the LH3D import converted, approximated or left out.
    Report,
    /// The project's storeys, added, removed and set (lot 9i); each level shown or hidden (lot 9y).
    Storeys,
    /// The materials' picker (lot 9k).
    Materials,
    /// File > Export drawing… (journal/D-014, lot 6f).
    Export,
}

/// The windows the menus opened, still open.
#[derive(Debug, Default)]
pub(super) struct Windows(std::collections::BTreeSet<Window>);

impl Windows {
    fn open(&mut self, window: Window) {
        self.0.insert(window);
    }

    fn is_open(&self, window: Window) -> bool {
        self.0.contains(&window)
    }

    /// Keeps `window` open or closes it, as its own close button or a tap outside left it.
    fn keep(&mut self, window: Window, open: bool) {
        if open {
            self.0.insert(window);
        } else {
            self.0.remove(&window);
        }
    }
}

impl App {
    /// Whether the settings window is open: the keys are its own.
    pub(super) fn settings_open(&self) -> bool {
        self.windows.is_open(Window::Settings)
    }

    /// The menu bar: File, Edit, View, Level, then Undo and Redo; home3d's name, a link to its repository, its
    /// version, the platform and the renderer's backend on the right.
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t!("menu-file"), |ui| self.file_menu(ui));
            ui.add_enabled_ui(self.opened.is_some(), |ui| {
                ui.menu_button(t!("menu-edit"), |ui| self.edit_menu(ui));
            });
            ui.menu_button(t!("menu-view"), |ui| self.view_menu(ui));
            self.level_menu(ui);
            ui.separator();
            self.history_buttons(ui);
            ui.separator();
            self.view_buttons(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(backend) = &self.backend {
                    ui.label(backend);
                    ui.separator();
                }
                ui.label(self.platform.name());
                ui.separator();
                ui.label(t!("menu-version", version = crate::VERSION));
                // A new tab: in the browser, the same tab would leave the app and its unsaved changes.
                ui.add(
                    egui::Hyperlink::from_label_and_url(
                        // l10n: as is, the app's name.
                        egui::RichText::new("home3d").strong(),
                        crate::REPOSITORY,
                    )
                    .open_in_new_tab(true),
                );
            });
        });
    }

    /// A new project, opening, the sample, saving or exporting, the projects the browser keeps, the import's report,
    /// the settings.
    fn file_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button(t!("file-new")).clicked() {
            self.request_new(ui.ctx());
        }
        if ui.button(t!("file-open")).clicked() {
            self.underlay_unread();
            self.platform.pick_file(&self.inbox, ui.ctx());
        }
        // The projects of our own the app holds, in a menu of their own rather than one entry each in File's.
        ui.menu_button(t!("file-demos"), |ui| {
            if ui.button(t!("file-demo-sample")).clicked() {
                self.request_open(Opened::sample(), ui.ctx());
            }
            if ui.button(t!("file-demo-roofs")).clicked() {
                self.request_open(Opened::roof_demo(), ui.ctx());
            }
        });
        // Our assets not embedded, from the disk: an export, or a zip of a tree of them (journal/D-011).
        if ui.button(t!("file-import-assets")).clicked() {
            self.underlay_unread();
            self.platform.pick_file(&self.inbox, ui.ctx());
        }
        self.kept_menu(ui);
        if let Some(opened) = &self.opened {
            ui.separator();
            let unsaved = opened.unsaved;
            let report = opened.report.is_some();
            // In a browser, Save keeps the project there, the first time too; Export downloads it.
            let store = self.platform.store().is_some();
            let savable = unsaved || store && opened.kept_as.is_none();
            let save = ui
                .add_enabled(savable, egui::Button::new(t!("file-save")))
                .clicked();
            let save_as = if self.platform.capabilities().file_system {
                ui.button(t!("file-save-as")).clicked()
            } else {
                // In a browser, Save as… keeps a copy there under a name typed, once the store has answered about
                // the project's name; Export downloads it.
                if store
                    && ui
                        .add_enabled(
                            !self.naming_under_way(),
                            egui::Button::new(t!("file-save-as")),
                        )
                        .clicked()
                {
                    self.ask_save_as();
                }
                ui.button(t!("file-export")).clicked()
            };
            if save && store {
                self.keep(ui.ctx());
            } else if save || save_as {
                self.save(save, ui.ctx());
            }
            // A drawing of the project for print or sharing: written where the user chooses, the project untouched.
            if ui.button(t!("file-export-drawing")).clicked() {
                self.windows.open(Window::Export);
            }
            if report && ui.button(t!("file-import-report")).clicked() {
                self.windows.open(Window::Report);
            }
        }
        ui.separator();
        if ui.button(t!("menu-settings")).clicked() {
            self.windows.open(Window::Settings);
        }
    }

    /// The edits that act on the project or the selection rather than through a tool; the materials' picker.
    fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let selected = self.selected;
        // Doors, windows, openings and objects have a copy beside them; one at a time.
        let opening = !self.several_selected()
            && selected.is_some_and(|id| {
                self.opened.as_ref().is_some_and(|opened| {
                    opened.bundle.project.levels().any(|level| {
                        level.openings.iter().any(|o| o.id == id)
                            || level.objects.iter().any(|o| o.id == id)
                    })
                })
            });
        if ui
            .add_enabled(
                selected.is_some(),
                egui::Button::new(t!("edit-delete-selection")),
            )
            .clicked()
        {
            self.delete(ui.ctx());
        }
        if ui
            .add_enabled(opening, egui::Button::new(t!("edit-duplicate-selection")))
            .clicked()
            && let Some(id) = selected
        {
            self.duplicate(id, ui.ctx());
        }
        ui.separator();
        if ui.button(t!("edit-clean-up-walls")).clicked() {
            self.clean_up(ui.ctx());
        }
        if ui
            .add_enabled(
                self.storey_under().is_some(),
                egui::Button::new(t!("edit-align-with-below")),
            )
            .clicked()
        {
            self.align_with_below(ui.ctx());
        }
        ui.separator();
        if ui.button(t!("edit-materials")).clicked() {
            self.windows.open(Window::Materials);
        }
        self.copy_menu(ui);
    }

    /// The views: reset, orbit or walk; the storeys' window, where each level is shown or hidden (lot 9y); the plan's
    /// families; the elements and diagnostics windows.
    fn view_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button(t!("view-reset")).clicked() {
            self.orbit = None;
            self.walk = None;
            self.refit();
        }
        if ui.radio(self.walk.is_none(), t!("view-orbit")).clicked() {
            self.walk = None;
        }
        if ui.radio(self.walk.is_some(), t!("view-walk")).clicked() && self.walk.is_none() {
            self.walk = Some(self.walk_in());
        }
        ui.separator();
        if ui
            .add_enabled(self.opened.is_some(), egui::Button::new(t!("view-storeys")))
            .clicked()
        {
            self.windows.open(Window::Storeys);
        }
        // Several families in a row: the submenu stays open until a click outside it.
        egui::containers::menu::SubMenuButton::new(t!("view-plan-content"))
            .config(
                egui::containers::menu::MenuConfig::new()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
            )
            .ui(ui, |ui| self.families_ui(ui));
        // The tops of every level's roofs from above, in the plan's pane (lot 11k).
        let mut roof_plan = self.roof_plan_shown();
        if ui
            .add_enabled(
                self.opened.is_some(),
                egui::Checkbox::new(&mut roof_plan, t!("view-roof-plan")),
            )
            .changed()
        {
            self.show_roof_plan(roof_plan, ui.ctx());
        }
        if ui.button(t!("view-elements")).clicked() {
            self.windows.open(Window::Elements);
            // Opened, it scrolls to the selection.
            self.elements_scrolled = None;
        }
        if ui.button(t!("view-diagnostics")).clicked() {
            self.windows.open(Window::Diagnostics);
        }
    }

    /// The level shown, named in the menu's title: the site or a storey.
    fn level_menu(&mut self, ui: &mut egui::Ui) {
        let Some(opened) = &self.opened else {
            ui.add_enabled(false, egui::Button::new(t!("level-menu")));
            return;
        };
        let names = opened.level_names();
        let shown = opened.level;
        let title = t!(
            "level-menu-shown",
            level = names.get(shown).map_or("", String::as_str)
        );
        let mut chosen = None;
        let mut underlay = false;
        ui.menu_button(title, |ui| {
            for (index, name) in names.iter().enumerate() {
                if ui.selectable_label(index == shown, name).clicked() {
                    chosen = Some(index);
                }
            }
            ui.separator();
            // A plan's picture under the level shown, to build on (lot 9j).
            underlay = ui.button(t!("level-import-underlay")).clicked();
        });
        if underlay {
            self.import_underlay(ui.ctx());
        }
        if let Some(index) = chosen {
            self.show_level(index);
        }
    }

    /// The windows the menus opened: the settings (modal), the elements, the diagnostics, the import's report, the
    /// projects a browser keeps and the name of a copy kept there, the materials.
    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        self.manage_window(ctx);
        self.save_as_window(ctx);
        if self.windows.is_open(Window::Settings) {
            let mut read = false;
            let automatic = self.automatic_language().clone();
            // The browser's languages may change during the session: the window would name one the app does not
            // speak.
            if self.settings.language == Language::Automatic && automatic != h3d_l10n::language() {
                self.apply_language(ctx);
            }
            let modal = egui::Modal::new(egui::Id::unique("settings")).show(ctx, |ui| {
                ui.heading(t!("settings-title"));
                self.settings.ui(ui, &self.languages, &automatic);
                read = self.asset_directory_ui(ui);
                ui.separator();
                ui.button(t!("close")).clicked()
            });
            let closed = modal.inner || modal.should_close();
            if closed {
                self.windows.keep(Window::Settings, false);
            }
            let changed = self.asset_directory != self.asset_directory_read
                || self.detailed_directory != self.detailed_directory_read;
            if read || (closed && changed) {
                self.read_assets(ctx);
            }
        }
        // Over the views' top right, clear of the side panel and the menu bar.
        let corner = ctx.content_rect().right_top() + egui::vec2(-8.0, 40.0);
        let mut open = self.windows.is_open(Window::Elements);
        egui::Window::new(t!("window-elements"))
            .id(egui::Id::unique("elements"))
            .open(&mut open)
            // Resized at will, its list filling it, long names cut short to its width (journal/D-010,
            // R11).
            .resizable(true)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(corner)
            .default_width(320.0)
            .default_height(460.0)
            .show(ctx, |ui| self.elements_ui(ui));
        self.windows.keep(Window::Elements, open);
        let mut open = self.windows.is_open(Window::Diagnostics);
        egui::Window::new(t!("window-diagnostics"))
            .id(egui::Id::unique("diagnostics"))
            .open(&mut open)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(corner)
            .vscroll(true)
            .show(ctx, |ui| self.diagnostics_ui(ui));
        self.windows.keep(Window::Diagnostics, open);
        let mut open = self.windows.is_open(Window::Report)
            && self.opened.as_ref().is_some_and(|o| o.report.is_some());
        egui::Window::new(t!("window-import-report"))
            .id(egui::Id::unique("import report"))
            .open(&mut open)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(corner)
            .vscroll(true)
            .show(ctx, |ui| {
                for line in self.opened.iter().flat_map(|o| o.report.iter().flatten()) {
                    ui.label(line);
                }
            });
        self.windows.keep(Window::Report, open);
        let mut open = self.windows.is_open(Window::Storeys) && self.opened.is_some();
        egui::Window::new(t!("window-storeys"))
            .id(egui::Id::unique("storeys"))
            .open(&mut open)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(corner)
            // The levels, their underlays and the layers, a score of rows: all in view where the screen allows, else
            // scrolled.
            .default_height(680.0)
            .vscroll(true)
            .show(ctx, |ui| self.storeys_ui(ui));
        self.windows.keep(Window::Storeys, open);
        let mut open = self.windows.is_open(Window::Materials) && self.opened.is_some();
        egui::Window::new(t!("window-materials"))
            .id(egui::Id::unique("materials"))
            .open(&mut open)
            .pivot(egui::Align2::RIGHT_TOP)
            // Off the Storeys window's place, both open at once.
            .default_pos(corner + egui::vec2(-24.0, 24.0))
            .default_width(260.0)
            .show(ctx, |ui| self.materials_ui(ui));
        if !open {
            self.material_not_awaited();
        }
        self.windows.keep(Window::Materials, open);
        let mut open = self.windows.is_open(Window::Export) && self.opened.is_some();
        egui::Window::new(t!("window-export-drawing"))
            .id(egui::Id::unique("export drawing"))
            .open(&mut open)
            // Over the views' top left, clear of the plan's middle, where a section line is tapped.
            .pivot(egui::Align2::LEFT_TOP)
            .default_pos(ctx.content_rect().left_top() + egui::vec2(8.0, 40.0))
            .vscroll(true)
            .show(ctx, |ui| self.export_ui(ui));
        if !open {
            self.exporting.closed();
        }
        self.windows.keep(Window::Export, open);
    }

    /// Whether the export window is open, which shows the section lines in the plan.
    pub(super) fn windows_export_open(&self) -> bool {
        self.windows.is_open(Window::Export) && self.opened.is_some()
    }
}
