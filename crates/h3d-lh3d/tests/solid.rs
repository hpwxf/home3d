//! The user's project in 3D (journal/D-008): every wall a solid, every wall and slab closed, facing out. Skips
//! without `projects/`.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_lh3d::{Lh3dFile, import};

#[test]
fn the_user_project_builds_closed_solids() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no project in projects/");
        return;
    };
    let imported = import(&Lh3dFile::read(&std::fs::read(path).unwrap()).unwrap()).unwrap();
    let project = &imported.bundle.project;
    let started = std::time::Instant::now();
    let all = h3d_core::solid::project(project);
    let elapsed = started.elapsed();
    let (mut solids, mut open, mut missing) = (0, Vec::new(), Vec::new());
    for (level, level_solids) in project.levels().zip(&all) {
        // Every wall long enough to join has a solid (journal/D-008).
        missing.extend(
            level
                .walls
                .iter()
                .filter(|wall| wall.length().in_metres() > h3d_core::plan::joins::NODE_TOLERANCE)
                .filter(|wall| level_solids.of(wall.id).next().is_none())
                .map(|wall| wall.id.short()),
        );
        let elements = level.walls.iter().map(|wall| Some(wall.id)).chain([None]);
        for element in elements {
            let mut mesh = h3d_core::solid::Mesh::default();
            for part in level_solids.parts.iter().filter(|p| p.element == element) {
                mesh.append(&part.mesh);
            }
            if mesh.is_empty() {
                continue;
            }
            solids += 1;
            if !mesh.is_closed(1e-9) || !mesh.normals_agree() || mesh.volume() <= 0.0 {
                open.push(element.map_or_else(|| "a slab".to_owned(), h3d_core::Id::short));
            }
        }
    }
    // Openings left uncut: on a wall whose two sides share no stretch of the axis (an irregular footprint, step 2),
    // a reserve for step 4's cleanup of imported walls (journal/D-008).
    let uncut: Vec<String> = project
        .levels()
        .zip(&all)
        .flat_map(|(level, solids)| {
            level
                .openings
                .iter()
                .filter(|opening| {
                    !solids
                        .of(opening.wall)
                        .any(|part| part.surface == h3d_core::solid::Surface::Reveal)
                })
                .map(|opening| opening.id.short())
        })
        .collect();
    // Every room its floor, but where its level's slab openings cover it whole; every roof with faces drawn.
    let mut floorless = 0;
    for (level, solids) in project.levels().zip(&all) {
        let voids: Vec<Vec<glam::DVec2>> = level
            .slab_openings
            .iter()
            .map(|opening| opening.outline.points().to_vec())
            .collect();
        for room in &level.rooms {
            let left: f64 =
                h3d_core::plan::shapes::difference(&[room.outline.points().to_vec()], &voids)
                    .iter()
                    .map(h3d_core::plan::Shape::area)
                    .sum();
            let floored = solids.of(room.id).next().is_some();
            assert_eq!(
                floored,
                left > 1e-6,
                "room {}: a floor where it is not a void",
                room.id.short()
            );
            floorless += usize::from(!floored);
        }
        for roof in level
            .roofs
            .iter()
            .filter(|roof| !roof.imported_faces.is_empty())
        {
            assert!(
                solids.of(roof.id).next().is_some(),
                "roof {} is drawn",
                roof.id.short()
            );
        }
    }
    let openings: usize = project.levels().map(|level| level.openings.len()).sum();
    eprintln!("{} of {openings} openings uncut: {uncut:?}", uncut.len());
    eprintln!("{floorless} rooms wholly over slab openings");
    let triangles: usize = all.iter().map(h3d_core::solid::Solids::triangles).sum();
    eprintln!("{solids} solids, {triangles} triangles, built in {elapsed:?}");
    assert_eq!(missing, Vec::<String>::new(), "walls without a solid");
    assert_eq!(open, Vec::<String>::new(), "open or inside out");
}
