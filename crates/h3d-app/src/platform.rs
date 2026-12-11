//! What differs between the native and the web build, behind one trait (journal/D-002, R3).
//!
//! The UI asks the platform what it can do instead of testing the target, so it stays one piece of code, built
//! and tested once; a test hands it a platform with chosen capabilities. A native-only capability must never be
//! needed to read or edit a project: it adds, it does not gate.

use std::fmt::Debug;
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui;

/// What a platform can do beyond the shared minimum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent yes-or-no answers, each named where a test or the diagnostics asks it"
)]
pub struct Capabilities {
    /// Projects open and save as files where the user chooses, rather than in the browser's private storage.
    pub file_system: bool,
    /// External programs can be launched (Blender, for renders and assets).
    pub external_tools: bool,
    /// The app can open several windows (the plan on one screen, the 3D view on another).
    pub multiple_windows: bool,
    /// Drawings are written as PDF too ([`Platform::write_pdf`]), natively: a PDF writer would weigh on the web
    /// build, whose browser prints the SVG to a PDF itself (journal/D-014).
    pub pdf: bool,
}

/// The format a drawing is exported in (journal/D-014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// SVG, everywhere.
    Svg,
    /// PDF, where the platform writes one ([`Capabilities::pdf`]).
    Pdf,
}

impl Format {
    /// Its files' extension.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Format::Svg => "svg",
            Format::Pdf => "pdf",
        }
    }

    /// Its media type, for a download.
    #[must_use]
    pub fn media_type(self) -> &'static str {
        match self {
            Format::Svg => "image/svg+xml",
            Format::Pdf => "application/pdf",
        }
    }

    /// Its name, as the export window offers it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Format::Svg => "SVG",
            Format::Pdf => "PDF",
        }
    }
}

/// A file the user handed to the app: its name and its bytes, never a path (a browser gives none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedFile {
    /// The file's name, with its extension.
    pub name: String,
    /// What it holds.
    pub bytes: Vec<u8>,
}

/// Where a project was read from or written to, so that Save writes it there again: a file's path on the desktop. A
/// browser hands over no path, so the web never has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place(std::path::PathBuf);

impl Place {
    /// The place of the file at `path`.
    #[must_use]
    pub fn path(path: &std::path::Path) -> Self {
        Self(path.to_owned())
    }
}

/// When a project was kept: the browser's clock, and how far east of UTC the viewer's time zone was at that instant
/// (its summer time included), so that it reads as the user's own time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedAt {
    /// Milliseconds since 1970-01-01 00:00 UTC.
    unix_ms: i64,
    /// Minutes to add to UTC for the viewer's local time: 60 for Paris in winter.
    offset_minutes: i32,
}

impl SavedAt {
    /// The instant `unix_ms` milliseconds after 1970-01-01 00:00 UTC, seen `offset_minutes` east of UTC.
    #[must_use]
    pub const fn new(unix_ms: i64, offset_minutes: i32) -> Self {
        Self {
            unix_ms,
            offset_minutes,
        }
    }

    /// The local date and time to the minute, `2026-12-09 14:45`: sorted as text, read the same in every language.
    #[must_use]
    pub fn local(self) -> String {
        let minutes = self.unix_ms.div_euclid(60_000) + i64::from(self.offset_minutes);
        let (days, minute) = (minutes.div_euclid(1440), minutes.rem_euclid(1440));
        // The proleptic Gregorian calendar from days since 1970-01-01 (Howard Hinnant's `civil_from_days`).
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let day_of_era = z - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_index = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_index + 2) / 5 + 1;
        let month = if month_index < 10 {
            month_index + 3
        } else {
            month_index - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        format!(
            "{year:04}-{month:02}-{day:02} {:02}:{:02}",
            minute / 60,
            minute % 60
        )
    }
}

/// A project the browser keeps, as listed: its name, and when it was last kept, unknown for one kept before dates
/// were (journal/D-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptEntry {
    /// The name it is kept under.
    pub name: String,
    /// When it was last kept.
    pub saved: Option<SavedAt>,
}

/// The extensions of the pictures the app decodes (journal/D-007): an underlay's, a material's texture's (lots 9j
/// and 9k), offered first by the picker where it filters.
pub const PICTURES: [&str; 3] = ["png", "jpg", "jpeg"];

/// Whether the file `name` is a picture the app decodes, by its extension, whatever its case.
#[must_use]
pub fn is_picture(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| PICTURES.contains(&extension.to_ascii_lowercase().as_str()))
}

/// What went wrong with a file or the browser's storage, as data: the app words it on its own thread, in the user's
/// language (journal/D-new-localisation), since a platform may answer from another thread (the desktop's dialog on
/// macOS). A `cause` is the system's or the browser's own words, shown as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The file named could not be read.
    Read {
        /// The file's name.
        file: String,
        /// Why.
        cause: String,
    },
    /// The file could not be written: its path natively.
    Written {
        /// Where it was to be written.
        file: String,
        /// Why.
        cause: String,
    },
    /// The browser could not list the projects it keeps.
    NotListed {
        /// Why.
        cause: String,
    },
    /// The browser could not remove the projects named.
    NotRemoved {
        /// The projects, their names joined.
        names: String,
        /// How many.
        count: usize,
        /// Why.
        cause: String,
    },
    /// The browser keeps nothing under `name` (a project removed meanwhile, by another tab).
    NothingKept {
        /// The project's name.
        name: String,
    },
    /// The browser could not keep the project.
    NotKept {
        /// The project's name.
        name: String,
        /// Why.
        cause: String,
    },
    /// The browser could not rename the project kept under `name`.
    NotRenamed {
        /// The project's name.
        name: String,
        /// Why.
        cause: String,
    },
    /// A kept project's files do not read.
    FilesUnreadable {
        /// The project's name.
        name: String,
        /// Why.
        cause: String,
    },
    /// A kept project's model does not read.
    ModelUnreadable {
        /// The project's name.
        name: String,
        /// Why.
        cause: String,
    },
    /// An asset imported was not kept for the next session: `cause`, or no folder for the app's data.
    AssetNotKept {
        /// The file's name.
        name: String,
        /// Why; `None` where the platform has no folder for the app's data.
        cause: Option<String>,
    },
    /// One of the assets kept does not read.
    AssetUnreadable {
        /// Why.
        cause: String,
    },
    /// The assets kept do not read.
    AssetsUnreadable {
        /// Why.
        cause: String,
    },
    /// A directory of assets the settings name gave an error.
    DirectoryUnreadable {
        /// The directory.
        directory: String,
        /// Why.
        cause: String,
    },
    /// The browser could not read back the project it keeps under `name`.
    NotReadBack {
        /// The project's name.
        name: String,
        /// Why.
        cause: String,
    },
}

