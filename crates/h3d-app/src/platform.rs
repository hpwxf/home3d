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
pub struct Capabilities {
    /// Projects open and save as files where the user chooses, rather than in the browser's private storage.
    pub file_system: bool,
    /// External programs can be launched (Blender, for renders and assets).
    pub external_tools: bool,
    /// The app can open several windows (the plan on one screen, the 3D view on another).
    pub multiple_windows: bool,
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

/// What the platform hands the app, now or at a later frame: the browser does everything asynchronously.
#[derive(Debug, Clone)]
pub enum Delivery {
    /// A file chosen, its name, being read: a browser reads it after the frame that chose it.
    Reading(String),
    /// A file picked or dropped, to open, and where it lies when Save may write it there again.
    File(PickedFile, Option<Place>),
    /// A file chosen that could not be read: a message for the user.
    Unreadable(String),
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
    /// A project the platform's [`Store`] could not keep: the ticket of the request, and why, for the user.
    NotKept {
        /// What the request said of itself: the project open when it was made.
        ticket: u64,
        /// Why, for the user.
        why: String,
    },
    /// A project that could not be written: a message for the user.
    NotSaved(String),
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
        /// Why, for the user.
        why: String,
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
}

/// Where the platform's deliveries arrive. On the web the file picker and the browser's storage answer after the
/// frame that asked, so the app reads its inbox at each frame.
#[derive(Debug, Clone, Default)]
pub struct Inbox(Arc<Mutex<Vec<Delivery>>>);

impl Inbox {
    /// Delivers a file to open.
    pub fn push(&self, file: PickedFile) {
        self.deliver(Delivery::File(file, None));
    }

    /// Reports that the file `name` was chosen but could not be read, and `why`, for the user.
    pub fn refuse(&self, name: &str, why: &str) {
        self.deliver(Delivery::Unreadable(format!(
            "{name}: cannot be read: {why}"
        )));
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
/// A message for the user: either does not read.
pub fn fetched(name: &str, bundle: &[u8], model: &[u8]) -> Result<h3d_core::Bundle, String> {
    let files = h3d_core::Bundle::read(bundle)
        .map_err(|error| format!("{name}: its files cannot be read: {error}"))?
        .files;
    h3d_core::Bundle::from_parts(model, files)
        .map_err(|error| format!("{name}: its model cannot be read: {error}"))
}

/// The platform the app runs on.
pub trait Platform: Debug {
    /// A short name for the diagnostics: `native` or `web`.
    fn name(&self) -> &'static str;

    /// What the platform can do beyond the shared minimum.
    fn capabilities(&self) -> Capabilities;

    /// Asks the user for a project file (journal/D-007, R3). It arrives in `inbox`, now or later, or why it could not
    /// be read, and `ctx` is asked to repaint when it does; nothing arrives when the user cancels.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context);

    /// Reads a file dropped on the app into `inbox`, now on the desktop, later in a browser, which reads files
    /// only asynchronously; `ctx` is asked to repaint when it arrives.
    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context);

    /// Puts `text` on the system clipboard, as egui does where it can.
    fn copy_text(&self, text: &str, ctx: &egui::Context) {
        ctx.copy_text(text.to_owned());
    }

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

    /// The projects the platform keeps itself, where it does (a browser's storage); `None` where projects are files
    /// the user handles (the desktop).
    fn store(&self) -> Option<&dyn Store> {
        None
    }

    /// Whether the page asks before it is closed or reloaded, `on` while changes would be lost: a browser tells the
    /// app nothing of a tab closed, so the page asks itself. Nothing elsewhere: the desktop's window asks the app.
    fn guard_unload(&self, _on: bool) {}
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

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            file_system: true,
            external_tools: true,
            multiple_windows: true,
        }
    }

