//! The project bundle, `.h3d` (journal/D-003): a zip holding `model.json` (the model, versioned, readable),
//! `images/` (underlays, photos), `meshes/` (glTF binary), `textures/` (materials' pictures) and `library/` (copies of
//! our assets the project uses and the app does not embed, journal/D-011).
//!
//! It works on bytes, not files, so the browser build reads and writes it too (journal/D-002). The same project
//! always gives the same bytes: entries are sorted, dated and permissioned identically, and the JSON is
//! pretty-printed, so a bundle diffs and tests well.

use std::collections::BTreeMap;
use std::io::{Cursor, Read as _, Write as _};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::model::{AssetRef, Project, RoofSideKind};

/// The model's schema version; a reader refuses a newer one rather than misread it. 2: materials, roof faces with
/// theirs. 3: materials' textures and levels' panels, which an older reader would drop without a word (journal/D-005,
/// R6, R7). 4: the outline a resized door's or window's mesh was made for (journal/D-005, R10). 5: the
/// elements marked hidden (journal/D-005, R11). 6: the hanging a door's or window's mesh shows (journal/D-005,
/// R13); a bundle may carry copies of our assets (`library/`), which an older reader would refuse as an
/// unexpected file rather than as a newer schema. 7: stairs and free texts, a roof side's materials and panels, a
/// sectional leaf, a room's floor offset (journal/D-005, R15), which an older reader would drop. 8: an object's tilt
/// (journal/D-005, R20), which an older reader would drop, standing a panel laid on a slope upright. 9: the project's
/// layers and each element's (journal/D-013), which an older reader would drop, every element then shown. 10: a
/// wall's apex (journal/D-005, R24), which an older reader would drop, a gable's wall then cutting through its
/// roof. 11: a window with no leaf, fixed glazing (journal/D-005, R26), which an older reader would draw
/// hinged and refuse as an issue. 12: a wall rising to a roof (journal/D-005, R-new-bound), which an older reader would drop,
/// the wall then at its stored top. 13: a roof side's segments over its first, and LH3D's hole a kind of its own
/// (journal/D-005, R-new-segments), which an older reader would drop and refuse; a hole an older bundle keeps as LH3D's
/// code is read as that kind.
pub const SCHEMA_VERSION: u32 = 13;

/// The oldest schema read: from it, every later version reads the user's bundles, a change of schema adding fields
/// with defaults or migrating the one before (journal/D-003, R2). Older ones came before the user saved any
/// work, and are refused.
pub const KEPT_SINCE: u32 = 3;

/// The bundle's file extension.
pub const EXTENSION: &str = "h3d";

const MODEL: &str = "model.json";
const FORMAT: &str = "home3d";
/// The only directories a bundle may hold files in.
const DIRECTORIES: [&str; 4] = ["images/", "library/", "meshes/", "textures/"];

/// A project and the files it refers to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bundle {
    /// The model.
    pub project: Project,
    /// The other files, by their path in the bundle (`images/…`, `library/…`, `meshes/…`, `textures/…`).
    pub files: BTreeMap<String, Vec<u8>>,
}

/// What `model.json` holds: the model under a header that says what it is.
#[derive(Serialize, Deserialize)]
struct Document {
    format: String,
    version: u32,
    project: Project,
}

/// Why a bundle cannot be written or read. The cause, when there is one, is the error's `source()`.
#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    /// The zip container itself.
    #[error("not a readable zip")]
    Zip(#[from] zip::result::ZipError),
    /// Reading or writing an entry.
    #[error("cannot read or write an entry")]
    Io(#[from] std::io::Error),
    /// `model.json` is not a home3d model.
    #[error("{MODEL} is not a home3d model")]
    Model(#[source] serde_json::Error),
    /// The file is some other zip.
    #[error("this zip is not a home3d project")]
    NotAProject,
    /// Written by a newer home3d.
    #[error("written by a newer home3d (schema {0}, this one reads up to {SCHEMA_VERSION})")]
    NewerVersion(u32),
    /// Written by a home3d older than the bundles kept (journal/D-003, R2).
    #[error(
        "written by an older home3d (schema {0}, this one reads from {KEPT_SINCE}): import its LH3D project again"
    )]
    OlderVersion(u32),
    /// A file sits outside `images/`, `library/`, `meshes/` and `textures/`, or its path is not plain.
    #[error("unexpected file in the bundle: {0}")]
    BadPath(String),
    /// The model refers to a file the bundle does not hold.
    #[error("the model refers to {0}, which the bundle does not hold")]
    MissingFile(String),
}

