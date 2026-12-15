//! The repository's `assets/` read as a library (journal/D-004, D-011): every export describes itself
//! and has its picture, as the app will read it.

use std::path::{Path, PathBuf};

use h3d_core::library::{AssetKind, Library, Placement, PlanSymbol};

/// Every file under `dir`, as its path below `base` and its bytes.
fn files(base: &Path, dir: &Path, found: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(dir).expect("assets/ reads").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(base, &path, found);
        } else {
            let relative = path.strip_prefix(base).expect("below the base");
            let relative = relative.to_string_lossy().replace('\\', "/");
            found.push((relative, std::fs::read(&path).expect("a file reads")));
        }
    }
}

#[test]
fn the_repository_s_assets_form_a_library() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    let (library, issues) = Library::read(found);
    assert!(issues.is_empty(), "{issues:?}");
    assert!(!library.is_empty());
    for asset in library.assets() {
        assert!(asset.picture.is_some(), "{}: no picture", asset.name);
        assert!(!asset.category.is_empty(), "{}: in no category", asset.name);
    }
    for (kit, label) in [
        ("door-kit", "Door"),
        ("window-kit", "Window"),
        // A garage door's and a window on a slope's (lot G2).
        ("sectional-door-kit", "Sectional door"),
        ("roof-window-kit", "Roof window"),
    ] {
        let asset = library.get(kit).unwrap_or_else(|| panic!("{kit}"));
        assert_eq!(asset.category, ["openings"]);
        assert_eq!(asset.metadata.kind, AssetKind::Kit);
        assert_eq!(asset.metadata.label, label);
        let sizes = asset.metadata.kit.expect("a kit's sizes");
        assert!(sizes.frame.in_metres() > 0.0, "{kit}: its frame's width");
    }
    // The trees the user asked for (2026-12-09), each a tree of the site, round in plan but the hedge, light enough
    // for a garden of them on the iPad.
    for tree in [
        "broadleaf-tree",
        "large-oak",
        "weeping-willow",
        "conifer",
        "fruit-tree",
        "shrub",
        "hedge",
    ] {
        let asset = library.get(tree).unwrap_or_else(|| panic!("{tree}"));
        assert_eq!(asset.metadata.kind, AssetKind::Tree, "{tree}");
        assert_eq!(asset.metadata.placement, Placement::Site, "{tree}");
        let round = asset.metadata.symbol == PlanSymbol::Round;
        assert_eq!(round, tree != "hedge", "{tree}");
        let triangles = triangles(&asset.export);
        assert!(triangles <= TREE_TRIANGLES, "{tree}: {triangles} triangles");
    }
    // Where the fixtures go: on a wall's face at their height (metres), under the ceiling.
    let wall = |height: f64| Placement::Wall {
        height: h3d_core::Length::metres(height),
    };
    for (name, placement, symbol) in [
        ("socket", wall(0.3), PlanSymbol::Box),
        ("switch", wall(1.1), PlanSymbol::Box),
        ("wall-cabinet", wall(1.45), PlanSymbol::Box),
        ("boiler", wall(1.2), PlanSymbol::Box),
        ("wall-light", wall(1.8), PlanSymbol::Box),
        ("ceiling-light", Placement::Ceiling, PlanSymbol::Round),
        ("wc", Placement::Floor, PlanSymbol::Box),
        ("fridge", Placement::Floor, PlanSymbol::Box),
        ("bed", Placement::Floor, PlanSymbol::Box),
        ("table", Placement::Floor, PlanSymbol::Box),
        ("chair", Placement::Floor, PlanSymbol::Box),
        ("sofa", Placement::Floor, PlanSymbol::Box),
        ("desk", Placement::Floor, PlanSymbol::Box),
        ("wardrobe", Placement::Floor, PlanSymbol::Box),
        ("carport", Placement::Site, PlanSymbol::Box),
        ("pond", Placement::Site, PlanSymbol::Box),
        ("garden-bench", Placement::Floor, PlanSymbol::Box),
        ("log-pile", Placement::Site, PlanSymbol::Box),
        ("swing-gate", Placement::Site, PlanSymbol::Box),
        ("sliding-gate", Placement::Site, PlanSymbol::Box),
        // The garden's structures and table of step 9 (lot G1).
        ("glazed-carport", Placement::Site, PlanSymbol::Box),
        ("pergola", Placement::Site, PlanSymbol::Box),
        ("garden-table", Placement::Floor, PlanSymbol::Box),
        ("compact-car", Placement::Site, PlanSymbol::Box),
        // Laid on a roof's slope (lot 9t).
        ("solar-panel", Placement::Slope, PlanSymbol::Box),
    ] {
        let asset = library.get(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(asset.metadata.placement, placement, "{name}");
        assert_eq!(asset.metadata.symbol, symbol, "{name}");
    }
}

