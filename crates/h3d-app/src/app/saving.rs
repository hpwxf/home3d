//! Saving and opening projects (journal/D-002, D-003): what the platform delivers, a project kept by the browser when
//! saved or, with autosave on, after every edit, saved as a file on the desktop, exported, and the question asked
//! before changes are lost. The projects the browser keeps, listed and managed, are `kept.rs`'s.
//!
//! A browser answers later: each request to keep carries a ticket, the project open when it was made
//! (`App::opened_at`), so that an answer about a project no longer open never touches the one open now.

use eframe::egui;

use super::App;
use super::loading::{self, Loading, Source, Stage};
use crate::platform::{Delivery, KeptEntry, Place};
use crate::project::Opened;
use crate::settings::Settings;

/// The key the settings are kept under (eframe's storage: `localStorage` in a browser, a file natively).
const SETTINGS: &str = "home3d settings";
/// The key the settings' directory of assets is kept under, apart from the settings, which stay a plain value
/// (journal/D-011).
const ASSETS_DIRECTORY: &str = "assets_directory";
/// The key the settings' directory of detailed assets is kept under (journal/D-011, R1).
const DETAILED_DIRECTORY: &str = "detailed_directory";

/// What saving and opening keep between frames.
#[derive(Debug, Default)]
pub(super) struct State {
    /// The decision asked of the user before changes are lost.
    pub(super) asking: Option<Ask>,
    /// What follows the save the user chose when asked: the project waiting opens, or the window closes.
    pub(super) after_save: Option<AfterSave>,
    /// Whether the window closes even with unsaved changes, the user having said so.
    pub(super) closing: bool,
    /// Whether the page asks before it is closed or reloaded, as last told to the platform.
    guarded: bool,
    /// The projects the browser keeps, by name, with when each was last kept.
    pub(super) kept_projects: Vec<KeptEntry>,
    /// The window managing them: the ones chosen, the one renamed, the removal asked about.
    pub(super) manage: super::kept::Manage,
    /// What the last save or cleanup of the walls did, for the user.
    pub(super) notice: Option<String>,
    /// Whether the news (the notice, a refusal), tapped in the status bar, is shown whole in a window of its own.
    pub(super) news_open: bool,
}

/// A decision the user is asked for before changes not saved, or not kept, are lost.
#[derive(Debug)]
pub(super) enum Ask {
    /// Another project to open in place of the one with changes.
    Open(Box<Opened>),
    /// A new project to begin in its place (File > New, lot 9i).
    New(Box<Opened>),
    /// The window to close.
    Close,
}

/// What follows a save the user chose when asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AfterSave {
    /// The project waiting opens.
    Open,
    /// The window closes.
    Quit,
}

impl App {
    /// Handles what the platform delivered since the last frame: files to open (the last project of several wins,
    /// every file that is none refused at once), projects saved, kept, listed or read back. A project's bytes are
    /// made a project at a step of the opening, once it is shown (lot 4m).
    pub(super) fn receive(&mut self, ctx: &egui::Context) {
        for file in ctx.input(|input| input.raw.dropped_files.clone()) {
            // A file dropped is no answer to Import underlay… (lot 9j).
            self.underlay_unread();
            self.platform.receive_drop(file, &self.inbox, ctx);
        }
        let mut refusals = Vec::new();
        for delivery in self.inbox.take() {
            match delivery {
                // What Import underlay… asked for: a picture made an underlay, anything else refused as one, never a
                // project opened (lot 9j).
                Delivery::Reading(_) if self.underlay_awaited() => {}
                Delivery::File(file, _) if self.underlay_awaited() => {
                    self.underlay_arrived(&file, ctx);
                }
                Delivery::Unreadable(why) if self.underlay_awaited() => {
                    self.underlay_unread();
                    refusals.push(why);
                }
                // Our assets are imported, not opened.
                Delivery::Reading(name) if super::catalogue::is_asset(&name) => {}
                Delivery::File(file, _) if super::catalogue::is_asset(&file.name) => {
                    self.import_assets(&file, ctx);
                }
                // A picture the materials' picker asked for: a new material, not a project (lot 9k).
                Delivery::Reading(name) if self.picture_awaited(&name) => {}
                Delivery::Cancelled => self.picture_not_awaited(),
                Delivery::File(file, _) if self.picture_awaited(&file.name) => {
                    self.picture_arrived(&file, ctx);
                }
                Delivery::Assets {
                    kept,
                    directory,
                    detailed,
                } => self.assets_kept(&kept, directory, detailed),
                // About our assets: no opening under way ends for it.
                Delivery::AssetsNews(news) => self.saving.notice = Some(news),
                // A drawing written (journal/D-new-drawings): said, the project's own state untouched.
                Delivery::Exported(name) => self.saving.notice = Some(format!("Exported {name}")),
                Delivery::Reading(name) => self.loading(&name, Stage::Reading),
                Delivery::File(file, place) => match Opened::readable(&file.name) {
                    Ok(()) => {
                        let name = file.name.clone();
                        self.loading(&name, Stage::Opening(Source::File(file, place)));
                    }
                    Err(why) => {
                        self.end_waiting();
                        refusals.push(why);
                    }
                },
                Delivery::Fetched {
                    name,
                    bundle,
                    model,
                } => {
                    self.loading(&name, Stage::Opening(Source::Kept { bundle, model }));
                }
                Delivery::Unreadable(why) | Delivery::NotSaved(why) => {
                    self.end_waiting();
                    refusals.push(why);
                }
                Delivery::Saved { name, place } => self.saved(&name, place, ctx),
                Delivery::Kept { ticket, name } => self.kept(ticket, &name, ctx),
                Delivery::NotKept { ticket, why } => {
                    self.not_kept(ticket);
                    refusals.push(why);
                }
                Delivery::Listed(entries) => self.listed(entries),
                Delivery::Renamed { ticket, from, to } => self.renamed(ticket, &from, Ok(&to), ctx),
                Delivery::NotRenamed { ticket, from, why } => {
                    self.renamed(ticket, &from, Err(&why), ctx);
                    refusals.push(why);
                }
            }
        }
        if !refusals.is_empty() {
            // One line: the status bar's.
            self.error = Some(refusals.join("; "));
        }
    }