/// What the platform hands the app, now or at a later frame: the browser does everything asynchronously, the
/// desktop's dialogs on macOS too.
#[derive(Debug, Clone)]
pub enum Delivery {
    /// A file chosen, its name, being read: a browser reads it after the frame that chose it.
    Reading(String),
    /// A file picked or dropped, to open, and where it lies when Save may write it there again.
    File(PickedFile, Option<Place>),
    /// A file chosen, or a project kept, that could not be read; the app words it.
    Unreadable(Failure),
    /// The file picker closed without a file: what asked for one waits no more (lot 9k).
    Cancelled,
    /// A project written as a file: its name, and where it went when Save may write there again (natively).
    Saved {
        /// The file's name.
        name: String,
        /// Where Save writes it again, if anywhere.
        place: Option<Place>,
    },
    /// A project kept by the platform's [`Store`]: the ticket of the request it answers, the name kept under.
    Kept {
        /// What the request said of itself: the project open when it was made.
        ticket: u64,
        /// The name the project is kept under.
        name: String,
    },
    /// A project the platform's [`Store`] could not keep: the ticket of the request, and why.
    NotKept {
        /// What the request said of itself: the project open when it was made.
        ticket: u64,
        /// Why; the app words it.
        why: Failure,
    },
    /// A project or a drawing that could not be written; the app words it.
    NotSaved(Failure),
    /// A drawing exported ([`Platform::export_file`]): its file's name. Not the project's: Save is not done by it.
    Exported(String),
    /// The projects the browser keeps, by name, each with when it was last kept.
    Listed(Vec<KeptEntry>),
    /// A project kept renamed by the platform's [`Store`]: the ticket of the request, its old name and its new.
    Renamed {
        /// What the request said of itself: the project open when it was made.
        ticket: u64,
        /// The name it was kept under.
        from: String,
        /// The name it is kept under now.
        to: String,
    },
    /// A project kept the platform's [`Store`] could not rename: the ticket of the request, its name, and why.
    NotRenamed {
        /// What the request said of itself: the project open when it was made.
        ticket: u64,
        /// The name it is still kept under.
        from: String,
        /// Why; the app words it.
        why: Failure,
    },
    /// A project the browser kept, read back as kept: made a project at a step of its opening, once shown (lot 4m).
    Fetched {
        /// The name it is kept under.
        name: String,
        /// Its whole bundle, for its files.
        bundle: Vec<u8>,
        /// Its `model.json`, newer than the bundle's.
        model: Vec<u8>,
    },
    /// What went wrong with our assets (one not kept, one kept that does not read), the app wording it, which ends no
    /// opening under way.
    AssetsNews(Vec<Failure>),
    /// The assets kept from earlier sessions, each as the user imported it (an export or a zip), and those of the
    /// settings' directory, each as its path below it and its bytes (journal/D-011).
    Assets {
        /// The files the user imported.
        kept: Vec<PickedFile>,
        /// The directory's exports and pictures.
        directory: Vec<(String, Vec<u8>)>,
        /// The detailed directory's exports, each as its path below it and its bytes.
        detailed: Vec<(String, Vec<u8>)>,
    },
}

/// Where the platform's deliveries arrive. On the web the file picker and the browser's storage answer after the
/// frame that asked, as the desktop's dialogs do on macOS, so the app reads its inbox at each frame.
#[derive(Debug, Clone, Default)]
pub struct Inbox(Arc<Mutex<Vec<Delivery>>>);

impl Inbox {
    /// Delivers a file to open.
    pub fn push(&self, file: PickedFile) {
        self.deliver(Delivery::File(file, None));
    }

    /// Reports that the file `name` was chosen but could not be read, and `why`, for the user.
    pub fn refuse(&self, name: &str, why: &str) {
        self.deliver(Delivery::Unreadable(Failure::Read {
            file: name.to_owned(),
            cause: why.to_owned(),
        }));
    }

    /// Delivers anything.
    pub fn deliver(&self, delivery: Delivery) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(delivery);
    }

    /// What arrived since the last call, in order.
    #[must_use]
    pub fn take(&self) -> Vec<Delivery> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The projects a platform keeps itself, apart from the user's files: the browser's storage (journal/D-002). A
/// project is kept as its bundle, written when its files change (once, as edits do not change them), and its model,
/// written at each keeping: the model is small, the files large. Each keeping records when it was made, by the
/// platform's clock.
pub trait Store: Debug {
    /// Lists the projects kept, into `inbox` ([`Delivery::Listed`]), sorted by name.
    fn list(&self, inbox: &Inbox, ctx: &egui::Context);

    /// Keeps the project `name`: its model (`model.json`), and its whole bundle when given, both at once or neither,
    /// with the time of the keeping.
    /// `new` asks for a name no project kept has yet, `name` with a number when taken, chosen in the same step, so
    /// that an import never overwrites a project corrected since. The answer carries `ticket`, for the app to know
    /// which project it is about: the name kept under ([`Delivery::Kept`]), or why not ([`Delivery::NotKept`]).
    #[expect(
        clippy::too_many_arguments,
        reason = "a request and its answer's address; a struct would only rename them"
    )]
    fn keep(
        &self,
        ticket: u64,
        name: &str,
        new: bool,
        model: Vec<u8>,
        bundle: Option<Vec<u8>>,
        inbox: &Inbox,
        ctx: &egui::Context,
    );

    /// Forgets the projects `names`, their bundles, models and dates, all at once or none, then lists what is left
    /// into `inbox`; a failure arrives as [`Delivery::Unreadable`].
    fn forget(&self, names: &[String], inbox: &Inbox, ctx: &egui::Context);

    /// Renames the project kept as `from` to `to`, refused when `to` is taken (another tab may have taken it since the
    /// list): [`Delivery::Renamed`] or [`Delivery::NotRenamed`], carrying `ticket`, then the list into `inbox`.
    fn rename(&self, ticket: u64, from: &str, to: &str, inbox: &Inbox, ctx: &egui::Context);

    /// Reads the project `name` back into `inbox` ([`Delivery::Fetched`]), or why not ([`Delivery::Unreadable`]).
    fn fetch(&self, name: &str, inbox: &Inbox, ctx: &egui::Context);
}

/// A kept project's bundle and model put together: the files from the one, the model from the other.
///
/// # Errors
///
/// Which does not read, and why; the app words it.
pub fn fetched(name: &str, bundle: &[u8], model: &[u8]) -> Result<h3d_core::Bundle, Failure> {
    let files = h3d_core::Bundle::read(bundle)
        .map_err(|error| Failure::FilesUnreadable {
            name: name.to_owned(),
            cause: error.to_string(),
        })?
        .files;
    h3d_core::Bundle::from_parts(model, files).map_err(|error| Failure::ModelUnreadable {
        name: name.to_owned(),
        cause: error.to_string(),
    })
}

/// The platform the app runs on.
pub trait Platform: Debug {
    /// A short name for the diagnostics: `native` or `web`.
    fn name(&self) -> &'static str;

    /// What the platform can do beyond the shared minimum.
    fn capabilities(&self) -> Capabilities;

