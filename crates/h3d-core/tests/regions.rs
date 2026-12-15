//! The regions the user's walls enclose (lot 9d): the extension redrawn by hand in the reproduction of 2026-12-09,
//! where Room > Fill from the walls failed, is enclosed. Skips without `projects/expectations.toml` or without its
//! `[extension]` section, which holds the walls (never committed, `AGENTS.md`).

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use glam::DVec2;
use h3d_core::id::Id;
use h3d_core::model::{Level, Wall, WallMaterials};
use h3d_core::plan::regions::{enclosed, gaps};
use h3d_core::units::Length;

#[derive(Debug, serde::Deserialize)]
struct Extension {
    /// Each wall as its axis's start `x`, `y`, its end `x`, `y` and its thickness, metres.
    walls: Vec<[f64; 5]>,
    /// A point inside it, where the fill was tapped.
    inside: [f64; 2],
}

#[derive(Debug, serde::Deserialize)]
struct Expectations {
    extension: Option<Extension>,
}

#[test]
fn the_user_s_extension_redrawn_is_enclosed() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/expectations.toml");
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("skipped: no projects/expectations.toml");
        return;
    };
    let Some(extension) = toml::from_str::<Expectations>(&text).unwrap().extension else {
        eprintln!("skipped: no [extension] in projects/expectations.toml");
        return;
    };
    let walls = extension
        .walls
        .iter()
        .zip(1..)
        .map(|(&[x0, y0, x1, y1, thickness], n)| Wall {
            id: Id::from_u128(n),
            start: DVec2::new(x0, y0),
            end: DVec2::new(x1, y1),
            thickness: Length::metres(thickness),
            height_start: Length::metres(2.0),
            height_end: Length::metres(2.0),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        })
        .collect();
    let level = Level {
        walls,
        ..Level::default()
    };
    let inside = DVec2::from(extension.inside);
    assert!(
        enclosed(&level, inside).is_some(),
        "it leaks at {:?}",
        gaps(&level, inside)
    );
}
