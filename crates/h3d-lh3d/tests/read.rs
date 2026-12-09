//! Reading a `.lhzd` (lot 1d): the archive, `project.xml`, and the inventory of its object classes.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_lh3d::{CONVERTED, Error, Lh3dFile, SKIPPED};

#[test]
fn the_fixture_reads() {
    let file = Lh3dFile::read(&common::fixture_lhzd()).unwrap();
    assert!(file.xml().contains("serializeVersion=\"335\""));
    // Two images, the car's mesh, a material script and its texture.
    assert_eq!(file.paths().count(), 5);
    assert!(
        file.file("Images/plan_{00000000-0000-4000-8000-0000000000a3}.png")
            .is_some()
    );

    let inventory = file.inventory().unwrap();
    assert_eq!(inventory.serialize_version, "335");
    assert_eq!(inventory.classes["Wall"], 5);
    assert_eq!(inventory.classes["RoofSide"], 4);
    assert_eq!(inventory.classes["Sprite"], 2);
}

#[test]
fn every_fixture_class_is_known() {
    let inventory = Lh3dFile::read(&common::fixture_lhzd())
        .unwrap()
        .inventory()
        .unwrap();
    for class in inventory.classes.keys() {
        assert!(
            CONVERTED.contains(&class.as_str()) || SKIPPED.contains(&class.as_str()),
            "{class} is neither converted nor skipped"
        );
    }
}

#[test]
fn what_is_not_a_project_says_so() {
    assert!(matches!(Lh3dFile::read(b"not a zip"), Err(Error::Zip(_))));
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("readme.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(matches!(Lh3dFile::read(&bytes), Err(Error::NoProject)));
}

/// The user's project, when present: it reads, and every class in it is either converted or skipped on purpose.
/// Prints the inventory, which stays on the user's machine.
#[test]
fn the_user_project_reads_and_every_class_is_known() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no .lhzd in projects/");
        return;
    };
    let file = Lh3dFile::read(&std::fs::read(&path).unwrap()).unwrap();
    let inventory = file.inventory().unwrap();
    eprintln!("{inventory:#?}");
    let unknown: Vec<&String> = inventory
        .classes
        .keys()
        .filter(|class| !CONVERTED.contains(&class.as_str()) && !SKIPPED.contains(&class.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "classes neither converted nor skipped: {unknown:?}"
    );
}