#[test]
fn the_repository_s_sectional_kit_builds_a_garage_door() {
    // A garage door 3 m by 2.25 m in a wall, its leaf sectional, built from the repository's kit: its frame on its
    // outline, its sections across it.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    let (library, _) = Library::read(found);
    let wall = h3d_core::model::Wall {
        id: h3d_core::Id::from_u128(1),
        start: glam::DVec2::ZERO,
        end: glam::DVec2::new(6.0, 0.0),
        thickness: h3d_core::Length::metres(0.25),
        height_start: h3d_core::Length::metres(2.6),
        height_end: h3d_core::Length::metres(2.6),
        materials: h3d_core::model::WallMaterials::default(),
        apex: None,
        closes: None,
        roof: None,
    };
    let mut door = h3d_core::model::Opening::new(
        h3d_core::Id::from_u128(2),
        &wall,
        h3d_core::model::FillingKind::Door,
        h3d_core::Length::metres(1.0),
    );
    door.position = h3d_core::Length::metres(1.0);
    door.outline =
        h3d_core::geometry::Polygon::rectangle(glam::DVec2::ZERO, glam::DVec2::new(3.0, 2.25));
    door.filling.leaf_kind = h3d_core::model::LeafKind::Sectional;
    let level = h3d_core::model::Level {
        walls: vec![wall],
        openings: vec![door],
        ..h3d_core::model::Level::default()
    };
    let solids = h3d_core::solid::level(
        &level,
        h3d_core::Length::ZERO,
        None,
        &std::collections::BTreeMap::new(),
        &[],
        &library,
    );
    let parts: Vec<_> = solids.of(h3d_core::Id::from_u128(2)).collect();
    let (low, high) = parts.iter().filter_map(|part| part.mesh.bounds()).fold(
        (glam::DVec3::MAX, glam::DVec3::MIN),
        |(low, high), (l, h)| (low.min(l), high.max(h)),
    );
    assert!(
        (low.x - 1.0).abs() < 1e-6 && (high.x - 4.0).abs() < 1e-6,
        "{low} {high}"
    );
    assert!(
        low.z.abs() < 1e-6 && (high.z - 2.25).abs() < 1e-6,
        "{low} {high}"
    );
    // Its frame's three parts; four sections, 2.2 m under a head of 5 cm, each its panel, two ribs and a seam; a
    // grip's plate and grip on each face.
    assert_eq!(parts.len(), 3 + 4 * 4 + 2 * 2);
}

/// The most triangles a tree may have (`assets/src/_lib/h3d_trees.py`'s budget).
const TREE_TRIANGLES: usize = 3000;

/// How many triangles an export holds.
fn triangles(export: &[u8]) -> usize {
    let gltf = gltf::Gltf::from_slice(export).expect("a glTF binary");
    gltf.document
        .meshes()
        .flat_map(|mesh| mesh.primitives())
        .map(|primitive| {
            primitive.indices().map_or_else(
                || {
                    primitive
                        .get(&gltf::Semantic::Positions)
                        .map_or(0, |a| a.count())
                },
                |a| a.count(),
            ) / 3
        })
        .sum()
}

