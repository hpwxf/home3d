//! Objects, doors, windows and roof windows in 3D (journal/D-008): their meshes from the bundle placed where the
//! model puts them, an object's box standing in for a mesh it lacks.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

use crate::model::{AssetRef, Level, Opening};
use crate::plan::Shape;
use crate::units::Length;

use super::mesh::{Frame, Mesh};
use super::{Part, Surface};

/// The parts of every object of `level`, and of every door, window and roof window, whose floor stands at
/// `elevation`, their meshes read from `files` (the bundle's). An object whose mesh is missing or unreadable is drawn
/// as its box; a door, window or roof window without a mesh draws nothing.
pub(super) fn meshes(
    level: &Level,
    elevation: Length,
    files: &BTreeMap<String, Vec<u8>>,
) -> Vec<Part> {
    let floor = elevation.in_metres();
    let mut parts = Vec::new();
    for object in &level.objects {
        let turn = DVec2::from_angle(object.rotation.in_radians());
        let origin = object.position + DVec3::Z * floor;
        let place = |p: DVec3| (turn.rotate(p.truncate())).extend(p.z) + origin;
        let normal = |n: DVec3| turn.rotate(n.truncate()).extend(n.z);
        if let Some(pieces) = pieces(object.asset.as_ref(), files) {
            parts.extend(pieces.into_iter().map(|piece| Part {
                element: Some(object.id),
                surface: Surface::Mesh,
                colour: piece.colour,
                material: piece.material,
                mesh: moved(piece.mesh, place, normal),
            }));
            continue;
        }
        // A box of no size (an object LH3D gave no mesh nor box) draws nothing.
        let mesh = moved(cuboid(object.size), place, normal);
        if mesh.volume() > 0.0 {
            parts.push(Part {
                element: Some(object.id),
                surface: Surface::Mesh,
                colour: None,
                material: None,
                mesh,
            });
        }
    }
    for opening in &level.openings {
        let (Some(wall), Some(pieces)) = (
            level.wall(opening.wall),
            pieces(opening.filling.asset.as_ref(), files),
        ) else {
            continue;
        };
        // The opening's frame (journal/D-005, R3): `x` along the wall from the opening's position, `y` towards its
        // left face, `z` up from the level's floor.
        let (along, across) = (wall.direction(), wall.direction().perp());
        let origin = (wall.start + along * opening.position.in_metres()).extend(floor);
        let (scale, shift) = stretch(opening);
        let place = |p: DVec3| {
            let p = DVec3::new(p.x * scale.x + shift.x, p.y, p.z * scale.y + shift.y);
            origin + (along * p.x + across * p.y).extend(p.z)
        };
        let normal = |n: DVec3| {
            let n = DVec3::new(n.x / scale.x, n.y, n.z / scale.y).normalize_or_zero();
            (along * n.x + across * n.y).extend(n.z)
        };
        parts.extend(pieces.into_iter().map(|piece| Part {
            element: Some(opening.id),
            surface: Surface::Mesh,
            colour: piece.colour,
            material: piece.material,
            mesh: moved(piece.mesh, place, normal),
        }));
    }
    // Roof windows' meshes are in the level's frame already (journal/D-005, R5).
    let lift = DVec3::Z * floor;
    for window in level.roofs.iter().flat_map(|roof| &roof.windows) {
        let Some(pieces) = pieces(window.asset.as_ref(), files) else {
            continue;
        };
        parts.extend(pieces.into_iter().map(|piece| Part {
            element: Some(window.id),
            surface: Surface::Mesh,
            colour: piece.colour,
            material: piece.material,
            mesh: moved(piece.mesh, |p| p + lift, |n| n),
        }));
    }
    parts
}

/// How an opening's mesh is stretched in its frame, along the wall (`x`) and up (`y` here, the frame's `z`): from the
/// outline it was made for onto the one the opening has (journal/D-005, R-new-fit), as a scale then a shift; none for a
/// mesh made for the outline it has.
fn stretch(opening: &Opening) -> (DVec2, DVec2) {
    let none = (DVec2::ONE, DVec2::ZERO);
    let (Some(fit), Some((min, max))) = (opening.filling.fitted, opening.outline.bounds()) else {
        return none;
    };
    let (from, to) = (fit.max - fit.min, max - min);
    if from.x <= 0.0 || from.y <= 0.0 || !from.is_finite() {
        return none;
    }
    let scale = to / from;
    (scale, min - fit.min * scale)
}

