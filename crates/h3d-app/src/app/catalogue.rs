//! The catalogue (lot 5f, journal/D-011): our assets, by category, with their pictures and a search;
//! one chosen, a tap in the plan places it as it says it goes (on the floor, on a wall's face at its height, under the
//! ceiling, on the site); Replace with… puts another in an object's place. Assets imported from the disk join the
//! embedded ones for the session; a project carries a copy of those it uses that the app does not embed.

use crate::app::typing::TypedFields as _;
use std::collections::HashMap;

use eframe::egui;
use glam::{DVec2, DVec3};
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::library::{Asset, AssetKind, Library, Placement};
use h3d_core::model::{AssetRef, Object};
use h3d_core::units::Angle;
use h3d_l10n::t;

use super::App;
use crate::platform::PickedFile;

/// The catalogue's state: open or not, what is searched, the asset chosen to place, the object to replace.
#[derive(Debug, Default)]
pub(super) struct Catalogue {
    /// Whether its window is open.
    pub(super) open: bool,
    /// The text searched.
    search: String,
    /// The asset a tap places, by name.
    pub(super) chosen: Option<String>,
    /// The object Replace with… acts on, while the catalogue is open for it.
    replacing: Option<Id>,
    /// Whether Replace with… takes the asset's box rather than keeping the object's: off, so that one of ours takes
    /// the exact place of one of LH3D's, unless the user unticks Keep its size for this replacement.
    resize: bool,
    /// The assets' pictures, made textures once.
    pictures: Pictures,
}

/// The assets' pictures as textures, by name.
#[derive(Default)]
struct Pictures(HashMap<String, Option<egui::TextureHandle>>);

impl std::fmt::Debug for Pictures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pictures({} textures)", self.0.len())
    }
}

/// The library the views and the catalogue use, in the order of precedence (journal/D-011): the
/// copies the project open carries, what it was made with; then the embedded assets; then those imported this
/// session.
pub(super) fn assembled(
    imported: &Library,
    detailed: &Library,
    bundle: Option<&h3d_core::Bundle>,
) -> Library {
    let mut library = bundle.map_or_else(Library::default, |bundle| {
        let copies = bundle
            .files
            .iter()
            .filter(|(path, _)| path.starts_with(COPIES))
            .map(|(path, bytes)| (path.clone(), bytes.clone()));
        Library::read(copies).0
    });
    library.merge(crate::library::embedded());
    library.merge(imported);
    // Natively, the detailed exports drawn in the stead of the low ones of their names (R1).
    library.set_detailed(detailed.clone());
    library
}

/// Where a bundle keeps its copies of our assets.
const COPIES: &str = "library/";

/// Whether a file named `name` is one the catalogue imports: an export (`.glb`) or a tree of them (`.zip`).
pub(super) fn is_asset(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("glb") || extension.eq_ignore_ascii_case("zip")
        })
}

