//! Objects, doors, windows and roof windows in 3D (journal/D-008): their meshes from the bundle placed where the
//! model puts them, an object's box standing in for a mesh it lacks.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

use crate::library::Library;
use crate::model::{AssetRef, FillingKind, LeafKind, Level, Opening};
use crate::plan::Shape;
use crate::units::Length;

use super::mesh::{Frame, Mesh};
use super::{Part, Surface};

/// The parts of every object of `level`, and of every door, window and roof window, whose floor stands at
/// `elevation`, their meshes read from `files` (the bundle's), and our assets' from the bundle's copies then from
/// `library` (journal/D-011). An object whose mesh is missing or unreadable is drawn as its box; a door,
/// window or roof window without a mesh draws nothing.
pub(super) fn meshes(
    level: &Level,
    elevation: Length,
    files: &BTreeMap<String, Vec<u8>>,
    library: &Library,
) -> Vec<Part> {
    let floor = elevation.in_metres();
    let mut parts = objects(level, floor, files, library);
    for opening in &level.openings {
        let Some(wall) = level.wall(opening.wall) else {
            continue;
        };
        // A door or window with no mesh, or naming a kit, is assembled from it (journal/D-011),
        // already in its frame and hanging.
        if let Some(pieces) = from_kit(opening, wall.thickness.in_metres() / 2.0, library) {
            let (along, across) = (wall.direction(), wall.direction().perp());
            let origin = (wall.start + along * opening.position.in_metres()).extend(floor);
            parts.extend(pieces.into_iter().map(|piece| Part {
                element: Some(opening.id),
                surface: Surface::Mesh,
                colour: piece.colour,
                material: piece.material,
                slot: None,
                picture: None,
                mesh: moved(
                    piece.mesh,
                    |p| origin + (along * p.x + across * p.y).extend(p.z),
                    |n| (along * n.x + across * n.y).extend(n.z),
                ),
            }));
            continue;
        }
        let Some(pieces) = pieces(bundled(opening.filling.asset.as_ref()), files, library) else {
            continue;
        };
        // The opening's frame (journal/D-005, R3): `x` along the wall from the opening's position, `y` towards its
        // left face, `z` up from the level's floor.
        let (along, across) = (wall.direction(), wall.direction().perp());
        let origin = (wall.start + along * opening.position.in_metres()).extend(floor);
        let (scale, shift) = stretch(opening);
        // The hanging the mesh shows turned to the one set (journal/D-005, R13): mirrored along the wall
        // about the outline's middle, across it about the wall's axis.
        let (flip, middle) = mirror(opening);
        let place = |p: DVec3| {
            let mut p = DVec3::new(p.x * scale.x + shift.x, p.y, p.z * scale.y + shift.y);
            if flip.x < 0.0 {
                p.x = 2.0 * middle - p.x;
            }
            p.y *= flip.y;
            origin + (along * p.x + across * p.y).extend(p.z)
        };
        let normal = |n: DVec3| {
            let n =
                DVec3::new(n.x / scale.x * flip.x, n.y * flip.y, n.z / scale.y).normalize_or_zero();
            (along * n.x + across * n.y).extend(n.z)
        };
        parts.extend(pieces.into_iter().map(|piece| {
            let mut mesh = moved(piece.mesh, place, normal);
            // One mirror turns the triangles inside out; two put them back.
            if flip.x * flip.y < 0.0 {
                mesh.indices = super::mesh::reversed(&mesh.indices);
            }
            Part {
                element: Some(opening.id),
                surface: Surface::Mesh,
                colour: piece.colour,
                material: piece.material,
                slot: None,
                picture: None,
                mesh,
            }
        }));
    }
    // Roof windows' meshes are in the level's frame already (journal/D-005, R5).
    let lift = DVec3::Z * floor;
    for window in level.roofs.iter().flat_map(|roof| &roof.windows) {
        // One of ours, dressed by the kit, assembled at its size (the user's check of 9t).
        let pieces = if crate::roofing::is_ours(window) {
            spatial_roof_window(window, library)
        } else {
            pieces(bundled(window.asset.as_ref()), files, library)
        };
        let Some(pieces) = pieces else {
            continue;
        };
        parts.extend(pieces.into_iter().map(|piece| Part {
            element: Some(window.id),
            surface: Surface::Mesh,
            colour: piece.colour,
            material: piece.material,
            slot: None,
            picture: None,
            mesh: moved(piece.mesh, |p| p + lift, |n| n),
        }));
    }
    parts
}

