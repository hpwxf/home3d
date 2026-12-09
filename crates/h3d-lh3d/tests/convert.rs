//! Converting a project's structure (lot 1e), on the invented fixture and, when present, on the user's project
//! against the values LH3D displays, kept in `projects/expectations.toml` (never committed).

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_core::model::{FillingKind, RoofSideKind};
use h3d_lh3d::{Lh3dFile, import};

fn fixture() -> h3d_lh3d::Import {
    import(&Lh3dFile::read(&common::fixture_lhzd()).unwrap()).unwrap()
}

#[test]
fn the_fixture_structure_converts() {
    let imported = fixture();
    let project = &imported.bundle.project;
    assert_eq!(project.validate(), Vec::new(), "{:#?}", imported.report);
    assert_eq!(project.site.walls.len(), 1);
    assert_eq!(project.storeys.len(), 1);

    let storey = &project.storeys[0];
    assert_eq!(storey.name, "Ground floor");
    assert!((storey.height.in_metres() - 2.7).abs() < 1e-9);
    let floor = storey.floor.as_ref().unwrap();
    assert!((floor.outline.area() - 48.0).abs() < 1e-9);

    let level = &storey.level;
    assert_eq!(level.walls.len(), 4);
    let east = &level.walls[1];
    assert!(east.start.distance(glam::DVec2::new(8.0, 0.0)) < 1e-6);
    assert!(east.end.distance(glam::DVec2::new(8.0, 6.0)) < 1e-6);
    assert!((east.height_end.in_metres() - 2.5).abs() < 1e-9);
}

#[test]
fn openings_sit_in_their_walls() {
    let project = fixture().bundle.project;
    let level = &project.storeys[0].level;
    assert_eq!(level.openings.len(), 3);

    let door = &level.openings[0];
    assert_eq!(door.filling.kind, FillingKind::Door);
    assert_eq!(door.filling.name, "Front door");
    let extent = door.extent().unwrap();
    assert!((extent.start.in_metres() - 2.0).abs() < 1e-9);
    assert!((extent.width.in_metres() - 0.9).abs() < 1e-9);
    assert!(extent.sill.in_metres().abs() < 1e-9);

    let window = &level.openings[1];
    assert_eq!(window.filling.kind, FillingKind::Window);
    assert_eq!(window.wall, level.walls[1].id);
    let extent = window.extent().unwrap();
    assert!((extent.start.in_metres() - 2.0).abs() < 1e-6);
    assert!((extent.sill.in_metres() - 0.9).abs() < 1e-9);
    assert!((extent.head.in_metres() - 2.1).abs() < 1e-9);

    // The back door, listed by no wall: placed in the north wall, which runs from x = 8 to x = 0.
    let back = &level.openings[2];
    assert_eq!(back.wall, level.walls[2].id);
    let extent = back.extent().unwrap();
    assert!((extent.start.in_metres() - 3.0).abs() < 1e-6, "{extent:?}");
}

#[test]
fn openings_hang_as_their_lh3d_symbol_shows() {
    use h3d_core::model::{HingeEnd, WallFace};
    // LH3D hangs a door at the opening's own `-x`, at its `+x` when the opening is mirrored (its contour starts at
    // its far end), and opens it towards the side its symbol's rectangle lies on (docs/lh3d-format.md). The
    // fixture's front door opens into the house, its back door, mirrored, out of it; its window has two leaves.
    let imported = fixture();
    let ground = &imported.bundle.project.storeys[0].level;
    let named = |name: &str| {
        ground
            .openings
            .iter()
            .find(|o| o.filling.name == name)
            .unwrap()
    };
    let front = &named("Front door").filling;
    assert_eq!(
        (
            front.leaf.hinges,
            front.leaf.opens,
            front.leaves,
            front.sliding
        ),
        (HingeEnd::Start, WallFace::Left, 1, false)
    );
    let back = &named("Back door").filling;
    assert_eq!(
        (back.leaf.hinges, back.leaf.opens),
        (HingeEnd::End, WallFace::Right)
    );
    let window = &named("Window").filling;
    assert_eq!((window.leaves, window.sliding), (2, false));
}