/// The assets `file` holds, an export or a zip of a tree of them, with the files left out and why; why it does not
/// read at all.
fn read(file: &PickedFile) -> Result<(Library, Vec<h3d_core::library::LibraryIssue>), String> {
    let zipped = std::path::Path::new(&file.name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
    if zipped {
        Library::read_zip(&file.bytes).map_err(|error| error.to_string())
    } else {
        Ok(Library::read([(file.name.clone(), file.bytes.clone())]))
    }
}

/// An asset's category as the catalogue shows it: its folders, or Imported for an export picked alone.
fn category(asset: &Asset) -> String {
    if asset.category.is_empty() {
        t!("catalogue-imported")
    } else {
        asset.category.join(" / ")
    }
}

impl App {
    /// Builds the library again when the project open changed or an import arrived.
    pub(super) fn keep_library(&mut self) {
        let at = (self.opened.is_some(), self.opened_at);
        if self.library_for != Some(at) {
            self.library = assembled(
                &self.imported,
                &self.detailed,
                self.opened.as_ref().map(|o| &o.bundle),
            );
            self.library_for = Some(at);
            self.library_version += 1;
            // The scene built with it is new to the renderer, which uploads by generation.
            self.generation += 1;
            // A name's picture may differ in the library assembled now.
            self.catalogue.pictures = Pictures::default();
        }
    }

    /// The assets kept from earlier sessions and those of the settings' directory, imported for this session; the
    /// news says only what was left out.
    pub(super) fn assets_kept(
        &mut self,
        kept: &[PickedFile],
        directory: Vec<(String, Vec<u8>)>,
        detailed: Vec<(String, Vec<u8>)>,
    ) {
        let mut news = Vec::new();
        for file in kept {
            match read(file) {
                Ok((assets, issues)) => {
                    self.imported.merge(&assets);
                    news.extend(issues.iter().map(|issue| {
                        t!(
                            "file-why",
                            file = file.name.as_str(),
                            why = crate::said::library_issue(issue)
                        )
                    }));
                }
                Err(why) => news.push(t!(
                    "failure-read",
                    file = file.name.as_str(),
                    cause = why.as_str()
                )),
            }
        }
        if !directory.is_empty() {
            let (assets, issues) = Library::read(directory);
            self.imported.merge(&assets);
            news.extend(issues.iter().map(|issue| {
                t!(
                    "catalogue-directory-issue",
                    issue = crate::said::library_issue(issue)
                )
            }));
        }
        if !detailed.is_empty() {
            let (assets, issues) = Library::read(detailed);
            self.detailed = assets;
            news.extend(issues.iter().map(|issue| {
                t!(
                    "catalogue-detailed-issue",
                    issue = crate::said::library_issue(issue)
                )
            }));
        }
        self.library_for = None;
        if !news.is_empty() {
            self.saving.notice = Some(news.join(&t!("list-separator")));
        }
    }

    /// Imports `file`, an export or a zip of a tree of them, for this session and, where the platform keeps them, the
    /// next ones; the news says how many and what was left out.
    pub(super) fn import_assets(&mut self, file: &PickedFile, ctx: &egui::Context) {
        let (imported, issues) = match read(file) {
            Ok(read) => read,
            Err(why) => {
                self.error = Some(t!(
                    "failure-read",
                    file = file.name.as_str(),
                    cause = why.as_str()
                ));
                return;
            }
        };
        // What this file's assets lose to: the embedded ones, and those imported before.
        let mut before = crate::library::embedded().clone();
        before.merge(&self.imported);
        let hidden = before.clone().merge(&imported);
        self.imported.merge(&imported);
        self.library_for = None;
        if !imported.is_empty() {
            self.platform.keep_asset(file, &self.inbox, ctx);
        }
        let taken = imported.len() - hidden.len();
        let mut news = t!(
            "catalogue-assets-imported",
            file = file.name.as_str(),
            count = taken
        );
        if !hidden.is_empty() {
            news.push_str(&t!(
                "catalogue-assets-hidden",
                names = hidden.join(&t!("list-comma"))
            ));
        }
        for issue in &issues {
            news.push_str(&t!("list-separator"));
            news.push_str(&crate::said::library_issue(issue));
        }
        self.saving.notice = Some(news);
    }

    /// Asks the platform for the assets kept and those of the settings' directory: at start, and when the directory
    /// changes. What was imported before is read again: the platform delivers it all.
    pub(super) fn read_assets(&mut self, ctx: &egui::Context) {
        self.imported = Library::default();
        self.detailed = Library::default();
        self.asset_directory_read.clone_from(&self.asset_directory);
        self.detailed_directory_read
            .clone_from(&self.detailed_directory);
        let named = |path: &str| Some(path.trim().to_owned()).filter(|path| !path.is_empty());
        let (directory, detailed) = (
            named(&self.asset_directory),
            named(&self.detailed_directory),
        );
        self.platform
            .kept_assets(directory.as_deref(), detailed.as_deref(), &self.inbox, ctx);
    }

    /// The settings' directories of assets, natively: a library's, and the detailed assets'; paths typed, read again
    /// when the settings close or on demand.
    pub(super) fn asset_directory_ui(&mut self, ui: &mut egui::Ui) -> bool {
        if !self.platform.capabilities().file_system {
            return false;
        }
        let mut read = false;
        ui.horizontal(|ui| {
            let label = ui.label(t!("settings-assets-directory"));
            let field = ui
                .add_typed(
                    egui::TextEdit::singleline(&mut self.asset_directory)
                        .hint_text(t!("settings-assets-directory-hint")),
                )
                .labelled_by(label.id);
            read |= field.lost_focus() && self.asset_directory != self.asset_directory_read;
        });
        ui.horizontal(|ui| {
            let label = ui.label(t!("settings-detailed-directory"));
            let field = ui
                .add_typed(
                    egui::TextEdit::singleline(&mut self.detailed_directory)
                        .hint_text(t!("settings-detailed-directory-hint")),
                )
                .labelled_by(label.id);
            read |= field.lost_focus() && self.detailed_directory != self.detailed_directory_read;
        });
        read |= ui.button(t!("settings-read-again")).clicked();
        read
    }

    /// The catalogue's window: a search, the assets by category, each with its picture; a tap chooses one to place,
    /// or, for Replace with…, puts it in the object's place.
    pub(super) fn catalogue_window(&mut self, ctx: &egui::Context) {
        // Replace with… acts on the object selected when it was asked: another selection forgets it.
        if self.catalogue.replacing.is_some() && self.catalogue.replacing != self.selected {
            self.catalogue.replacing = None;
            self.catalogue.open = false;
        }
        let mut open = self.catalogue.open;
        let mut picked = None;
        // Most of the screen's height: a catalogue of dozens of assets, scrolled by a finger on the iPad.
        let tall = (ctx.content_rect().height() * 0.75).max(200.0);
        egui::Window::new(t!("catalogue-window"))
            .id(egui::Id::unique("catalogue"))
            .open(&mut open)
            .default_width(300.0)
            .default_height(tall)
            .vscroll(true)
            .show(ctx, |ui| {
                if self.catalogue.replacing.is_some() {
                    let mut keep = !self.catalogue.resize;
                    ui.checkbox(&mut keep, t!("catalogue-keep-size"));
                    self.catalogue.resize = !keep;
                }
                ui.horizontal(|ui| {
                    let label = ui.label(t!("catalogue-search"));
                    ui.add_typed(
                        egui::TextEdit::singleline(&mut self.catalogue.search)
                            .hint_text(t!("catalogue-search-hint")),
                    )
                    .labelled_by(label.id);
                });
                let mut groups: std::collections::BTreeMap<String, Vec<&Asset>> =
                    std::collections::BTreeMap::new();
                // Kits are no one's to place: doors and windows are built from them.
                for asset in self.library.search(&self.catalogue.search) {
                    if asset.metadata.kind != AssetKind::Kit {
                        groups.entry(category(asset)).or_default().push(asset);
                    }
                }
                if groups.is_empty() {
                    ui.label(t!("catalogue-nothing-found"));
                }
                for (group, assets) in groups {
                    egui::CollapsingHeader::new(group)
                        .default_open(true)
                        .show(ui, |ui| {
                            for asset in assets {
                                ui.horizontal(|ui| {
                                    if let Some(texture) = picture(
                                        &mut self.catalogue.pictures,
                                        ctx,
                                        &self.library,
                                        asset,
                                    ) {
                                        ui.add(
                                            egui::Image::new(&texture)
                                                .fit_to_exact_size(egui::vec2(48.0, 48.0)),
                                        );
                                    }
                                    if ui.button(&asset.metadata.label).clicked() {
                                        picked = Some(asset.name.clone());
                                    }
                                });
                            }
                        });
                }
            });
        if let Some(name) = picked {
            open = false;
            if let Some(id) = self.catalogue.replacing.take() {
                self.replace_object(id, &name, ctx);
            } else {
                self.catalogue.chosen = Some(name);
                self.editing.choose(super::editing::Tool::Object);
            }
        }
        if !open {
            self.catalogue.replacing = None;
        }
        self.catalogue.open = open;
    }

    /// Opens the catalogue to choose what replaces the object `id`.
    pub(super) fn replace_with(&mut self, id: Id) {
        self.catalogue.replacing = Some(id);
        // Each replacement keeps the size unless told otherwise.
        self.catalogue.resize = false;
        self.catalogue.open = true;
    }

    /// A tap at `point` with the Object tool: the chosen asset placed there as it says it goes, then selected; where
    /// it cannot go, a message says why. `met`, the height from the site's ground where a tap in the 3D view met the
    /// model: an asset laid on slopes goes onto the roof met there, else the highest over `point`.
    pub(super) fn place_object(
        &mut self,
        point: DVec2,
        reach: f64,
        met: Option<f64>,
        ctx: &egui::Context,
    ) {
        let Some(name) = self.catalogue.chosen.clone() else {
            self.catalogue.open = true;
            return;
        };
        let Some(asset) = self.library.get(&name).cloned() else {
            self.error = Some(t!("catalogue-gone", name = name.as_str()));
            return;
        };
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(mut level) = LevelRef::at(project, opened.level) else {
            return;
        };
        let size = asset.size().unwrap_or(DVec3::splat(0.5));
        let storey = opened
            .level
            .checked_sub(1)
            .and_then(|storey| project.storeys.get(storey));
        let (position, rotation) = match asset.metadata.placement {
            Placement::Floor | Placement::Slope => (point.extend(0.0), Angle::ZERO),
            // On the site's ground, whatever the storey shown: a tree never floats at a storey's height.
            Placement::Site => {
                level = LevelRef::Site;
                (point.extend(0.0), Angle::ZERO)
            }
            Placement::Ceiling => {
                let Some(storey) = storey else {
                    self.error = Some(t!(
                        "catalogue-ceiling",
                        object = asset.metadata.label.as_str()
                    ));
                    return;
                };
                (
                    point.extend(storey.height.in_metres() - size.z),
                    Angle::ZERO,
                )
            }
            Placement::Wall { height } => {
                let Some((wall, along)) = super::openings::wall_under(opened.shown(), point, reach)
                else {
                    self.error = Some(t!(
                        "catalogue-on-a-wall",
                        object = asset.metadata.label.as_str()
                    ));
                    return;
                };
                // The face on the tapped side; the object's back against it, its front (its own -y) facing out.
                let across = wall.direction().perp();
                let facing = if (point - wall.start).dot(across) >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let out = across * facing;
                let on_axis = wall.start + wall.direction() * along;
                let centre = on_axis + out * (wall.thickness.in_metres() / 2.0 + size.y / 2.0);
                (
                    centre.extend(height.in_metres()),
                    Angle::radians(out.x.atan2(-out.y)),
                )
            }
        };
        let object = Object {
            id: project.fresh_id(),
            name: asset.metadata.label.clone(),
            asset: Some(AssetRef::Library(name.clone())),
            position,
            rotation,
            size,
            tilt: h3d_core::units::Angle::ZERO,
        };
        // Over a roof's slope, laid on it, of the roof's level (lot 9t, a solar panel); elsewhere on the floor.
        let roofs = met.map_or(super::objects::Roofs::Above, super::objects::Roofs::Met);
        let (level, object) = match asset.metadata.placement {
            Placement::Slope => self
                .laid_on(level, &object, point, roofs)
                .unwrap_or((level, object)),
            _ => (level, object),
        };
        // A panel laid on a roof of another level is said so; a tree or the car going to the site is the rule
        // (journal/D-009, R14), not news.
        let elsewhere = (asset.metadata.placement == Placement::Slope)
            .then(|| self.laid_elsewhere(level, &asset.metadata.label))
            .flatten();
        self.carry(&asset);
        // Said once put: the storey shown no longer draws it.
        if self.put_object(level, object, ctx) && elsewhere.is_some() {
            self.saving.notice = elsewhere;
        }
    }

    /// The object `id` given the asset `name` in its place and turn, its box kept, or the asset's when Keep its size is
    /// unticked.
    fn replace_object(&mut self, id: Id, name: &str, ctx: &egui::Context) {
        let Some(asset) = self.library.get(name).cloned() else {
            return;
        };
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let (Some(level), Some(object)) = (
            LevelRef::holding(project, id),
            project
                .levels()
                .find_map(|level| level.objects.iter().find(|object| object.id == id))
                .cloned(),
        ) else {
            return;
        };
        // A name the old asset gave it follows the new one; one the user gave stays.
        let named_by_its_asset = match &object.asset {
            Some(AssetRef::Library(old)) => self
                .library
                .get(old)
                .is_some_and(|old| old.metadata.label == object.name),
            _ => false,
        };
        let replaced = Object {
            name: if named_by_its_asset {
                asset.metadata.label.clone()
            } else {
                object.name.clone()
            },
            asset: Some(AssetRef::Library(name.to_owned())),
            size: if self.catalogue.resize {
                asset.size().unwrap_or(object.size)
            } else {
                object.size
            },
            // Upright unless the new asset is laid on slopes, which lays it where it stands (lot 9t).
            tilt: h3d_core::units::Angle::ZERO,
            ..object
        };
        let replaced = if asset.metadata.placement == Placement::Slope {
            let at = replaced.position.truncate();
            self.laid_on(level, &replaced, at, super::objects::Roofs::Own)
                .map_or(replaced, |(_, laid)| laid)
        } else {
            replaced
        };
        self.carry(&asset);
        self.put_object(level, replaced, ctx);
    }

    /// The project's copy of `asset` when the app does not embed it, so that the project opens anywhere with it; the
    /// app's doing, outside the edit (journal/D-011).
    fn carry(&mut self, asset: &Asset) {
        if crate::library::embedded().get(&asset.name).is_some() {
            return;
        }
        if let Some(opened) = &mut self.opened {
            let files = &mut opened.bundle.files;
            files
                .entry(format!("{COPIES}{}.glb", asset.name))
                .or_insert_with(|| asset.export.clone());
            // Its picture too, for the catalogue where the project opens.
            if let Some(picture) = &asset.picture {
                files
                    .entry(format!("{COPIES}{}.png", asset.name))
                    .or_insert_with(|| picture.clone());
            }
        }
    }

    /// Puts `object` in `level` as one edit, then selects it; or says why the edit was refused. Whether it was put.
    fn put_object(&mut self, level: LevelRef, object: Object, ctx: &egui::Context) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        let id = object.id;
        match opened.apply(&Edit::Put {
            level,
            element: Element::Object(object),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(id));
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }
}

/// The encoded picture the catalogue shows for `asset`: its detailed export's natively, where `library` has one
/// (lot 5n), else its own.
fn picture_bytes<'a>(library: &'a Library, asset: &'a Asset) -> Option<&'a [u8]> {
    library.picture(&asset.name).or(asset.picture.as_deref())
}

/// The picture of `asset` as a texture, its detailed export's natively where `library` has one (lot 5n), made once and
/// kept in `pictures`; `None` without one, or one that does not decode.
fn picture(
    Pictures(pictures): &mut Pictures,
    ctx: &egui::Context,
    library: &Library,
    asset: &Asset,
) -> Option<egui::TextureHandle> {
    if let Some(texture) = pictures.get(&asset.name) {
        return texture.clone();
    }
    // A picture that does not decode is tried once.
    pictures.insert(asset.name.clone(), None);
    let image = image::load_from_memory(picture_bytes(library, asset)?)
        .ok()?
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let texture = ctx.load_texture(
        format!("catalogue {}", asset.name),
        egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    pictures.insert(asset.name.clone(), Some(texture.clone()));
    Some(texture)
}

#[cfg(test)]
mod tests {
    use h3d_core::library::Library;

    #[test]
    fn the_catalogue_shows_a_detailed_asset_s_picture() {
        // Natively, the detailed export's picture in the low one's stead (lot 5n); the low one's where it has none.
        let export = crate::library::embedded()
            .get("broadleaf-tree")
            .expect("an embedded tree")
            .export
            .clone();
        let library = |picture: &[u8]| {
            Library::read([
                ("garden/tree.glb".to_owned(), export.clone()),
                ("garden/tree.png".to_owned(), picture.to_vec()),
            ])
            .0
        };
        let mut low = library(b"low");
        let asset = low.get("tree").expect("the tree").clone();
        assert_eq!(super::picture_bytes(&low, &asset), Some(&b"low"[..]));
        low.set_detailed(library(b"detailed"));
        assert_eq!(super::picture_bytes(&low, &asset), Some(&b"detailed"[..]));
    }
}