impl Bundle {
    /// The bundle as zip bytes, every file it holds: what a browser keeps, an undo there naming again a mesh an edit
    /// dropped (journal/D-002, D-011).
    ///
    /// # Errors
    /// A file outside `images/`, `library/`, `meshes/` and `textures/`, or a file the model refers to and the bundle
    /// lacks.
    pub fn write(&self) -> Result<Vec<u8>, BundleError> {
        self.zipped(|_| true)
    }

    /// The bundle as zip bytes for a file the user saves or exports: a mesh (`meshes/`), a copy of one of our assets
    /// (`library/`) or a picture (`images/`, an underlay's import undone, lot 9j) that no element names is left out,
    /// one an undo might have wanted while the project was open (journal/D-011, journal/D-009).
    ///
    /// # Errors
    /// As [`Bundle::write`].
    pub fn write_pruned(&self) -> Result<Vec<u8>, BundleError> {
        let named: std::collections::BTreeSet<&str> =
            referenced_files(&self.project).into_iter().collect();
        let copies: std::collections::BTreeSet<String> = self
            .project
            .levels()
            .flat_map(library_names)
            .flat_map(|name| [format!("library/{name}.glb"), format!("library/{name}.png")])
            .collect();
        self.zipped(|path| {
            !(path.starts_with("meshes/")
                || path.starts_with("library/")
                || path.starts_with("images/"))
                || named.contains(path)
                || copies.contains(path)
        })
    }

    /// The bundle as zip bytes, its files those `kept` keeps.
    fn zipped(&self, kept: impl Fn(&str) -> bool) -> Result<Vec<u8>, BundleError> {
        self.check_files()?;
        let json = self.model_json()?;

        let fixed = SimpleFileOptions::default()
            .last_modified_time(DateTime::default())
            .unix_permissions(0o644);
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(MODEL, fixed.compression_method(CompressionMethod::Deflated))?;
        zip.write_all(&json)?;
        // Images and meshes are compressed already: stored as they are.
        for (path, bytes) in self.files.iter().filter(|(path, _)| kept(path)) {
            zip.start_file(
                path.as_str(),
                fixed.compression_method(CompressionMethod::Stored),
            )?;
            zip.write_all(bytes)?;
        }
        Ok(zip.finish()?.into_inner())
    }

    /// The bundle's `model.json`, its model under the header that says what it is: what the browser keeps after each
    /// edit, apart from the files, which edits do not change (journal/D-002).
    ///
    /// # Errors
    /// The model cannot be written as JSON (a map with keys that are not strings: never, for this model).
    pub fn model_json(&self) -> Result<Vec<u8>, BundleError> {
        let document = Document {
            format: FORMAT.to_owned(),
            version: SCHEMA_VERSION,
            project: self.project.clone(),
        };
        serde_json::to_vec_pretty(&document).map_err(BundleError::Model)
    }

