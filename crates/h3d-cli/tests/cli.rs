//! The `home3d` command line, run as a user would, on the importer's invented fixture.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURE_XML: &str = include_str!("../../h3d-lh3d/tests/fixtures/house.xml");

/// A fresh directory holding the fixture as `house.lhzd`.
fn workspace(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("home3d-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("project.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(FIXTURE_XML.as_bytes()).unwrap();
    std::fs::write(dir.join("house.lhzd"), zip.finish().unwrap().into_inner()).unwrap();
    dir
}

fn home3d(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_home3d"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The version, then the build identifier (journal/D-012), which this test builds from the very tree it
/// checks out: inside a checkout with `git` at hand, a short hash, `-dirty` or not, so a build script that cannot read
/// this checkout fails here rather than showing the version alone; outside a checkout, or without `git`, nothing. An
/// identifier imposed through the environment is taken as is.
#[test]
fn version_names_the_build() {
    let dir = workspace("version");
    let out = home3d(&dir, &["--version"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout.trim_end();
    let version = concat!("home3d ", env!("CARGO_PKG_VERSION"));
    assert_eq!(
        line,
        format!("{version} {}", env!("H3D_BUILD_ID")).trim_end()
    );
    if std::env::var_os("H3D_BUILD_ID").is_some() {
        return;
    }
    let git = Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    let checkout = git
        && Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.git")
            .exists();
    let id = line
        .strip_prefix(version)
        .and_then(|rest| rest.strip_prefix(' '));
    assert_eq!(
        id.is_some(),
        checkout,
        "an identifier exactly inside a checkout: {line}"
    );
    if let Some(id) = id {
        let hash = id.strip_suffix("-dirty").unwrap_or(id);
        assert!(
            hash.len() >= 7 && hash.chars().all(|c| c.is_ascii_hexdigit()),
            "a short commit hash: {id}"
        );
    }
}

#[test]
fn help_prints_and_writes_nothing() {
    let dir = workspace("help");
    for args in [
        &["--help"][..],
        &["import", "--help"],
        &["import", "house.lhzd", "--help"],
    ] {
        let out = home3d(&dir, args);
        assert!(out.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("Usage:"),
            "{args:?}"
        );
    }
    assert_eq!(files(&dir), ["house.lhzd"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn import_writes_beside_the_input_and_refuses_to_overwrite() {
    let dir = workspace("import");
    let first = home3d(&dir, &["import", "house.lhzd", "--svg", "svg"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let report = String::from_utf8_lossy(&first.stdout);
    assert!(report.contains("converted:") && report.contains("skipped:"));
    assert!(report.contains("joins: 4 of 4 corners"), "{report}");
    let bundle = h3d_core::Bundle::read(&std::fs::read(dir.join("house.h3d")).unwrap()).unwrap();
    assert_eq!(bundle.project.name, "house");
    assert!(dir.join("svg/storey-0 Ground floor.svg").is_file());

    let again = home3d(&dir, &["import", "house.lhzd"]);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("--force"));
    assert!(
        home3d(&dir, &["import", "house.lhzd", "--force"])
            .status
            .success()
    );
    assert!(
        home3d(&dir, &["import", "house.lhzd", "-o", "other.h3d"])
            .status
            .success()
    );
    assert!(dir.join("other.h3d").is_file());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn info_describes_a_bundle() {
    let dir = workspace("info");
    assert!(home3d(&dir, &["import", "house.lhzd"]).status.success());
    let out = home3d(&dir, &["info", "house.h3d"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("Ground floor") && text.contains("4 walls"),
        "{text}"
    );

    // Sizes depend on the zip library's compression, not on home3d: left out of the snapshot.
    insta::assert_snapshot!(without_sizes(&text));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn info_counts_roof_windows_and_panels() {
    // A reserve from lots 3j and 3l: the sample's roof given two windows, its first floor a panel.
    let dir = workspace("info-roofs");
    let mut bundle = h3d_core::sample::bundle();
    let level = bundle
        .project
        .storeys
        .iter_mut()
        .map(|storey| &mut storey.level)
        .find(|level| !level.roofs.is_empty())
        .unwrap();
    // A triangle of the roof's first face: in its plane, as a roof window or a panel lies.
    let triangle = level.roofs[0].imported_faces[0].points[..3].to_vec();
    for n in 0..2 {
        level.roofs[0].windows.push(h3d_core::model::RoofWindow {
            id: h3d_core::Id::from_u128(0x5c0 + n),
            name: String::new(),
            outline: triangle.clone(),
            asset: None,
        });
    }
    level.panels.push(h3d_core::model::Panel {
        id: h3d_core::Id::from_u128(0x9a0),
        name: String::new(),
        face: triangle,
        thickness: h3d_core::Length::metres(0.04),
        materials: h3d_core::model::PanelMaterials::default(),
    });
    std::fs::write(dir.join("sample.h3d"), bundle.write().unwrap()).unwrap();
    let out = home3d(&dir, &["info", "sample.h3d"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    // Each level its own: the roof's level two windows and a panel, the others none.
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.contains(" walls, "))
        .collect();
    let roof = lines
        .iter()
        .filter(|line| line.contains("1 roofs, 2 roof windows, ") && line.ends_with(" 1 panels"));
    assert_eq!(roof.count(), 1, "{text}");
    let others = lines
        .iter()
        .filter(|line| line.contains(" 0 roof windows, ") && line.ends_with(" 0 panels"));
    assert_eq!(others.count(), lines.len() - 1, "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn drawing_writes_an_svg_or_a_pdf() {
    let dir = workspace("drawing");
    let out = home3d(
        &dir,
        &[
            "drawing",
            "house.lhzd",
            "--level",
            "Ground floor",
            "--scale",
            "100",
            "--paper",
            "a3",
            "--date",
            "2026-12-10",
            "-o",
            "plan.svg",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = std::fs::read_to_string(dir.join("plan.svg")).unwrap();
    assert!(
        svg.starts_with("<svg") && svg.contains("width=\"420mm\""),
        "{svg}"
    );
    for text in [
        "Level: Ground floor",
        "Scale 1:100",
        "2026-12-10",
        ">house<",
    ] {
        assert!(svg.contains(text), "{text}");
    }
    // A bundle too, the first storey by default, portrait.
    assert!(home3d(&dir, &["import", "house.lhzd"]).status.success());
    let out = home3d(
        &dir,
        &["drawing", "house.h3d", "--portrait", "-o", "first.svg"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = std::fs::read_to_string(dir.join("first.svg")).unwrap();
    assert!(svg.contains("width=\"297mm\""), "A3 by default, upright");

    // A storey by its number from 0, as `import --svg` names them.
    let out = home3d(
        &dir,
        &["drawing", "house.h3d", "--level", "0", "-o", "numbered.svg"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = std::fs::read_to_string(dir.join("numbered.svg")).unwrap();
    assert!(svg.contains("Level: Ground floor"));

    // A level that is not there names those that are; a view too large says by how much; no other format.
    let out = home3d(
        &dir,
        &["drawing", "house.h3d", "--level", "Attic", "-o", "x.svg"],
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("site, 0 Ground floor"));
    let out = home3d(
        &dir,
        &["drawing", "house.h3d", "--scale", "1", "-o", "x.svg"],
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("at 1:1 the view needs"));
    let out = home3d(&dir, &["drawing", "house.h3d", "-o", "x.dwg"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains(".svg or .pdf"));
    // As PDF, by its extension.
    let out = home3d(&dir, &["drawing", "house.h3d", "-o", "plan.PDF"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        std::fs::read(dir.join("plan.PDF"))
            .unwrap()
            .starts_with(b"%PDF-")
    );
    assert!(!dir.join("x.svg").exists() && !dir.join("x.dwg").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn drawing_writes_a_section() {
    let dir = workspace("section");
    assert!(home3d(&dir, &["import", "house.lhzd"]).status.success());
    // By its plane's two points in plan, looking to the left of the first to the second.
    let out = home3d(
        &dir,
        &[
            "drawing",
            "house.h3d",
            "--section",
            "-1,2,9,2",
            "--scale",
            "50",
            "-o",
            "section.svg",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = std::fs::read_to_string(dir.join("section.svg")).unwrap();
    assert!(
        svg.contains(">Section<") && svg.contains(">+0.00<"),
        "{svg}"
    );
    let out = home3d(
        &dir,
        &["drawing", "house.h3d", "--section", "1,2,3", "-o", "x.svg"],
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("x0,y0,x1,y1"));
    // Numbers that are not, a depth behind the plane, and a level beside a section are refused.
    for args in [
        &["--section", "nan,0,1,0"][..],
        &["--section", "0,0,1,0", "--depth", "-1"],
        &["--section", "0,0,1,0", "--level", "0"],
    ] {
        let mut all = vec!["drawing", "house.h3d", "-o", "x.svg"];
        all.extend_from_slice(args);
        let out = home3d(&dir, &all);
        assert!(!out.status.success(), "{args:?}");
    }
    assert!(!dir.join("x.svg").exists());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn drawing_writes_an_elevation() {
    let dir = workspace("elevation");
    assert!(home3d(&dir, &["import", "house.lhzd"]).status.success());
    // The façade facing south, the site's elements with it: titled by the point it faces, the fixture's north being
    // turned (its plan's `-y` faces south-west).
    let out = home3d(
        &dir,
        &[
            "drawing",
            "house.h3d",
            "--elevation",
            "south",
            "--site",
            "-o",
            "south.svg",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = std::fs::read_to_string(dir.join("south.svg")).unwrap();
    assert!(
        svg.contains(">South-west elevation<") && svg.contains(">+0.00<"),
        "{svg}"
    );
    // Not with a section or a level; `--site` not for a plan.
    for args in [
        &["--elevation", "south", "--section", "0,0,1,0"][..],
        &["--elevation", "south", "--level", "0"],
        &["--site"],
    ] {
        let mut all = vec!["drawing", "house.h3d", "-o", "x.svg"];
        all.extend_from_slice(args);
        assert!(!home3d(&dir, &all).status.success(), "{args:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn drawing_writes_a_roof_plan() {
    let dir = workspace("roof-plan");
    assert!(home3d(&dir, &["import", "house.lhzd"]).status.success());
    // The fixture's roofs from above, titled, north shown as a plan's.
    let out = home3d(
        &dir,
        &["drawing", "house.h3d", "--roof-plan", "-o", "roofs.svg"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = std::fs::read_to_string(dir.join("roofs.svg")).unwrap();
    assert!(
        svg.contains(">Roof plan<") && svg.contains(">N<") && svg.contains("stroke-width=\"0.18\""),
        "{svg}"
    );
    // Not with a level, a section, an elevation, nor the site's elements.
    for args in [
        &["--roof-plan", "--level", "0"][..],
        &["--roof-plan", "--section", "0,0,1,0"],
        &["--roof-plan", "--elevation", "south"],
        &["--roof-plan", "--site"],
    ] {
        let mut all = vec!["drawing", "house.h3d", "-o", "x.svg"];
        all.extend_from_slice(args);
        assert!(!home3d(&dir, &all).status.success(), "{args:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn mistakes_are_errors() {
    let dir = workspace("errors");
    assert!(!home3d(&dir, &[]).status.success());
    assert!(
        !home3d(&dir, &["import", "house.lhzd", "--unknown"])
            .status
            .success()
    );
    assert!(!home3d(&dir, &["import", "missing.lhzd"]).status.success());
    assert_eq!(files(&dir), ["house.lhzd"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `text` with every `(N KiB)` replaced by `(… KiB)`.
fn without_sizes(text: &str) -> String {
    text.lines()
        .map(|line| match (line.rfind('('), line.strip_suffix(" KiB)")) {
            (Some(open), Some(_)) => format!("{}(… KiB)", &line[..open]),
            _ => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}
