//! The asset library (journal/D-011): a directory tree of `.glb` exports, its folders the catalogue's
//! categories, each export describing itself in its glTF scene's `extras`, its picture beside it. The core reads the
//! files it is given; finding them (embedded, imported, a directory) is the app's.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::units::Length;

/// The key of an export's own description among its scene's `extras`.
const EXTRAS_KEY: &str = "home3d";

/// A library: its assets by name, and the former names that still lead to them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Library {
    assets: BTreeMap<String, Asset>,
    aliases: BTreeMap<String, String>,
    /// The detailed exports, by name, that stand in for the low ones natively (journal/D-011, R1).
    detailed: BTreeMap<String, Vec<u8>>,
    /// The detailed exports' pictures, by name, that the catalogue shows natively in the low ones' stead.
    detailed_pictures: BTreeMap<String, Vec<u8>>,
}

/// One asset of a library.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    /// Its name, its file's stem: what a project's `AssetRef::Library` names, kept forever once released.
    pub name: String,
    /// The folders it lies in, from the library's root: the catalogue's category, outermost first.
    pub category: Vec<String>,
    /// What it says of itself.
    pub metadata: Metadata,
    /// The `.glb` export's bytes.
    pub export: Vec<u8>,
    /// Its picture's bytes (a `.png` beside the export), when there is one.
    pub picture: Option<Vec<u8>>,
}

/// What an export says of itself, under `home3d` in its glTF scene's `extras`; an export without it is an object
/// placed on the floor, labelled by its name, drawn as its box in plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Metadata {
    /// What it is.
    pub kind: AssetKind,
    /// Its name in the catalogue, for the user.
    pub label: String,
    /// Where it goes when placed.
    pub placement: Placement,
    /// How the plan draws it.
    pub symbol: PlanSymbol,
    /// The names it had before, which still lead to it.
    pub aliases: Vec<String>,
    /// For a kit, the widths its parts keep whatever the opening's size.
    pub kit: Option<KitSizes>,
}

/// The widths a door's or window's kit keeps when the core assembles it for an opening (journal/D-011):
/// its frame's and its leaves' or sashes' profiles stay as modelled, what lies between them stretches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KitSizes {
    /// The frame's width, seen from the front: its jambs' and its head's.
    pub frame: Length,
    /// A sash's profile, seen from the front; zero for a plain leaf, stretched whole. Sliding sashes overlap by it.
    pub profile: Length,
}

/// What an asset is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetKind {
    /// An object placed as it is: furniture, a fixture, a car; also what a kind this version does not know reads as,
    /// so that an asset of a later release still draws.
    #[default]
    Object,
    /// A door's or window's parts, which the core assembles for an opening.
    Kit,
    /// A tree or a shrub, what LH3D's sprites become.
    Tree,
}

/// Where an asset goes when placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// Standing on the level's floor.
    Floor,
    /// Against a wall's face, its box's bottom `height` above the level's floor.
    Wall {
        /// The height of its box's bottom above the level's floor.
        height: Length,
    },
    /// Under the ceiling, its box's top against it.
    Ceiling,
    /// On the site's ground.
    Site,
    /// Laid on the roof's slope it is placed over, at its pitch, its front down the slope (lot 9t: a solar panel);
    /// elsewhere standing on the level's floor.
    Slope,
}

/// How the plan draws an asset's object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlanSymbol {
    /// Its box from above; also what a symbol this version does not know reads as.
    #[default]
    Box,
    /// The circle its box holds: a crown, a light.
    Round,
}

/// A file of a library left out, and why.
#[derive(Debug, thiserror::Error)]
pub enum LibraryIssue {
    /// The file's stem is not a name: lowercase ASCII letters, digits and `-`.
    #[error("{path}: its name must be lowercase letters, digits and `-`")]
    BadName {
        /// The file's path in the library.
        path: String,
    },
    /// The file is no glTF binary.
    #[error("{path}: not a glTF binary file")]
    NotGltf {
        /// The file's path in the library.
        path: String,
        /// What did not read.
        #[source]
        source: gltf::Error,
    },
    /// Its description is not one this version reads.
    #[error("{path}: its description does not read")]
    BadMetadata {
        /// The file's path in the library.
        path: String,
        /// What did not read.
        #[source]
        source: serde_json::Error,
    },
    /// Its name, or one of its former names, is another asset's already.
    #[error("{path}: the name `{name}` is taken by {first}")]
    Taken {
        /// The name taken.
        name: String,
        /// The file's path in the library.
        path: String,
        /// The path of the asset that has it.
        first: String,
    },
}