    /// A bundle from its `model.json` and its files, as [`Bundle::model_json`] and the bundle's files give them.
    ///
    /// # Errors
    /// Not a home3d model, a schema older than [`KEPT_SINCE`] or newer than this one, an unexpected or missing file.
    pub fn from_parts(model: &[u8], files: BTreeMap<String, Vec<u8>>) -> Result<Self, BundleError> {
        let header: serde_json::Value =
            serde_json::from_slice(model).map_err(BundleError::Model)?;
        if header.get("format").and_then(serde_json::Value::as_str) != Some(FORMAT) {
            return Err(BundleError::NotAProject);
        }
        if let Some(version) = header.get("version").and_then(serde_json::Value::as_u64) {
            let version = u32::try_from(version).unwrap_or(u32::MAX);
            if version > SCHEMA_VERSION {
                return Err(BundleError::NewerVersion(version));
            }
            if version < KEPT_SINCE {
                return Err(BundleError::OlderVersion(version));
            }
        }
        let Document { project, .. } =
            serde_json::from_value(header).map_err(BundleError::Model)?;
        // A bundle before schema 9 holds no layer: Main given (journal/D-013).
        let mut project = project.with_layers();
        // A bundle before schema 13 keeps LH3D's hole as its code: the kind of its own since.
        for roof in std::iter::once(&mut project.site)
            .chain(project.storeys.iter_mut().map(|storey| &mut storey.level))
            .flat_map(|level| &mut level.roofs)
        {
            for side in &mut roof.sides {
                if side.kind
                    == (RoofSideKind::Other {
                        code: RoofSideKind::LH3D_HOLE,
                    })
                {
                    side.kind = RoofSideKind::Hole;
                }
            }
        }
        let bundle = Self { project, files };
        bundle.check_files()?;
        Ok(bundle)
    }

    /// A bundle from zip bytes.
    ///
    /// # Errors
    /// Not a zip, not a home3d project, a newer schema, an unexpected or missing file.
    pub fn read(bytes: &[u8]) -> Result<Self, BundleError> {
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        let mut document = None;
        let mut files = BTreeMap::new();
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name()?.into_owned();
            let mut content = Vec::new();
            entry.read_to_end(&mut content)?;
            if name == MODEL {
                document = Some(content);
            } else {
                // Paths are checked once the zip is known to be a project, in `check_files`.
                files.insert(name, content);
            }
        }
        let document = document.ok_or(BundleError::NotAProject)?;
        Self::from_parts(&document, files)
    }

    /// Every file is in an allowed directory, and every file the model refers to is there.
    fn check_files(&self) -> Result<(), BundleError> {
        for path in self.files.keys() {
            check_path(path)?;
        }
        for path in referenced_files(&self.project) {
            if !self.files.contains_key(path) {
                return Err(BundleError::MissingFile(path.to_owned()));
            }
        }
        Ok(())
    }
}

fn check_path(path: &str) -> Result<(), BundleError> {
    let plain = DIRECTORIES.iter().any(|dir| path.starts_with(dir))
        && !path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        && !path.contains('\\');
    if plain {
        Ok(())
    } else {
        Err(BundleError::BadPath(path.to_owned()))
    }
}

/// A mesh's path in the bundle, when it lives there.
fn in_bundle(asset: Option<&AssetRef>) -> Option<&str> {
    match asset {
        Some(AssetRef::Bundle(path)) => Some(path.as_str()),
        _ => None,
    }
}

/// The names of our assets a level's elements name (journal/D-011), whose copies a bundle may carry.
fn library_names(level: &crate::model::Level) -> impl Iterator<Item = &str> {
    level
        .objects
        .iter()
        .filter_map(|object| named(object.asset.as_ref()))
        .chain(
            level
                .openings
                .iter()
                .filter_map(|opening| named(opening.filling.asset.as_ref())),
        )
        .chain(
            level
                .roofs
                .iter()
                .flat_map(|roof| &roof.windows)
                .filter_map(|window| named(window.asset.as_ref())),
        )
        .chain(
            level
                .roofs
                .iter()
                .flat_map(crate::model::Roof::slope_windows)
                .filter_map(|window| named(window.asset.as_ref())),
        )
}

/// The name of our asset `asset` names, if it names one.
fn named(asset: Option<&AssetRef>) -> Option<&str> {
    match asset {
        Some(AssetRef::Library(name)) => Some(name.as_str()),
        _ => None,
    }
}

/// The bundle files the model refers to: underlay images and meshes (objects', doors' and windows', roof
/// windows', imported or placed on a slope).
fn referenced_files(project: &Project) -> Vec<&str> {
    let textures = project
        .materials
        .iter()
        .filter_map(|material| material.texture.as_ref())
        .map(|texture| texture.image.as_str());
    textures
        .chain(project.levels().flat_map(level_files))
        .collect()
}

