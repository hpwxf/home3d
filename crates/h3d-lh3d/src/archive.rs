//! The `.lhzd` container: a zip holding `project.xml`, images, meshes, materials and textures.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Cursor, Read as _};

use zip::ZipArchive;

/// A Live Home 3D project, read from its bytes.
#[derive(Debug, Clone)]
pub struct Lh3dFile {
    xml: String,
    files: BTreeMap<String, Vec<u8>>,
}

/// Why a `.lhzd` cannot be read.
#[derive(Debug)]
pub enum Error {
    /// Not a zip.
    Zip(zip::result::ZipError),
    /// An entry cannot be read.
    Io(std::io::Error),
    /// The zip has no `project.xml`.
    NoProject,
    /// `project.xml` is not UTF-8.
    NotUtf8,
    /// `project.xml` is not well-formed XML.
    Xml(roxmltree::Error),
    /// An object is not as the importer expects it.
    Unexpected(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(error) => write!(f, "not a Live Home 3D project (not a zip): {error}"),
            Self::Io(error) => write!(f, "cannot read an entry of the project: {error}"),
            Self::NoProject => write!(f, "not a Live Home 3D project: no project.xml"),
            Self::NotUtf8 => write!(f, "project.xml is not UTF-8"),
            Self::Xml(error) => write!(f, "project.xml is not well-formed: {error}"),
            Self::Unexpected(what) => write!(f, "unexpected in project.xml: {what}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        Self::Zip(error)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<roxmltree::Error> for Error {
    fn from(error: roxmltree::Error) -> Self {
        Self::Xml(error)
    }
}

/// What a project holds, before any conversion: the writer, and how many objects of each class.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Inventory {
    /// The application that wrote the file (`generator`).
    pub generator: String,
    /// LH3D's serialisation version (`serializeVersion`).
    pub serialize_version: String,
    /// The number of objects of each class.
    pub classes: BTreeMap<String, usize>,
}

impl Lh3dFile {
    /// Reads a `.lhzd` from its bytes.
    ///
    /// # Errors
    /// Not a zip, no `project.xml`, or `project.xml` not UTF-8.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        let mut xml = None;
        let mut files = BTreeMap::new();
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name()?.into_owned();
            let mut content = Vec::new();
            entry.read_to_end(&mut content)?;
            if name == "project.xml" {
                xml = Some(String::from_utf8(content).map_err(|_| Error::NotUtf8)?);
            } else {
                files.insert(name, content);
            }
        }
        Ok(Self {
            xml: xml.ok_or(Error::NoProject)?,
            files,
        })
    }

    /// The text of `project.xml`.
    #[must_use]
    pub fn xml(&self) -> &str {
        &self.xml
    }

    /// Another entry of the archive (`Images/…`, `Meshes/…`), by its path.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }

    /// The paths of the archive's other entries.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// The writer and the count of objects per class.
    ///
    /// # Errors
    /// `project.xml` is not well-formed.
    pub fn inventory(&self) -> Result<Inventory, Error> {
        let document = roxmltree::Document::parse(&self.xml)?;
        let root = document.root_element();
        let mut inventory = Inventory {
            generator: root.attribute("generator").unwrap_or_default().to_owned(),
            serialize_version: root
                .attribute("serializeVersion")
                .unwrap_or_default()
                .to_owned(),
            classes: BTreeMap::new(),
        };
        for node in root.descendants() {
            if let Some(class) = node.attribute("class") {
                *inventory.classes.entry(class.to_owned()).or_default() += 1;
            }
        }
        Ok(inventory)
    }
}
