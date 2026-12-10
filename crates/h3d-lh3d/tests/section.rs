//! Sections of the user's house (journal/D-new-drawings, lot 6d): every wall and slab a plane through its middle
//! crosses closes, so that it is filled; an imported roof's faces, which LH3D gives as faces that do not close a
//! volume, and rooms' floors, surfaces, are drawn as lines and left out. Skips without `projects/`; it needs no
//! expected value.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use std::collections::BTreeMap;

use glam::DVec2;
use h3d_core::library::Library;
use h3d_core::section::{Cut, CutPlane, cut};
use h3d_lh3d::{Lh3dFile, import};

#[test]
fn every_wall_and_slab_a_section_crosses_closes() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no .lhzd in projects/");
        return;
    };
    let file = Lh3dFile::read(&std::fs::read(path).unwrap()).unwrap();
    let bundle = import(&file).unwrap().bundle;
    let project = &bundle.project;
    let solids = h3d_core::solid::project(project, &BTreeMap::new(), &Library::default());
    // The storeys' walls' bounds, and the two planes through their middle, across each other.
    let points: Vec<DVec2> = project
        .storeys
        .iter()
        .flat_map(|storey| &storey.level.walls)
        .flat_map(|wall| [wall.start, wall.end])
        .collect();
    let (low, high) = points.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(low, high), &p| (low.min(p), high.max(p)),
    );
    let middle = (low + high) / 2.0;
    let planes = [
        (
            DVec2::new(low.x - 1.0, middle.y),
            DVec2::new(high.x + 1.0, middle.y),
        ),
        (
            DVec2::new(middle.x, high.y + 1.0),
            DVec2::new(middle.x, low.y - 1.0),
        ),
    ];
    let mut open = Vec::new();
    let mut closed = 0;
    for (from, to) in planes {
        let plane = CutPlane {
            from,
            to,
            depth: None,
        };
        for piece in cut(&solids, &plane) {
            let imported_roof = piece.element.is_some_and(|id| {
                project
                    .levels()
                    .flat_map(|level| &level.roofs)
                    .any(|roof| roof.id == id && !roof.imported_faces.is_empty())
            });
            if matches!(piece.cut, Cut::Mesh | Cut::Surface) || imported_roof {
                continue;
            }
            closed += piece.shapes.len();
            if !piece.open.is_empty() {
                open.push((
                    piece.cut,
                    piece.element.map(|id| what(project, id)),
                    piece.open.len(),
                ));
            }
        }
    }
    assert!(closed > 0, "the planes cross the house");
    assert!(open.is_empty(), "{} pieces open: {open:?}", open.len());
}

/// What `id` names, for the report.
fn what(project: &h3d_core::Project, id: h3d_core::Id) -> String {
    for storey in &project.storeys {
        if storey.id == id {
            return "a floor slab".to_owned();
        }
    }
    for level in project.levels() {
        if level.rooms.iter().any(|room| room.id == id) {
            return "a room".to_owned();
        }
        if let Some(roof) = level.roofs.iter().find(|roof| roof.id == id) {
            return format!("a roof ({} imported faces)", roof.imported_faces.len());
        }
        if level.stairs.iter().any(|stair| stair.id == id) {
            return "a stair".to_owned();
        }
    }
    id.short()
}