/// The bundle files a level refers to: its underlays' pictures and its meshes.
fn level_files(level: &crate::model::Level) -> impl Iterator<Item = &str> {
    let objects = level
        .objects
        .iter()
        .filter_map(|object| in_bundle(object.asset.as_ref()));
    let fillings = level
        .openings
        .iter()
        .filter_map(|opening| in_bundle(opening.filling.asset.as_ref()));
    let roof_windows = level
        .roofs
        .iter()
        .flat_map(|roof| &roof.windows)
        .filter_map(|window| in_bundle(window.asset.as_ref()));
    let slope_windows = level
        .roofs
        .iter()
        .flat_map(crate::model::Roof::slope_windows)
        .filter_map(|window| in_bundle(window.asset.as_ref()));
    let images = level
        .underlays
        .iter()
        .map(|underlay| underlay.image.as_str());
    objects
        .chain(fillings)
        .chain(roof_windows)
        .chain(slope_windows)
        .chain(images)
}

#[cfg(test)]
mod tests {
    use super::{Bundle, BundleError, KEPT_SINCE, SCHEMA_VERSION};
    use crate::sample;

    fn sample_bundle() -> Bundle {
        let mut bundle = Bundle {
            project: sample::house(),
            ..Bundle::default()
        };
        bundle.files.insert(
            "images/site-plan.png".to_owned(),
            b"\x89PNG not really".to_vec(),
        );
        bundle
    }

    #[test]
    fn the_sample_round_trips() {
        let bundle = sample_bundle();
        let bytes = bundle.write().unwrap();
        assert_eq!(Bundle::read(&bytes).unwrap(), bundle);
    }

    #[test]
    fn numbers_read_back_exactly() {
        let mut bundle = sample_bundle();
        // 0.1 + 7.8 is not 7.9 in binary: the very bits must come back.
        let odd = 0.1 + 7.8;
        bundle.project.storeys[0].level.walls[0].end.x = odd;
        let read = Bundle::read(&bundle.write().unwrap()).unwrap();
        assert_eq!(
            read.project.storeys[0].level.walls[0].end.x.to_bits(),
            odd.to_bits()
        );
    }

    #[test]
    fn the_same_project_gives_the_same_bytes() {
        assert_eq!(
            sample_bundle().write().unwrap(),
            sample_bundle().write().unwrap()
        );
    }

    #[test]
    fn a_bundle_carries_copies_of_library_assets() {
        // A copy of one of our assets not embedded in the app, which an object names (journal/D-011).
        let mut bundle = sample_bundle();
        bundle.project.storeys[0]
            .level
            .objects
            .push(crate::model::Object {
                id: crate::id::Id::from_u128(9999),
                name: "Stool".to_owned(),
                asset: Some(crate::model::AssetRef::Library("stool".to_owned())),
                position: glam::DVec3::new(2.0, 2.0, 0.0),
                rotation: crate::units::Angle::degrees(0.0),
                size: glam::DVec3::splat(0.4),
                tilt: crate::units::Angle::ZERO,
            });
        bundle
            .files
            .insert("library/stool.glb".to_owned(), b"glTF".to_vec());
        let read = Bundle::read(&bundle.write().unwrap()).unwrap();
        assert_eq!(
            read.files.get("library/stool.glb").map(Vec::as_slice),
            Some(&b"glTF"[..])
        );
    }

    #[test]
    fn a_save_drops_meshes_no_element_names() {
        // A door switched to our kit leaves its LH3D mesh, an undone placement its asset's copy: kept while the
        // project is open, an undo may want them; not saved (journal/D-011).
        let mut bundle = sample_bundle();
        for orphan in ["meshes/old-door.glb", "library/stool.glb"] {
            bundle.files.insert(orphan.to_owned(), b"glTF".to_vec());
        }
        let read = Bundle::read(&bundle.write_pruned().unwrap()).unwrap();
        assert!(!read.files.contains_key("meshes/old-door.glb"));
        assert!(!read.files.contains_key("library/stool.glb"));
        assert!(
            read.files.contains_key("images/site-plan.png"),
            "pictures are kept"
        );
    }