    /// The languages the user prefers, the first most preferred, as BCP 47 tags or POSIX locales (`fr-FR`,
    /// `fr_FR.UTF-8`): what the language setting's Automatic negotiates among the packs (journal/D-new-localisation).
    /// None where the platform tells none, which reads as English.
    fn preferred_languages(&self) -> Vec<String> {
        Vec::new()
    }

    /// Says to the platform the language the app speaks now (`tag`, BCP 47): a browser's page gets it as its `lang`,
    /// for its screen readers and its hyphenation. Nothing elsewhere.
    fn language_shown(&self, _tag: &str) {}

    /// Asks the user for a project file (journal/D-007, R3). It arrives in `inbox`, now or later, or why it could not
    /// be read, and `ctx` is asked to repaint when it does; [`Delivery::Cancelled`] when the user cancels, where the
    /// platform says so.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context);

    /// Asks the user for a picture (an underlay, lot 9j; a material's texture, lot 9k), as [`Platform::pick_file`]
    /// asks for a project, offering pictures where the platform filters; [`Delivery::Cancelled`] when the user
    /// cancels, where the platform says so.
    fn pick_picture(&self, inbox: &Inbox, ctx: &egui::Context) {
        self.pick_file(inbox, ctx);
    }

    /// Reads a file dropped on the app into `inbox`, now on the desktop, later in a browser, which reads files
    /// only asynchronously; `ctx` is asked to repaint when it arrives.
    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context);

    /// Puts `text` on the system clipboard, as egui does where it can.
    fn copy_text(&self, text: &str, ctx: &egui::Context) {
        ctx.copy_text(text.to_owned());
    }

    /// Whether a finger presses a field the user types into this frame (`app/typing.rs`): in a browser, its touch
    /// then brings up a tablet's keyboard (9w); nothing to do elsewhere.
    fn text_field_pressed(&self, _pressed: bool) {}

    /// Writes `bytes`, a bundle named `name`, to `place` when given, else where the user chooses: natively through
    /// the system's dialog, on the web as a download (into Files on the iPad). What happened arrives in `inbox`
    /// ([`Delivery::Saved`] or [`Delivery::NotSaved`]); nothing when the user cancels.
    fn save_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        place: Option<&Place>,
        inbox: &Inbox,
        ctx: &egui::Context,
    );

    /// Writes `bytes`, a drawing named `name` in `format`, where the user chooses: natively through the system's
    /// dialog, filtered to the format; on the web as a download of the format's media type. What happened arrives
    /// in `inbox` ([`Delivery::Exported`] or [`Delivery::NotSaved`]); nothing when the user cancels. The project's
    /// own place and state are untouched.
    fn export_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        format: Format,
        inbox: &Inbox,
        ctx: &egui::Context,
    );

    /// Now, by the platform's clock: what a drawing's title block dates it by. In the viewer's time zone where the
    /// platform tells it (a browser), in UTC natively, where the app reads no time zone (a sheet made between midnight
    /// and the zone's offset dated the day before); `None` where the platform tells no time.
    fn now(&self) -> Option<SavedAt> {
        None
    }

    /// `sheet` as PDF, where the platform writes one ([`Capabilities::pdf`]), or why it could not; `None` elsewhere.
    fn write_pdf(&self, _sheet: &h3d_core::sheet::Sheet) -> Option<Result<Vec<u8>, String>> {
        None
    }

    /// The projects the platform keeps itself, where it does (a browser's storage); `None` where projects are files
    /// the user handles (the desktop).
    fn store(&self) -> Option<&dyn Store> {
        None
    }

    /// Whether the page asks before it is closed or reloaded, `on` while changes would be lost: a browser tells the
    /// app nothing of a tab closed, so the page asks itself. Nothing elsewhere: the desktop's window asks the app.
    fn guard_unload(&self, _on: bool) {}

    /// Keeps `file`, an export or a zip of them the user imported, so that the next session imports it again
    /// (journal/D-011): in a browser in its storage, natively in the app's data folder. Nothing where
    /// the platform keeps none; a failure is said in `inbox`.
    fn keep_asset(&self, _file: &PickedFile, _inbox: &Inbox, _ctx: &egui::Context) {}

    /// Delivers ([`Delivery::Assets`]) the assets kept from earlier sessions and, natively, those of `directory` (the
    /// settings' directory of assets, read in place) and of `detailed` (the settings' directory of detailed assets,
    /// journal/D-011, R1); nothing where the platform keeps none.
    fn kept_assets(
        &self,
        _directory: Option<&str>,
        _detailed: Option<&str>,
        _inbox: &Inbox,
        _ctx: &egui::Context,
    ) {
    }
}

