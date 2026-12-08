//! Saving and opening projects (journal/D-002, D-003): what the platform delivers, a project kept by the browser after
//! every edit, saved as a file on the desktop, exported, and the question asked before changes are lost.
//!
//! A browser answers later: each request to keep carries a ticket, the project open when it was made
//! (`App::opened_at`), so that an answer about a project no longer open never touches the one open now.

use eframe::egui;

use super::App;
use super::loading::{self, Loading, Source, Stage};
use crate::platform::{Delivery, Place};
use crate::project::Opened;
use crate::settings::Settings;

/// The key the settings are kept under (eframe's storage: `localStorage` in a browser, a file natively).
const SETTINGS: &str = "home3d settings";

/// What saving and opening keep between frames.
#[derive(Debug, Default)]
pub(super) struct State {
    /// The decision asked of the user before changes are lost.
    pub(super) asking: Option<Ask>,
    /// What follows the save the user chose when asked: the project waiting opens, or the window closes.
    pub(super) after_save: Option<AfterSave>,
    /// Whether the window closes even with unsaved changes, the user having said so.
    pub(super) closing: bool,
    /// The projects the browser keeps, by name.
    pub(super) kept_projects: Vec<String>,
    /// The project kept whose removal the user is asked to confirm.
    pub(super) forgetting: Option<String>,
    /// What the last save or cleanup of the walls did, for the user.
    pub(super) notice: Option<String>,
}

