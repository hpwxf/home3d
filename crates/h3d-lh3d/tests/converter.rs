//! The `lh3d2home3d` converter and its debug drawings (lot 1h), on the invented fixture.

mod common;

use std::process::Command;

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

#[test]
fn the_converter_writes_a_bundle_and_drawings() {
    let dir = std::env::temp_dir().join(format!("h3d-converter-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("house.lhzd");
    std::fs::write(&input, common::fixture_lhzd()).unwrap();
    let output = dir.join("house.h3d");

    let run = Command::new(env!("CARGO_BIN_EXE_lh3d2home3d"))
        .arg(&input)
        .arg(&output)
        .arg("--svg")
        .arg(dir.join("svg"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(stdout.contains("converted:") && stdout.contains("skipped:"));

    let bundle = h3d_core::Bundle::read(&std::fs::read(&output).unwrap()).unwrap();
    assert_eq!(bundle.project.name, "house");
    assert!(dir.join("svg/site.svg").is_file());
    assert!(dir.join("svg/storey-0 Ground floor.svg").is_file());

    let usage = Command::new(env!("CARGO_BIN_EXE_lh3d2home3d"))
        .output()
        .unwrap();
    assert!(!usage.status.success());
    std::fs::remove_dir_all(&dir).unwrap();
}