/// A dropped file's name, from the path egui gives (the name alone in a browser).
fn dropped_name(file: &egui::DroppedFileHandle) -> String {
    file.path()
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// A desktop build: macOS, Windows or Linux.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, Default)]
pub struct Native;

#[cfg(not(target_arch = "wasm32"))]
impl Platform for Native {
    fn name(&self) -> &'static str {
        "native"
    }

    /// The system's languages, from its settings (`sys-locale`).
    fn preferred_languages(&self) -> Vec<String> {
        sys_locale::get_locales().collect()
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            file_system: true,
            external_tools: true,
            multiple_windows: true,
            pdf: true,
        }
    }

    /// The system's dialog ([`ask_path`]).
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        ask_path(
            &[
                (
                    &h3d_l10n::t!("dialog-projects"),
                    &[h3d_core::bundle::EXTENSION, "lhzd"],
                ),
                (&h3d_l10n::t!("dialog-assets"), &["glb", "zip"]),
                (&h3d_l10n::t!("dialog-pictures"), &PICTURES),
                (&h3d_l10n::t!("dialog-all-files"), &["*"]),
            ],
            None,
            move |picked| {
                match picked {
                    Some(path) => read_picked(&path, true, &inbox, &ctx),
                    None => inbox.deliver(Delivery::Cancelled),
                }
                ctx.request_repaint();
            },
        );
    }

    /// The system's dialog ([`ask_path`]), offering pictures first.
    fn pick_picture(&self, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        ask_path(
            &[
                (&h3d_l10n::t!("dialog-pictures"), &PICTURES),
                (&h3d_l10n::t!("dialog-all-files"), &["*"]),
            ],
            None,
            move |picked| {
                match picked {
                    Some(path) => read_picked(&path, false, &inbox, &ctx),
                    None => inbox.deliver(Delivery::Cancelled),
                }
                ctx.request_repaint();
            },
        );
    }

    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
        read_dropped_now(&file, inbox, ctx);
    }

    /// To `place` without asking, else where the system's dialog says ([`ask_path`]).
    fn save_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        place: Option<&Place>,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        if let Some(Place(path)) = place {
            write_saved(path, &bytes, inbox);
            ctx.request_repaint();
            return;
        }
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        ask_path(
            &[(
                &h3d_l10n::t!("dialog-home3d-project"),
                &[h3d_core::bundle::EXTENSION],
            )],
            Some(name),
            move |chosen| {
                if let Some(path) = chosen {
                    write_saved(&with_extension(path), &bytes, &inbox);
                    ctx.request_repaint();
                }
            },
        );
    }

    /// Where the system's dialog says ([`ask_path`]: a sheet on macOS), filtered to the format.
    fn export_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        format: Format,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        ask_path(
            &[(format.label(), &[format.extension()])],
            Some(name),
            move |chosen| {
                let Some(path) = chosen else {
                    return;
                };
                // The format's extension, added unless the name typed ends with it: `Plan v1.2` gets its `.pdf`, and
                // a PDF is never written under `.svg`.
                let typed = path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case(format.extension()));
                let path = if typed {
                    path
                } else {
                    let mut name = path.into_os_string();
                    name.push(".");
                    name.push(format.extension());
                    std::path::PathBuf::from(name)
                };
                inbox.deliver(match write_whole(&path, &bytes) {
                    Ok(()) => Delivery::Exported(file_name(&path)),
                    Err(error) => Delivery::NotSaved(Failure::Written {
                        file: path.display().to_string(),
                        cause: error.to_string(),
                    }),
                });
                ctx.request_repaint();
            },
        );
    }

    /// The system's clock, read in UTC: the native app knows no time zone without a crate of its own for it.
    fn now(&self) -> Option<SavedAt> {
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        Some(SavedAt::new(i64::try_from(since.as_millis()).ok()?, 0))
    }

    fn write_pdf(&self, sheet: &h3d_core::sheet::Sheet) -> Option<Result<Vec<u8>, String>> {
        Some(h3d_print::pdf::write(sheet).map_err(|error| {
            // The chain of causes on one line, as the app says its errors.
            let mut text = error.to_string();
            let mut source = std::error::Error::source(&error);
            while let Some(cause) = source {
                text.push_str(": ");
                text.push_str(&cause.to_string());
                source = cause.source();
            }
            text
        }))
    }

    /// Into the app's data folder (`assets/` in eframe's storage directory), whole or not at all.
    fn keep_asset(&self, file: &PickedFile, inbox: &Inbox, ctx: &egui::Context) {
        // The file's name alone: a name given never reaches outside the folder.
        let (Some(folder), Some(name)) = (
            kept_assets_folder(),
            std::path::Path::new(&file.name).file_name(),
        ) else {
            inbox.deliver(Delivery::AssetsNews(vec![Failure::AssetNotKept {
                name: file.name.clone(),
                cause: None,
            }]));
            ctx.request_repaint();
            return;
        };
        let written = std::fs::create_dir_all(&folder)
            .and_then(|()| write_whole(&folder.join(name), &file.bytes));
        if let Err(error) = written {
            inbox.deliver(Delivery::AssetsNews(vec![Failure::AssetNotKept {
                name: file.name.clone(),
                cause: Some(error.to_string()),
            }]));
            ctx.request_repaint();
        }
    }

    /// The app's data folder's files, by name, and `directory`'s exports and pictures, read now; what does not read
    /// is said, the rest delivered.
    fn kept_assets(
        &self,
        directory: Option<&str>,
        detailed: Option<&str>,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        let mut news = Vec::new();
        let mut kept = Vec::new();
        if let Some(folder) = kept_assets_folder() {
            match std::fs::read_dir(&folder) {
                Ok(entries) => {
                    for entry in entries {
                        let read = entry.and_then(|entry| {
                            let name = entry.file_name().to_string_lossy().into_owned();
                            if !entry.file_type()?.is_file() || name.ends_with(".saving") {
                                return Ok(None);
                            }
                            Ok(Some(PickedFile {
                                name,
                                bytes: std::fs::read(entry.path())?,
                            }))
                        });
                        match read {
                            Ok(Some(file)) => kept.push(file),
                            Ok(None) => {}
                            Err(error) => {
                                news.push(Failure::AssetUnreadable {
                                    cause: error.to_string(),
                                });
                            }
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => news.push(Failure::AssetsUnreadable {
                    cause: error.to_string(),
                }),
            }
        }
        // By name: of two claiming one name, the same wins at every start.
        kept.sort_by(|a: &PickedFile, b| a.name.cmp(&b.name));
        let mut walk = |directory: Option<&str>| {
            let mut read = Vec::new();
            if let Some(directory) = directory {
                let root = std::path::Path::new(directory);
                for error in files_below(root, root, 0, &mut read) {
                    news.push(Failure::DirectoryUnreadable {
                        directory: directory.to_owned(),
                        cause: error.clone(),
                    });
                }
                read.sort_by(|a: &(String, Vec<u8>), b| a.0.cmp(&b.0));
            }
            read
        };
        let read = walk(directory);
        let detailed = walk(detailed);
        if !news.is_empty() {
            inbox.deliver(Delivery::AssetsNews(news));
        }
        inbox.deliver(Delivery::Assets {
            kept,
            directory: read,
            detailed,
        });
        ctx.request_repaint();
    }
}

/// Asks the user for a file through the system's dialog, to open, or to save as `save_as` when given, with `filters`
/// (a name and its extensions); gives `then` the path chosen, `None` when the user cancels.
///
/// On macOS, a dialog run modally from the frame (`rfd::FileDialog`) spins a nested event loop inside winit's handler,
/// and the first event it dispatches to the app (resizing the dialog) aborts the process ("tried to handle event
/// while another event is currently being handled"). There `rfd::AsyncFileDialog` opens a sheet on the app's window,
/// which returns at once and keeps the window from input until it closes; its answer is awaited, and `then` run, on a
/// thread of its own. Elsewhere the dialog stays modal and `then` runs before this returns: an asynchronous dialog
/// there is a window of its own that leaves the app usable, and an edit made meanwhile would be marked saved, or a
/// project opened meanwhile given the place chosen for the one before.
#[cfg(not(target_arch = "wasm32"))]
fn ask_path(
    filters: &[(&str, &[&str])],
    save_as: Option<&str>,
    then: impl FnOnce(Option<std::path::PathBuf>) + Send + 'static,
) {
    #[cfg(target_os = "macos")]
    {
        let mut dialog = rfd::AsyncFileDialog::new();
        for (name, extensions) in filters {
            dialog = dialog.add_filter(*name, extensions);
        }
        // Started here, on the main thread, where macOS wants the sheet begun.
        let answer: std::pin::Pin<Box<dyn std::future::Future<Output = _> + Send>> = match save_as {
            Some(name) => Box::pin(dialog.set_file_name(name).save_file()),
            None => Box::pin(dialog.pick_file()),
        };
        std::thread::spawn(move || {
            then(block_on(answer).map(|handle| handle.path().to_path_buf()));
        });
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut dialog = rfd::FileDialog::new();
        for (name, extensions) in filters {
            dialog = dialog.add_filter(*name, extensions);
        }
        then(match save_as {
            Some(name) => dialog.set_file_name(name).save_file(),
            None => dialog.pick_file(),
        });
    }
}

/// Wakes the thread that waits in [`block_on`].
#[cfg(target_os = "macos")]
struct Unpark(std::thread::Thread);

#[cfg(target_os = "macos")]
impl std::task::Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs `future` to its end on the calling thread, parked between polls: a dialog's answer needs no executor.
#[cfg(target_os = "macos")]
fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let waker = std::task::Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut context = std::task::Context::from_waker(&waker);
    loop {
        if let std::task::Poll::Ready(answer) = future.as_mut().poll(&mut context) {
            return answer;
        }
        std::thread::park();
    }
}

/// Reads the file picked at `path` into `inbox`, with the place it can be saved back to when `project`; said
/// first, for the app to show a large file being read off the frame.
#[cfg(not(target_arch = "wasm32"))]
fn read_picked(path: &std::path::Path, project: bool, inbox: &Inbox, ctx: &egui::Context) {
    inbox.deliver(Delivery::Reading(file_name(path)));
    ctx.request_repaint();
    match std::fs::read(path) {
        Ok(bytes) => inbox.deliver(Delivery::File(
            PickedFile {
                name: file_name(path),
                bytes,
            },
            if project { saved_here(path) } else { None },
        )),
        Err(error) => inbox.refuse(&file_name(path), &error.to_string()),
    }
}

/// Writes a bundle to `path` whole, and says in `inbox` whether it was.
#[cfg(not(target_arch = "wasm32"))]
fn write_saved(path: &std::path::Path, bytes: &[u8], inbox: &Inbox) {
    inbox.deliver(match write_whole(path, bytes) {
        Ok(()) => Delivery::Saved {
            name: file_name(path),
            place: Some(Place::path(path)),
        },
        Err(error) => Delivery::NotSaved(Failure::Written {
            file: path.display().to_string(),
            cause: error.to_string(),
        }),
    });
}

/// `path`, ending with the bundle's extension: where a dialog does not add it (GTK, Windows), a name typed without it
/// would give a file home3d refuses, and `x.lhzd` would make Save write over an LH3D project.
#[cfg(not(target_arch = "wasm32"))]
fn with_extension(path: std::path::PathBuf) -> std::path::PathBuf {
    if saved_here(&path).is_some() {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(h3d_core::bundle::EXTENSION);
    name.into()
}

/// Writes `bytes` to `path` whole or not at all: into a file beside it, renamed over it once written, so that a full
/// disk or a crash never leaves the only copy of the user's house cut short.
#[cfg(not(target_arch = "wasm32"))]
fn write_whole(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".saving");
    let beside = std::path::PathBuf::from(beside);
    let written = std::fs::write(&beside, bytes).and_then(|()| std::fs::rename(&beside, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

/// Where the native app keeps the assets the user imported: `assets/` in eframe's storage directory.
#[cfg(not(target_arch = "wasm32"))]
fn kept_assets_folder() -> Option<std::path::PathBuf> {
    eframe::storage_dir("home3d").map(|folder| folder.join("assets"))
}

/// How deep below a directory of assets `files_below` looks: categories rarely nest more, and a directory named by
/// mistake (a home folder) is not read whole.
#[cfg(not(target_arch = "wasm32"))]
const ASSETS_DEPTH: usize = 6;

/// The exports and pictures below `dir`, `depth` folders below `root`, each as its path below `root` (`/` between
/// folders) and its bytes; and what could not be read, the walk going on. Links are not followed (a cycle never
/// ends), hidden folders and files and `src` folders (sources beside their exports) are left out, and nothing deeper
/// than [`ASSETS_DEPTH`] is read.
#[cfg(not(target_arch = "wasm32"))]
fn files_below(
    root: &std::path::Path,
    dir: &std::path::Path,
    depth: usize,
    found: &mut Vec<(String, Vec<u8>)>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => return vec![format!("{}: {error}", dir.display())],
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                errors.push(format!("{}: {error}", dir.display()));
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            errors.push(format!("{}: cannot be read", path.display()));
            continue;
        };
        if name.starts_with('.') || kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if name != "src" && depth < ASSETS_DEPTH {
                errors.extend(files_below(root, &path, depth + 1, found));
            }
            continue;
        }
        let wanted = path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("glb") || extension.eq_ignore_ascii_case("png")
        });
        if let (true, Ok(relative)) = (wanted, path.strip_prefix(root)) {
            match std::fs::read(&path) {
                Ok(bytes) => found.push((relative.to_string_lossy().replace('\\', "/"), bytes)),
                Err(error) => errors.push(format!("{}: {error}", path.display())),
            }
        }
    }
    errors
}

