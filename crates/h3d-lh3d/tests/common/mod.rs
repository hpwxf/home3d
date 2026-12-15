//! Shared by the importer's tests: the synthetic fixture zipped as a `.lhzd`, and the user's real project when it is
//! present (never committed, `AGENTS.md`).

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses part of this module: an expectation would fail in some of them"
)]

use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};

/// The fixture's `project.xml`, an invented house.
pub const FIXTURE_XML: &str = include_str!("../fixtures/house.xml");

/// The fixture's material script: one textured datablock.
const MATERIALS: &str = r#"{ "pbs": { "{00000000-0000-4000-8000-0000000000b1}": {
    "li3d_names": "\"Tiles/Fixture\"", "li3d_tilesize": [2.0, 2.0],
    "diffuse": { "value": [1, 1, 1], "texture": "tiles/tiles.png" } } } }"#;

/// The fixture as `.lhzd` bytes, with an image per underlay, a mesh for the car and a textured material.
pub fn fixture_lhzd() -> Vec<u8> {
    fixture_lhzd_with(FIXTURE_XML)
}

/// [`fixture_lhzd`], its `project.xml` replaced by `xml`.
pub fn fixture_lhzd_with(xml: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let entries: [(&str, &[u8]); 6] = [
        ("project.xml", xml.as_bytes()),
        (
            "Images/site_{00000000-0000-4000-8000-0000000000a1}.png",
            b"\x89PNG site",
        ),
        (
            "Images/plan_{00000000-0000-4000-8000-0000000000a3}.png",
            b"\x89PNG plan",
        ),
        (
            "Meshes/car_{00000000-0000-4000-8000-0000000000a2}.mesh",
            b"not an Ogre mesh",
        ),
        // One textured material, 2 m tiles, which the south wall dresses its faces in.
        ("Materials/scripts/fixture.mat_json", MATERIALS.as_bytes()),
        (
            "Materials/textures/tiles/tiles.png",
            h3d_core::sample::SITE_PLAN_PNG,
        ),
    ];
    for (name, bytes) in entries {
        zip.start_file(name, stored).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The user's project: the first `.lhzd` in `projects/`, if any. Tests that use it skip without it.
pub fn user_project() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects");
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "lhzd")
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The repository's own library (`assets/`, journal/D-011), read as the app reads one.
pub fn repository_library() -> h3d_core::library::Library {
    fn files(base: &Path, dir: &Path, found: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).expect("assets/ reads").flatten() {
            let path = entry.path();
            if path.is_dir() {
                files(base, &path, found);
            } else {
                let relative = path.strip_prefix(base).expect("below the base");
                found.push((
                    relative.to_string_lossy().replace('\\', "/"),
                    std::fs::read(&path).expect("a file reads"),
                ));
            }
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    h3d_core::library::Library::read(found).0
}