#[test]
fn rooms_and_roofs() {
    let imported = fixture();
    let level = &imported.bundle.project.storeys[0].level;
    assert_eq!(level.rooms.len(), 1, "the ceiling slab is not a room");
    assert!((level.rooms[0].area() - 7.8 * 5.8).abs() < 1e-9);
    assert_eq!(level.rooms[0].name, "Living room");

    let roof = &level.roofs[0];
    assert!((roof.base.in_metres() - 2.5).abs() < 1e-9);
    assert_eq!(roof.sides.len(), 4);
    match roof.sides[0].kind {
        RoofSideKind::Slope { pitch } => assert!((pitch.in_degrees() - 35.0).abs() < 1e-3),
        other => panic!("side 0 should slope, is {other:?}"),
    }
    assert_eq!(roof.sides[1].kind, RoofSideKind::Gable);
    assert_eq!(roof.imported_faces.len(), 1);
    assert!(
        roof.imported_faces[0]
            .points
            .iter()
            .all(|p| (p.z - 2.5).abs() < 1e-9)
    );
}

#[test]
fn what_is_left_out_is_counted() {
    let report = fixture().report;
    assert_eq!(report.skipped.get("Sprite: out of scope for now"), None);
    assert_eq!(report.converted["Sprite (as a broadleaf tree)"], 2);
    assert_eq!(
        report.skipped["RoomSlab ceilings: derived from the storey"],
        1
    );
    assert_eq!(report.converted["Wall"], 5);
    assert_eq!(report.notes.len(), 4, "{:#?}", report.notes);
    assert!(report.notes.iter().any(|note| note.contains("by geometry")));
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("bounding box stands in"))
    );
}

#[test]
fn a_sprite_becomes_a_tree_of_its_size() {
    // LH3D's upright picture of a tree, 4 m across in plan, its picture 5.5 m high: our broadleaf tree in its place
    // (journal/D-new-asset-library).
    let imported = fixture();
    let tree = imported
        .bundle
        .project
        .site
        .objects
        .iter()
        .find(|object| object.name == "Tree 1")
        .expect("the sprite imported as an object");
    assert_eq!(
        tree.asset,
        Some(h3d_core::model::AssetRef::Library(
            h3d_lh3d::TREE_ASSET.to_owned()
        ))
    );
    assert!(
        (tree.size - glam::DVec3::new(4.0, 4.0, 5.5)).length() < 1e-9,
        "{}",
        tree.size
    );
    assert!(
        (tree.position - glam::DVec3::new(12.0, 8.0, 0.0)).length() < 1e-9,
        "{}",
        tree.position
    );
    // Drawn with the tree of the repository's library, not a box.
    let library = common::repository_library();
    let solids =
        h3d_core::solid::project(&imported.bundle.project, &imported.bundle.files, &library);
    assert!(
        solids[0].of(tree.id).any(|part| part.colour.is_some()),
        "its mesh drawn"
    );
    // A sprite whose size LH3D does not give: a common tree's, the report saying what was missing.
    let common = imported
        .bundle
        .project
        .site
        .objects
        .iter()
        .find(|object| object.name == "Tree 2")
        .expect("the second sprite");
    assert!((common.size - glam::DVec3::new(5.0, 5.0, 7.0)).length() < 1e-9);
    assert!(imported.report.notes.iter().any(|note| {
        note.contains("its plan symbol's rectangle and its picture's height not given")
    }));
}

#[test]
fn the_report_counts_hangings_not_read() {
    // The window's symbol shows no swing; the doors' do (journal/D-005, R-new-hanging).
    let imported = fixture();
    let notes = &imported.report.notes;
    assert!(
        notes
            .iter()
            .any(|note| note.starts_with("doors and windows whose hanging was not read: 1 ")),
        "{notes:#?}"
    );
    // Without a mesh, no hanging is kept for one.
    assert!(
        imported
            .bundle
            .project
            .levels()
            .flat_map(|level| &level.openings)
            .all(|opening| opening.filling.mesh_hanging.is_none())
    );
}

