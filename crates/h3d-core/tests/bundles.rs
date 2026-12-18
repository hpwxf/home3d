//! Bundles the user saved stay readable (journal/D-003, R2): a synthetic bundle of each schema kept,
//! committed when the schema came, is read by every later version, every value it holds kept.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use glam::{DVec2, DVec3};
use h3d_core::Bundle;
use h3d_core::bundle::{KEPT_SINCE, SCHEMA_VERSION};
use h3d_core::id::Id;
use h3d_core::model::{
    AssetRef, Colour, FillingKind, Flight, Leaf, LeafKind, Material, MaterialTexture, MeshFit,
    Object, Panel, PanelLayout, PanelMaterials, RoofSideKind, RoofSideMaterials, RoofWindow,
    SlabMaterials, SlopeWindow, Stair, StairMaterials, StairShape, Text, Turn, WallMaterials,
};
use h3d_core::units::{Angle, Length};
use serde_json::Value;

/// Where the bundles of each schema are committed.
fn fixtures() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The schemas whose bundle is committed, and their bytes, from the files themselves: a schema's bundle once
/// committed is read for good, whatever `KEPT_SINCE` says.
fn committed() -> Vec<(u32, Vec<u8>)> {
    let mut bundles: Vec<(u32, Vec<u8>)> = std::fs::read_dir(fixtures())
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name()?.to_str()?;
            let schema = name
                .strip_prefix("schema-")?
                .strip_suffix(".h3d")?
                .parse()
                .ok()?;
            Some((schema, std::fs::read(&path).unwrap()))
        })
        .collect();
    bundles.sort_by_key(|(schema, _)| *schema);
    bundles
}

/// The model's JSON in a bundle's bytes.
fn model_json(bytes: &[u8]) -> Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name("model.json").unwrap()).unwrap()
}

/// Where `old` holds a value that `new` does not hold the same: a key dropped or renamed, a value changed. `new` may
/// hold more (fields added with their defaults).
fn lost(old: &Value, new: &Value, at: &str) -> Vec<String> {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => old
            .iter()
            .flat_map(|(key, value)| match new.get(key) {
                Some(kept) => lost(value, kept, &format!("{at}.{key}")),
                None => vec![format!("{at}.{key}: gone")],
            })
            .collect(),
        (Value::Array(old), Value::Array(new)) if old.len() == new.len() => old
            .iter()
            .zip(new)
            .enumerate()
            .flat_map(|(index, (old, new))| lost(old, new, &format!("{at}[{index}]")))
            .collect(),
        _ if old == new => Vec::new(),
        _ => vec![format!("{at}: {old} became {new}")],
    }
}

#[test]
fn every_schema_s_bundle_still_opens() {
    let bundles = committed();
    assert!(
        bundles.iter().any(|(schema, _)| *schema == SCHEMA_VERSION),
        "schema {SCHEMA_VERSION} needs its bundle committed (journal/D-003, R2): \
         `cargo test -p h3d-core --test bundles -- --ignored`"
    );
    for (schema, bytes) in bundles {
        assert!(
            (KEPT_SINCE..=SCHEMA_VERSION).contains(&schema),
            "schema {schema}'s bundle is committed: it must stay readable"
        );
        let bundle =
            Bundle::read(&bytes).unwrap_or_else(|error| panic!("schema {schema}: {error:#?}"));
        assert_eq!(bundle.project.validate(), Vec::new(), "schema {schema}");
        // Every value it held, read and written again by this version: nothing dropped, renamed or changed.
        let again = bundle.write().unwrap();
        let lost = lost(
            &model_json(&bytes)["project"],
            &model_json(&again)["project"],
            "project",
        );
        assert!(lost.is_empty(), "schema {schema}: {lost:#?}");
        assert_eq!(
            Bundle::read(&again).unwrap().files,
            bundle.files,
            "schema {schema}"
        );
    }
}

#[test]
fn the_current_schema_s_bundle_holds_every_field() {
    // What a bundle may hold, each optional field set somewhere: a field the fixture never holds would never be
    // checked.
    let model = model_json(&every_field().write().unwrap());
    let (mut null, mut set) = (
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    );
    fields(&model["project"], "project", &mut null, &mut set);
    let never: Vec<_> = null.difference(&set).collect();
    assert!(never.is_empty(), "never set: {never:#?}");
    let committed = committed();
    let (_, current) = committed
        .iter()
        .find(|(schema, _)| *schema == SCHEMA_VERSION)
        .unwrap();
    let lost = lost(
        &model["project"],
        &model_json(current)["project"],
        "project",
    );
    assert!(
        lost.is_empty(),
        "schema {SCHEMA_VERSION}'s bundle lacks what a bundle holds: {lost:#?}"
    );
}