    /// An opening that waited for the platform ended: what it waited for will not come.
    fn end_waiting(&mut self) {
        if self.loading.as_ref().is_some_and(Loading::waits) {
            self.loading = None;
        }
    }

    /// Whether the project open has changes that would be lost: not saved (natively), or, in a browser, not kept
    /// with no keeping under way that covers them all (not saved yet, autosave off, or after a keeping failed).
    fn losing(&self) -> bool {
        self.opened.as_ref().is_some_and(|opened| {
            opened.unsaved && (self.platform.store().is_none() || !opened.covered())
        })
    }

    /// Tells the platform whether the page should ask before it is closed or reloaded: while changes would be lost
    /// (a browser tells the app nothing of a tab closed).
    pub(super) fn guard_unload(&mut self) {
        let losing = self.losing();
        if losing != self.saving.guarded {
            self.saving.guarded = losing;
            self.platform.guard_unload(losing);
        }
    }

    /// Begins a new project, the site and one storey (File > New, lot 9i), once the user decides about changes that
    /// would be lost.
    pub(super) fn request_new(&mut self, ctx: &egui::Context) {
        let opened = Opened::new_project();
        if self.losing() {
            self.saving.asking = Some(Ask::New(Box::new(opened)));
            return;
        }
        self.open_and_keep(opened, ctx);
    }

    /// Opens `opened`, once the user decides about changes that would be lost. In a browser, a project not kept yet
    /// (read from a file) is kept at once, under a name of its own.
    pub(super) fn request_open(&mut self, opened: Opened, ctx: &egui::Context) {
        if self.losing() {
            self.saving.asking = Some(Ask::Open(Box::new(opened)));
            // The opening waits for the answer, in a dialog of its own.
            self.loading = None;
            return;
        }
        self.open_and_keep(opened, ctx);
    }

    /// Opens `opened`, its 3D view built at a step of its own, shown (lot 4m), under the name its opening began
    /// with; and, with autosave on, keeps it in a browser when it is not kept yet.
    fn open_and_keep(&mut self, opened: Opened, ctx: &egui::Context) {
        let name = self
            .loading
            .as_ref()
            .map_or_else(|| loading::title(&opened), |loading| loading.name.clone());
        self.open(opened);
        self.loading(&name, Stage::Building);
        if self.settings.autosave && self.opened.as_ref().is_some_and(|opened| opened.unsaved) {
            self.keep(ctx);
        }
    }