    #[test]
    fn a_save_drops_pictures_no_underlay_names() {
        // An underlay's import undone leaves its picture (lot 9j): kept while the project is open, not saved.
        let mut bundle = sample_bundle();
        bundle
            .files
            .insert("images/undone-scan.jpg".to_owned(), b"JPEG".to_vec());
        let read = Bundle::read(&bundle.write_pruned().unwrap()).unwrap();
        assert!(!read.files.contains_key("images/undone-scan.jpg"));
        assert!(read.files.contains_key("images/site-plan.png"));
        // The browser's keeping holds it, an undo there naming it again.
        let kept = Bundle::read(&bundle.write().unwrap()).unwrap();
        assert!(kept.files.contains_key("images/undone-scan.jpg"));
    }

    #[test]
    fn a_referenced_file_must_be_there() {
        let mut bundle = sample_bundle();
        bundle.files.clear();
        assert!(
            matches!(bundle.write(), Err(BundleError::MissingFile(path)) if path == "images/site-plan.png")
        );
    }

    #[test]
    fn a_roof_window_s_mesh_must_be_there() {
        let mut bundle = sample_bundle();
        let roof = bundle
            .project
            .storeys
            .iter_mut()
            .find_map(|storey| storey.level.roofs.first_mut())
            .expect("the sample's roof");
        roof.windows.push(crate::model::RoofWindow {
            id: crate::Id::from_u128(0x5c1),
            name: String::new(),
            outline: vec![glam::DVec3::ZERO, glam::DVec3::X, glam::DVec3::Y],
            asset: Some(crate::model::AssetRef::Bundle(
                "meshes/skylight.glb".to_owned(),
            )),
        });
        assert!(
            matches!(bundle.write(), Err(BundleError::MissingFile(path)) if path == "meshes/skylight.glb")
        );
    }

    #[test]
    fn a_window_on_a_slope_must_find_its_mesh_and_a_save_keeps_it() {
        // Placed on a roof side's slope (journal/D-005, R15): its mesh in the bundle, or a copy of our asset.
        let window = |asset: crate::model::AssetRef| crate::model::SlopeWindow {
            id: crate::Id::from_u128(0x5c2),
            name: String::new(),
            offset: glam::DVec2::new(1.0, 1.0),
            size: glam::DVec2::new(0.78, 1.18),
            asset: Some(asset),
        };
        let mut bundle = sample_bundle();
        bundle.project.storeys[1].level.roofs[0].sides[0]
            .windows
            .push(window(crate::model::AssetRef::Bundle(
                "meshes/velux.glb".to_owned(),
            )));
        assert!(
            matches!(bundle.write(), Err(BundleError::MissingFile(path)) if path == "meshes/velux.glb")
        );
        bundle
            .files
            .insert("meshes/velux.glb".to_owned(), b"glTF".to_vec());
        let saved = Bundle::read(&bundle.write_pruned().unwrap()).unwrap();
        assert!(saved.files.contains_key("meshes/velux.glb"));

        bundle.project.storeys[1].level.roofs[0].sides[0]
            .windows
            .push(crate::model::SlopeWindow {
                id: crate::Id::from_u128(0x5c3),
                ..window(crate::model::AssetRef::Library("roof-window".to_owned()))
            });
        bundle
            .files
            .insert("library/roof-window.glb".to_owned(), b"glTF".to_vec());
        let saved = Bundle::read(&bundle.write_pruned().unwrap()).unwrap();
        assert!(saved.files.contains_key("library/roof-window.glb"));
    }

    #[test]
    fn a_material_s_texture_must_be_there() {
        let mut bundle = sample_bundle();
        bundle.project.materials[0].texture = Some(crate::model::MaterialTexture {
            image: "textures/bricks.png".to_owned(),
            tint: crate::model::Colour::linear([1.0; 4]),
            size: glam::DVec2::new(0.5, 0.25),
            transform: crate::model::MaterialTexture::IDENTITY,
            cut_out: false,
        });
        assert!(
            matches!(bundle.write(), Err(BundleError::MissingFile(path)) if path == "textures/bricks.png")
        );
        bundle
            .files
            .insert("textures/bricks.png".to_owned(), b"bricks".to_vec());
        let read = Bundle::read(&bundle.write().unwrap()).unwrap();
        assert_eq!(
            read.project.materials[0].texture,
            bundle.project.materials[0].texture
        );
    }