/// Every field of `value` by its path, array indices left out: into `null` where it holds nothing, into `set`
/// where it holds a value.
fn fields(
    value: &Value,
    at: &str,
    null: &mut std::collections::BTreeSet<String>,
    set: &mut std::collections::BTreeSet<String>,
) {
    match value {
        Value::Null => {
            null.insert(at.to_owned());
        }
        Value::Object(map) => {
            set.insert(at.to_owned());
            for (key, value) in map {
                fields(value, &format!("{at}.{key}"), null, set);
            }
        }
        Value::Array(items) => {
            set.insert(at.to_owned());
            for value in items {
                fields(value, &format!("{at}[]"), null, set);
            }
        }
        _ => {
            set.insert(at.to_owned());
        }
    }
}

#[test]
fn a_bundle_is_its_model_and_its_files() {
    // The browser keeps a project as its model, written after each edit, and its files, written once (journal/D-002).
    let bundle = every_field();
    let model = bundle.model_json().unwrap();
    let parts = Bundle::from_parts(&model, bundle.files.clone()).unwrap();
    assert_eq!(parts, bundle);
    assert!(Bundle::from_parts(b"{}", bundle.files.clone()).is_err());
}

/// A one-pixel PNG, for a texture's picture.
const PIXEL: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The sample house given every optional value a bundle may hold: textures, panels, roof windows, meshes in the
/// bundle and in the library, materials on every surface, doors that slide, a sectional door, every kind of roof
/// side, panels and a window laid on a side, stairs of every shape, a free text, a room's floor lowered, a second
/// layer with a wall on it, a wall with an apex. Synthetic.
fn every_field() -> Bundle {
    let mut bundle = h3d_core::sample::bundle();
    let project = &mut bundle.project;
    let id = |n: u128| Id::from_u128(0xf1e1_d000 + n);
    let textured = Material {
        id: id(1),
        name: "Fixture/Brick".to_owned(),
        colour: Colour::linear([0.5, 0.3, 0.2, 1.0]),
        texture: Some(MaterialTexture {
            image: "textures/brick.png".to_owned(),
            tint: Colour::linear([1.0, 0.9, 0.8, 1.0]),
            size: DVec2::new(0.25, 0.065),
            transform: [[0.0, 1.0, 0.25], [-1.0, 0.0, 0.5]],
            cut_out: true,
        }),
    };
    project.materials.push(textured);
    bundle
        .files
        .insert("textures/brick.png".to_owned(), PIXEL.to_vec());
    for mesh in [
        "meshes/sofa.glb",
        "meshes/door.glb",
        "meshes/roof-window.glb",
    ] {
        // Read only by the 3D view; the bundle checks that it is there.
        bundle.files.insert(mesh.to_owned(), b"glTF".to_vec());
    }
    let project = &mut bundle.project;
    let material = Some(id(1));
    on_every_surface(project, material, id(2));
    let ground = &mut project.storeys[0].level;
    let door = &mut ground.openings[0].filling;
    door.asset = Some(AssetRef::Bundle("meshes/door.glb".to_owned()));
    door.leaf.flip_hinges();
    door.leaf.flip_side();
    door.mesh_hanging = Some(Leaf::default());
    door.leaves = 2;
    door.sliding = true;
    door.fitted = Some(MeshFit {
        min: DVec2::new(0.0, 0.0),
        max: DVec2::new(0.9, 2.1),
    });
    let wall = ground.walls[1].id;
    ground.hidden.insert(wall);
    ground.objects.push(Object {
        id: id(3),
        name: "Sofa".to_owned(),
        asset: Some(AssetRef::Bundle("meshes/sofa.glb".to_owned())),
        position: DVec3::new(2.0, 3.0, 0.0),
        rotation: Angle::degrees(90.0),
        size: DVec3::new(2.0, 0.9, 0.8),
        // Schema 8: an object tilted (lot 9t), written only when it is.
        tilt: Angle::degrees(20.0),
    });
    ground.objects.push(Object {
        id: id(4),
        name: "Socket".to_owned(),
        asset: Some(AssetRef::Library("socket".to_owned())),
        position: DVec3::new(0.2, 1.0, 0.3),
        rotation: Angle::ZERO,
        size: DVec3::new(0.08, 0.04, 0.08),
        tilt: Angle::ZERO,
    });
    ground.panels.push(Panel {
        id: id(5),
        name: "Solar panel".to_owned(),
        face: vec![
            DVec3::new(0.0, 0.0, 3.0),
            DVec3::new(1.0, 0.0, 3.0),
            DVec3::new(1.0, 1.7, 3.5),
        ],
        thickness: Length::metres(0.04),
        materials: PanelMaterials {
            face: material,
            rest: material,
        },
    });
    stairs_and_texts(&mut bundle.project, material, id);
    // Fixed glazing: a window with no leaf (journal/D-005, R26), schema 11, on the first floor's first wall.
    let upstairs = &mut bundle.project.storeys[1].level;
    let wall = upstairs.walls[0].clone();
    let mut fixed =
        h3d_core::model::Opening::new(id(20), &wall, FillingKind::Window, Length::metres(1.0));
    fixed.filling.leaves = 0;
    upstairs.openings.push(fixed);
    assert_eq!(bundle.project.validate(), Vec::new());
    bundle
}

