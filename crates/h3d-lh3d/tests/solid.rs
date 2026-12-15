//! The user's project in 3D (journal/D-008): every wall a solid, every wall and slab closed, facing out. Skips
//! without `projects/`.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_core::model::FillingKind;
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
    let all = h3d_core::solid::project(
        project,
        &imported.bundle.files,
        &h3d_core::library::Library::default(),
    );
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
    let uncut = uncut_openings(project, &all);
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
    let meshes = meshes_drawn(project, &all);
    let (milliseconds, hits, rays) = time_taps(&all);
    eprintln!("a tap's ray through every level: {milliseconds:.2} ms ({hits} of {rays} hit)");
    let roof_windows = roof_windows_cut(project, &all);
    eprintln!("{roof_windows} roof windows cut");
    eprintln!("{meshes} meshes drawn");
    let openings: usize = project.levels().map(|level| level.openings.len()).sum();
    assert_eq!(uncut, Vec::<String>::new(), "openings uncut, of {openings}");
    eprintln!("{floorless} rooms wholly over slab openings");
    let triangles: usize = all.iter().map(h3d_core::solid::Solids::triangles).sum();
    eprintln!("{solids} solids, {triangles} triangles, built in {elapsed:?}");
    assert_eq!(missing, Vec::<String>::new(), "walls without a solid");
    assert_eq!(open, Vec::<String>::new(), "open or inside out");
}

/// How many objects, doors and windows with a mesh are drawn with it, not a box (journal/D-008); panics on one that
/// is not.
fn meshes_drawn(project: &h3d_core::Project, all: &[h3d_core::solid::Solids]) -> usize {
    let mut meshes = 0;
    for (level, solids) in project.levels().zip(all) {
        let with_mesh = level
            .objects
            .iter()
            // The importer's meshes; a tree it made ours is the library's (lot 5e).
            .filter(|object| matches!(object.asset, Some(h3d_core::model::AssetRef::Bundle(_))))
            .map(|object| object.id)
            .chain(
                level
                    .openings
                    .iter()
                    .filter(|opening| opening.filling.asset.is_some())
                    .map(|opening| opening.id),
            )
            .chain(
                level
                    .roofs
                    .iter()
                    .flat_map(|roof| &roof.windows)
                    .filter(|window| window.asset.is_some())
                    .map(|window| window.id),
            );
        for element in with_mesh {
            // A box stands in without a colour; a mesh's parts have their materials'.
            assert!(
                solids.of(element).any(|part| part.colour.is_some()),
                "element {} drawn with its mesh, not a box",
                element.short()
            );
            meshes += 1;
        }
        // Every door and window has its mesh, within its opening along its wall, give or take a frame.
        for opening in level
            .openings
            .iter()
            .filter(|o| o.filling.kind != FillingKind::None)
        {
            assert!(
                opening.filling.asset.is_some(),
                "opening {} has its mesh",
                opening.id.short()
            );
            let (Some(wall), Some(extent)) = (level.wall(opening.wall), opening.extent()) else {
                continue;
            };
            let along = |p: glam::DVec3| (p.truncate() - wall.start).dot(wall.direction());
            let (from, to) = (
                extent.start.in_metres(),
                (extent.start + extent.width).in_metres(),
            );
            let positions = solids.of(opening.id).flat_map(|part| &part.mesh.positions);
            for &p in positions {
                assert!(
                    along(p) > from - FRAME && along(p) < to + FRAME,
                    "opening {}: its mesh past its ends",
                    opening.id.short()
                );
            }
        }
    }
    meshes
}

/// How far a door's or window's frame may reach past its opening, metres.
const FRAME: f64 = 0.05;

/// How long a tap's ray takes, milliseconds, from above every level down through the middle of the house, against
/// every level's triangles, as the app searches them; how many of the rays met something, of how many.
fn time_taps(all: &[h3d_core::solid::Solids]) -> (f64, usize, u32) {
    let (low, high) = all
        .iter()
        .filter_map(h3d_core::solid::Solids::bounds)
        .reduce(|(l, h), (a, b)| (l.min(a), h.max(b)))
        .expect("the house has solids");
    let started = std::time::Instant::now();
    let rays = 20;
    let mut hits = 0;
    for i in 0..rays {
        let t = f64::from(i) / f64::from(rays);
        let origin = glam::DVec3::new(
            low.x + (high.x - low.x) * t,
            f64::midpoint(low.y, high.y),
            high.z + 10.0,
        );
        let direction = glam::DVec3::new(0.2, 0.1, -1.0).normalize();
        // Every level searched, as the app does, the nearest hit kept.
        let nearest = all
            .iter()
            .filter_map(|solids| solids.hit(origin, direction))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        hits += usize::from(nearest.is_some());
    }
    (
        started.elapsed().as_secs_f64() * 1e3 / f64::from(rays),
        hits,
        rays,
    )
}