impl Asset {
    /// The size of its mesh's bounds, metres, `x` and `y` in plan, `z` up: the box an object of it takes when placed
    /// (journal/D-011). `None` for an export with no triangle.
    #[must_use]
    pub fn size(&self) -> Option<glam::DVec3> {
        let pieces = crate::solid::glb::read(&self.export)?;
        let (low, high) = pieces.iter().flat_map(|piece| &piece.mesh.positions).fold(
            None,
            |bounds: Option<(glam::DVec3, glam::DVec3)>, p| {
                Some(bounds.map_or((*p, *p), |(low, high)| (low.min(*p), high.max(*p))))
            },
        )?;
        Some(high - low)
    }
}

impl Library {
    /// The library `files` make, each a path from the library's root (`/` between folders) and its bytes, with the
    /// files left out and why. Only `.glb` exports and their `.png` pictures are read; anything else, and anything
    /// under a `src` folder (the sources beside the exports), is ignored. Files are taken in the order of their
    /// paths: of two with one name, the first is kept, and of two with one path, the first given. An extension's case
    /// does not matter. A former name that is not a name is ignored.
    #[must_use]
    pub fn read(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> (Self, Vec<LibraryIssue>) {
        let mut exports = BTreeMap::new();
        let mut pictures = BTreeMap::new();
        for (path, bytes) in files {
            if path.split('/').any(|folder| folder == "src") {
                continue;
            }
            let Some((stem, extension)) = path.rsplit_once('.') else {
                continue;
            };
            let found = if extension.eq_ignore_ascii_case("glb") {
                &mut exports
            } else if extension.eq_ignore_ascii_case("png") {
                &mut pictures
            } else {
                continue;
            };
            found.entry(stem.to_owned()).or_insert(bytes);
        }
        let mut library = Self::default();
        let mut issues = Vec::new();
        // Where each name and former name was first met, to say so when another file claims it.
        let mut owners: BTreeMap<String, String> = BTreeMap::new();
        for (stem, export) in exports {
            let path = format!("{stem}.glb");
            let (folders, name) = stem.rsplit_once('/').unwrap_or(("", &stem));
            if !is_name(name) {
                issues.push(LibraryIssue::BadName { path });
                continue;
            }
            let metadata = match metadata(&export, name) {
                Ok(metadata) => metadata,
                Err(issue) => {
                    issues.push(issue.at(path));
                    continue;
                }
            };
            let claimed = std::iter::once(name).chain(metadata.aliases.iter().map(String::as_str));
            if let Some((taken, first)) = claimed
                .clone()
                .find_map(|claim| owners.get(claim).map(|first| (claim, first)))
            {
                issues.push(LibraryIssue::Taken {
                    name: taken.to_owned(),
                    path,
                    first: first.clone(),
                });
                continue;
            }
            for claim in claimed {
                owners.insert(claim.to_owned(), path.clone());
            }
            for alias in &metadata.aliases {
                library.aliases.insert(alias.clone(), name.to_owned());
            }
            library.assets.insert(
                name.to_owned(),
                Asset {
                    name: name.to_owned(),
                    category: folders
                        .split('/')
                        .filter(|folder| !folder.is_empty())
                        .map(str::to_owned)
                        .collect(),
                    picture: pictures.remove(&stem),
                    metadata,
                    export,
                },
            );
        }
        (library, issues)
    }

    /// The assets of `other` this library lacks, added after its own: of one name in both, this library's is kept
    /// (journal/D-011). The names `other` had that this one hides. `other`'s detailed exports are not
    /// taken: they are set on the library assembled ([`Library::set_detailed`]).
    pub fn merge(&mut self, other: &Library) -> Vec<String> {
        let mut hidden = Vec::new();
        for asset in other.assets() {
            let claims = std::iter::once(&asset.name).chain(&asset.metadata.aliases);
            if claims.clone().any(|claim| self.get(claim).is_some()) {
                hidden.push(asset.name.clone());
                continue;
            }
            for alias in &asset.metadata.aliases {
                self.aliases.insert(alias.clone(), asset.name.clone());
            }
            self.assets.insert(asset.name.clone(), asset.clone());
        }
        hidden
    }

    /// The library a zip of a tree of exports makes, with the files left out and why; a tree under one top folder
    /// (a zip of `assets/`) has that folder as its root.
    ///
    /// # Errors
    /// The bytes are no readable zip.
    pub fn read_zip(bytes: &[u8]) -> Result<(Self, Vec<LibraryIssue>), zip::result::ZipError> {
        use std::io::Read as _;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        let mut files = Vec::new();
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            let name = entry.name()?.replace('\\', "/");
            // What macOS adds to a zip (`__MACOSX/`, `._` files), and what is no export nor its picture, unread.
            let wanted = !name
                .split('/')
                .any(|part| part.starts_with('.') || part == "__MACOSX")
                && std::path::Path::new(&name)
                    .extension()
                    .is_some_and(|extension| {
                        extension.eq_ignore_ascii_case("glb")
                            || extension.eq_ignore_ascii_case("png")
                    });
            if entry.is_dir() || !wanted {
                continue;
            }
            let mut content = Vec::new();
            entry.read_to_end(&mut content)?;
            files.push((name, content));
        }
        // One top folder holding everything is the library's root.
        let top = files
            .first()
            .and_then(|(path, _)| path.split_once('/'))
            .map(|(top, _)| format!("{top}/"));
        if let Some(top) = top
            && files.iter().all(|(path, _)| path.starts_with(&top))
        {
            for (path, _) in &mut files {
                path.drain(..top.len());
            }
        }
        Ok(Self::read(files))
    }