/// Schema 7's elements on the ground floor (journal/D-005): stairs of every shape, a free text, a sectional door, a
/// room's floor lowered.
fn stairs_and_texts(
    project: &mut h3d_core::Project,
    material: Option<Id>,
    id: impl Fn(u128) -> Id,
) {
    let ground = &mut project.storeys[0].level;
    let garage = &mut ground.openings[1].filling;
    garage.kind = FillingKind::Door;
    garage.leaf_kind = LeafKind::Sectional;
    ground.rooms[1].floor_offset = Length::metres(-0.17);
    ground.texts.push(Text {
        id: id(6),
        content: "Terrace\nlevel with the floor".to_owned(),
        position: DVec2::new(4.5, -1.5),
        size: Length::metres(0.3),
        rotation: Angle::degrees(15.0),
    });
    let stair = |n: u128, shape: StairShape, risers: &[u32]| Stair {
        id: id(n),
        name: "Stair".to_owned(),
        start: DVec2::new(4.6, 4.0),
        direction: Angle::degrees(90.0),
        shape,
        flights: risers.iter().map(|&risers| Flight { risers }).collect(),
        width: Length::metres(0.9),
        going: Length::metres(0.25),
        materials: StairMaterials {
            treads: material,
            risers: material,
            sides: material,
        },
    };
    ground.stairs.extend([
        stair(7, StairShape::Straight, &[15]),
        stair(8, StairShape::L { turn: Turn::Left }, &[4, 11]),
        stair(
            9,
            StairShape::U {
                turn: Turn::Right,
                gap: Length::metres(0.1),
            },
            &[8, 7],
        ),
    ]);
}

/// `material` on every surface of `project` that names one, every kind of roof side, and a roof window (`window`) on
/// each roof.
fn on_every_surface(project: &mut h3d_core::Project, material: Option<Id>, window: Id) {
    for storey in &mut project.storeys {
        if let Some(floor) = &mut storey.floor {
            floor.materials = SlabMaterials {
                top: material,
                edge: material,
                under: material,
            };
        }
        let level = &mut storey.level;
        for wall in &mut level.walls {
            wall.materials = WallMaterials {
                left: material,
                right: material,
                top: material,
                ends: material,
            };
        }
        for room in &mut level.rooms {
            room.floor = material;
        }
        for roof in &mut level.roofs {
            for side in &mut roof.sides {
                side.materials = RoofSideMaterials {
                    top: material,
                    under: material,
                    edge: material,
                };
            }
            roof.sides[0].panels = Some(PanelLayout {
                size: DVec2::new(1.13, 1.72),
                columns: 4,
                rows: 2,
                gap: Length::metres(0.02),
                offset: DVec2::new(0.6, 0.5),
                standoff: Length::metres(0.1),
                tilt: Angle::degrees(10.0),
                thickness: Length::metres(0.035),
                materials: PanelMaterials {
                    face: material,
                    rest: material,
                },
            });
            roof.sides[2].windows.push(SlopeWindow {
                id: Id::from_u128(window.as_u128() + 0x100),
                name: "Roof window".to_owned(),
                offset: DVec2::new(2.0, 1.2),
                size: DVec2::new(0.78, 1.18),
                asset: Some(AssetRef::Library("roof-window".to_owned())),
            });
            roof.sides[1].kind = RoofSideKind::Gable;
            roof.sides[3].kind = RoofSideKind::Other { code: 7 };
            // A jerkinhead's small hip over the gable, and a hole over a slope (journal/D-005, R-new-segments).
            roof.sides[1].above.push(h3d_core::model::RoofSegment {
                under: Length::metres(1.2),
                kind: RoofSideKind::Slope {
                    pitch: Angle::degrees(40.0),
                },
                thickness: Length::metres(0.2),
            });
            roof.sides[2].above.push(h3d_core::model::RoofSegment {
                under: Length::metres(0.8),
                kind: RoofSideKind::Hole,
                thickness: Length::metres(0.2),
            });
            for face in &mut roof.imported_faces {
                face.material = material;
            }
            roof.windows.push(RoofWindow {
                id: window,
                name: "Roof window".to_owned(),
                outline: vec![
                    DVec3::new(1.0, 1.0, 3.0),
                    DVec3::new(2.0, 1.0, 3.0),
                    DVec3::new(2.0, 2.0, 3.5),
                ],
                asset: Some(AssetRef::Bundle("meshes/roof-window.glb".to_owned())),
            });
        }
    }
    for wall in &mut project.site.walls {
        wall.materials = WallMaterials {
            left: material,
            right: material,
            top: material,
            ends: material,
        };
    }
    for object in &mut project.site.objects {
        object.asset = Some(AssetRef::Bundle("meshes/sofa.glb".to_owned()));
    }
    // A layer after Main, a wall on it (journal/D-013).
    let layer = h3d_core::model::Layer {
        id: Id::from_u128(0xf1e1_d000 + 90),
        name: "Fixture/Electricity".to_owned(),
    };
    let wall = project.storeys[0].level.walls[0].id;
    project.storeys[0].level.layer_of.insert(wall, layer.id);
    project.layers.push(layer);
    gables(project);
}