/// The parts of every object of `level` whose floor stands at `floor` metres: its mesh, an asset's scaled onto its
/// box and dressed in its export's pictures, or its box where it has none.
fn objects(
    level: &Level,
    floor: f64,
    files: &BTreeMap<String, Vec<u8>>,
    library: &Library,
) -> Vec<Part> {
    let mut parts = Vec::new();
    for object in &level.objects {
        let turn = DVec2::from_angle(object.rotation.in_radians());
        let origin = object.position + DVec3::Z * floor;
        // Tilted about its own `x` first (lot 9t), then turned and moved.
        let place = |p: DVec3| {
            let p = object.tilted(p);
            turn.rotate(p.truncate()).extend(p.z) + origin
        };
        let normal = |n: DVec3| {
            let n = object.tilted(n);
            turn.rotate(n.truncate()).extend(n.z)
        };
        if let Some(mut pieces) = pieces(object.asset.as_ref(), files, library) {
            if matches!(object.asset, Some(AssetRef::Library(_))) {
                onto_box(&mut pieces, object.size);
            }
            // A library export's own pictures dress its pieces; an imported mesh's are its materials' (journal/D-008).
            let asset = match &object.asset {
                Some(AssetRef::Library(name)) => Some(name),
                _ => None,
            };
            parts.extend(pieces.into_iter().map(|piece| {
                Part {
                    element: Some(object.id),
                    surface: Surface::Mesh,
                    colour: piece.colour,
                    material: piece.material,
                    slot: None,
                    picture: asset
                        .zip(piece.image)
                        .map(|(name, image)| super::LibraryPicture {
                            asset: name.clone(),
                            image,
                        }),
                    mesh: moved(piece.mesh, place, normal),
                }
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
                slot: None,
                picture: None,
                mesh,
            });
        }
    }
    parts
}

/// How an opening's mesh is mirrored in its frame, to show the hanging its leaf has rather than the one the mesh
/// shows: `-1` along `x` (the wall) when the hinges differ, along `y` (across it) when the face it opens to does,
/// `1` otherwise; and the middle of its outline along the wall, the mirror's axis. Nothing mirrored when the mesh's
/// hanging is not known.
fn mirror(opening: &Opening) -> (DVec2, f64) {
    let filling = &opening.filling;
    let middle = opening
        .outline
        .bounds()
        .map_or(0.0, |(min, max)| f64::midpoint(min.x, max.x));
    let Some(shown) = filling.mesh_hanging else {
        return (DVec2::ONE, middle);
    };
    let sign = |differs: bool| if differs { -1.0 } else { 1.0 };
    (
        DVec2::new(
            sign(shown.hinges != filling.leaf.hinges),
            sign(shown.opens != filling.leaf.opens),
        ),
        middle,
    )
}

/// How an opening's mesh is stretched in its frame, along the wall (`x`) and up (`y` here, the frame's `z`): from the
/// outline it was made for onto the one the opening has (journal/D-005, R10), as a scale then a shift; none for a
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

/// The pieces of the mesh an asset names, when it is found and reads into triangles: a bundle's mesh in the bundle;
/// one of our assets first in the bundle's copy (`library/<name>.glb`), what the project was made with, then in
/// `library` (journal/D-011).
fn pieces(
    asset: Option<&AssetRef>,
    files: &BTreeMap<String, Vec<u8>>,
    library: &Library,
) -> Option<Vec<super::glb::Piece>> {
    let bytes = match asset? {
        AssetRef::Bundle(path) => files.get(path)?,
        AssetRef::Library(name) => export(name, files, library)?,
    };
    let pieces = super::glb::read(bytes)?;
    (!pieces.is_empty()).then_some(pieces)
}

/// The export one of our assets is drawn from: the detailed one first, then the bundle's copy (`library/<name>.glb`),
/// what the project was made with, then `library`'s (journal/D-011).
pub(super) fn export<'a>(
    name: &str,
    files: &'a BTreeMap<String, Vec<u8>>,
    library: &'a Library,
) -> Option<&'a [u8]> {
    library
        .detailed_export(name)
        .or_else(|| {
            files
                .get(&format!("{LIBRARY_FOLDER}{name}.glb"))
                .map(Vec::as_slice)
        })
        .or_else(|| library.get(name).map(|asset| asset.export.as_slice()))
}

/// The asset if it is a bundle's mesh: a door, window or roof window naming one of ours draws its hole only, never
/// the export as an object's (journal/D-011); a door or window naming none is built from our kit.
fn bundled(asset: Option<&AssetRef>) -> Option<&AssetRef> {
    asset.filter(|asset| matches!(asset, AssetRef::Bundle(_)))
}

/// The kit a door or window is built from, by its kind, when it names no mesh (journal/D-011).
pub(crate) const DOOR_KIT: &str = "door-kit";
/// The window's kit.
pub(crate) const WINDOW_KIT: &str = "window-kit";
/// A sectional door's kit (journal/D-011, R2).
pub(crate) const SECTIONAL_DOOR_KIT: &str = "sectional-door-kit";
/// A window on a roof's slope's kit (journal/D-011, R2).
pub(crate) const ROOF_WINDOW_KIT: &str = "roof-window-kit";

