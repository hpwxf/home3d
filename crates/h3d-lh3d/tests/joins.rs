//! Our wall joins (journal/D-007) against the corners LH3D computed: on the invented fixture, then on the user's
//! project when it is present.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_core::Length;
use h3d_lh3d::{Lh3dFile, import};

const TOLERANCE: Length = Length::metres(0.01);

#[test]
fn the_fixture_corners_are_read_and_matched() {
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd()).unwrap()).unwrap();
    let [corners] = &imported.corners[..] else {
        panic!("{:?}", imported.corners)
    };
    let (start, end) = (corners.start.unwrap(), corners.end.unwrap());
    // Seen along the wall, which runs east: its left is north.
    assert!(start.left.y > start.right.y && end.left.y > end.right.y);
    let comparison =
        h3d_lh3d::joins::compare(&imported.bundle.project, &imported.corners, TOLERANCE);
    assert_eq!(
        (comparison.corners, comparison.within),
        (4, 4),
        "{comparison:?}"
    );
}

/// Prints the outliers: run with `--nocapture` to read them.
#[test]
fn the_user_project_joins_like_lh3d() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no project in projects/");
        return;
    };
    let imported = import(&Lh3dFile::read(&std::fs::read(path).unwrap()).unwrap()).unwrap();
    let comparison =
        h3d_lh3d::joins::compare(&imported.bundle.project, &imported.corners, TOLERANCE);
    eprintln!(
        "{} of {} corners within {:.0} mm ({:.1} %)",
        comparison.within,
        comparison.corners,
        TOLERANCE.in_metres() * 1000.0,
        comparison.ratio() * 100.0
    );
    for outlier in &comparison.outliers {
        eprintln!(
            "  {} {}: {:.1} mm off",
            outlier.wall,
            outlier.corner,
            outlier.distance().in_metres() * 1000.0
        );
    }
    assert!(comparison.corners > 0);
    assert!(comparison.ratio() >= 0.95, "{:.3}", comparison.ratio());
}

/// The plan of every level of the user's project, drawn: how long it takes, how much it holds.
#[test]
fn the_user_project_draws() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no project in projects/");
        return;
    };
    let imported = import(&Lh3dFile::read(&std::fs::read(path).unwrap()).unwrap()).unwrap();
    let started = std::time::Instant::now();
    let drawings: Vec<_> = imported
        .bundle
        .project
        .levels()
        .map(|level| h3d_core::plan::drawing(level, h3d_core::plan::Symbols::French))
        .collect();
    let elapsed = started.elapsed();
    let triangles: usize = drawings
        .iter()
        .flat_map(|d| &d.items)
        .map(|item| match &item.primitive {
            h3d_core::plan::Primitive::Fill { triangles, .. } => triangles.indices.len() / 3,
            _ => 0,
        })
        .sum();
    let items: usize = drawings.iter().map(|d| d.items.len()).sum();
    eprintln!(
        "{} levels drawn in {:.1} ms: {items} items, {triangles} triangles",
        drawings.len(),
        elapsed.as_secs_f64() * 1000.0
    );
    assert!(drawings.iter().all(|d| d.bounds().is_some()));
}