/// Where Save may write a file read from `path` again: a bundle's place, not an LH3D project's, which home3d never
/// writes.
#[must_use]
pub fn saved_here(path: &std::path::Path) -> Option<Place> {
    let bundle = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(h3d_core::bundle::EXTENSION));
    bundle.then(|| Place::path(path))
}

/// A dropped file read at once, as a desktop can.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_dropped_now(file: &egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
    match file.bytes() {
        Ok(bytes) => inbox.push(PickedFile {
            name: dropped_name(file),
            bytes,
        }),
        Err(why) => inbox.refuse(&dropped_name(file), &why),
    }
    ctx.request_repaint();
}

#[cfg(not(target_arch = "wasm32"))]
fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// A page in a browser, the iPad's Safari first.
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Copy, Default)]
pub struct Web;

#[cfg(target_arch = "wasm32")]
impl Platform for Web {
    fn name(&self) -> &'static str {
        "web"
    }

    /// The browser's, `navigator.languages`, else its one `navigator.language` when that list is empty (a browser
    /// without the list at all lies below the web build's minimum, `docs/web-compatibility.md`).
    fn preferred_languages(&self) -> Vec<String> {
        let Some(navigator) = web_sys::window().map(|window| window.navigator()) else {
            return Vec::new();
        };
        let listed: Vec<String> = navigator
            .languages()
            .iter()
            .filter_map(|language| language.as_string())
            .collect();
        if listed.is_empty() {
            navigator.language().into_iter().collect()
        } else {
            listed
        }
    }

    /// The page's `lang`, on its root element.
    fn language_shown(&self, tag: &str) {
        if let Some(root) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element())
        {
            let _ = root.set_attribute("lang", tag);
        }
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    /// The page's file input, through a card with its own buttons, so that Safari sees the tap it requires. No
    /// filter: iOS greys out the extensions it does not know, `.h3d` and `.lhzd` among them.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(handle) = rfd::AsyncFileDialog::new().pick_file().await {
                let name = handle.file_name();
                inbox.deliver(Delivery::Reading(name.clone()));
                ctx.request_repaint();
                // Read by the file's own promise, which fails when the browser cannot read it; rfd's `read` would
                // then never answer, and the opening would wait for good.
                match wasm_bindgen_futures::JsFuture::from(handle.inner().array_buffer()).await {
                    Ok(buffer) => inbox.push(PickedFile {
                        name,
                        bytes: js_sys::Uint8Array::new(&buffer).to_vec(),
                    }),
                    Err(why) => inbox.refuse(&name, &format!("{why:?}")),
                }
                ctx.request_repaint();
            } else {
                inbox.deliver(Delivery::Cancelled);
                ctx.request_repaint();
            }
        });
    }

    /// A download, which Safari on the iPad puts in Files: the page cannot choose where.
    fn save_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        _place: Option<&Place>,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        h3d_download(name, &bytes, "application/octet-stream");
        inbox.deliver(Delivery::Saved {
            name: name.to_owned(),
            place: None,
        });
        ctx.request_repaint();
    }

    /// The browser's clock, in the viewer's time zone.
    fn now(&self) -> Option<SavedAt> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "milliseconds since 1970 and minutes of a time zone, whole numbers far inside i64 and i32"
        )]
        let (ms, offset) = (
            js_sys::Date::now() as i64,
            -js_sys::Date::new_0().get_timezone_offset() as i32,
        );
        Some(SavedAt::new(ms, offset))
    }

    /// A download of the format's media type, which Safari on the iPad puts in Files.
    fn export_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        format: Format,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        h3d_download(name, &bytes, format.media_type());
        inbox.deliver(Delivery::Exported(name.to_owned()));
        ctx.request_repaint();
    }

    fn store(&self) -> Option<&dyn Store> {
        Some(&WebStore)
    }

    /// The page's `beforeunload`, which makes the browser ask before the tab closes or reloads; Safari on the iPad
    /// may close a tab without asking all the same.
    fn guard_unload(&self, on: bool) {
        h3d_guard(on);
    }

    fn text_field_pressed(&self, pressed: bool) {
        h3d_text_field_pressed(pressed);
    }

    /// egui's way, the asynchronous clipboard, exists only in a secure context (HTTPS, localhost); on the plain
    /// HTTP that serves the iPad on the local network, the older `execCommand("copy")` on a hidden text area,
    /// which browsers still allow right after a tap.
    fn copy_text(&self, text: &str, ctx: &egui::Context) {
        let Some(window) = web_sys::window() else {
            return;
        };
        if window.is_secure_context() {
            ctx.copy_text(text.to_owned());
        } else if !copy_by_command(&window, text) {
            web_sys::console::warn_1(&"home3d: the browser refused to copy (not HTTPS)".into());
        }
    }

    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        inbox.deliver(Delivery::Reading(dropped_name(&file)));
        ctx.request_repaint();
        wasm_bindgen_futures::spawn_local(async move {
            match file.bytes_async().await {
                Ok(bytes) => inbox.push(PickedFile {
                    name: dropped_name(&file),
                    bytes,
                }),
                Err(why) => inbox.refuse(&dropped_name(&file), &why),
            }
            ctx.request_repaint();
        });
    }

    /// Into the browser's storage beside the projects, under the file's name.
    fn keep_asset(&self, file: &PickedFile, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx, name) = (inbox.clone(), ctx.clone(), file.name.clone());
        let promise = h3d_keep_asset(&name, &file.bytes);
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(why) = settled(promise).await {
                inbox.deliver(Delivery::AssetsNews(vec![Failure::AssetNotKept {
                    name,
                    cause: Some(why),
                }]));
                ctx.request_repaint();
            }
        });
    }

    /// The assets the browser keeps; a browser reads no directory.
    fn kept_assets(
        &self,
        _directory: Option<&str>,
        _detailed: Option<&str>,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let kept = match settled(h3d_assets()).await {
                Ok(value) => js_sys::Array::from(&value)
                    .iter()
                    .filter_map(|pair| {
                        let pair = js_sys::Array::from(&pair);
                        Some(PickedFile {
                            name: pair.get(0).as_string()?,
                            bytes: js_sys::Uint8Array::new(&pair.get(1)).to_vec(),
                        })
                    })
                    .collect(),
                Err(why) => {
                    inbox.deliver(Delivery::AssetsNews(vec![Failure::AssetsUnreadable {
                        cause: why,
                    }]));
                    Vec::new()
                }
            };
            inbox.deliver(Delivery::Assets {
                kept,
                directory: Vec::new(),
                detailed: Vec::new(),
            });
            ctx.request_repaint();
        });
    }
}