/// How many roof windows there are, each over its roof and cutting it, its mesh within its outline (journal/D-005,
/// R5): a segment square to it through its middle meets its roof uncut, and no face of its roof cut; its mesh, laid
/// in its plane, lies within its outline give or take a frame. Panics on one that does not.
fn roof_windows_cut(project: &h3d_core::Project, all: &[h3d_core::solid::Solids]) -> usize {
    let elevations: Vec<_> = std::iter::once(h3d_core::Length::ZERO)
        .chain(project.storeys.iter().map(|s| s.elevation))
        .collect();
    let floors: Vec<_> = std::iter::once(None)
        .chain(project.storeys.iter().map(|s| s.floor.as_ref()))
        .collect();
    let mut count = 0;
    for (index, (level, solids)) in project.levels().zip(all).enumerate() {
        let elevation = elevations[index].in_metres();
        // The level with its roofs whole: what the windows lie over.
        let mut uncut_level = level.clone();
        uncut_level
            .roofs
            .iter_mut()
            .for_each(|roof| roof.windows.clear());
        let uncut = h3d_core::solid::level(
            &uncut_level,
            elevations[index],
            floors[index],
            &std::collections::BTreeMap::new(),
            &project.materials,
            &h3d_core::library::Library::default(),
        );
        for roof in &level.roofs {
            for window in &roof.windows {
                let short = window.id.short();
                let points: Vec<glam::DVec3> = window
                    .outline
                    .iter()
                    .map(|p| *p + glam::DVec3::Z * elevation)
                    .collect();
                #[expect(clippy::cast_precision_loss, reason = "a handful of points")]
                let middle = points.iter().sum::<glam::DVec3>() / points.len() as f64;
                let normal = (0..points.len())
                    .map(|i| (points[i] - middle).cross(points[(i + 1) % points.len()] - middle))
                    .sum::<glam::DVec3>()
                    .normalize();
                let (from, to) = (middle - normal * 0.3, middle + normal * 0.3);
                assert!(
                    uncut.of(roof.id).any(|part| crosses(&part.mesh, from, to)),
                    "roof window {short} lies over its roof"
                );
                assert!(
                    !solids.of(roof.id).any(|part| crosses(&part.mesh, from, to)),
                    "roof window {short} opens its roof"
                );
                // Its mesh, laid in its plane, within its outline.
                let along = (points[1] - points[0]).normalize();
                let across = normal.cross(along);
                let laid = |p: glam::DVec3| {
                    glam::DVec2::new((p - middle).dot(along), (p - middle).dot(across))
                };
                let (low, high) = points.iter().fold(
                    (glam::DVec2::INFINITY, glam::DVec2::NEG_INFINITY),
                    |(l, h), &p| (l.min(laid(p)), h.max(laid(p))),
                );
                let mut mesh = solids
                    .of(window.id)
                    .flat_map(|part| &part.mesh.positions)
                    .peekable();
                assert!(mesh.peek().is_some(), "roof window {short} has its mesh");
                for &p in mesh {
                    let q = laid(p);
                    assert!(
                        q.cmpge(low - FRAME).all() && q.cmple(high + FRAME).all(),
                        "roof window {short}: its mesh past its outline"
                    );
                }
                count += 1;
            }
        }
    }
    count
}

/// The openings a segment across meets a wall through, at their middle and mid-height (journal/D-008, R4).
fn uncut_openings(project: &h3d_core::Project, all: &[h3d_core::solid::Solids]) -> Vec<String> {
    let elevations =
        std::iter::once(0.0).chain(project.storeys.iter().map(|s| s.elevation.in_metres()));
    let mut uncut = Vec::new();
    for ((level, solids), elevation) in project.levels().zip(all).zip(elevations) {
        for opening in &level.openings {
            let (Some(wall), Some(extent)) = (level.wall(opening.wall), opening.extent()) else {
                continue;
            };
            // A wall bound to a roof rises to its underside, above the heights it keeps (lot 11c: a gable's wall put
            // with its eaves' heights holds the gable's window).
            let top = if wall.roof.is_some() {
                f64::INFINITY
            } else {
                wall.height_start
                    .in_metres()
                    .min(wall.height_end.in_metres())
            };
            let along = extent.start.in_metres() + extent.width.in_metres() / 2.0;
            let height = elevation
                + f64::midpoint(
                    extent.sill.in_metres().max(0.0),
                    extent.head.in_metres().min(top),
                );
            let middle = (wall.start + wall.direction() * along).extend(height);
            let across =
                wall.direction().perp().extend(0.0) * (wall.thickness.in_metres() / 2.0 + 0.3);
            let mut walls = level.walls.iter().flat_map(|w| solids.of(w.id));
            if walls.any(|part| crosses(&part.mesh, middle - across, middle + across)) {
                uncut.push(opening.id.short());
            }
        }
    }
    uncut
}

/// Whether the segment from `a` to `b` meets a triangle of `mesh` (Möller and Trumbore).
fn crosses(mesh: &h3d_core::solid::Mesh, from: glam::DVec3, to: glam::DVec3) -> bool {
    let direction = to - from;
    mesh.corners().any(|[first, second, third]| {
        let (edge1, edge2) = (second - first, third - first);
        let normal = direction.cross(edge2);
        let det = edge1.dot(normal);
        if det.abs() < 1e-15 {
            return false;
        }
        let offset = from - first;
        let along1 = offset.dot(normal) / det;
        let turn = offset.cross(edge1);
        let along2 = direction.dot(turn) / det;
        let at = edge2.dot(turn) / det;
        (0.0..=1.0).contains(&along1)
            && along2 >= 0.0
            && along1 + along2 <= 1.0
            && (0.0..=1.0).contains(&at)
    })
}