    /// The system's dialog, which holds the frame while it is open.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Projects", &[h3d_core::bundle::EXTENSION, "lhzd"])
            .add_filter("Assets", &["glb", "zip"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => inbox.deliver(Delivery::File(
                PickedFile {
                    name: file_name(&path),
                    bytes,
                },
                saved_here(&path),
            )),
            Err(error) => inbox.refuse(&file_name(&path), &error.to_string()),
        }
        ctx.request_repaint();
    }

    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
        read_dropped_now(&file, inbox, ctx);
    }

    /// To `place` without asking, else through the system's dialog, which holds the frame while it is open.
    fn save_file(
        &self,
        name: &str,
        bytes: Vec<u8>,
        place: Option<&Place>,
        inbox: &Inbox,
        ctx: &egui::Context,
    ) {
        let path = if let Some(Place(path)) = place {
            path.clone()
        } else {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("home3d project", &[h3d_core::bundle::EXTENSION])
                .set_file_name(name)
                .save_file()
            else {
                return;
            };
            with_extension(path)
        };
        inbox.deliver(match write_whole(&path, &bytes) {
            Ok(()) => Delivery::Saved {
                name: file_name(&path),
                place: Some(Place::path(&path)),
            },
            Err(error) => {
                Delivery::NotSaved(format!("{}: cannot be written: {error}", path.display()))
            }
        });
        ctx.request_repaint();
    }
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
        h3d_download(name, &bytes);
        inbox.deliver(Delivery::Saved {
            name: name.to_owned(),
            place: None,
        });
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
}

/// The page's own script for what `web-sys` makes long-winded: `IndexedDB`'s requests turned into promises, and a
/// download. A project is kept in three object stores under its name: `bundles` (its whole bundle, written when its
/// files change), `models` (its `model.json`, written at each keeping) and `saved` (the time of the keeping, in
/// milliseconds since 1970, from the database's version 2: a project kept before has none), all in one transaction,
/// a new name chosen in it too (two tabs importing at once cannot take the same). Bytes are copied before anything
/// waits, while the view on the module's memory is still valid; a failure comes back as its message.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
const DB = 'home3d';
const STORES = ['bundles', 'models', 'saved'];
function why(error) {
  return error && error.name ? `${error.name}: ${error.message}` : String(error);
}
function open() {
  return new Promise((resolve, reject) => {
    // Given up after a while: a connection that opens later is closed at once, never left open.
    let late = false;
    const timer = setTimeout(() => { late = true; reject('the browser storage does not answer'); }, 20000);
    const request = indexedDB.open(DB, 2);
    request.onupgradeneeded = () => {
      const db = request.result;
      for (const store of STORES) {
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
function h3d_ask_before_leaving(event) {
  event.preventDefault();
  event.returnValue = '';
  return '';
}
export function h3d_guard(on) {
  if (on) window.addEventListener('beforeunload', h3d_ask_before_leaving);
  else window.removeEventListener('beforeunload', h3d_ask_before_leaving);
}
export function h3d_download(name, bytes) {
  const url = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }));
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
    fn h3d_forget(names: &js_sys::Array) -> js_sys::Promise;
    fn h3d_rename(from: &str, to: &str) -> js_sys::Promise;
    fn h3d_download(name: &str, bytes: &[u8]);
    fn h3d_guard(on: bool);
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
        Err(why) => Delivery::Unreadable(format!("the projects kept cannot be listed: {why}")),
    }
}

/// The bytes kept in `store` under `name`.
#[cfg(target_arch = "wasm32")]
async fn get(store: &str, name: &str) -> Result<Vec<u8>, String> {
    let value = settled(h3d_get(store, name)).await?;
    if value.is_undefined() {
        return Err(format!("nothing kept in {store}"));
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
                Err(why) => Delivery::NotKept {
                    ticket,
                    why: format!("{name}: not kept in this browser: {why}"),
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
        let names = names.join(", ");
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(why) = settled(promise).await {
                inbox.deliver(Delivery::Unreadable(format!("{names}: not removed: {why}")));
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
                Err(why) => Delivery::NotRenamed {
                    ticket,
                    why: format!("{from}: not renamed: {why}"),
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
                Ok::<_, String>((bundle, model))
            };
            inbox.deliver(match read.await {
                Ok((bundle, model)) => Delivery::Fetched {
                    name,
                    bundle,
                    model,
                },
                Err(why) => Delivery::Unreadable(format!("{name}: cannot be read back: {why}")),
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