    /// The assets whose label, name or category holds `text`, whatever its case; every asset for an empty text; by
    /// name.
    pub fn search<'a>(&'a self, text: &'a str) -> impl Iterator<Item = &'a Asset> {
        let text = text.trim().to_lowercase();
        self.assets.values().filter(move |asset| {
            text.is_empty()
                || asset.metadata.label.to_lowercase().contains(&text)
                || asset.name.contains(&text)
                || asset
                    .metadata
                    .aliases
                    .iter()
                    .any(|alias| alias.contains(&text))
                || asset
                    .category
                    .iter()
                    .any(|folder| folder.to_lowercase().contains(&text))
        })
    }

    /// Takes `detailed`'s exports as the detailed ones of the assets of their names (journal/D-011,
    /// R1): drawn in their stead, before a project's copy; the catalogue and the plan keep the low ones' metadata.
    pub fn set_detailed(&mut self, detailed: Library) {
        self.detailed.clear();
        self.detailed_pictures.clear();
        for asset in detailed.assets.into_values() {
            if let Some(picture) = asset.picture {
                self.detailed_pictures.insert(asset.name.clone(), picture);
            }
            self.detailed.insert(asset.name, asset.export);
        }
    }

    /// The picture of the asset `name` names: its detailed export's where it has one (lot 5n), else its own.
    #[must_use]
    pub fn picture(&self, name: &str) -> Option<&[u8]> {
        let name = self.aliases.get(name).map_or(name, String::as_str);
        self.detailed_pictures
            .get(name)
            .or_else(|| self.assets.get(name)?.picture.as_ref())
            .map(Vec::as_slice)
    }

    /// The detailed export of the asset `name` names, if one was set.
    #[must_use]
    pub fn detailed_export(&self, name: &str) -> Option<&[u8]> {
        let name = self.aliases.get(name).map_or(name, String::as_str);
        self.detailed.get(name).map(Vec::as_slice)
    }

    /// The asset `name` names, as its name or as one of its former names.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Asset> {
        self.assets
            .get(name)
            .or_else(|| self.assets.get(self.aliases.get(name)?))
    }

    /// Every asset, by name.
    pub fn assets(&self) -> impl Iterator<Item = &Asset> {
        self.assets.values()
    }

    /// How many assets it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.assets.len()
    }

    /// Whether it holds no asset.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }
}

/// Whether `name` is an asset's name: lowercase ASCII letters, digits and `-`, not empty.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// What an export's scene says of itself under [`EXTRAS_KEY`]; unknown keys are left for later versions.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Described {
    /// `object`, `kit` or `tree`; another reads as `object`, so that an asset of a later release still draws.
    kind: String,
    label: Option<String>,
    /// `floor`, `wall`, `ceiling` or `site`; another reads as `floor`.
    placement: String,
    /// A wall's placement's height, metres.
    height: f64,
    /// `box` or `round`; another reads as `box`.
    symbol: String,
    /// Former names, separated by commas: Blender's custom properties hold no list of strings.
    aliases: String,
    /// A kit's frame width, metres.
    frame: f64,
    /// A kit's sashes' profile, metres.
    profile: f64,
}

