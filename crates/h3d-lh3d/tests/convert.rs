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

/// The fixture with its roof as LH3D would write a gable roof over its walls (lot 11c): its outline on the walls'
/// outer faces, 8.2 by 6.2 m, its two slopes at 35° rising from the long sides with their true top faces, a window on
/// the south slope at the roof's mid-thickness, as LH3D places one, and one upright in the east gable, on the wall's
/// axis; `top` moves the south slope's top face up, metres.
fn fixture_with_a_gable_roof(top: f64) -> String {
    let cot: f64 = 1.428_148;
    let (rise, pitch) = (cot.recip(), cot.recip().atan());
    let depth = 0.2 / pitch.cos();
    // A slope's top face in its side's frame: `x` along the edge, `y` inwards, raised `y` times the rise.
    let face = |lift: f64| {
        format!(
            r#"<roofFaces count="1"><_0 segment="0" kind="2" matrix4="1,0,0,0,0,1,0,0,0,{rise},1,{lift},0,0,0,1" height="2.17"><polyContour count="1" _0="-0.4,-0.4,8.6,-0.4,8.6,3.1,-0.4,3.1" /></_0></roofFaces>"#
        )
    };
    let side = |k: usize,
                base: &str,
                orientation: &str,
                length: f64,
                attributes: &str,
                faces: &str| {
        format!(
            r#"<_{k} class="RoofSide" GUID="{{00000000-0000-4000-8000-00000000009{k}}}" roofBasePt0="{base},0" roofBaseOri="{orientation}" roofBaseLen="{length}" roofIndex="{k}"><roofAttributes count="1" _0="{attributes}" />{faces}</_{k}>"#
        )
    };
    let slope = format!("0,{cot},2,0.2,0.4");
    let gable = "1,1,2,0.2,0.4";
    // Tilted from upright onto the slope: a turn of the pitch less a right angle about `x`.
    let (s, c) = ((pitch - std::f64::consts::FRAC_PI_2) / 2.0).sin_cos();
    let up = 1.0;
    let on_slope = format!(
        r#"<_4 class="Opening" GUID="{{00000000-0000-4000-8000-0000000000c0}}" materialContour="F1M0 0 1 0 1 0.8 0 0.8 0 0" thickness="0.2"><place location="{x},{y},{z}" direction="{s},0,0,{c}" /><openingFillings count="1"><_0 class="Window" GUID="{{00000000-0000-4000-8000-0000000000c1}}" customName="Skylight"><place location="{x},{y},{z}" direction="{s},0,0,{c}" /></_0></openingFillings></_4>"#,
        x = 2.0,
        y = -0.1 + up * pitch.cos(),
        z = up * pitch.sin() - depth / 2.0,
    );
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let in_gable = format!(
        r#"<_5 class="Opening" GUID="{{00000000-0000-4000-8000-0000000000c2}}" materialContour="F1M0 0 0.8 0 0.8 0.7 0 0.7 0 0" thickness="0.2"><place location="8,2.7,0.3" direction="0,0,{h},{h}" /><openingFillings count="1"><_0 class="Window" GUID="{{00000000-0000-4000-8000-0000000000c3}}" customName="Gable window"><place location="8,2.7,0.3" direction="0,0,{h},{h}" /></_0></openingFillings></_5>"#
    );
    let roof = format!(
        r#"<_8 class="Roof" GUID="{{00000000-0000-4000-8000-000000000090}}" customName="Roof" soffitType="3" fasciaHeight="0.15" customContour="F1M-0.1 -0.1 8.1 -0.1 8.1 6.1 -0.1 6.1 -0.1 -0.1"><place location="0,0,2.5" direction="0,0,0,1" /><products count="6">{}{}{}{}{on_slope}{in_gable}</products></_8>"#,
        side(0, "-0.1,-0.1", "1,0", 8.2, &slope, &face(top)),
        side(1, "8.1,-0.1", "0,1", 6.2, gable, ""),
        side(2, "8.1,6.1", "-1,0", 8.2, &slope, &face(0.0)),
        side(3, "-0.1,6.1", "0,-1", 6.2, gable, ""),
    );
    let fixture = common::FIXTURE_XML;
    let start = fixture.find(r#"<_8 class="Roof""#).unwrap();
    let end = start + fixture[start..].find("</_8>").unwrap() + "</_8>".len();
    format!("{}{roof}{}", &fixture[..start], &fixture[end..])
}

#[test]
fn an_imported_gambrel_is_generated() {
    // The gable roof's slopes each two segments (journal/D-005, R-new-segments): 60° for 1 m, then 30°, LH3D's faces
    // of both drawn where ours lie; its skylight left out, placed for the 35° slope. Generated, its sides' segments
    // read, its gables closed by walls bound to it.
    let rise = 1.428_148_f64.recip();
    let (steep, gentle) = (60_f64.to_radians().tan(), 30_f64.to_radians().tan());
    let bend = 1.0 / steep;
    let plain = format!(
        r#"<roofFaces count="1"><_0 segment="0" kind="2" matrix4="1,0,0,0,0,1,0,0,0,{rise},1,0,0,0,0,1" height="2.17"><polyContour count="1" _0="-0.4,-0.4,8.6,-0.4,8.6,3.1,-0.4,3.1" /></_0></roofFaces>"#
    );
    let lower = bend;
    let faces = format!(
        r#"<roofFaces count="2"><_0 segment="0" kind="2" matrix4="1,0,0,0,0,1,0,0,0,{steep},1,{l0},0,0,0,1"><polyContour count="1" _0="-0.4,-0.4,8.6,-0.4,8.6,{lower},-0.4,{lower}" /></_0><_1 segment="1" kind="2" matrix4="1,0,0,0,0,1,0,0,0,{gentle},1,{l1},0,0,0,1"><polyContour count="1" _0="-0.4,{lower},8.6,{lower},8.6,3.1,-0.4,3.1" /></_1></roofFaces>"#,
        // In the side's frame: `y` inwards from the outline's edge, where the roof's base is.
        l0 = 0.0,
        l1 = 1.0 - gentle * bend,
    );
    let attributes = r#"<roofAttributes count="1" _0="0,1.428148,2,0.2,0.4" />"#;
    let segments = format!(
        r#"<roofAttributes count="2" _0="0,{},1,0.2,0.4" _1="0,{},2,0.2,0.4" />"#,
        steep.recip(),
        gentle.recip()
    );
    let mut xml = fixture_with_a_gable_roof(0.0);
    assert_eq!(xml.matches(attributes).count(), 2);
    assert_eq!(xml.matches(&plain).count(), 2);
    xml = xml.replace(attributes, &segments).replace(&plain, &faces);
    let roof = xml.find(r#"<_8 class="Roof""#).unwrap();
    let skylight = roof + xml[roof..].find(r#"<_4 class="Opening""#).unwrap();
    let end = skylight + xml[skylight..].find("</_4>").unwrap() + "</_4>".len();
    xml.replace_range(skylight..end, "");
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd_with(&xml)).unwrap()).unwrap();
    let level = &imported.bundle.project.storeys[0].level;
    let roof = &level.roofs[0];
    assert!(
        roof.imported_faces.is_empty(),
        "generated: {:#?}",
        imported.report
    );
    for k in [0, 2] {
        let side = &roof.sides[k];
        assert_eq!(side.above.len(), 1, "side {k}: {side:?}");
        assert!((side.above[0].under.in_metres() - 1.0).abs() < 1e-12);
        let RoofSideKind::Slope { pitch } = side.above[0].kind else {
            panic!("side {k}'s upper segment sloped: {side:?}");
        };
        assert!((pitch.in_degrees() - 30.0).abs() < 1e-9);
    }
    for x in [0.0, 8.0] {
        assert!(
            level.walls.iter().any(|wall| wall.roof == Some(roof.id)
                && (wall.start.x - x).abs() < 1e-9
                && (wall.end.x - x).abs() < 1e-9),
            "a wall at x = {x} bound to the roof"
        );
    }
}

#[test]
fn a_roof_whose_gables_another_closed_is_generated() {
    // Two roofs over the same walls, the second without windows (11c's review): the first closes the gables, its walls
    // bound to it; the second, nothing left to close, is generated all the same, its gables left to the first.
    let xml = fixture_with_a_gable_roof(0.0);
    let start = xml.find(r#"<_8 class="Roof""#).unwrap();
    let end = start + xml[start..].find("</_8>").unwrap() + "</_8>".len();
    let first = &xml[start..end];
    let windows = first.find(r#"<_4 class="Opening""#).unwrap();
    let second = format!(
        "{}</products></_10>",
        first[..windows]
            .replace("<_8 ", "<_10 ")
            .replace(r#"<products count="6">"#, r#"<products count="4">"#)
            .replace("-00000000009", "-0000000000a")
    );
    let xml = format!("{}{second}{}", &xml[..end], &xml[end..]).replacen(
        r#"<products count="10">"#,
        r#"<products count="11">"#,
        1,
    );
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd_with(&xml)).unwrap()).unwrap();
    let level = &imported.bundle.project.storeys[0].level;
    assert_eq!(level.roofs.len(), 2);
    assert_eq!(
        imported.report.converted.get("Roof (generated)"),
        Some(&2),
        "{:#?}",
        imported.report
    );
}

#[test]
fn an_imported_gable_roof_is_generated_with_walls_on_its_gables() {
    let imported = import(
        &Lh3dFile::read(&common::fixture_lhzd_with(&fixture_with_a_gable_roof(0.0))).unwrap(),
    )
    .unwrap();
    let level = &imported.bundle.project.storeys[0].level;
    let roof = &level.roofs[0];
    assert!(
        roof.imported_faces.is_empty(),
        "generated: {:#?}",
        imported.report
    );
    assert_eq!(imported.report.converted.get("Roof (generated)"), Some(&1));
    // Its gables closed: the east and west walls, their outer faces on the gables' edges, raised to it and bound.
    let bound: Vec<_> = level
        .walls
        .iter()
        .filter(|wall| wall.roof == Some(roof.id))
        .collect();
    for x in [0.0, 8.0] {
        assert!(
            bound
                .iter()
                .any(|wall| (wall.start.x - x).abs() < 1e-9 && (wall.end.x - x).abs() < 1e-9),
            "a wall at x = {x} bound to the roof: {bound:#?}"
        );
    }
    // The window on the south slope, placed by the slope's frame: its top face's corners, where the hole square to
    // the slope through LH3D's outline at mid-thickness comes out, 2.1 m along the edge from its first corner.
    let windows: Vec<_> = roof.slope_windows().collect();
    assert_eq!(windows.len(), 1, "{:#?}", imported.report);
    assert!(roof.sides[0].windows.len() == 1, "on the south slope");
    let pitch = 1.428_148_f64.recip().atan();
    let expected = glam::DVec2::new(2.1, 1.0 - 0.1 * pitch.tan());
    assert!(
        (windows[0].offset - expected).length() < 1e-9,
        "{:?}",
        windows[0].offset
    );
    assert!(
        (windows[0].size - glam::DVec2::new(1.0, 0.8)).length() < 1e-9,
        "{:?}",
        windows[0].size
    );
    assert!(roof.windows.is_empty(), "no window left as LH3D placed it");
    // The gable's window, a window of the east wall: 0.8 m wide, from 2.8 m above the floor to 3.5 m.
    let opening = level
        .openings
        .iter()
        .find(|opening| opening.filling.name == "Gable window")
        .expect("the gable's window in its wall");
    let host = level.wall(opening.wall).unwrap();
    assert_eq!(host.roof, Some(roof.id));
    assert_eq!(opening.filling.kind, FillingKind::Window);
    let extent = opening.extent().unwrap();
    assert!((extent.width.in_metres() - 0.8).abs() < 1e-9, "{extent:?}");
    assert!((extent.sill.in_metres() - 2.8).abs() < 1e-9, "{extent:?}");
    assert!((extent.head.in_metres() - 3.5).abs() < 1e-9, "{extent:?}");
    assert_eq!(imported.bundle.project.validate(), Vec::new());
}

#[test]
fn a_roof_unlike_lh3d_s_faces_keeps_them() {
    // The south slope's top face 2 cm higher than its sides give: LH3D's faces kept, the report saying where.
    let imported = import(
        &Lh3dFile::read(&common::fixture_lhzd_with(&fixture_with_a_gable_roof(0.02))).unwrap(),
    )
    .unwrap();
    let roof = &imported.bundle.project.storeys[0].level.roofs[0];
    assert_ne!(roof.imported_faces.len(), 0);
    assert_eq!(roof.windows.len(), 2, "its windows as LH3D placed them");
    assert_eq!(
        imported.report.converted.get("Roof (LH3D's faces kept)"),
        Some(&1)
    );
    assert!(
        imported
            .report
            .notes
            .iter()
            .any(|note| note.contains("LH3D's faces kept") && note.contains("side 0")),
        "{:#?}",
        imported.report.notes
    );
}

#[test]
fn a_roof_reaching_past_lh3d_s_faces_keeps_them() {
    // LH3D's slopes reaching 20 cm past their eaves, where their sides say 40: on our planes, but ours larger (11c's
    // review): LH3D's faces kept.
    let xml = fixture_with_a_gable_roof(0.0).replace(
        "-0.4,-0.4,8.6,-0.4,8.6,3.1,-0.4,3.1",
        "-0.4,-0.2,8.6,-0.2,8.6,3.1,-0.4,3.1",
    );
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd_with(&xml)).unwrap()).unwrap();
    assert_eq!(
        imported.report.converted.get("Roof (LH3D's faces kept)"),
        Some(&1),
        "{:#?}",
        imported.report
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
    assert_eq!(report.notes.len(), 5, "{:#?}", report.notes);
    assert!(report.notes.iter().any(|note| note.contains("by geometry")));
    // Its roof's one face, invented, unlike the roof its sides give: kept, said (lot 11c).
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("LH3D's faces kept"))
    );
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
    // (journal/D-011).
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
    // The window's symbol shows no swing; the doors' do (journal/D-005, R13).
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
    /// How many of its roofs are generated, LH3D's faces dropped (lot 11c); absent, not checked.
    #[serde(default)]
    roofs_generated: Option<usize>,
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