    #[test]
    fn files_stay_in_their_directories() {
        let mut bundle = sample_bundle();
        bundle
            .files
            .insert("images/../model.json".to_owned(), Vec::new());
        assert!(matches!(bundle.write(), Err(BundleError::BadPath(_))));
        let mut bundle = sample_bundle();
        bundle.files.insert("notes.txt".to_owned(), Vec::new());
        assert!(matches!(bundle.write(), Err(BundleError::BadPath(_))));
    }

    #[test]
    fn an_older_schema_is_refused_and_says_so() {
        let bytes = sample_bundle().write().unwrap();
        let text = String::from_utf8_lossy(&unzip_model(&bytes)).replace(
            &format!("\"version\": {SCHEMA_VERSION}"),
            &format!("\"version\": {}", KEPT_SINCE - 1),
        );
        let older = rezip_model(&bytes, text.as_bytes());
        let error = Bundle::read(&older).unwrap_err();
        assert!(matches!(error, BundleError::OlderVersion(v) if v == KEPT_SINCE - 1));
        assert!(error.to_string().contains("import its LH3D project again"));
    }

    #[test]
    fn a_newer_schema_is_refused() {
        let bytes = sample_bundle().write().unwrap();
        let text = String::from_utf8_lossy(&unzip_model(&bytes)).replace(
            &format!("\"version\": {SCHEMA_VERSION}"),
            &format!("\"version\": {}", SCHEMA_VERSION + 1),
        );
        let newer = rezip_model(&bytes, text.as_bytes());
        assert!(matches!(
            Bundle::read(&newer),
            Err(BundleError::NewerVersion(_))
        ));
    }

    #[test]
    fn a_hole_kept_as_lh3d_s_code_is_read_as_a_hole() {
        // Schema 12 kept LH3D's hole as its code (lot 11c); schema 13 gives it a kind of its own.
        let mut bundle = sample_bundle();
        let roof = bundle
            .project
            .storeys
            .iter_mut()
            .flat_map(|storey| &mut storey.level.roofs)
            .next()
            .expect("the sample's roof");
        roof.sides[1].kind = crate::model::RoofSideKind::Other {
            code: crate::model::RoofSideKind::LH3D_HOLE,
        };
        let bytes = bundle.write().unwrap();
        let text = String::from_utf8_lossy(&unzip_model(&bytes))
            .replace(&format!("\"version\": {SCHEMA_VERSION}"), "\"version\": 12");
        let read = Bundle::read(&rezip_model(&bytes, text.as_bytes())).unwrap();
        let roof = read
            .project
            .storeys
            .iter()
            .flat_map(|storey| &storey.level.roofs)
            .next()
            .unwrap();
        assert_eq!(roof.sides[1].kind, crate::model::RoofSideKind::Hole);
    }

    #[test]
    fn another_zip_is_not_a_project() {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("readme.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert!(matches!(
            Bundle::read(&bytes),
            Err(BundleError::NotAProject)
        ));
        assert!(matches!(
            Bundle::read(b"not a zip"),
            Err(BundleError::Zip(_))
        ));
    }

    fn unzip_model(bytes: &[u8]) -> Vec<u8> {
        use std::io::Read as _;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut model = Vec::new();
        zip.by_name("model.json")
            .unwrap()
            .read_to_end(&mut model)
            .unwrap();
        model
    }

    fn rezip_model(bytes: &[u8], model: &[u8]) -> Vec<u8> {
        use std::io::{Read as _, Write as _};
        let mut source = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut content = Vec::new();
            entry.read_to_end(&mut content).unwrap();
            zip.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(if name == "model.json" {
                model
            } else {
                &content
            })
            .unwrap();
        }
        zip.finish().unwrap().into_inner()
    }
}
