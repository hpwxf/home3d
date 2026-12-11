//! A project opening, shown (lot 4m, the user's request): the file's name, the step under way and the time taken,
//! from the moment the file is chosen. Each step is shown before it runs: the work itself holds the browser's one
//! thread, so the indicator stands still during a step, but says which.

use eframe::egui;
use h3d_l10n::t;

use super::App;
use crate::platform::{PickedFile, Place};
use crate::project::Opened;

/// A project being opened.
#[derive(Debug)]
pub(super) struct Loading {
    /// The file's name, or the name the browser keeps the project under.
    pub(super) name: String,
    /// The step under way.
    stage: Stage,
    /// When the opening began, milliseconds since the app started.
    since: f64,
    /// On how many frames the step under way was drawn: it runs on the frame after the second, egui drawing a
    /// dialog's first frame invisible, to measure it.
    drawn: u8,
}

/// The steps of an opening.
#[derive(Debug)]
pub(super) enum Stage {
    /// The file is being read (a browser reads a chosen file after the frame that chose it).
    Reading,
    /// The browser's storage is reading a project it keeps.
    Fetching,
    /// The bytes there, to make a project of: a bundle read, a Live Home 3D project imported.
    Opening(Source),
    /// The project open, its 3D view being built.
    Building,
}

/// Where the bytes of a project being opened come from.
#[derive(Debug)]
pub(super) enum Source {
    /// A file picked or dropped, and where it lies when Save may write it there again.
    File(PickedFile, Option<Place>),
    /// A project the browser keeps: its bundle and its model, as kept (journal/D-002).
    Kept {
        /// Its whole bundle, for its files.
        bundle: Vec<u8>,
        /// Its `model.json`, newer than the bundle's.
        model: Vec<u8>,
    },
}

impl Loading {
    /// Whether it waits for the platform: a file being read, the browser's storage answering.
    pub(super) fn waits(&self) -> bool {
        matches!(self.stage, Stage::Reading | Stage::Fetching)
    }

    /// What the step under way does, for the user.
    fn doing(&self) -> String {
        match &self.stage {
            Stage::Reading => t!("loading-reading"),
            Stage::Fetching => t!("loading-fetching"),
            Stage::Opening(Source::File(file, _))
                if file.name.to_ascii_lowercase().ends_with(".lhzd") =>
            {
                t!("loading-importing")
            }
            Stage::Opening(_) => t!("loading-project"),
            Stage::Building => t!("loading-building"),
        }
    }
}

impl App {
    /// An opening begun, or gone on to its next step: `name` at `stage`, its start kept if it is the same file's. A
    /// new opening clears an earlier message; one that comes with it (another file refused) is set after.
    pub(super) fn loading(&mut self, name: &str, stage: Stage) {
        let going_on = self.loading.as_ref().filter(|loading| loading.name == name);
        if going_on.is_none() {
            self.error = None;
            self.saving.notice = None;
        }
        let since = going_on.map_or_else(crate::stats::since_start_ms, |loading| loading.since);
        self.loading = Some(Loading {
            name: name.to_owned(),
            stage,
            since,
            drawn: 0,
        });
    }

    /// Runs the opening's step, once it was shown: makes a project of the bytes, then builds its 3D view. The steps
    /// that wait for the platform (reading a file, the browser's storage) go on when it delivers.
    pub(super) fn advance_loading(&mut self, ctx: &egui::Context) {
        let Some(loading) = &mut self.loading else {
            return;
        };
        if loading.drawn < 2 || loading.waits() {
            return;
        }
        let name = loading.name.clone();
        match std::mem::replace(&mut loading.stage, Stage::Building) {
            Stage::Opening(source) => {
                let read = match source {
                    Source::File(file, place) => {
                        Opened::read(&file.name, &file.bytes).map(|mut opened| {
                            opened.place = place;
                            // In a browser, not kept yet: it is, as soon as it opens.
                            opened.unsaved = self.platform.store().is_some();
                            opened
                        })
                    }
                    Source::Kept { bundle, model } => {
                        crate::platform::fetched(&name, &bundle, &model)
                            .map(|bundle| Opened::kept(name.clone(), bundle))
                            .map_err(|failure| super::saving::failure(&failure))
                    }
                };
                match read {
                    // Its 3D view the next step; or the user asked first, in a dialog of its own.
                    Ok(opened) => self.request_open(opened, ctx),
                    Err(error) => {
                        self.loading = None;
                        self.error = Some(error);
                    }
                }
            }
            Stage::Building => {
                self.loading = None;
                self.scene();
                // Fitted to the project on the next frame: the frames before had no scene to fit.
                self.orbit = None;
            }
            Stage::Reading | Stage::Fetching => {}
        }
    }

    /// The opening under way, over everything: a spinner, the file's name, the step, the time taken.
    pub(super) fn loading_overlay(&mut self, ctx: &egui::Context) {
        let Some(loading) = &mut self.loading else {
            return;
        };
        let seconds = (crate::stats::since_start_ms() - loading.since) / 1000.0;
        let id = egui::Id::unique("opening a project");
        // Modal: nothing else is to be touched while a project opens, and the dialog is in the accessibility tree.
        // Not faded in: the work that follows holds the thread, and would leave it half drawn.
        egui::Modal::new(id)
            .area(egui::Modal::default_area(id).fade_in(false))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.strong(t!("loading-opening", name = loading.name.as_str()));
                });
                ui.label(loading.doing());
                ui.label(t!(
                    "loading-seconds",
                    seconds = h3d_l10n::number(seconds, 1)
                ));
            });
        loading.drawn = loading.drawn.saturating_add(1);
        ctx.request_repaint();
    }
}

/// The name an opening shows for `opened` when none began it: an answer to a question, the sample.
pub(super) fn title(opened: &Opened) -> String {
    opened
        .kept_as
        .clone()
        .unwrap_or_else(|| opened.bundle.project.name.clone())
}