/// A gable's wall on a storey and on the site: an apex, and what Close the gables raised it from.
fn gables(project: &mut h3d_core::Project) {
    // A gable's wall, its top turning at an apex (journal/D-005, R24), on a storey and on the site.
    for gable in [
        &mut project.storeys[1].level.walls[1],
        &mut project.site.walls[0],
    ] {
        gable.apex = Some(h3d_core::model::Apex {
            along: gable.length() / 2.0,
            height: gable.height_start + h3d_core::Length::metres(0.6),
        });
        // Raised by Close the gables, what it was kept (journal/D-005, R25).
        gable.closes = Some(h3d_core::model::Closing {
            roof: Id::from_u128(0xf1e1_d000 + 95),
            raised: Some(h3d_core::model::Raised {
                from: gable.id,
                height_start: gable.height_start,
                height_end: gable.height_end,
                apex: gable.apex,
                // Risen to a roof before (journal/D-005, R-new-bound).
                roof: Some(Id::from_u128(0xf1e1_d000 + 96)),
            }),
        });
        // Risen to its roof (journal/D-005, R-new-bound).
        gable.roof = Some(Id::from_u128(0xf1e1_d000 + 95));
    }
}

/// Writes the current schema's bundle, once, when a schema comes: `cargo test -p h3d-core --test bundles -- --ignored`.
#[test]
#[ignore = "writes the fixture of a new schema; run once, by hand, when the schema changes"]
fn write_the_current_schema_s_bundle() {
    let path = fixtures().join(format!("schema-{SCHEMA_VERSION}.h3d"));
    assert!(
        std::fs::metadata(&path).is_err(),
        "{} exists: a schema's bundle is never written again",
        path.display()
    );
    std::fs::write(&path, every_field().write().unwrap()).unwrap();
}

#[test]
fn a_hidden_mark_is_kept_in_the_bundle() {
    let mut bundle = h3d_core::sample::bundle();
    let wall = bundle.project.storeys[0].level.walls[2].id;
    bundle.project.storeys[0].level.hidden.insert(wall);
    let again = Bundle::read(&bundle.write().unwrap()).unwrap();
    assert!(again.project.storeys[0].level.hidden.contains(&wall));
}

#[test]
fn an_element_s_layer_survives_the_bundle() {
    // Lot 9za: the project's layers and each element's, written and read back; a bundle of the schema before, which
    // holds none, read with Main alone, every element on it.
    let mut bundle = h3d_core::sample::bundle();
    let electricity = h3d_core::model::Layer {
        id: bundle.project.fresh_id(),
        name: "Electricity".to_owned(),
    };
    bundle.project.layers.push(electricity.clone());
    let wall = bundle.project.storeys[0].level.walls[1].id;
    bundle.project.storeys[0]
        .level
        .layer_of
        .insert(wall, electricity.id);
    let again = Bundle::read(&bundle.write().unwrap()).unwrap();
    assert_eq!(again.project.layers, bundle.project.layers);
    let level = &again.project.storeys[0].level;
    assert_eq!(again.project.layer_of(level, wall), Some(electricity.id));
    let other = level.walls[0].id;
    assert_eq!(
        again.project.layer_of(level, other),
        Some(again.project.layers[0].id),
        "the first layer"
    );
    let (_, eight) = committed()
        .into_iter()
        .find(|(schema, _)| *schema == 8)
        .unwrap();
    let old = Bundle::read(&eight).unwrap();
    assert_eq!(
        old.project
            .layers
            .iter()
            .map(|layer| layer.name.as_str())
            .collect::<Vec<_>>(),
        ["Main"]
    );
    assert!(old.project.levels().all(|level| level.layer_of.is_empty()));
}