/// The parts of `opening`'s kit assembled for it, in its frame: the kit of its kind when it names no mesh, kits being
/// implied, never named; a sectional leaf on its wall's face, `half` metres from its axis. `None` for an empty
/// opening, one naming a mesh, or a kit `library` lacks.
fn from_kit(opening: &Opening, half: f64, library: &Library) -> Option<Vec<super::glb::Piece>> {
    let filling = &opening.filling;
    let name = match (&filling.asset, filling.kind) {
        (None, FillingKind::Door) if filling.leaf_kind == LeafKind::Sectional => SECTIONAL_DOOR_KIT,
        (None, FillingKind::Door) => DOOR_KIT,
        (None, FillingKind::Window) => WINDOW_KIT,
        _ => return None,
    };
    let asset = library.get(name)?;
    let sizes = asset.metadata.kit?;
    let kit = super::glb::read(library.detailed_export(name).unwrap_or(&asset.export))?;
    let pieces = super::kit::assemble(&kit, sizes, opening, half);
    (!pieces.is_empty()).then_some(pieces)
}

/// The parts of a window on a roof's slope built from our roof window kit when it names no mesh, the kit implied as a
/// door's is (journal/D-011, R2), in the window's frame: `x` along the side's edge and `y` up the
/// slope, both from the window's [`SlopeWindow::offset`] corner, `z` out of the roof's top face; a right-handed frame,
/// which `solid::roof::slope_windows` carries onto the slope's frame (`crate::roofing::SlopeFrame`: `x` the stored
/// edge's direction, `y` up the slope on it, `z` out of the roof, a mirror where the outline turns clockwise), the
/// roof cut by the window's outline. `None` for a window naming a mesh or a kit `library` lacks.
///
/// [`SlopeWindow::offset`]: crate::model::SlopeWindow::offset
pub(super) fn slope_window_kit(
    window: &crate::model::SlopeWindow,
    library: &Library,
) -> Option<Vec<super::glb::Piece>> {
    if window.asset.is_some() {
        return None;
    }
    roof_window_kit(window.size, library)
}

/// The roof window kit's pieces for a window of `size` (along, up the slope), in its frame: from its lower left
/// corner, `x` along, `y` up the slope, `z` out of the roof.
fn roof_window_kit(size: DVec2, library: &Library) -> Option<Vec<super::glb::Piece>> {
    let asset = library.get(ROOF_WINDOW_KIT)?;
    let sizes = asset.metadata.kit?;
    let kit = super::glb::read(
        library
            .detailed_export(ROOF_WINDOW_KIT)
            .unwrap_or(&asset.export),
    )?;
    let pieces = super::kit::on_slope(&kit, sizes, size);
    (!pieces.is_empty()).then_some(pieces)
}

/// The pieces of a roof window in space of ours (on a roof keeping LH3D's faces, the user's check of 9t), built from
/// the roof window kit in the frame of its outline's first three corners; `None` for an outline of another shape, or
/// without the kit.
fn spatial_roof_window(
    window: &crate::model::RoofWindow,
    library: &Library,
) -> Option<Vec<super::glb::Piece>> {
    let [first, second, _, fourth] = window.outline[..] else {
        return None;
    };
    let (along, up) = (second - first, fourth - first);
    let size = DVec2::new(along.length(), up.length());
    let (along, up) = (along.normalize_or_zero(), up.normalize_or_zero());
    let out = along.cross(up);
    let mut pieces = roof_window_kit(size, library)?;
    for piece in &mut pieces {
        for p in &mut piece.mesh.positions {
            *p = first + along * p.x + up * p.y + out * p.z;
        }
        for n in &mut piece.mesh.normals {
            *n = along * n.x + up * n.y + out * n.z;
        }
    }
    Some(pieces)
}

/// Where a bundle keeps its copies of our assets (journal/D-011).
const LIBRARY_FOLDER: &str = "library/";