/// Why an export's description did not read, before its path is known.
enum Unread {
    NotGltf(gltf::Error),
    Metadata(serde_json::Error),
}

impl Unread {
    fn at(self, path: String) -> LibraryIssue {
        match self {
            Self::NotGltf(source) => LibraryIssue::NotGltf { path, source },
            Self::Metadata(source) => LibraryIssue::BadMetadata { path, source },
        }
    }
}

/// The metadata the export `bytes` named `name` gives, from its default scene's (or first scene's) `extras`.
fn metadata(bytes: &[u8], name: &str) -> Result<Metadata, Unread> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(Unread::NotGltf)?;
    let scene = gltf
        .document
        .default_scene()
        .or_else(|| gltf.document.scenes().next());
    let described = match scene.as_ref().and_then(|scene| scene.extras().as_ref()) {
        Some(extras) => {
            let mut all: BTreeMap<String, serde_json::Value> =
                serde_json::from_str(extras.get()).map_err(Unread::Metadata)?;
            match all.remove(EXTRAS_KEY) {
                Some(value) => serde_json::from_value(value).map_err(Unread::Metadata)?,
                None => Described::default(),
            }
        }
        None => Described::default(),
    };
    let kind = match described.kind.as_str() {
        "kit" => AssetKind::Kit,
        "tree" => AssetKind::Tree,
        _ => AssetKind::Object,
    };
    Ok(Metadata {
        kit: (kind == AssetKind::Kit).then(|| KitSizes {
            frame: Length::metres(described.frame.max(0.0)),
            profile: Length::metres(described.profile.max(0.0)),
        }),
        kind,
        label: described
            .label
            .filter(|label| !label.trim().is_empty())
            .unwrap_or_else(|| name.to_owned()),
        placement: match described.placement.as_str() {
            "wall" => Placement::Wall {
                height: Length::metres(described.height),
            },
            "ceiling" => Placement::Ceiling,
            "site" => Placement::Site,
            "slope" => Placement::Slope,
            _ => Placement::Floor,
        },
        symbol: match described.symbol.as_str() {
            "round" => PlanSymbol::Round,
            _ => PlanSymbol::Box,
        },
        aliases: described
            .aliases
            .split(',')
            .map(str::trim)
            .filter(|alias| is_name(alias))
            .map(str::to_owned)
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::{AssetKind, Library, LibraryIssue, Placement, PlanSymbol};
    use crate::testing::described_glb;
    use crate::units::Length;

    fn files(list: &[(&str, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
        list.iter()
            .map(|(path, bytes)| ((*path).to_owned(), bytes.clone()))
            .collect()
    }

    #[test]
    fn a_detailed_asset_s_picture_stands_in_for_its_low_one() {
        // Natively, the catalogue shows the detailed export's picture where there is one (lot 5n), by a former name
        // too; the low one's otherwise.
        let mut library = Library::read(files(&[
            (
                "shapes/cube.glb",
                described_glb(r#"{"home3d":{"aliases":"old-cube"}}"#),
            ),
            ("shapes/cube.png", b"low".to_vec()),
            ("shapes/ball.glb", described_glb("")),
            ("shapes/ball.png", b"low ball".to_vec()),
        ]))
        .0;
        assert_eq!(library.picture("cube"), Some(&b"low"[..]));
        library.set_detailed(
            Library::read(files(&[
                ("shapes/cube.glb", described_glb("")),
                ("shapes/cube.png", b"detailed".to_vec()),
                ("shapes/ball.glb", described_glb("")),
            ]))
            .0,
        );
        assert_eq!(library.picture("cube"), Some(&b"detailed"[..]));
        assert_eq!(library.picture("old-cube"), Some(&b"detailed"[..]));
        assert_eq!(library.picture("ball"), Some(&b"low ball"[..]));
        assert_eq!(library.picture("nothing"), None);
    }

    #[test]
    fn a_library_is_read_from_a_tree_of_exports() {
        let tree = described_glb(
            r#"{"home3d":{"kind":"tree","label":"Broadleaf tree","placement":"site","symbol":"round","aliases":"tree, oak-old"}}"#,
        );
        let socket = described_glb(
            r#"{"home3d":{"label":"Socket","placement":"wall","height":0.3,"future":"ignored"}}"#,
        );
        let (library, issues) = Library::read(files(&[
            ("MANIFEST", b"door fnv1a64:0 blender-5".to_vec()),
            ("garden/trees/broadleaf.glb", tree.clone()),
            ("garden/trees/broadleaf.png", b"\x89PNG".to_vec()),
            ("electrical/socket.glb", socket),
            ("plain/stool.glb", described_glb("")),
            ("src/plain/stool/build.py", b"print()".to_vec()),
            ("src/plain/stool.glb", described_glb("")),
        ]));
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(library.len(), 3);

        let broadleaf = library.get("broadleaf").expect("read");
        assert_eq!(broadleaf.category, ["garden", "trees"]);
        assert_eq!(broadleaf.metadata.kind, AssetKind::Tree);
        assert_eq!(broadleaf.metadata.label, "Broadleaf tree");
        assert_eq!(broadleaf.metadata.placement, Placement::Site);
        assert_eq!(broadleaf.metadata.symbol, PlanSymbol::Round);
        assert_eq!(broadleaf.export, tree);
        assert_eq!(broadleaf.picture.as_deref(), Some(&b"\x89PNG"[..]));
        // Its former names still lead to it.
        assert_eq!(
            library.get("oak-old").map(|asset| &asset.name),
            Some(&"broadleaf".to_owned())
        );

        let socket = library.get("socket").expect("read");
        assert_eq!(socket.metadata.kind, AssetKind::Object);
        assert_eq!(
            socket.metadata.placement,
            Placement::Wall {
                height: Length::metres(0.3)
            }
        );
        assert_eq!(socket.picture, None);

        // No description: an object on the floor, labelled by its name.
        let stool = library.get("stool").expect("read");
        assert_eq!(stool.metadata.label, "stool");
        assert_eq!(stool.metadata.placement, Placement::Floor);
        assert_eq!(stool.metadata.symbol, PlanSymbol::Box);
        assert_eq!(stool.category, ["plain"]);
    }

    #[test]
    fn a_library_merged_keeps_its_own_first() {
        // The embedded assets hide an imported asset of their name (journal/D-011).
        let (mut embedded, _) = Library::read(files(&[(
            "furniture/chair.glb",
            described_glb(r#"{"home3d":{"label":"Ours"}}"#),
        )]));
        let (imported, _) = Library::read(files(&[
            (
                "chair.glb",
                described_glb(r#"{"home3d":{"label":"Theirs"}}"#),
            ),
            ("stool.glb", described_glb("")),
        ]));
        assert_eq!(embedded.merge(&imported), ["chair"]);
        assert_eq!(embedded.get("chair").unwrap().metadata.label, "Ours");
        assert!(embedded.get("stool").is_some());
    }

    #[test]
    fn a_zip_of_a_tree_is_a_library() {
        use std::io::Write as _;
        // A zip of the repository's `assets/`: its one top folder is the library's root, not a category.
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (path, bytes) in [
            ("assets/garden/trees/oak.glb", described_glb("")),
            ("assets/garden/trees/oak.png", b"\x89PNG".to_vec()),
            ("assets/MANIFEST", b"oak".to_vec()),
            ("assets/src/garden/oak/oak.blend", b"BLENDER".to_vec()),
            // What macOS's Finder adds.
            (
                "__MACOSX/assets/garden/trees/._oak.glb",
                b"\0\x05\x16\x07".to_vec(),
            ),
            ("assets/garden/trees/._oak.glb", b"\0\x05\x16\x07".to_vec()),
        ] {
            zip.start_file(path, options).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let (library, issues) = Library::read_zip(&bytes).unwrap();
        assert!(issues.is_empty(), "{issues:?}");
        let oak = library.get("oak").expect("read");
        assert_eq!(oak.category, ["garden", "trees"]);
        assert!(oak.picture.is_some());
        assert!(Library::read_zip(b"not a zip").is_err());
    }

    #[test]
    fn an_asset_s_size_is_its_mesh_s_bounds() {
        // Three sides apart, in our frame (`z` up), as the glTF's `y` up is turned back.
        let glb =
            crate::testing::boxes_glb("", &[("part", [0.0, 0.0, 0.0], [2.0, 3.0, 4.0], [1.0; 4])]);
        let (library, _) = Library::read(files(&[("box.glb", glb)]));
        let size = library.get("box").unwrap().size().expect("triangles");
        assert!(
            (size - glam::DVec3::new(2.0, 3.0, 4.0)).length() < 1e-6,
            "{size}"
        );
    }

    #[test]
    fn the_catalogue_searches_labels_and_categories() {
        let (library, _) = Library::read(files(&[
            (
                "garden/trees/oak.glb",
                described_glb(r#"{"home3d":{"label":"Large oak"}}"#),
            ),
            (
                "kitchen/sink.glb",
                described_glb(r#"{"home3d":{"label":"Sink unit"}}"#),
            ),
        ]));
        let names = |text: &str| -> Vec<String> {
            library
                .search(text)
                .map(|asset| asset.name.clone())
                .collect()
        };
        assert_eq!(names("OAK"), ["oak"]);
        assert_eq!(names("garden"), ["oak"]);
        assert_eq!(names(""), ["oak", "sink"]);
        assert_eq!(names("bath"), Vec::<String>::new());
    }

    #[test]
    fn a_name_twice_in_a_library_is_refused() {
        let (library, issues) = Library::read(files(&[
            (
                "b/chair.glb",
                described_glb(r#"{"home3d":{"label":"Second"}}"#),
            ),
            (
                "a/chair.glb",
                described_glb(r#"{"home3d":{"label":"First"}}"#),
            ),
            (
                "a/stool.glb",
                described_glb(r#"{"home3d":{"aliases":"chair"}}"#),
            ),
        ]));
        assert_eq!(library.len(), 1);
        assert_eq!(library.get("chair").unwrap().metadata.label, "First");
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert!(issues.iter().all(|issue| matches!(
            issue,
            LibraryIssue::Taken { name, first, .. } if name == "chair" && first == "a/chair.glb"
        )));
    }

    #[test]
    fn a_later_release_s_description_still_reads() {
        let (library, issues) = Library::read(files(&[(
            "lights/lamp.glb",
            described_glb(
                r#"{"home3d":{"kind":"lamp","placement":"roof","symbol":"star","label":" ","aliases":"Old Lamp, lamp-1"}}"#,
            ),
        )]));
        assert!(issues.is_empty(), "{issues:?}");
        let lamp = library.get("lamp").expect("read");
        assert_eq!(lamp.metadata.kind, AssetKind::Object);
        assert_eq!(lamp.metadata.placement, Placement::Floor);
        assert_eq!(lamp.metadata.symbol, PlanSymbol::Box);
        assert_eq!(lamp.metadata.label, "lamp");
        assert_eq!(lamp.metadata.aliases, ["lamp-1"]);
        // An upper-case extension is an export; its stem, upper-case, is no name.
        let (_, issues) = Library::read(files(&[("lights/LAMP.GLB", described_glb(""))]));
        assert!(matches!(&issues[..], [LibraryIssue::BadName { .. }]));
    }

    #[test]
    fn of_two_files_at_one_path_the_first_is_kept() {
        let (library, _) = Library::read(files(&[
            (
                "a/chair.glb",
                described_glb(r#"{"home3d":{"label":"First"}}"#),
            ),
            (
                "a/chair.glb",
                described_glb(r#"{"home3d":{"label":"Second"}}"#),
            ),
        ]));
        assert_eq!(library.get("chair").unwrap().metadata.label, "First");
    }

    #[test]
    fn files_that_are_not_assets_are_left_out_saying_why() {
        let (library, issues) = Library::read(files(&[
            ("furniture/Chair 2.glb", described_glb("")),
            ("furniture/table.glb", b"not a glb".to_vec()),
            (
                "furniture/bench.glb",
                described_glb(r#"{"home3d":{"height":"high"}}"#),
            ),
        ]));
        assert!(library.is_empty());
        assert!(matches!(
            &issues[..],
            [
                LibraryIssue::NotGltf { .. }
                    | LibraryIssue::BadName { .. }
                    | LibraryIssue::BadMetadata { .. },
                _,
                _
            ]
        ));
        assert!(issues.iter().any(|issue| matches!(issue, LibraryIssue::BadName { path } if path == "furniture/Chair 2.glb")));
        assert!(issues.iter().any(
            |issue| matches!(issue, LibraryIssue::NotGltf { path, .. } if path == "furniture/table.glb")
        ));
        assert!(issues.iter().any(|issue| matches!(issue, LibraryIssue::BadMetadata { path, .. } if path == "furniture/bench.glb")));
    }

    #[test]
    fn an_export_laid_on_a_slope_says_so() {
        // Lot 9t: a solar panel.
        let (library, issues) = Library::read(files(&[(
            "utility/solar-panel.glb",
            described_glb(r#"{"home3d":{"label":"Solar panel","placement":"slope"}}"#),
        )]));
        assert!(issues.is_empty(), "{issues:?}");
        let panel = library.get("solar-panel").expect("read");
        assert_eq!(panel.metadata.placement, Placement::Slope);
    }
}