/// The pieces of the mesh an asset names, when the bundle holds it and it reads into triangles; our library's are
/// not read yet (step 5).
fn pieces(
    asset: Option<&AssetRef>,
    files: &BTreeMap<String, Vec<u8>>,
) -> Option<Vec<super::glb::Piece>> {
    let pieces = match asset? {
        AssetRef::Bundle(path) => super::glb::read(files.get(path)?)?,
        AssetRef::Library(_) => return None,
    };
    (!pieces.is_empty()).then_some(pieces)
}

/// The mesh with its points carried by `place` and its normals by `normal`, a rotation and a move.
fn moved(mut mesh: Mesh, place: impl Fn(DVec3) -> DVec3, normal: impl Fn(DVec3) -> DVec3) -> Mesh {
    for p in &mut mesh.positions {
        *p = place(*p);
    }
    for n in &mut mesh.normals {
        *n = normal(*n);
    }
    mesh
}

/// A box of `size`, centred on the origin in plan and standing on it, as an object's box stands in for its mesh.
fn cuboid(size: DVec3) -> Mesh {
    let half = size.truncate() / 2.0;
    let mut mesh = Mesh::default();
    let footprint = Shape {
        outline: vec![
            -half,
            DVec2::new(half.x, -half.y),
            half,
            DVec2::new(-half.x, half.y),
        ],
        holes: Vec::new(),
    };
    // The bottom, the top, then each side, each laid in a frame whose `along × across` looks out.
    mesh.add_shape(
        &Frame {
            origin: DVec3::ZERO,
            along: DVec3::Y,
            across: DVec3::X,
        },
        &Shape {
            outline: footprint
                .outline
                .iter()
                .map(|p| DVec2::new(p.y, p.x))
                .rev()
                .collect(),
            holes: Vec::new(),
        },
    );
    mesh.add_shape(
        &Frame {
            origin: DVec3::Z * size.z,
            along: DVec3::X,
            across: DVec3::Y,
        },
        &footprint,
    );
    let corners = &footprint.outline;
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let length = a.distance(b);
        if length <= 0.0 {
            continue;
        }
        mesh.add_shape(
            &Frame {
                origin: a.extend(0.0),
                along: ((b - a) / length).extend(0.0),
                across: DVec3::Z,
            },
            &Shape {
                outline: vec![
                    DVec2::ZERO,
                    DVec2::new(length, 0.0),
                    DVec2::new(length, size.z),
                    DVec2::new(0.0, size.z),
                ],
                holes: Vec::new(),
            },
        );
    }
    mesh
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glam::{DVec2, DVec3};

    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{AssetRef, Filling, FillingKind, Leaf, Level, Object, Opening, Wall};
    use crate::solid::{self, Surface};
    use crate::units::{Angle, Length};

    /// A `.glb` of a unit cube from the origin, in glTF's frame (`y` up), coloured `colour`: as Blender or the
    /// importer writes one, by hand.
    fn cube_glb(colour: [f32; 4]) -> Vec<u8> {
        let material = format!(
            r#""materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[{},{},{},{}]}}}}],"#,
            colour[0], colour[1], colour[2], colour[3]
        );
        glb(r#"[{"mesh":0}]"#, r#""material":0"#, &material)
    }

    /// A `.glb` of a unit cube's triangles, without normals, under `nodes` (the first node's mesh is the cube), its
    /// primitive given `primitive` (a material, a mode) and the file `materials`.
    fn glb(nodes: &str, primitive: &str, materials: &str) -> Vec<u8> {
        let corners: [[f32; 3]; 8] = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        // Counter-clockwise from outside.
        let indices: [u32; 36] = [
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6,
            5, 0, 4, 7, 0, 7, 3,
        ];
        let mut binary: Vec<u8> = corners
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let positions = binary.len();
        binary.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
        let separator = if primitive.is_empty() { "" } else { "," };
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":{nodes},
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1{separator}{primitive}}}]}}],
            {materials}
            "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}},
            {{"bufferView":1,"componentType":5125,"count":36,"type":"SCALAR"}}],
            "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{positions}}},
            {{"buffer":0,"byteOffset":{positions},"byteLength":144}}],"buffers":[{{"byteLength":{}}}]}}"#,
            binary.len()
        );
        let mut json = json.into_bytes();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let total = 12 + 8 + json.len() + 8 + binary.len();
        let mut glb = Vec::new();
        glb.extend(b"glTF");
        glb.extend(2_u32.to_le_bytes());
        glb.extend(u32::try_from(total).expect("a small file").to_le_bytes());
        glb.extend(
            u32::try_from(json.len())
                .expect("a small file")
                .to_le_bytes(),
        );
        glb.extend(b"JSON");
        glb.extend(&json);
        glb.extend(
            u32::try_from(binary.len())
                .expect("a small file")
                .to_le_bytes(),
        );
        glb.extend(b"BIN\0");
        glb.extend(&binary);
        glb
    }

    /// The pieces of an object of `glb`, at the origin.
    fn drawn(glb: Vec<u8>) -> Vec<crate::solid::Part> {
        let files = BTreeMap::from([("meshes/o.glb".to_owned(), glb)]);
        let level = Level {
            objects: vec![object(Some("meshes/o.glb"), DVec3::ZERO, 0.0, DVec3::ONE)],
            ..Level::default()
        };
        solid::level(&level, Length::ZERO, None, &files, &[]).parts
    }

    #[test]
    fn a_node_among_its_own_children_is_read_once() {
        let parts = drawn(glb(r#"[{"mesh":0,"children":[0]}]"#, "", ""));
        assert_eq!(parts.len(), 1);
    }

    #[test]
    fn a_mirrored_mesh_without_normals_faces_out() {
        for nodes in [
            r#"[{"mesh":0,"scale":[-1,1,1]}]"#,
            r#"[{"children":[1],"scale":[1,1,-1]},{"mesh":0}]"#,
        ] {
            let parts = drawn(glb(nodes, "", ""));
            let mesh = &parts[0].mesh;
            assert!(mesh.is_closed(1e-9) && mesh.normals_agree(), "{nodes}");
            assert!((mesh.volume() - 1.0).abs() < 1e-6, "{nodes}");
        }
    }

    #[test]
    fn a_mesh_without_a_material_takes_the_palette() {
        let parts = drawn(glb(r#"[{"mesh":0}]"#, "", ""));
        assert_eq!(parts[0].colour, None);
    }

    #[test]
    fn a_mesh_of_nothing_drawable_is_its_box() {
        // A triangle strip, which is not read: the object's box stands in.
        let parts = drawn(glb(r#"[{"mesh":0}]"#, r#""mode":5"#, ""));
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].colour, None);
        assert!((parts[0].mesh.volume() - 1.0).abs() < 1e-9);
        // A library asset, not read yet, the same.
        let level = Level {
            objects: vec![Object {
                asset: Some(AssetRef::Library("door".to_owned())),
                ..object(None, DVec3::ZERO, 0.0, DVec3::ONE)
            }],
            ..Level::default()
        };
        assert_eq!(
            solid::level(&level, Length::ZERO, None, &BTreeMap::new(), &[])
                .parts
                .len(),
            1
        );
    }

    fn object(asset: Option<&str>, position: DVec3, rotation: f64, size: DVec3) -> Object {
        Object {
            id: Id::from_u128(7),
            name: String::new(),
            asset: asset.map(|path| AssetRef::Bundle(path.to_owned())),
            position,
            rotation: Angle::degrees(rotation),
            size,
        }
    }

    #[test]
    fn an_object_stands_where_it_is_placed() {
        let files =
            BTreeMap::from([("meshes/o.glb".to_owned(), cube_glb([0.5, 0.25, 0.125, 1.0]))]);
        let level = Level {
            objects: vec![object(
                Some("meshes/o.glb"),
                DVec3::new(5.0, 2.0, 0.5),
                90.0,
                DVec3::ONE,
            )],
            ..Level::default()
        };
        let solids = solid::level(&level, Length::metres(3.0), None, &files, &[]);
        let parts: Vec<_> = solids.of(Id::from_u128(7)).collect();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].surface, Surface::Mesh);
        assert_eq!(
            parts[0].colour,
            Some(crate::model::Colour::linear([0.5, 0.25, 0.125, 1.0]))
        );
        let mesh = &parts[0].mesh;
        // glTF's cube, `y` up, is ours from `y` -1 to 0, `z` up; turned a quarter round, moved, on a storey at 3 m.
        let (low, high) = mesh.bounds().expect("a cube");
        assert!(low.distance(DVec3::new(5.0, 2.0, 3.5)) < 1e-6, "{low}");
        assert!(high.distance(DVec3::new(6.0, 3.0, 4.5)) < 1e-6, "{high}");
        assert!(mesh.is_closed(1e-9) && mesh.normals_agree());
        assert!((mesh.volume() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn an_object_without_its_mesh_is_its_box() {
        let level = Level {
            objects: vec![
                object(
                    None,
                    DVec3::new(1.0, 1.0, 0.0),
                    0.0,
                    DVec3::new(2.0, 1.0, 3.0),
                ),
                object(Some("meshes/missing.glb"), DVec3::ZERO, 0.0, DVec3::ONE),
            ],
            ..Level::default()
        };
        let solids = solid::level(&level, Length::ZERO, None, &BTreeMap::new(), &[]);
        let boxes: Vec<_> = solids
            .parts
            .iter()
            .filter(|p| p.surface == Surface::Mesh)
            .collect();
        assert_eq!(boxes.len(), 2, "a box for each");
        let mesh = &boxes[0].mesh;
        assert_eq!(boxes[0].colour, None);
        let (low, high) = mesh.bounds().expect("a box");
        assert!(
            low.distance(DVec3::new(0.0, 0.5, 0.0)) < 1e-9
                && high.distance(DVec3::new(2.0, 1.5, 3.0)) < 1e-9
        );
        assert!(mesh.is_closed(1e-9) && mesh.normals_agree());
        assert!((mesh.volume() - 6.0).abs() < 1e-9);
    }

    #[test]
    fn a_roof_window_draws_its_mesh() {
        // Its mesh in the level's frame, raised by the storey's elevation.
        let files = BTreeMap::from([("meshes/w.glb".to_owned(), cube_glb([0.4, 0.6, 0.9, 1.0]))]);
        let window = crate::model::RoofWindow {
            id: Id::from_u128(9),
            name: String::new(),
            outline: vec![DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0)],
            asset: Some(AssetRef::Bundle("meshes/w.glb".to_owned())),
        };
        let level = Level {
            roofs: vec![crate::model::Roof {
                id: Id::from_u128(8),
                name: String::new(),
                outline: Polygon::rectangle(DVec2::ZERO, DVec2::ONE),
                base: Length::ZERO,
                sides: Vec::new(),
                imported_faces: Vec::new(),
                windows: vec![window],
            }],
            ..Level::default()
        };
        let solids = solid::level(&level, Length::metres(2.0), None, &files, &[]);
        let parts: Vec<_> = solids.of(Id::from_u128(9)).collect();
        assert_eq!(parts.len(), 1);
        let (low, high) = parts[0].mesh.bounds().expect("a cube");
        assert!(low.distance(DVec3::new(0.0, -1.0, 2.0)) < 1e-6, "{low}");
        assert!(high.distance(DVec3::new(1.0, 0.0, 3.0)) < 1e-6, "{high}");
    }

    #[test]
    fn a_filling_sits_in_its_opening() {
        // A wall running north, a window 1 m along it: its mesh, in the opening's frame, follows the wall.
        let wall = Wall {
            id: Id::from_u128(1),
            start: DVec2::ZERO,
            end: DVec2::new(0.0, 5.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
        };
        let opening = Opening {
            id: Id::from_u128(2),
            wall: wall.id,
            position: Length::metres(1.0),
            outline: Polygon::rectangle(DVec2::new(0.0, 0.5), DVec2::new(1.0, 1.0)),
            filling: Filling {
                kind: FillingKind::Window,
                name: String::new(),
                asset: Some(AssetRef::Bundle("meshes/w.glb".to_owned())),
                leaf: Leaf::default(),
                leaves: 1,
                sliding: false,
                fitted: None,
            },
        };
        let files = BTreeMap::from([("meshes/w.glb".to_owned(), cube_glb([1.0; 4]))]);
        let level = Level {
            walls: vec![wall],
            openings: vec![opening],
            ..Level::default()
        };
        let solids = solid::level(&level, Length::metres(2.0), None, &files, &[]);
        let parts: Vec<_> = solids.of(Id::from_u128(2)).collect();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].surface, Surface::Mesh);
        // Along the wall from 1 m to 2 m; across it, the cube's `y` from -1 to 0 is the wall's right side (east).
        let (low, high) = parts[0].mesh.bounds().expect("a cube");
        assert!(low.distance(DVec3::new(0.0, 1.0, 2.0)) < 1e-6, "{low}");
        assert!(high.distance(DVec3::new(1.0, 2.0, 3.0)) < 1e-6, "{high}");
        assert!(parts[0].mesh.normals_agree());
    }

    #[test]
    fn a_hidden_wall_s_window_has_no_mesh() {
        let wall = Wall {
            id: Id::from_u128(1),
            start: DVec2::ZERO,
            end: DVec2::new(0.0, 5.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
        };
        let mut window = Opening::new(
            Id::from_u128(2),
            &wall,
            FillingKind::Window,
            Length::metres(1.5),
        );
        window.filling.asset = Some(AssetRef::Bundle("meshes/w.glb".to_owned()));
        let files = BTreeMap::from([("meshes/w.glb".to_owned(), cube_glb([1.0; 4]))]);
        let mut level = Level {
            walls: vec![wall],
            openings: vec![window],
            ..Level::default()
        };
        let meshes = |level: &Level| {
            solid::level(level, Length::ZERO, None, &files, &[])
                .of(Id::from_u128(2))
                .count()
        };
        assert_eq!(meshes(&level), 1);
        // The wall hidden, its window goes with it.
        level.hidden.insert(Id::from_u128(1));
        assert_eq!(meshes(&level), 0);
    }

    #[test]
    fn a_resized_opening_stretches_its_mesh() {
        // The window above, its sill raised by 0.5 m and its width doubled from its first side.
        let wall = Wall {
            id: Id::from_u128(1),
            start: DVec2::ZERO,
            end: DVec2::new(0.0, 5.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
        };
        let mut opening = Opening::new(
            Id::from_u128(2),
            &wall,
            FillingKind::Window,
            Length::metres(1.5),
        );
        opening.outline = Polygon::rectangle(DVec2::new(0.0, 0.5), DVec2::new(1.0, 1.0));
        opening.position = Length::metres(1.0);
        opening.filling.asset = Some(AssetRef::Bundle("meshes/w.glb".to_owned()));
        let opening = opening
            .reshaped(crate::model::OpeningExtent {
                start: Length::metres(1.0),
                width: Length::metres(2.0),
                sill: Length::metres(1.0),
                head: Length::metres(2.0),
            })
            .expect("a size");
        let files = BTreeMap::from([("meshes/w.glb".to_owned(), cube_glb([1.0; 4]))]);
        let level = Level {
            walls: vec![wall],
            openings: vec![opening],
            ..Level::default()
        };
        let solids = solid::level(&level, Length::metres(2.0), None, &files, &[]);
        let parts: Vec<_> = solids.of(Id::from_u128(2)).collect();
        // Made for x from 0 to 1 and a sill at 0.5: now from 0 to 2, raised by 0.5, as tall.
        let (low, high) = parts[0].mesh.bounds().expect("a cube");
        assert!(low.distance(DVec3::new(0.0, 1.0, 2.5)) < 1e-6, "{low}");
        assert!(high.distance(DVec3::new(1.0, 3.0, 3.5)) < 1e-6, "{high}");
        assert!(parts[0].mesh.normals_agree());
    }
}