/// A decision the user is asked for before changes not saved, or not kept, are lost.
#[derive(Debug)]
pub(super) enum Ask {
    /// Another project to open in place of the one with changes.
    Open(Box<Opened>),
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
            self.platform.receive_drop(file, &self.inbox, ctx);
        }
        let mut refusals = Vec::new();
        for delivery in self.inbox.take() {
            match delivery {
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
                Delivery::Listed(names) => self.saving.kept_projects = names,
            }
        }
        if !refusals.is_empty() {
            self.error = Some(refusals.join("\n"));
        }
    }

    /// An opening that waited for the platform ended: what it waited for will not come.
    fn end_waiting(&mut self) {
        if self.loading.as_ref().is_some_and(Loading::waits) {
            self.loading = None;
        }
    }

    /// Whether the project open has changes that would be lost: not saved (natively), or not kept with no keeping
    /// under way that would keep them (in a browser, after a keeping failed).
    fn losing(&self) -> bool {
        self.opened.as_ref().is_some_and(|opened| {
            opened.unsaved
                && (self.platform.store().is_none()
                    || opened.in_flight == 0 && opened.first_keeping.is_none())
        })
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
    /// with; and keeps it in a browser when it is not kept yet.
    fn open_and_keep(&mut self, opened: Opened, ctx: &egui::Context) {
        let name = self
            .loading
            .as_ref()
            .map_or_else(|| loading::title(&opened), |loading| loading.name.clone());
        self.open(opened);
        self.loading(&name, Stage::Building);
        if self.opened.as_ref().is_some_and(|opened| opened.unsaved) {
            self.keep(ctx);
        }
    }

    /// Keeps the project in the browser, when the platform has a store: its model after an edit; its whole bundle
    /// the first time, under a new name, and again whenever its files changed. A first keeping under way makes later
    /// edits wait for its name.
    pub(super) fn keep(&mut self, ctx: &egui::Context) {
        let ticket = self.opened_at;
        let (Some(store), Some(opened)) = (self.platform.store(), &mut self.opened) else {
            return;
        };
        if let Some(waiting) = &mut opened.first_keeping {
            *waiting = true;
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
        let name = opened
            .kept_as
            .clone()
            .unwrap_or_else(|| opened.bundle.project.name.clone());
        store.keep(ticket, &name, new, model, bundle, &self.inbox, ctx);
    }

    /// The project of `ticket` kept under `name`: if it is still the one open, the name it goes on being kept under,
    /// the edits made meanwhile kept too, and kept as a whole once no keeping is under way.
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
            opened.kept_as = Some(name.to_owned());
        }
        if first == Some(true) {
            self.keep(ctx);
        } else if opened.in_flight == 0 {
            opened.unsaved = false;
        }
        if let Some(store) = self.platform.store() {
            store.list(&self.inbox, ctx);
        }
    }

    /// The project of `ticket` not kept: if it is the one open, its changes stay to be kept (the next edit, or Keep
    /// again, tries again), and a first keeping failed leaves it without a name.
    fn not_kept(&mut self, ticket: u64) {
        if ticket != self.opened_at {
            return;
        }
        let Some(opened) = &mut self.opened else {
            return;
        };
        opened.in_flight = opened.in_flight.saturating_sub(1);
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
        match self.saving.after_save.take() {
            Some(AfterSave::Open) => {
                if let Some(Ask::Open(next)) = self.saving.asking.take() {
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
        match opened.bundle.write() {
            Ok(bytes) => {
                let place = opened.place.as_ref().filter(|_| again);
                self.platform
                    .save_file(&opened.file_name(), bytes, place, &self.inbox, ctx);
            }
            Err(error) => self.error = Some(format!("cannot be saved: {error}")),
        }
    }

    /// The project panel's saving: Save and Save as where projects are files, else Export; what is kept, in a
    /// browser, and Keep again after a failure.
    pub(super) fn saving_panel(&mut self, ui: &mut egui::Ui) {
        let files = self.platform.capabilities().file_system;
        let store = self.platform.store().is_some();
        let Some(opened) = &self.opened else { return };
        let status = if store {
            if opened.first_keeping.is_some() || opened.in_flight > 0 {
                "Keeping in this browser…".to_owned()
            } else if opened.failed {
                "Not kept in this browser".to_owned()
            } else {
                match &opened.kept_as {
                    Some(name) if !opened.unsaved => format!("Kept in this browser as {name}"),
                    _ => "Kept in this browser once edited".to_owned(),
                }
            }
        } else if opened.unsaved {
            "Changes not saved".to_owned()
        } else {
            String::new()
        };
        let (unsaved, failed) = (opened.unsaved, opened.failed);
        let (mut save, mut save_as, mut keep) = (false, false, false);
        ui.horizontal(|ui| {
            if files {
                save = ui.add_enabled(unsaved, egui::Button::new("Save")).clicked();
                save_as = ui.button("Save as…").clicked();
            } else {
                save_as = ui.button("Export…").clicked();
            }
            if store && failed {
                keep = ui.button("Keep again").clicked();
            }
        });
        if !status.is_empty() {
            ui.label(status);
        }
        if let Some(notice) = &self.saving.notice {
            ui.label(notice.as_str());
        }
        if save || save_as {
            self.save(save, ui.ctx());
        }
        if keep {
            self.keep(ui.ctx());
        }
    }

    /// The projects the browser keeps: a click opens one; Remove asks first.
    pub(super) fn kept_panel(&mut self, ui: &mut egui::Ui) {
        if self.platform.store().is_none() {
            return;
        }
        let (mut chosen, mut removed) = (None, None);
        egui::CollapsingHeader::new("In this browser").show(ui, |ui| {
            if self.saving.kept_projects.is_empty() {
                ui.label("No project kept yet.");
            }
            for name in &self.saving.kept_projects {
                ui.horizontal(|ui| {
                    if ui.button(name).clicked() {
                        chosen = Some(name.clone());
                    }
                    if ui.small_button("Remove…").clicked() {
                        removed = Some(name.clone());
                    }
                });
            }
        });
        if removed.is_some() {
            self.saving.forgetting = removed;
        }
        if let Some(name) = chosen {
            self.loading(&name, Stage::Fetching);
            if let Some(store) = self.platform.store() {
                store.fetch(&name, &self.inbox, ui.ctx());
            }
        }
    }

    /// The questions: before changes are lost, and before a project kept is removed; the window's close held back for
    /// the first.
    pub(super) fn ask(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.viewport().close_requested())
            && self.losing()
            && !self.saving.closing
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.saving.asking = Some(Ask::Close);
        }
        self.ask_to_forget(ctx);
        let Some(asking) = &self.saving.asking else {
            return;
        };
        let what = match asking {
            Ask::Open(_) => "Open the other project",
            Ask::Close => "Quit",
        };
        let save = if self.platform.capabilities().file_system {
            "Save first"
        } else {
            "Export first"
        };
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("unsaved changes")).show(ctx, |ui| {
            ui.heading("Save the changes?");
            ui.label("The project open has changes that are not saved.");
            ui.horizontal(|ui| {
                if ui.button(save).clicked() {
                    choice = Some(Choice::Save);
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
                    Some(Ask::Open(next)) => self.open_and_keep(*next, ctx),
                    Some(Ask::Close) => {
                        self.saving.closing = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    None => {}
                }
            }
            Some(Choice::Save) => {
                // The question stays until the save is done: a dialog cancelled leaves it to answer again.
                self.saving.after_save = Some(match self.saving.asking {
                    Some(Ask::Close) => AfterSave::Quit,
                    _ => AfterSave::Open,
                });
                self.save(true, ctx);
            }
        }
    }

    /// The question before a project kept is removed from the browser, which cannot be undone.
    fn ask_to_forget(&mut self, ctx: &egui::Context) {
        let Some(name) = self.saving.forgetting.clone() else {
            return;
        };
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("remove a kept project")).show(ctx, |ui| {
            ui.heading(format!("Remove {name}?"));
            ui.label("It leaves this browser for good: export it first to keep a copy.");
            ui.horizontal(|ui| {
                if ui.button(format!("Remove {name}")).clicked() {
                    choice = Some(true);
                }
                if ui.button("Keep it").clicked() {
                    choice = Some(false);
                }
            });
        });
        let Some(remove) = choice else { return };
        self.saving.forgetting = None;
        if !remove {
            return;
        }
        if let Some(opened) = &mut self.opened
            && opened.kept_as.as_deref() == Some(name.as_str())
        {
            // Open still: kept again, under a new name, at its next edit.
            opened.kept_as = None;
            opened.kept_files = None;
        }
        if let Some(store) = self.platform.store() {
            store.forget(&name, &self.inbox, ctx);
        }
    }

    /// The settings kept from the last session, if any.
    pub(super) fn restore_settings(&mut self, storage: &dyn eframe::Storage) {
        if let Some(settings) = eframe::get_value::<Settings>(storage, SETTINGS) {
            self.settings = settings;
        }
    }

    /// Keeps the settings for the next session, at once: a browser closed by its user may not say so.
    pub(super) fn keep_settings(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS, &self.settings);
        storage.flush();
    }
}

/// What the user answers about changes that would be lost.
#[derive(Debug, Clone, Copy)]
enum Choice {
    Save,
    Discard,
    Cancel,
}