#[test]
fn measurements_underlays_and_north() {
    let imported = fixture();
    let project = &imported.bundle.project;
    assert!((project.north.in_radians() - 0.5).abs() < 1e-12);

    let site = &project.site.underlays[0];
    assert_eq!(site.centre, glam::DVec2::new(5.0, 2.0));
    assert_eq!(site.size, glam::DVec2::new(30.0, 20.0));
    let level = &project.storeys[0].level;
    let plan = &level.underlays[0];
    assert_eq!(plan.centre, glam::DVec2::new(4.0, 3.0));
    assert!((plan.opacity - 0.5).abs() < 1e-12);
    assert!(imported.bundle.files.contains_key(&plan.image));

    let measurement = &level.measurements[0];
    assert!((measurement.length().in_metres() - 8.0).abs() < 1e-9);
    assert!((measurement.offset.in_metres() + 0.5).abs() < 1e-12);
    assert_eq!(
        measurement.bindings[0].map(|b| b.element),
        Some(level.walls[0].id)
    );
    assert_eq!(measurement.bindings[1], None);
}

#[test]
fn the_car_keeps_its_place_and_size() {
    let imported = fixture();
    let car = imported
        .bundle
        .project
        .site
        .objects
        .iter()
        .find(|object| object.name == "Car")
        .expect("the car");
    assert_eq!(car.position, glam::DVec3::new(11.0, 2.0, 0.0));
    assert!((car.rotation.in_degrees() - 90.0).abs() < 1e-4);
    // The fixture's mesh is not a real Ogre mesh: the bounding box LH3D records stands in.
    assert!(car.asset.is_none());
    assert!((car.size - glam::DVec3::new(4.7, 1.85, 1.45)).length() < 1e-9);
}

#[test]
fn an_import_saves_as_a_bundle() {
    let bundle = fixture().bundle;
    let bytes = bundle.write().unwrap();
    assert_eq!(h3d_core::Bundle::read(&bytes).unwrap(), bundle);
}

/// The values LH3D displays for the user's house, kept out of the repository.
#[derive(Debug, serde::Deserialize)]
struct Expectations {
    storeys: usize,
    /// Room areas as LH3D labels them, square metres, to one decimal.
    room_areas: Vec<f64>,
    /// The dimension lines' lengths as LH3D labels them, metres, to two decimals.
    measurements: Vec<f64>,
    /// How many objects (furniture, the car) the project places.
    objects: usize,
    /// How many roof windows (windows, glazed bays) its roofs hold.
    roof_windows: usize,
    /// How many flat panels (solar panels) it holds.
    panels: usize,
    /// How many trees LH3D draws as pictures (`Sprite`), ours once imported (lot 5e); absent, not checked.
    #[serde(default)]
    trees: Option<usize>,
    /// How many doors and windows hang as the import could not read (lot 5c); absent, not checked.
    #[serde(default)]
    hangings_unread: Option<usize>,
    /// How many materials its elements' own texture transforms make (lot 4k): their tile sizes differing from their
    /// materials', or turned; absent, not checked.
    #[serde(default)]
    texture_variants: Option<usize>,
}