/// The user's project imported and what LH3D displays for it; `None`, said, without them.
fn the_user_s_import() -> Option<(h3d_lh3d::Import, Expectations)> {
    let Some(path) = common::user_project() else {
        eprintln!("skipped: no .lhzd in projects/");
        return None;
    };
    let Ok(text) = std::fs::read_to_string(path.with_file_name("expectations.toml")) else {
        eprintln!("skipped: no projects/expectations.toml");
        return None;
    };
    let imported = import(&Lh3dFile::read(&std::fs::read(&path).unwrap()).unwrap()).unwrap();
    Some((imported, toml::from_str(&text).unwrap()))
}

#[test]
fn the_user_s_roofs_are_generated_as_lh3d_drew_them() {
    // Each of the user's roofs generated from its outline and sides, its top planes, eaves and ridge within a
    // centimetre of LH3D's faces: none kept.
    let Some((imported, expected)) = the_user_s_import() else {
        return;
    };
    let roofs: Vec<_> = imported
        .bundle
        .project
        .levels()
        .flat_map(|level| &level.roofs)
        .collect();
    let generated = roofs
        .iter()
        .filter(|roof| roof.imported_faces.is_empty())
        .count();
    if let Some(expected) = expected.roofs_generated {
        assert_eq!(generated, expected, "{:#?}", imported.report.notes);
    }
    assert_eq!(generated, roofs.len(), "{:#?}", imported.report.notes);
}

