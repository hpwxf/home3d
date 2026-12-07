//! The debug drawings (lot 1h), on the invented fixture; the command line that writes them is tested in `h3d-cli`.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_lh3d::{Lh3dFile, debug_svg, import};

#[test]
fn a_level_draws_what_it_holds() {
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd()).unwrap()).unwrap();
    let level = &imported.bundle.project.storeys[0].level;
    let svg = debug_svg::level(&imported.bundle, level, "Ground floor");
    assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
    // The underlay embedded, the four walls, the room and its area, the measurement's length.
    assert!(svg.contains("data:image/png;base64,"));
    assert_eq!(svg.matches("fill=\"#666666\"").count(), 4);
    assert!(svg.contains("Living room 45.2 m²"));
    assert!(svg.contains("8.00 m"));
}

#[test]
fn an_empty_level_still_draws() {
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd()).unwrap()).unwrap();
    let svg = debug_svg::level(
        &imported.bundle,
        &h3d_core::model::Level::default(),
        "nothing",
    );
    assert!(svg.contains("nothing: empty"));
}