#[test]
fn the_user_project_matches_what_lh3d_displays() {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no .lhzd in projects/");
        return;
    };
    let expectations_path = path.with_file_name("expectations.toml");
    let Ok(text) = std::fs::read_to_string(&expectations_path) else {
        eprintln!("skipped: no projects/expectations.toml");
        return;
    };
    let expected: Expectations = toml::from_str(&text).unwrap();
    let imported = import(&Lh3dFile::read(&std::fs::read(&path).unwrap()).unwrap()).unwrap();
    eprintln!("{:#?}", imported.report);
    let project = &imported.bundle.project;

    assert_eq!(project.storeys.len(), expected.storeys);
    let areas: Vec<f64> = project
        .levels()
        .flat_map(|level| level.rooms.iter().map(h3d_core::model::Room::area))
        .collect();
    for area in &expected.room_areas {
        assert!(
            areas.iter().any(|a| (a - area).abs() < 0.05 + 1e-9),
            "no room of {area} m² among {areas:?}"
        );
    }
    let lengths: Vec<f64> = project
        .levels()
        .flat_map(|level| level.measurements.iter().map(|m| m.length().in_metres()))
        .collect();
    for length in &expected.measurements {
        assert!(
            lengths.iter().any(|l| (l - length).abs() < 0.005 + 1e-9),
            "no measurement of {length} m among {lengths:?}"
        );
    }
    assert!(
        imported.bundle.write().is_ok(),
        "the import saves as a bundle"
    );
    // An element's own texture scale read as its tile size: a factor once made the main roof's tiles 2.56 times too
    // large, with four variants more.
    if let Some(variants) = expected.texture_variants {
        assert_eq!(
            imported
                .report
                .converted
                .get("Material (an element's own texture scale or turn)")
                .copied()
                .unwrap_or_default(),
            variants
        );
    }
    if let Some(unread) = expected.hangings_unread {
        let note = format!("doors and windows whose hanging was not read: {unread} ");
        assert!(
            imported.report.notes.iter().any(|n| n.starts_with(&note)),
            "{note} expected: {:#?}",
            imported.report.notes
        );
    }
    // LH3D's pieces of furniture, apart from its trees, which become ours (lot 5e).
    let (trees, objects): (Vec<_>, Vec<_>) = project
        .levels()
        .flat_map(|level| &level.objects)
        .partition(|object| matches!(object.asset, Some(h3d_core::model::AssetRef::Library(_))));
    assert_eq!(objects.len(), expected.objects);
    if let Some(expected) = expected.trees {
        assert_eq!(trees.len(), expected);
    }
    assert!(
        objects.iter().all(|object| object.asset.is_some()),
        "every object's mesh converts: {:#?}",
        imported.report.notes
    );
    let roof_windows: Vec<_> = project
        .levels()
        .flat_map(|level| &level.roofs)
        .flat_map(|roof| &roof.windows)
        .collect();
    assert_eq!(roof_windows.len(), expected.roof_windows);
    assert!(
        roof_windows.iter().all(|window| window.asset.is_some()),
        "every roof window's mesh converts: {:#?}",
        imported.report.notes
    );
    let panels = project
        .levels()
        .map(|level| level.panels.len())
        .sum::<usize>();
    assert_eq!(panels, expected.panels);
    let invalid: Vec<_> = project.validate();
    assert!(invalid.is_empty(), "{invalid:#?}");
}

#[test]
fn a_slot_s_own_texture_transform_is_read() {
    // The fixture's east wall dresses both faces in its one textured material (2 m tiles): its left face in tiles of
    // 0.5 by 0.25 m, turned a quarter; its right face in the material's own tile, as LH3D writes it: as it is.
    let imported = fixture();
    let project = &imported.bundle.project;
    let tiles: h3d_core::Id = "{00000000-0000-4000-8000-0000000000b1}".parse().unwrap();
    let east = &project.storeys[0].level.walls[1];
    assert_eq!(east.materials.right, Some(tiles));
    let left = east.materials.left.unwrap();
    assert_ne!(left, tiles, "its own variant");
    let variant = project.materials.iter().find(|m| m.id == left).unwrap();
    let texture = variant.texture.as_ref().unwrap();
    assert!(
        (texture.size - glam::DVec2::new(0.5, 0.25)).length() < 1e-12,
        "{texture:?}"
    );
    // Turned a quarter on the face: along it, the picture runs down, one copy (0.25 m down the picture) for each
    // 0.25 m along the face; the front end divides the face's metres by the tile (0.5 m across) first.
    let [u, v] = texture.transform;
    let down_per_metre = v[0] / texture.size.x;
    assert!(
        u[0].abs() < 1e-12 && (down_per_metre - 4.0).abs() < 1e-12,
        "{texture:?}"
    );
    // Both kept: the material, its variant, and no other (slot `_5`, transformed too, is not read); the report counts
    // the variant.
    assert_eq!(project.materials.len(), 2, "{:#?}", project.materials);
    assert!(project.materials.iter().any(|m| m.id == tiles));
    assert!(
        imported
            .report
            .converted
            .get("Material (an element's own texture scale or turn)")
            == Some(&1),
        "{:#?}",
        imported.report
    );
}