/// Whether `wall` closes the gable from `from` to `to`, `thickness` thick, of the roof `roof`, its underside `under`
/// along it (shares of the edge and heights): standing along it, its footprint within the side's thickness of the edge
/// at both ends (journal/D-009), and bound to the roof, or rising above its underside wherever it runs under it (a
/// wall the roof leans against, 11c's review).
fn closes(
    wall: &h3d_core::model::Wall,
    (from, to): (glam::DVec2, glam::DVec2),
    thickness: h3d_core::Length,
    roof: h3d_core::Id,
    under: &[glam::DVec2],
) -> bool {
    let direction = (to - from).normalize();
    let near = |point: glam::DVec2| {
        (point - from).perp_dot(direction).abs() - wall.thickness.in_metres() / 2.0
            < thickness.in_metres()
    };
    if !near(wall.start) || !near(wall.end) || (wall.end - wall.start).dot(direction) == 0.0 {
        return false;
    }
    wall.roof == Some(roof)
        || under.iter().all(|p| {
            let along = (from.lerp(to, p.x) - wall.start).dot(wall.direction());
            !(0.0..=wall.length().in_metres()).contains(&along)
                || wall.top_at(h3d_core::Length::metres(along)).in_metres() >= p.y - 1e-3
        })
}

/// Whether the spans `spans` (from, to) cover `needed`, but for gaps of a centimetre (where two walls' footprints meet
/// at a joint, their axes stop short of each other's).
fn covers(spans: &[(f64, f64)], needed: (f64, f64)) -> bool {
    const GAP: f64 = 0.01;
    let mut spans = spans.to_vec();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reached = needed.0;
    for (a, b) in spans {
        if a > reached + GAP {
            break;
        }
        reached = reached.max(b);
    }
    reached >= needed.1 - GAP
}