/// The page's own script for what `web-sys` makes long-winded: `IndexedDB`'s requests turned into promises, and a
/// download. A project is kept in three object stores under its name: `bundles` (its whole bundle, written when its
/// files change), `models` (its `model.json`, written at each keeping) and `saved` (the time of the keeping, in
/// milliseconds since 1970, from the database's version 2: a project kept before has none), all in one transaction,
/// a new name chosen in it too (two tabs importing at once cannot take the same). Bytes are copied before anything
/// waits, while the view on the module's memory is still valid; a failure comes back as its message. Our assets the
/// user imports have a store of their own, `assets`, by their file's name (the database's version 3, its stores
/// created when missing, whatever version it held).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
const DB = 'home3d';
const STORES = ['bundles', 'models', 'saved'];
// The assets the user imported, by their file's name (journal/D-011): apart from the projects.
const ASSETS = 'assets';
function why(error) {
  return error && error.name ? `${error.name}: ${error.message}` : String(error);
}
function open() {
  return new Promise((resolve, reject) => {
    // Given up after a while: a connection that opens later is closed at once, never left open.
    let late = false;
    const timer = setTimeout(() => { late = true; reject('the browser storage does not answer'); }, 20000);
    const request = indexedDB.open(DB, 3);
    request.onupgradeneeded = () => {
      const db = request.result;
      for (const store of [...STORES, ASSETS]) {
        if (!db.objectStoreNames.contains(store)) db.createObjectStore(store);
      }
    };
    request.onsuccess = () => {
      const db = request.result;
      if (late) { db.close(); return; }
      clearTimeout(timer);
      // Another tab upgrading the database: this connection gives way.
      db.onversionchange = () => db.close();
      resolve(db);
    };
    request.onerror = () => { clearTimeout(timer); reject(why(request.error)); };
    // Another tab still holds the older version: wait for it to give way, within the timer.
    request.onblocked = () => {};
  });
}
async function run(stores, mode, act) {
  const db = await open();
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(stores, mode);
      let result, failed;
      const watch = (request) => {
        request.onerror = () => { failed = why(request.error); };
        return request;
      };
      const refuse = (message) => { failed = message; tx.abort(); };
      act(tx, watch, (value) => { result = value; }, refuse);
      tx.oncomplete = () => resolve(result);
      tx.onabort = () => reject(failed || why(tx.error) || 'aborted');
    });
  } finally {
    db.close();
  }
}
export function h3d_list() {
  return run(['models', 'saved'], 'readonly', (tx, watch, done) => {
    watch(tx.objectStore('models').getAllKeys()).onsuccess = (e) => {
      const names = e.target.result;
      const saved = tx.objectStore('saved');
      watch(saved.getAllKeys()).onsuccess = (k) => {
        watch(saved.getAll()).onsuccess = (v) => {
          const when = new Map(k.target.result.map((key, i) => [key, v.target.result[i]]));
          done(names.map((name) => {
            const ms = when.get(name);
            return typeof ms === 'number'
              ? [name, ms, -new Date(ms).getTimezoneOffset()]
              : [name];
          }));
        };
      };
    };
  });
}
export function h3d_keep(name, fresh, model, bundle) {
  const m = model.slice();
  const b = bundle.slice();
  return run(STORES, 'readwrite', (tx, watch, done) => {
    const put = (chosen) => {
      if (b.length > 0) watch(tx.objectStore('bundles').put(b, chosen));
      watch(tx.objectStore('models').put(m, chosen));
      watch(tx.objectStore('saved').put(Date.now(), chosen));
      done(chosen);
    };
    if (!fresh) { put(name); return; }
    watch(tx.objectStore('models').getAllKeys()).onsuccess = (e) => {
      const taken = new Set(e.target.result);
      let chosen = name;
      for (let n = 2; taken.has(chosen); n++) chosen = `${name} (${n})`;
      put(chosen);
    };
  });
}
export function h3d_keep_asset(name, bytes) {
  const b = bytes.slice();
  return run([ASSETS], 'readwrite', (tx, watch) => {
    watch(tx.objectStore(ASSETS).put(b, name));
  });
}
export function h3d_assets() {
  return run([ASSETS], 'readonly', (tx, watch, done) => {
    const store = tx.objectStore(ASSETS);
    watch(store.getAllKeys()).onsuccess = (k) => {
      watch(store.getAll()).onsuccess = (v) => done(k.target.result.map((key, i) => [key, v.target.result[i]]));
    };
  });
}
export function h3d_get(store, name) {
  return run([store], 'readonly', (tx, watch, done) => {
    watch(tx.objectStore(store).get(name)).onsuccess = (e) => done(e.target.result);
  });
}
export function h3d_forget(names) {
  return run(STORES, 'readwrite', (tx, watch) => {
    for (const name of names) {
      for (const store of STORES) watch(tx.objectStore(store).delete(name));
    }
  });
}
export function h3d_rename(from, to) {
  return run(STORES, 'readwrite', (tx, watch, done, refuse) => {
    const models = tx.objectStore('models');
    watch(models.count(to)).onsuccess = (taken) => {
      if (taken.target.result > 0) { refuse(`${to} is already taken`); return; }
      watch(models.count(from)).onsuccess = (kept) => {
        if (kept.target.result === 0) { refuse(`${from} is no longer kept`); return; }
        for (const name of STORES) {
          const store = tx.objectStore(name);
          watch(store.get(from)).onsuccess = (e) => {
            if (e.target.result !== undefined) watch(store.put(e.target.result, to));
            watch(store.delete(from));
          };
        }
        done(to);
      };
    };
  });
}
// The iPad's keyboard (9w): Safari shows it only when an input takes the focus within the touch itself, while egui
// focuses eframe's hidden input a frame after the touch ends. The app says each frame whether a finger presses a field;
// when that finger lifts from what egui counts a click (within 6 points and 0.8 s), the hidden input (the canvas's
// next sibling) is focused here, within the touch, before eframe's own `touchend`, which keeps it focused.
let h3d_field_pressed = false;
let h3d_touch_start = null;
function h3d_keyboard_listen() {
  document.addEventListener('touchstart', (event) => {
    const touch = event.changedTouches[0];
    h3d_touch_start = touch
      ? { id: touch.identifier, x: touch.clientX, y: touch.clientY, at: event.timeStamp }
      : null;
  }, { capture: true, passive: true });
  document.addEventListener('touchend', (event) => {
    const start = h3d_touch_start;
    const touch = start && Array.from(event.changedTouches).find((t) => t.identifier === start.id);
    if (!h3d_field_pressed || !touch) return;
    const moved = Math.hypot(touch.clientX - start.x, touch.clientY - start.y);
    if (moved > 6 || event.timeStamp - start.at >= 800) return;
    const input = document.getElementById('canvas')?.nextElementSibling;
    if (input && input.tagName === 'INPUT') input.focus({ preventScroll: true });
  }, { capture: true, passive: true });
}
let h3d_keyboard_listening = false;
export function h3d_text_field_pressed(on) {
  if (!h3d_keyboard_listening) {
    h3d_keyboard_listening = true;
    h3d_keyboard_listen();
  }
  h3d_field_pressed = on;
}
function h3d_ask_before_leaving(event) {
  event.preventDefault();
  event.returnValue = '';
  return '';
}
export function h3d_guard(on) {
  if (on) window.addEventListener('beforeunload', h3d_ask_before_leaving);
  else window.removeEventListener('beforeunload', h3d_ask_before_leaving);
}
export function h3d_download(name, bytes, type) {
  const url = URL.createObjectURL(new Blob([bytes], { type }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  document.body.appendChild(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}
"#)]
extern "C" {
    fn h3d_list() -> js_sys::Promise;
    fn h3d_keep(name: &str, fresh: bool, model: &[u8], bundle: &[u8]) -> js_sys::Promise;
    fn h3d_get(store: &str, name: &str) -> js_sys::Promise;
    fn h3d_keep_asset(name: &str, bytes: &[u8]) -> js_sys::Promise;
    fn h3d_assets() -> js_sys::Promise;
    fn h3d_forget(names: &js_sys::Array) -> js_sys::Promise;
    fn h3d_rename(from: &str, to: &str) -> js_sys::Promise;
    fn h3d_download(name: &str, bytes: &[u8], media_type: &str);
    fn h3d_guard(on: bool);
    fn h3d_text_field_pressed(on: bool);
}

/// The projects the browser keeps, in `IndexedDB`: the one storage Safari gives a page over plain HTTP (journal/D-002).
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Copy, Default)]
pub struct WebStore;

/// What a promise of the page's script gave, or a message for the user.
#[cfg(target_arch = "wasm32")]
async fn settled(promise: js_sys::Promise) -> Result<wasm_bindgen::JsValue, String> {
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|error| error.as_string().unwrap_or_else(|| format!("{error:?}")))
}