    /// Keeps the project in the browser, when the platform has a store: its model, as it is now; its whole bundle
    /// the first time, under a new name, and again whenever its files changed. A first keeping or a renaming under way
    /// makes the keeping wait for the name.
    pub(super) fn keep(&mut self, ctx: &egui::Context) {
        let ticket = self.opened_at;
        let (Some(store), Some(opened)) = (self.platform.store(), &mut self.opened) else {
            return;
        };
        if let Some(waiting) = opened.first_keeping.as_mut().or(opened.renaming.as_mut()) {
            *waiting = true;
            opened.requested = opened.revision;
            return;
        }
        let files: Vec<String> = opened.bundle.files.keys().cloned().collect();
        let new = opened.kept_as.is_none();
        let bundle = if new || opened.kept_files.as_ref() != Some(&files) {
            match opened.bundle.write() {
                Ok(bundle) => Some(bundle),
                Err(error) => {
                    self.error = Some(format!("not kept in this browser: {error}"));
                    return;
                }
            }
        } else {
            None
        };
        let model = match opened.bundle.model_json() {
            Ok(model) => model,
            Err(error) => {
                self.error = Some(format!("not kept in this browser: {error}"));
                return;
            }
        };
        if bundle.is_some() {
            opened.kept_files = Some(files);
        }
        opened.first_keeping = new.then_some(false);
        opened.failed = false;
        opened.in_flight += 1;
        opened.requested = opened.revision;
        let name = opened
            .kept_as
            .clone()
            .unwrap_or_else(|| opened.bundle.project.name.clone());
        store.keep(ticket, &name, new, model, bundle, &self.inbox, ctx);
    }

    /// The project of `ticket` kept under `name`: if it is still the one open, the name it goes on being kept under,
    /// the keepings asked meanwhile made too, and kept as a whole once no keeping is under way and no change came
    /// since the last was asked; then what the user chose to follow the save, when asked.
    fn kept(&mut self, ticket: u64, name: &str, ctx: &egui::Context) {
        if ticket != self.opened_at {
            // About a project no longer open: kept, nothing to change here.
            return;
        }
        let Some(opened) = &mut self.opened else {
            return;
        };
        opened.in_flight = opened.in_flight.saturating_sub(1);
        let first = opened.first_keeping.take();
        if first.is_some() {
            // The name kept under is the project's (journal/D-002): `house (2)` when `house` was taken.
            opened.kept_as = Some(name.to_owned());
            name.clone_into(&mut opened.bundle.project.name);
        }
        let mut done = false;
        if first == Some(true) {
            self.keep(ctx);
        } else if opened.in_flight == 0 {
            opened.unsaved = opened.requested != opened.revision;
            done = !opened.unsaved;
        }
        if let Some(store) = self.platform.store() {
            store.list(&self.inbox, ctx);
        }
        if done {
            self.go_on_after_save(ctx);
        }
    }

    /// The project of `ticket` not kept: if it is the one open, its changes stay to be kept (Save again, or with
    /// autosave the next edit, tries again), and a first keeping failed leaves it without a name. A question before
    /// changes are lost stays, to answer again.
    fn not_kept(&mut self, ticket: u64) {
        if ticket != self.opened_at {
            return;
        }
        let Some(opened) = &mut self.opened else {
            return;
        };
        opened.in_flight = opened.in_flight.saturating_sub(1);
        if opened.in_flight == 0 {
            // No later save under way that could still follow the question's answer.
            self.saving.after_save = None;
        }
        opened.failed = true;
        if opened.first_keeping.take().is_some() {
            opened.kept_files = None;
        }
    }

    /// The project written as the file `name`: natively, where Save writes it again; then what the user chose to
    /// follow the save when asked.
    fn saved(&mut self, name: &str, place: Option<Place>, ctx: &egui::Context) {
        if let Some(opened) = &mut self.opened
            && place.is_some()
        {
            opened.place = place;
            opened.unsaved = false;
        }
        self.saving.notice = Some(format!("Saved as {name}"));
        self.go_on_after_save(ctx);
    }