#[test]
fn every_catalogue_asset_draws() {
    // Each asset placed alone, at its own size: drawn with its mesh's parts, not a box (journal/D-011).
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    let (library, _) = Library::read(found);
    let mut drawn = 0;
    for asset in library
        .assets()
        .filter(|asset| asset.metadata.kind != AssetKind::Kit)
    {
        // Its box stretched, as a user resizes it: the mesh fills it.
        let size = asset
            .size()
            .unwrap_or_else(|| panic!("{}: no triangle", asset.name))
            * glam::DVec3::new(1.5, 0.8, 1.2);
        let level = h3d_core::model::Level {
            objects: vec![h3d_core::model::Object {
                id: h3d_core::Id::from_u128(1),
                name: asset.metadata.label.clone(),
                asset: Some(h3d_core::model::AssetRef::Library(asset.name.clone())),
                position: glam::DVec3::ZERO,
                rotation: h3d_core::Angle::ZERO,
                size,
                tilt: h3d_core::units::Angle::ZERO,
            }],
            ..h3d_core::model::Level::default()
        };
        let solids = h3d_core::solid::level(
            &level,
            h3d_core::Length::ZERO,
            None,
            &std::collections::BTreeMap::new(),
            &[],
            &library,
        );
        assert!(
            solids.parts.iter().any(|part| part.colour.is_some()),
            "{}: drawn as a box",
            asset.name
        );
        let (low, high) = solids.bounds().expect("drawn");
        assert!(
            ((high - low) - size).abs().max_element() < 1e-4 * size.max_element(),
            "{}: {} != {size}",
            asset.name,
            high - low
        );
        drawn += 1;
    }
    assert!(drawn >= 40, "{drawn} assets drawn");
}

/// An asset placed alone at its own size, at the origin, as the 3D view draws it.
fn drawn_alone(library: &Library, name: &str) -> (glam::DVec3, h3d_core::solid::Solids) {
    let size = library
        .get(name)
        .unwrap_or_else(|| panic!("{name}"))
        .size()
        .unwrap_or_else(|| panic!("{name}: no triangle"));
    let level = h3d_core::model::Level {
        objects: vec![h3d_core::model::Object {
            id: h3d_core::Id::from_u128(1),
            name: String::new(),
            asset: Some(h3d_core::model::AssetRef::Library(name.to_owned())),
            position: glam::DVec3::ZERO,
            rotation: h3d_core::Angle::ZERO,
            size,
            tilt: h3d_core::units::Angle::ZERO,
        }],
        ..h3d_core::model::Level::default()
    };
    let solids = h3d_core::solid::level(
        &level,
        h3d_core::Length::ZERO,
        None,
        &std::collections::BTreeMap::new(),
        &[],
        library,
    );
    (size, solids)
}