/// The pieces moved and scaled, per axis, from their bounds onto a box of `size` standing centred on the origin, as
/// an object's box stands (journal/D-011): the export's own origin plays no part. An axis along which
/// the pieces have no extent keeps its scale; a box of no size, which `validate` reports, moves them unscaled.
fn onto_box(pieces: &mut [super::glb::Piece], size: DVec3) {
    let points = pieces.iter().flat_map(|piece| &piece.mesh.positions);
    let Some((low, high)) = points.fold(None, |bounds: Option<(DVec3, DVec3)>, p| {
        Some(bounds.map_or((*p, *p), |(low, high)| (low.min(*p), high.max(*p))))
    }) else {
        return;
    };
    let extent = high - low;
    let sized = size.cmpgt(DVec3::ZERO).all() && size.is_finite();
    let scale = if sized {
        DVec3::select(extent.cmpgt(DVec3::ZERO), size / extent, DVec3::ONE)
    } else {
        DVec3::ONE
    };
    let foot = DVec3::new(
        f64::midpoint(low.x, high.x),
        f64::midpoint(low.y, high.y),
        low.z,
    );
    for piece in pieces {
        for p in &mut piece.mesh.positions {
            *p = (*p - foot) * scale;
        }
        for n in &mut piece.mesh.normals {
            *n = (*n / scale).normalize_or_zero();
        }
    }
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
    use crate::library::Library;
    use crate::model::{AssetRef, Filling, FillingKind, Leaf, Level, Object, Opening, Wall};
    use crate::solid::{self, Surface};
    use crate::testing::{cube_glb, glb};
    use crate::units::{Angle, Length};

    /// The pieces of an object of `glb`, at the origin.
    fn drawn(glb: Vec<u8>) -> Vec<crate::solid::Part> {
        let files = BTreeMap::from([("meshes/o.glb".to_owned(), glb)]);
        let level = Level {
            objects: vec![object(Some("meshes/o.glb"), DVec3::ZERO, 0.0, DVec3::ONE)],
            ..Level::default()
        };
        solid::level(&level, Length::ZERO, None, &files, &[], &Library::default()).parts
    }

    #[test]
    fn a_part_under_an_unnamed_child_keeps_its_parent_s_role() {
        let pieces = crate::solid::glb::read(&glb(
            r#"[{"name":"handle_lever","children":[1]},{"mesh":0}]"#,
            "",
            "",
        ))
        .expect("reads");
        assert_eq!(pieces[0].node.as_deref(), Some("handle_lever"));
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
    }

    /// An object of our library named `name`, at `position`, of `size`, turned by `rotation` degrees.
    fn library_object(name: &str, position: DVec3, rotation: f64, size: DVec3) -> Object {
        Object {
            asset: Some(AssetRef::Library(name.to_owned())),
            ..object(None, position, rotation, size)
        }
    }

    /// The parts of `objects` on a level whose floor is 2 m up, the bundle holding `files`, the library `library`.
    fn drawn_from(
        objects: Vec<Object>,
        files: &BTreeMap<String, Vec<u8>>,
        library: &Library,
    ) -> Vec<crate::solid::Part> {
        let level = Level {
            objects,
            ..Level::default()
        };
        solid::level(&level, Length::metres(2.0), None, files, &[], library).parts
    }

    /// The lower and upper corners of a mesh's points.
    fn bounds(mesh: &crate::solid::Mesh) -> (DVec3, DVec3) {
        mesh.positions.iter().fold(
            (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
            |(low, high), p| (low.min(*p), high.max(*p)),
        )
    }

    fn assert_near(actual: DVec3, expected: DVec3) {
        assert!(actual.distance(expected) < 1e-9, "{actual} != {expected}");
    }

    /// A library of one unit cube, `cube`, coloured `colour`.
    fn cube_library(colour: [f32; 4]) -> Library {
        Library::read([("shapes/cube.glb".to_owned(), cube_glb(colour))]).0
    }

    #[test]
    fn a_library_object_is_drawn_at_its_box_s_size() {
        // The cube's own bounds are 1 m each way, from its origin: the box stands centred on the position, 2 × 1 × 3.
        let library = cube_library([1.0; 4]);
        let size = DVec3::new(2.0, 1.0, 3.0);
        let parts = drawn_from(
            vec![library_object("cube", DVec3::new(5.0, 5.0, 1.0), 0.0, size)],
            &BTreeMap::new(),
            &library,
        );
        assert_eq!(parts.len(), 1);
        // The library's mesh, not the box standing in for a mesh missing, which has no colour.
        assert_eq!(
            parts[0].colour,
            Some(crate::model::Colour {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0
            })
        );
        let (low, high) = bounds(&parts[0].mesh);
        assert_near(low, DVec3::new(4.0, 4.5, 3.0));
        assert_near(high, DVec3::new(6.0, 5.5, 6.0));
        assert!(parts[0].mesh.is_closed(1e-9) && parts[0].mesh.normals_agree());
        assert!((parts[0].mesh.volume() - 6.0).abs() < 1e-9);
        // Turned a quarter, its box turns with it.
        let parts = drawn_from(
            vec![library_object("cube", DVec3::ZERO, 90.0, size)],
            &BTreeMap::new(),
            &library,
        );
        let (low, high) = bounds(&parts[0].mesh);
        assert_near(low, DVec3::new(-0.5, -1.0, 2.0));
        assert_near(high, DVec3::new(0.5, 1.0, 5.0));
    }

    #[test]
    fn a_detailed_asset_stands_in_for_its_low_one() {
        // Natively, the detailed export of a name draws it, before the project's copy and the library's low one
        // (journal/D-011, R1), scaled onto the same box.
        let blue = [0.0, 0.0, 1.0, 1.0];
        let files = BTreeMap::from([(
            "library/cube.glb".to_owned(),
            cube_glb([1.0, 0.0, 0.0, 1.0]),
        )]);
        let mut library = cube_library([1.0; 4]);
        library.set_detailed(Library::read([("shapes/cube.glb".to_owned(), cube_glb(blue))]).0);
        let size = DVec3::new(2.0, 1.0, 3.0);
        let parts = drawn_from(
            vec![library_object("cube", DVec3::ZERO, 0.0, size)],
            &files,
            &library,
        );
        assert_eq!(
            parts[0].colour,
            Some(crate::model::Colour {
                r: 0.0,
                g: 0.0,
                b: 1.0,
                a: 1.0
            })
        );
        let (low, high) = bounds(&parts[0].mesh);
        assert_near(high - low, size);
        // By a former name too.
        let mut renamed = Library::read([(
            "shapes/cube.glb".to_owned(),
            crate::testing::described_glb(r#"{"home3d":{"aliases":"old-cube"}}"#),
        )])
        .0;
        renamed.set_detailed(Library::read([("shapes/cube.glb".to_owned(), cube_glb(blue))]).0);
        assert!(renamed.detailed_export("old-cube").is_some());
    }

    #[test]
    fn a_library_mesh_s_picture_is_read() {
        // A detailed export's baked picture (journal/D-011, R1): the part dressed in it names it, and
        // its bytes are found in the export the mesh was read from.
        let picture = b"a picture, not decoded here".to_vec();
        let mut library = cube_library([1.0; 4]);
        library.set_detailed(
            Library::read([(
                "shapes/cube.glb".to_owned(),
                crate::testing::textured_glb(&picture),
            )])
            .0,
        );
        let none = BTreeMap::new();
        let parts = drawn_from(
            vec![library_object("cube", DVec3::ZERO, 0.0, DVec3::ONE)],
            &none,
            &library,
        );
        let named = parts[0]
            .picture
            .as_ref()
            .expect("the part names its picture");
        assert_eq!(
            named,
            &solid::LibraryPicture {
                asset: "cube".to_owned(),
                image: 0
            }
        );
        assert_eq!(
            solid::library_picture(named, &none, &library),
            Some(picture.as_slice())
        );
        assert_eq!(parts[0].mesh.uvs.len(), parts[0].mesh.positions.len());
        // The low export embeds none: its part names none.
        let parts = drawn_from(
            vec![library_object("cube", DVec3::ZERO, 0.0, DVec3::ONE)],
            &none,
            &cube_library([1.0; 4]),
        );
        assert_eq!(parts[0].picture, None);
        // An imported mesh's pictures are its project's materials' business (journal/D-008, R9), never a library's.
        assert_eq!(
            drawn(crate::testing::textured_glb(&picture))[0].picture,
            None
        );
    }

    #[test]
    fn a_detailed_kit_builds_doors() {
        // A door with no mesh, from the detailed door kit when there is one (journal/D-011, R1).
        let kit = |colour: [f32; 4]| {
            crate::testing::boxes_glb(
                r#"{"home3d":{"kind":"kit","frame":0.06,"profile":0}}"#,
                &[
                    ("jamb_left", [-0.5, -0.05, 0.0], [-0.44, 0.05, 2.1], colour),
                    ("jamb_right", [0.44, -0.05, 0.0], [0.5, 0.05, 2.1], colour),
                    ("head", [-0.44, -0.05, 2.04], [0.44, 0.05, 2.1], colour),
                    ("leaf", [-0.435, -0.02, 0.005], [0.435, 0.02, 2.035], colour),
                ],
            )
        };
        let mut library = Library::read([("openings/door-kit.glb".to_owned(), kit([1.0; 4]))]).0;
        library.set_detailed(
            Library::read([(
                "openings/door-kit.glb".to_owned(),
                kit([0.0, 0.0, 1.0, 1.0]),
            )])
            .0,
        );
        let (mut level, _) = door_level(None, Leaf::default());
        level.openings[0].filling.asset = None;
        let solids = solid::level(&level, Length::ZERO, None, &BTreeMap::new(), &[], &library);
        let parts: Vec<_> = solids.of(Id::from_u128(2)).collect();
        assert_ne!(parts.len(), 0);
        assert!(parts.iter().all(|part| {
            part.colour
                .is_some_and(|colour| colour.b > 0.9 && colour.r < 0.1)
        }));
    }

    #[test]
    fn a_name_carried_by_the_bundle_is_drawn() {
        let red = [1.0, 0.0, 0.0, 1.0];
        let files = BTreeMap::from([("library/cube.glb".to_owned(), cube_glb(red))]);
        let object = library_object("cube", DVec3::ZERO, 0.0, DVec3::ONE);
        // Not in the library: the project's copy draws it.
        let parts = drawn_from(vec![object.clone()], &files, &Library::default());
        assert_eq!(parts.len(), 1);
        assert_eq!(
            parts[0].colour,
            Some(crate::model::Colour {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0
            })
        );
        // In the library too, another cube: the project's copy wins, the project showing what it was made with.
        let parts = drawn_from(vec![object], &files, &cube_library([0.0, 0.0, 1.0, 1.0]));
        assert_eq!(
            parts[0].colour,
            Some(crate::model::Colour {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0
            })
        );
    }

    #[test]
    fn an_unknown_library_name_draws_the_box() {
        let size = DVec3::new(0.5, 0.4, 0.3);
        let parts = drawn_from(
            vec![library_object(
                "from-a-later-release",
                DVec3::ZERO,
                0.0,
                size,
            )],
            &BTreeMap::new(),
            &cube_library([1.0; 4]),
        );
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].colour, None);
        assert!((parts[0].mesh.volume() - 0.06).abs() < 1e-9);
    }

    #[test]
    fn a_door_naming_an_asset_that_is_no_kit_draws_its_hole() {
        // An object's export drawn in a door's frame would stand shifted and unstretched: only a kit builds a door
        // (journal/D-011).
        let wall = Wall {
            id: Id::from_u128(1),
            start: DVec2::ZERO,
            end: DVec2::new(4.0, 0.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        };
        let mut door = Opening::new(
            Id::from_u128(2),
            &wall,
            FillingKind::Door,
            Length::metres(2.0),
        );
        door.filling.asset = Some(AssetRef::Library("cube".to_owned()));
        let level = Level {
            walls: vec![wall],
            openings: vec![door],
            ..Level::default()
        };
        let solids = solid::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &cube_library([1.0; 4]),
        );
        assert_eq!(solids.of(Id::from_u128(2)).count(), 0);
    }

    #[test]
    fn a_library_mesh_of_a_box_of_no_size_stands_by_its_foot() {
        let parts = drawn_from(
            vec![library_object(
                "cube",
                DVec3::new(3.0, 3.0, 0.0),
                0.0,
                DVec3::ZERO,
            )],
            &BTreeMap::new(),
            &cube_library([1.0; 4]),
        );
        let (low, high) = bounds(&parts[0].mesh);
        assert_near(low, DVec3::new(2.5, 2.5, 2.0));
        assert_near(high, DVec3::new(3.5, 3.5, 3.0));
    }

    proptest::proptest! {
        /// Whatever its size, place and turn, a library object's mesh fills its box exactly.
        #[test]
        fn a_library_mesh_fills_its_object_s_box(
            size in (0.05..20.0, 0.05..20.0, 0.05..20.0),
            position in (-50.0..50.0, -50.0..50.0, -3.0..3.0),
            turn in 0.0..360.0_f64,
        ) {
            let size = DVec3::new(size.0, size.1, size.2);
            let position = DVec3::new(position.0, position.1, position.2);
            let library = cube_library([1.0; 4]);
            let parts = drawn_from(vec![library_object("cube", position, turn, size)], &BTreeMap::new(), &library);
            let (low, high) = bounds(&parts[0].mesh);
            let (sin, cos) = turn.to_radians().sin_cos();
            let half = DVec2::new(
                (size.x * cos).abs() + (size.y * sin).abs(),
                (size.x * sin).abs() + (size.y * cos).abs(),
            ) / 2.0;
            let floor = position.z + 2.0;
            let tolerance = 1e-9 * (1.0 + size.max_element() + position.abs().max_element());
            proptest::prop_assert!(low.distance(DVec3::new(position.x - half.x, position.y - half.y, floor)) < tolerance);
            proptest::prop_assert!(high.distance(DVec3::new(position.x + half.x, position.y + half.y, floor + size.z)) < tolerance);
            proptest::prop_assert!((parts[0].mesh.volume() - size.x * size.y * size.z).abs() < tolerance * size.max_element().powi(2));
        }
    }

    /// A door's level: a wall along `x` from the origin, 4 m long, a door 1 m wide by 2 m from 1 m along it, its mesh a
    /// slab 0.2 m wide at its start end, on the wall's left face (the hinges' jamb, LH3D's hanging `Start`, `Left`),
    /// shown hanging as `mesh_hanging` says and set to hang as `leaf`.
    fn door_level(mesh_hanging: Option<Leaf>, leaf: Leaf) -> (Level, BTreeMap<String, Vec<u8>>) {
        let wall = Wall {
            id: Id::from_u128(1),
            start: DVec2::ZERO,
            end: DVec2::new(4.0, 0.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        };
        let mut door = Opening::new(
            Id::from_u128(2),
            &wall,
            FillingKind::Door,
            Length::metres(1.5),
        );
        door.position = Length::metres(1.0);
        door.outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(1.0, 2.0));
        door.filling.asset = Some(AssetRef::Bundle("meshes/d.glb".to_owned()));
        door.filling.mesh_hanging = mesh_hanging;
        door.filling.leaf = leaf;
        // glTF's (x, y, z) is ours (x, -z, y): the cube scaled to 0.2 along the wall, 2 m up, 0.1 m towards -z, our
        // +y, the wall's left.
        let slab = glb(r#"[{"mesh":0,"scale":[0.2,2,-0.1]}]"#, "", "");
        let level = Level {
            walls: vec![wall],
            openings: vec![door],
            ..Level::default()
        };
        (level, BTreeMap::from([("meshes/d.glb".to_owned(), slab)]))
    }

    /// The bounds of the door's mesh, drawn on a level at 0, hung as `leaf`, its mesh showing `mesh_hanging`.
    fn door_bounds(mesh_hanging: Option<Leaf>, leaf: Leaf) -> (DVec3, DVec3, crate::solid::Mesh) {
        let (level, files) = door_level(mesh_hanging, leaf);
        let solids = solid::level(&level, Length::ZERO, None, &files, &[], &Library::default());
        let mut parts = solids.of(Id::from_u128(2));
        let mesh = parts.next().expect("the door's mesh").mesh.clone();
        let (low, high) = bounds(&mesh);
        (low, high, mesh)
    }

    fn hung(hinges: crate::model::HingeEnd, opens: crate::model::WallFace) -> Leaf {
        Leaf { hinges, opens }
    }

    /// [`assert_near`] within what a mesh's `f32` vertices hold.
    fn assert_near_f32(actual: DVec3, expected: DVec3) {
        assert!(actual.distance(expected) < 1e-6, "{actual} != {expected}");
    }

    #[test]
    fn flipping_hinges_mirrors_a_door_s_mesh() {
        use crate::model::{HingeEnd, WallFace};
        let shown = hung(HingeEnd::Start, WallFace::Left);
        let (low, high, _) = door_bounds(Some(shown), shown);
        assert_near_f32(low, DVec3::new(1.0, 0.0, 0.0));
        assert_near_f32(high, DVec3::new(1.2, 0.1, 2.0));
        // Hinged at the other end: mirrored about the outline's middle, along the wall.
        let (low, high, _) = door_bounds(Some(shown), hung(HingeEnd::End, WallFace::Left));
        assert_near_f32(low, DVec3::new(1.8, 0.0, 0.0));
        assert_near_f32(high, DVec3::new(2.0, 0.1, 2.0));
    }

    #[test]
    fn flipping_the_side_mirrors_it_across_the_wall() {
        use crate::model::{HingeEnd, WallFace};
        let shown = hung(HingeEnd::Start, WallFace::Left);
        let (low, high, _) = door_bounds(Some(shown), hung(HingeEnd::Start, WallFace::Right));
        assert_near_f32(low, DVec3::new(1.0, -0.1, 0.0));
        assert_near_f32(high, DVec3::new(1.2, 0.0, 2.0));
    }

    #[test]
    fn a_mirrored_mesh_faces_outwards() {
        use crate::model::{HingeEnd, WallFace};
        let shown = hung(HingeEnd::Start, WallFace::Left);
        for leaf in [
            hung(HingeEnd::End, WallFace::Left),
            hung(HingeEnd::Start, WallFace::Right),
            hung(HingeEnd::End, WallFace::Right),
        ] {
            let (_, _, mesh) = door_bounds(Some(shown), leaf);
            assert!(mesh.is_closed(1e-9), "{leaf:?}");
            assert!(
                mesh.normals_agree(),
                "{leaf:?}: normals against the winding"
            );
            assert!((mesh.volume() - 0.04).abs() < 1e-6, "{leaf:?}: faces in");
        }
    }

    #[test]
    fn a_resized_door_is_mirrored_after_its_stretch() {
        use crate::model::{HingeEnd, WallFace};
        // Made for 1 m, widened to 2 m: the slab at the hinges' end stretched to 0.4 m, then mirrored to the far end.
        let shown = hung(HingeEnd::Start, WallFace::Left);
        let (mut level, files) = door_level(Some(shown), hung(HingeEnd::End, WallFace::Left));
        let door = &mut level.openings[0];
        door.filling.fitted = Some(crate::model::MeshFit {
            min: DVec2::ZERO,
            max: DVec2::new(1.0, 2.0),
        });
        door.outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(2.0, 2.0));
        let solids = solid::level(&level, Length::ZERO, None, &files, &[], &Library::default());
        let (low, high) = bounds(&solids.of(Id::from_u128(2)).next().expect("drawn").mesh);
        assert_near_f32(low, DVec3::new(2.6, 0.0, 0.0));
        assert_near_f32(high, DVec3::new(3.0, 0.1, 2.0));
    }

    #[test]
    fn a_hanging_not_known_mirrors_nothing() {
        use crate::model::{HingeEnd, WallFace};
        let (low, high, _) = door_bounds(None, hung(HingeEnd::End, WallFace::Right));
        assert_near_f32(low, DVec3::new(1.0, 0.0, 0.0));
        assert_near_f32(high, DVec3::new(1.2, 0.1, 2.0));
    }

    fn object(asset: Option<&str>, position: DVec3, rotation: f64, size: DVec3) -> Object {
        Object {
            id: Id::from_u128(7),
            name: String::new(),
            asset: asset.map(|path| AssetRef::Bundle(path.to_owned())),
            position,
            rotation: Angle::degrees(rotation),
            size,
            tilt: crate::units::Angle::ZERO,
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
        let solids = solid::level(
            &level,
            Length::metres(3.0),
            None,
            &files,
            &[],
            &Library::default(),
        );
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
        let solids = solid::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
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
        let solids = solid::level(
            &level,
            Length::metres(2.0),
            None,
            &files,
            &[],
            &Library::default(),
        );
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
            apex: None,
            closes: None,
            roof: None,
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
                mesh_hanging: None,
                leaf_kind: crate::model::LeafKind::Rigid,
            },
        };
        let files = BTreeMap::from([("meshes/w.glb".to_owned(), cube_glb([1.0; 4]))]);
        let level = Level {
            walls: vec![wall],
            openings: vec![opening],
            ..Level::default()
        };
        let solids = solid::level(
            &level,
            Length::metres(2.0),
            None,
            &files,
            &[],
            &Library::default(),
        );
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
            apex: None,
            closes: None,
            roof: None,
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
            solid::level(level, Length::ZERO, None, &files, &[], &Library::default())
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
            apex: None,
            closes: None,
            roof: None,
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
        let solids = solid::level(
            &level,
            Length::metres(2.0),
            None,
            &files,
            &[],
            &Library::default(),
        );
        let parts: Vec<_> = solids.of(Id::from_u128(2)).collect();
        // Made for x from 0 to 1 and a sill at 0.5: now from 0 to 2, raised by 0.5, as tall.
        let (low, high) = parts[0].mesh.bounds().expect("a cube");
        assert!(low.distance(DVec3::new(0.0, 1.0, 2.5)) < 1e-6, "{low}");
        assert!(high.distance(DVec3::new(1.0, 3.0, 3.5)) < 1e-6, "{high}");
        assert!(parts[0].mesh.normals_agree());
    }

    #[test]
    fn an_object_tilted_turns_about_the_middle_of_its_bottom() {
        // Lot 9t: a box 1 × 2 m, 0.1 m thick, its bottom's middle a metre up, tilted 30°: its back (`+y`) rises, its
        // front goes down, about that middle; then turned and moved as any object.
        let mut tilted = object(
            None,
            DVec3::new(0.0, 0.0, 1.0),
            0.0,
            DVec3::new(1.0, 2.0, 0.1),
        );
        tilted.tilt = Angle::degrees(30.0);
        let level = Level {
            objects: vec![tilted.clone()],
            ..Level::default()
        };
        let solids = solid::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let (low, high) = solids
            .of(Id::from_u128(7))
            .filter_map(|part| part.mesh.bounds())
            .reduce(|(l, h), (a, b)| (l.min(a), h.max(b)))
            .expect("its box");
        let (sin, cos) = 30f64.to_radians().sin_cos();
        assert!(
            low.distance(DVec3::new(-0.5, -cos - 0.1 * sin, 1.0 - sin)) < 1e-9,
            "{low}"
        );
        assert!(
            high.distance(DVec3::new(0.5, cos, 1.0 + sin + 0.1 * cos)) < 1e-9,
            "{high}"
        );
        // What the plan draws across it: the same.
        let (least, most) = tilted.across();
        assert!((least - low.y).abs() < 1e-9 && (most - high.y).abs() < 1e-9);
    }
}
