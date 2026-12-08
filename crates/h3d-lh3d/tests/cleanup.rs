//! The cleanup of the user's walls (journal/D-new-editing, lot 4f): each wall's footprint a plain shape afterwards, a
//! simple polygon overlapping none of its neighbours'. Skips without `projects/`; its counts live in
//! `projects/expectations.toml`.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_core::edit::{Edit, History, LevelRef};
use h3d_core::model::Level;
use h3d_core::plan::{footprints, shapes};
use h3d_lh3d::{Lh3dFile, import};

/// The cleanup's counts on the user's project, before and after it.
#[derive(Debug, serde::Deserialize)]
struct Counts {
    /// Pairs of walls whose footprints overlap, as imported.
    walls_overlapping: usize,
}

#[derive(Debug, serde::Deserialize)]
struct Expectations {
    cleanup: Counts,
}

/// The pairs of `level`'s walls whose footprints overlap by more than a square millimetre, and its walls whose
/// footprint is not a simple polygon. (A footprint at a node of three walls may well be concave: its centre point.)
fn irregular(level: &Level) -> (usize, usize) {
    let footprints = footprints(&level.walls);
    let outlines: Vec<Vec<glam::DVec2>> = footprints
        .iter()
        .map(|f| f.outline().points().to_vec())
        .collect();
    let mut overlapping = 0;
    for (a, outline) in outlines.iter().enumerate() {
        for other in &outlines[a + 1..] {
            let area: f64 =
                shapes::intersection(std::slice::from_ref(outline), std::slice::from_ref(other))
                    .iter()
                    .map(shapes::Shape::area)
                    .sum();
            if area > 1e-6 {
                overlapping += 1;
            }
        }
    }
    let crossed = footprints
        .iter()
        .filter(|f| !f.outline().is_simple())
        .count();
    (overlapping, crossed)
}

#[test]
fn cleaned_walls_have_plain_footprints() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no .lhzd in projects/");
        return;
    };
    let Ok(text) = std::fs::read_to_string(path.with_file_name("expectations.toml")) else {
        eprintln!("skipped: no projects/expectations.toml");
        return;
    };
    let imported = import(&Lh3dFile::read(&std::fs::read(&path).unwrap()).unwrap()).unwrap();
    let mut project = imported.bundle.project.clone();
    let count = |project: &h3d_core::Project| {
        project
            .levels()
            .map(irregular)
            .fold((0, 0), |(a, b), (c, d)| (a + c, b + d))
    };
    let before = count(&project);
    eprintln!("before the cleanup: {before:?}");
    let levels = (0..=project.storeys.len())
        .filter_map(|i| LevelRef::at(&project, i))
        .collect();
    let mut history = History::default();
    history
        .apply(&mut project, &Edit::CleanUpWalls { levels })
        .unwrap();
    let after = count(&project);
    eprintln!("after: {after:?}");
    let expected: Expectations = toml::from_str(&text).unwrap();
    assert_eq!(before, (expected.cleanup.walls_overlapping, 0));
    assert_eq!(after, (0, 0));
    // One undo gives the import back.
    history.undo(&mut project);
    assert_eq!(project, imported.bundle.project);
}