#[test]
fn the_garden_s_structures_are_roofed_as_named() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    let (library, _) = Library::read(found);
    // The glazed carport's roof is glass, seen through, curved across its width: its upper face, seen from the
    // front, an arc whose top is over the middle, every point of it above the chord of its neighbours.
    let (size, solids) = drawn_alone(&library, "glazed-carport");
    let glass: Vec<_> = solids
        .parts
        .iter()
        .filter(|part| part.colour.is_some_and(|colour| colour.a < 0.9))
        .collect();
    assert!(!glass.is_empty(), "its glass");
    let mut arc: Vec<(f64, f64)> = glass
        .iter()
        .flat_map(|part| part.mesh.positions.iter().zip(&part.mesh.normals))
        .filter(|(_, normal)| normal.z > 0.5)
        .map(|(point, _)| (point.x, point.z))
        .collect();
    arc.sort_by(|a, b| a.0.total_cmp(&b.0));
    arc.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-3);
    assert!(arc.len() >= 8, "an arc of {} points", arc.len());
    let top = arc
        .iter()
        .copied()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("points");
    assert!(
        top.0.abs() < 0.1 * size.x,
        "its top over the middle: {top:?}"
    );
    assert!(
        (top.1 - size.z).abs() < 0.02,
        "the glass on top: {top:?} in {size}"
    );
    for (x, z) in [arc[0], arc[arc.len() - 1]] {
        assert!(top.1 - z > 0.3, "an edge below the top: {x}, {z}");
    }
    assert!(
        arc[arc.len() - 1].0 - arc[0].0 > 0.9 * size.x,
        "the glass across its width"
    );
    for points in arc.windows(3) {
        let [(x0, z0), (x1, z1), (x2, z2)] = [points[0], points[1], points[2]];
        let chord = z0 + (z2 - z0) * (x1 - x0) / (x2 - x0);
        assert!(z1 > chord + 1e-4, "curved at {x1}: {z1} <= {chord}");
    }
    // The pergola's roof is tiled on two slopes: terracotta courses on top, as many facing left as right, each
    // facing up at about its pitch (30 degrees, a course a little flatter); a ridge tile, on neither.
    let (size, solids) = drawn_alone(&library, "pergola");
    let tiles: Vec<_> = solids
        .parts
        .iter()
        .filter(|part| {
            part.colour
                .is_some_and(|colour| colour.r > 1.5 * colour.g && colour.r > 2.0 * colour.b)
        })
        .collect();
    assert!(!tiles.is_empty(), "its tiles");
    let top = tiles
        .iter()
        .filter_map(|part| part.mesh.bounds())
        .map(|(_, high)| high.z)
        .fold(f64::MIN, f64::max);
    assert!(
        (top - size.z).abs() < 0.02,
        "the tiles on top: {top} in {size}"
    );
    // Which way a course faces: the slope of its upper faces, the same for all of them, or none.
    let facing = |part: &h3d_core::solid::Part| {
        let slopes: Vec<f64> = part
            .mesh
            .normals
            .iter()
            .filter(|normal| normal.z > 0.5)
            .map(|normal| normal.x / normal.z)
            .collect();
        let first = *slopes.first()?;
        slopes
            .iter()
            .all(|slope| (slope - first).abs() < 1e-6)
            .then_some(first)
    };
    let slopes: Vec<f64> = tiles.iter().filter_map(|part| facing(part)).collect();
    let left = slopes.iter().filter(|slope| **slope < 0.0).count();
    let right = slopes.iter().filter(|slope| **slope > 0.0).count();
    assert!(left >= 3 && left == right, "two slopes: {left} and {right}");
    for slope in slopes {
        let pitch = slope.abs().atan().to_degrees();
        assert!(pitch > 20.0 && pitch < 32.0, "a course at {pitch} degrees");
    }
}

#[test]
fn the_car_lies_along_y_facing_its_front() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    let (library, _) = Library::read(found);
    // The car lies along y, as LH3D's do, its front facing -y as every asset's; at a compact car's size.
    let car = library.get("compact-car").unwrap();
    let size = car.size().unwrap();
    assert!(
        size.y > 4.0
            && size.y < 4.4
            && size.x > 1.6
            && size.x < 2.0
            && size.z > 1.4
            && size.z < 1.6,
        "{size}"
    );
    let level = h3d_core::model::Level {
        objects: vec![h3d_core::model::Object {
            id: h3d_core::Id::from_u128(1),
            name: String::new(),
            asset: Some(h3d_core::model::AssetRef::Library("compact-car".to_owned())),
            position: glam::DVec3::ZERO,
            rotation: h3d_core::Angle::ZERO,
            size,
            tilt: h3d_core::units::Angle::ZERO,
        }],
        ..h3d_core::model::Level::default()
    };
    let solids = h3d_core::solid::level(
        &level,
        h3d_core::Length::ZERO,
        None,
        &std::collections::BTreeMap::new(),
        &[],
        &library,
    );
    // Its headlamps, the palest parts, at its front.
    let lamp = h3d_core::model::Colour::linear([0.95, 0.95, 0.9, 1.0]);
    let lamps: Vec<_> = solids
        .parts
        .iter()
        .filter(|part| {
            part.colour
                .is_some_and(|colour| (colour.r - lamp.r).abs() < 0.01)
        })
        .filter_map(|part| part.mesh.bounds())
        .collect();
    assert!(!lamps.is_empty(), "its headlamps");
    assert!(
        lamps.iter().all(|(_, high)| high.y < -size.y / 2.0 + 0.1),
        "at its front, -y"
    );
}