    /// What the user chose to follow a save when asked, the save done: the project waiting opens, or the window
    /// closes.
    fn go_on_after_save(&mut self, ctx: &egui::Context) {
        match self.saving.after_save.take() {
            Some(AfterSave::Open) => {
                if let Some(Ask::Open(next) | Ask::New(next)) = self.saving.asking.take() {
                    self.open_and_keep(*next, ctx);
                }
            }
            Some(AfterSave::Quit) => {
                self.saving.asking = None;
                self.saving.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
    }

    /// Writes the project as a file: where it was read from or last saved when `again`, else where the user chooses
    /// (natively a dialog, in a browser a download).
    pub(super) fn save(&mut self, again: bool, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        // What no element names is left out of a file, kept in memory for an undo (journal/D-011).
        match opened.bundle.write_pruned() {
            Ok(bytes) => {
                let place = opened.place.as_ref().filter(|_| again);
                self.platform
                    .save_file(&opened.file_name(), bytes, place, &self.inbox, ctx);
            }
            Err(error) => self.error = Some(format!("cannot be saved: {error}")),
        }
    }

    /// The project's saving state, under its name: whether it is saved, in the browser and when, or has changes not
    /// saved; Save again after a keeping failed. Saving and exporting are in the File menu.
    pub(super) fn saving_status(&mut self, ui: &mut egui::Ui) {
        let store = self.platform.store().is_some();
        let Some(opened) = &self.opened else { return };
        let mut when = None;
        let status = if store {
            if opened.first_keeping.is_some() || opened.in_flight > 0 || opened.renaming.is_some() {
                "Saving in this browser…".to_owned()
            } else if opened.failed {
                "Not saved in this browser".to_owned()
            } else if opened.unsaved {
                "Changes not saved".to_owned()
            } else if let Some(name) = &opened.kept_as {
                when = self
                    .saving
                    .kept_projects
                    .iter()
                    .find(|entry| &entry.name == name)
                    .and_then(|entry| entry.saved);
                format!("Saved in this browser as {name}")
            } else if self.settings.autosave {
                "Saved in this browser once edited".to_owned()
            } else {
                "Not saved in this browser yet".to_owned()
            }
        } else if opened.unsaved {
            "Changes not saved".to_owned()
        } else {
            String::new()
        };
        let failed = opened.failed;
        // Each on one line, cut short where long: the side panel's header keeps its height (lot 9f).
        if !status.is_empty() {
            super::side::cut_short(ui, status);
        }
        if let Some(when) = when {
            super::side::cut_short(ui, format!("Last saved {}", when.local()));
        }
        if store && failed && ui.button("Save again").clicked() {
            self.keep(ui.ctx());
        }
    }

    /// The questions: before changes are lost, and before projects kept are removed; the window's close held back for
    /// the first. In a browser, saving first keeps the project there; exporting first downloads it.
    pub(super) fn ask(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.viewport().close_requested())
            && self.losing()
            && !self.saving.closing
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.saving.asking = Some(Ask::Close);
        }
        self.ask_to_delete(ctx);
        let Some(asking) = &self.saving.asking else {
            return;
        };
        let what = match asking {
            Ask::Open(_) => "Open the other project",
            Ask::New(_) => "Begin a new project",
            Ask::Close => "Quit",
        };
        let store = self.platform.store().is_some();
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("unsaved changes")).show(ctx, |ui| {
            ui.heading("Save the changes?");
            ui.label("The project open has changes that are not saved.");
            ui.horizontal(|ui| {
                if ui.button("Save first").clicked() {
                    choice = Some(Choice::Save);
                }
                if store && ui.button("Export first").clicked() {
                    choice = Some(Choice::Export);
                }
                if ui.button(format!("{what} without saving")).clicked() {
                    choice = Some(Choice::Discard);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(Choice::Cancel);
                }
            });
        });
        match choice {
            None => {}
            Some(Choice::Cancel) => {
                self.saving.asking = None;
                self.saving.after_save = None;
            }
            Some(Choice::Discard) => {
                self.saving.after_save = None;
                match self.saving.asking.take() {
                    Some(Ask::Open(next) | Ask::New(next)) => self.open_and_keep(*next, ctx),
                    Some(Ask::Close) => {
                        self.saving.closing = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    None => {}
                }
            }
            Some(choice @ (Choice::Save | Choice::Export)) => {
                // The question stays until the save is done: a dialog cancelled, or a keeping failed, leaves it to
                // answer again.
                self.saving.after_save = Some(match self.saving.asking {
                    Some(Ask::Close) => AfterSave::Quit,
                    _ => AfterSave::Open,
                });
                if store && choice == Choice::Save {
                    self.keep(ctx);
                } else {
                    self.save(true, ctx);
                }
            }
        }
    }

    /// The settings kept from the last session, if any.
    pub(super) fn restore_settings(&mut self, storage: &dyn eframe::Storage) {
        if let Some(settings) = eframe::get_value::<Settings>(storage, SETTINGS) {
            self.settings = settings;
        }
        if let Some(directory) = eframe::get_value::<String>(storage, ASSETS_DIRECTORY) {
            self.asset_directory = directory;
        }
        if let Some(directory) = eframe::get_value::<String>(storage, DETAILED_DIRECTORY) {
            self.detailed_directory = directory;
        }
    }

    /// Keeps the settings for the next session, at once: a browser closed by its user may not say so.
    pub(super) fn keep_settings(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS, &self.settings);
        eframe::set_value(storage, ASSETS_DIRECTORY, &self.asset_directory);
        eframe::set_value(storage, DETAILED_DIRECTORY, &self.detailed_directory);
        storage.flush();
    }
}

/// What the user answers about changes that would be lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// Saved first: as a file, or kept in the browser.
    Save,
    /// Exported first, in a browser: downloaded.
    Export,
    Discard,
    Cancel,
}