/// The projects kept, each `[name]`, or `[name, milliseconds, offset]` once dated.
#[cfg(target_arch = "wasm32")]
async fn entries() -> Result<Vec<KeptEntry>, String> {
    let list = js_sys::Array::from(&settled(h3d_list()).await?);
    Ok(list
        .iter()
        .filter_map(|entry| {
            let entry = js_sys::Array::from(&entry);
            let name = entry.get(0).as_string()?;
            let saved = entry
                .get(1)
                .as_f64()
                .zip(entry.get(2).as_f64())
                .map(|(ms, offset)| SavedAt::new(whole(ms), whole(offset).try_into().unwrap_or(0)));
            Some(KeptEntry { name, saved })
        })
        .collect())
}

/// A whole number the page's script gave as a float: milliseconds since 1970, or an offset in minutes.
#[cfg(target_arch = "wasm32")]
#[expect(
    clippy::cast_possible_truncation,
    reason = "whole numbers far inside i64: a date in milliseconds, an offset in minutes"
)]
fn whole(value: f64) -> i64 {
    value.round() as i64
}

/// The list of the projects kept, or why not, as a delivery.
#[cfg(target_arch = "wasm32")]
async fn listed() -> Delivery {
    match entries().await {
        Ok(entries) => Delivery::Listed(entries),
        Err(why) => Delivery::Unreadable(Failure::NotListed { cause: why }),
    }
}