#[test]
fn the_user_s_gables_are_walls_bound_to_their_roof() {
    let Some((imported, _)) = the_user_s_import() else {
        return;
    };
    for level in imported.bundle.project.levels() {
        for roof in level
            .roofs
            .iter()
            .filter(|roof| roof.imported_faces.is_empty())
        {
            let points = roof.outline.points();
            for (k, side) in roof.sides.iter().enumerate() {
                let (from, to) = (points[k], points[(k + 1) % points.len()]);
                let length = from.distance(to);
                let direction = (to - from) / length;
                let under = h3d_core::solid::underside_along(roof, from, to).expect("generated");
                let standing = level
                    .walls
                    .iter()
                    .filter(|wall| closes(wall, (from, to), side.thickness, roof.id, &under))
                    .map(|wall| {
                        let (a, b) = (
                            (wall.start - from).dot(direction),
                            (wall.end - from).dot(direction),
                        );
                        (a.min(b), a.max(b))
                    })
                    .collect::<Vec<_>>();
                // And what the walls across the gable take of the band a wall closing it stands on (a corner).
                let inward = if roof.outline.signed_area() > 0.0 {
                    direction.perp()
                } else {
                    -direction.perp()
                };
                let band = vec![
                    from,
                    to,
                    to + inward * side.thickness.in_metres(),
                    from + inward * side.thickness.in_metres(),
                ];
                let across: Vec<(f64, f64)> = h3d_core::plan::footprints(&level.walls)
                    .iter()
                    .filter(|footprint| {
                        level
                            .wall(footprint.wall)
                            .is_some_and(|wall| wall.direction().perp_dot(direction).abs() > 0.5)
                    })
                    .flat_map(|footprint| {
                        h3d_core::plan::shapes::intersection(
                            std::slice::from_ref(&band),
                            &[footprint.outline().points().to_vec()],
                        )
                    })
                    .map(|shape| {
                        shape.contours().flatten().fold(
                            (f64::INFINITY, f64::NEG_INFINITY),
                            |(low, high), point| {
                                let s = (*point - from).dot(direction);
                                (low.min(s), high.max(s))
                            },
                        )
                    })
                    .collect();
                match side.kind {
                    RoofSideKind::Gable => {
                        // Where the gable needs a wall: where its underside rises over a centimetre above the floor
                        // (Close the gables' `LOWEST`), less a side's thickness at each corner; covered by walls
                        // closing it, or by walls across it, at a corner.
                        let (Some(low), Some(high)) = (
                            under.iter().find(|p| p.y > 0.01),
                            under.iter().rev().find(|p| p.y > 0.01),
                        ) else {
                            continue;
                        };
                        let corner = side.thickness.in_metres();
                        let needed = (
                            (low.x * length).max(corner),
                            (high.x * length).min(length - corner),
                        );
                        assert!(
                            covers(&[standing.clone(), across].concat(), needed),
                            "roof {}'s gable {k} closed along {needed:?} by walls: {standing:?}",
                            roof.id
                        );
                    }
                    // LH3D's hole: left open, no wall put or raised to the roof along it.
                    RoofSideKind::Hole => {
                        let bound = level.walls.iter().any(|wall| {
                            wall.roof == Some(roof.id)
                                && closes(wall, (from, to), side.thickness, roof.id, &under)
                        });
                        assert!(!bound, "roof {}'s hole {k} left open", roof.id);
                    }
                    _ => {}
                }
            }
        }
    }
    assert_eq!(imported.bundle.project.validate(), Vec::new());
}

#[test]
fn the_user_s_roof_windows_are_on_their_slopes_or_gables() {
    let Some((imported, expected)) = the_user_s_import() else {
        return;
    };
    let project = &imported.bundle.project;
    let on_slopes = project
        .levels()
        .flat_map(|level| &level.roofs)
        .flat_map(h3d_core::model::Roof::slope_windows)
        .count();
    let kept = project
        .levels()
        .flat_map(|level| &level.roofs)
        .map(|roof| roof.windows.len())
        .sum::<usize>();
    let in_gables = imported
        .report
        .converted
        .get("Roof window (in its gable's wall)")
        .copied()
        .unwrap_or_default();
    assert_eq!(kept, 0, "{:#?}", imported.report.notes);
    assert_eq!(on_slopes + in_gables, expected.roof_windows);
    assert!(in_gables > 0, "a window in a gable, its wall's");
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