/// The bytes kept in `store` under `name`.
#[cfg(target_arch = "wasm32")]
async fn get(store: &str, name: &str) -> Result<Vec<u8>, Failure> {
    let value = settled(h3d_get(store, name))
        .await
        .map_err(|cause| Failure::NotReadBack {
            name: name.to_owned(),
            cause,
        })?;
    if value.is_undefined() {
        return Err(Failure::NothingKept {
            name: name.to_owned(),
        });
    }
    Ok(js_sys::Uint8Array::new(&value).to_vec())
}

#[cfg(target_arch = "wasm32")]
impl Store for WebStore {
    fn list(&self, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            inbox.deliver(listed().await);
            ctx.request_repaint();
        });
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
        let (inbox, ctx, name) = (inbox.clone(), ctx.clone(), name.to_owned());
        let promise = h3d_keep(&name, new, &model, bundle.as_deref().unwrap_or_default());
        wasm_bindgen_futures::spawn_local(async move {
            inbox.deliver(match settled(promise).await {
                Ok(kept) => Delivery::Kept {
                    ticket,
                    name: kept.as_string().unwrap_or(name),
                },
                Err(cause) => Delivery::NotKept {
                    ticket,
                    why: Failure::NotKept { name, cause },
                },
            });
            ctx.request_repaint();
        });
    }

    fn forget(&self, names: &[String], inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        let list: js_sys::Array = names
            .iter()
            .map(|name| wasm_bindgen::JsValue::from_str(name))
            .collect();
        let promise = h3d_forget(&list);
        let count = names.len();
        let names = names.join(", ");
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(why) = settled(promise).await {
                inbox.deliver(Delivery::Unreadable(Failure::NotRemoved {
                    names,
                    count,
                    cause: why,
                }));
            }
            inbox.deliver(listed().await);
            ctx.request_repaint();
        });
    }

    fn rename(&self, ticket: u64, from: &str, to: &str, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx, from, to) = (inbox.clone(), ctx.clone(), from.to_owned(), to.to_owned());
        let promise = h3d_rename(&from, &to);
        wasm_bindgen_futures::spawn_local(async move {
            inbox.deliver(match settled(promise).await {
                Ok(_) => Delivery::Renamed { ticket, from, to },
                Err(cause) => Delivery::NotRenamed {
                    ticket,
                    why: Failure::NotRenamed {
                        name: from.clone(),
                        cause,
                    },
                    from,
                },
            });
            inbox.deliver(listed().await);
            ctx.request_repaint();
        });
    }

    fn fetch(&self, name: &str, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx, name) = (inbox.clone(), ctx.clone(), name.to_owned());
        wasm_bindgen_futures::spawn_local(async move {
            let read = async {
                let bundle = get("bundles", &name).await?;
                let model = get("models", &name).await?;
                Ok::<_, Failure>((bundle, model))
            };
            inbox.deliver(match read.await {
                Ok((bundle, model)) => Delivery::Fetched {
                    name,
                    bundle,
                    model,
                },
                Err(why) => Delivery::Unreadable(why),
            });
            ctx.request_repaint();
        });
    }
}

/// Copies `text` through a hidden text area and `execCommand("copy")`; whether the browser did.
#[cfg(target_arch = "wasm32")]
fn copy_by_command(window: &web_sys::Window, text: &str) -> bool {
    use wasm_bindgen::JsCast as _;
    let Some(document) = window.document() else {
        return false;
    };
    let Some(area) = document
        .create_element("textarea")
        .ok()
        .and_then(|element| element.dyn_into::<web_sys::HtmlTextAreaElement>().ok())
    else {
        return false;
    };
    area.set_value(text);
    let _ = area.set_attribute("readonly", "");
    let _ = area.set_attribute("style", "position:fixed;top:0;left:0;opacity:0");
    let Some(body) = document.body() else {
        return false;
    };
    if body.append_child(&area).is_err() {
        return false;
    }
    area.select();
    area.set_selection_range(0, u32::try_from(text.len()).unwrap_or(u32::MAX))
        .ok();
    let copied = document
        .dyn_ref::<web_sys::HtmlDocument>()
        .and_then(|html| html.exec_command("copy").ok())
        .unwrap_or(false);
    area.remove();
    copied
}

/// The platform this build runs on.
#[must_use]
pub fn current() -> Box<dyn Platform> {
    #[cfg(not(target_arch = "wasm32"))]
    let platform = Native;
    #[cfg(target_arch = "wasm32")]
    let platform = Web;
    Box::new(platform)
}

#[cfg(test)]
mod tests {
    /// A directory of assets as a user may fill one: a category, a hidden folder, sources, a link looping back.
    #[cfg(unix)]
    #[test]
    fn a_directory_of_assets_is_read_safely() {
        let root = std::env::temp_dir().join(format!("home3d-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["garden/trees", ".git", "garden/src/oak", "locked"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("garden/trees/oak.glb"), b"glTF").unwrap();
        std::fs::write(root.join("garden/trees/oak.png"), b"PNG").unwrap();
        std::fs::write(root.join("garden/trees/notes.txt"), b"no").unwrap();
        std::fs::write(root.join(".git/x.glb"), b"glTF").unwrap();
        std::fs::write(root.join("garden/src/oak/oak.glb"), b"glTF").unwrap();
        std::os::unix::fs::symlink(&root, root.join("garden/trees/loop")).unwrap();
        let mut found = Vec::new();
        let errors = super::files_below(&root, &root, 0, &mut found);
        found.sort();
        let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(paths, ["garden/trees/oak.glb", "garden/trees/oak.png"]);
        assert!(errors.is_empty(), "{errors:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    use super::SavedAt;

    #[test]
    fn a_saved_time_reads_in_the_viewer_s_time_zone() {
        assert_eq!(SavedAt::new(0, 0).local(), "1970-01-01 00:00");
        // 2026-12-09 13:45 UTC, in Paris's winter.
        assert_eq!(
            SavedAt::new(1_796_823_900_000, 60).local(),
            "2026-12-09 14:45"
        );
        // West of UTC, across midnight and a year: 2026-01-01 00:30 UTC in New York.
        assert_eq!(
            SavedAt::new(1_767_227_400_000, -300).local(),
            "2025-12-31 19:30"
        );
        // A leap day, and seconds that do not round the minute up: 2024-02-29 12:00:59 UTC.
        assert_eq!(
            SavedAt::new(1_709_208_059_000, 0).local(),
            "2024-02-29 12:00"
        );
        // Before 1970.
        assert_eq!(SavedAt::new(-86_400_000, 0).local(), "1969-12-31 00:00");
    }
}
