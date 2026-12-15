//! Floor slabs in 3D (journal/D-008): a storey's floor outline less its voids (its slab openings and the stairs that
//! reach it), extruded down by its thickness from the storey's floor; and rooms' floors over them, less the same
//! voids.

use glam::{DVec2, DVec3};

use crate::floors::Floors;
use crate::id::Id;
use crate::model::{FloorSlab, Level, MaterialSlot, SheetFace};
use crate::plan::Shape;
use crate::plan::shapes::{difference, intersection};
use crate::units::Length;

use super::mesh::{Frame, Mesh, reversed, snapped, triangles};
use super::{Colours, Part, Surface};

/// The voids through `level`'s floor slab and its rooms' floors: its slab openings, drawn by hand or imported, and
/// what each stair of the level `below` covers in plan, since it reaches this floor (journal/D-003, R3):
/// derived here, never stored.
pub(super) fn voids(level: &Level, below: Option<&Level>) -> Vec<Vec<DVec2>> {
    let stairs = below.into_iter().flat_map(|below| &below.stairs);
    level
        .slab_openings
        .iter()
        .map(|opening| opening.outline.points().to_vec())
        .chain(
            stairs
                .flat_map(crate::plan::stair_footprint)
                .map(|shape| shape.outline),
        )
        .collect()
}

/// The footprints of the walls of `below`, whose floor stands at `elevation`, that rise through the slab above them
/// to its top, the storey's floor at `top`, at both their ends (journal/D-008, R18): cut from that slab, so
/// that a wall's faces and top and the slab's edge and top never lie in one plane, which the depth buffer cannot
/// order (the user's check of 2b, a slab laid under the walls' outer faces). A wall stopping under the slab, within
/// it, or sloping down into it at one end cuts nothing: the slab stays whole over it, no slot nor hole left above
/// its top. The walls the user hid are left out: no hole where nothing is drawn. A wall's lowest top is `lowest`'s:
/// its stored top's, or under the roof it rises to, the underside's (journal/D-005, R-new-bound).
pub(super) fn bearing(
    below: &Level,
    elevation: Length,
    top: Length,
    lowest: &dyn Fn(&crate::model::Wall) -> Length,
) -> Vec<Vec<DVec2>> {
    let hidden = below.hidden_ids();
    let reach = top.in_metres() - elevation.in_metres() - BEARING_TOLERANCE;
    crate::plan::footprints(&below.walls)
        .into_iter()
        .filter(|footprint| !hidden.contains(&footprint.wall))
        .filter(|footprint| {
            below
                .wall(footprint.wall)
                .is_some_and(|wall| lowest(wall).in_metres() >= reach)
        })
        .map(|footprint| footprint.outline().points().to_vec())
        .collect()
}

/// How far, metres, a wall's top may stop under the slab's top and still go through it: the rounding of heights
/// typed or imported.
const BEARING_TOLERANCE: f64 = 1e-3;

/// The floor slab under a level whose floor stands at `elevation`, as its top, its edge and its underside, each in
/// its material; nothing when nothing is left of it. `cuts`, the level's [`voids`], go through it. Its parts carry
/// `element`: its storey's identifier, which selects it (journal/D-009, R27), or none. Its top follows the
/// floors of a split level, `floors`, raised or lowered over it ([`heights`]); its underside stays.
pub(super) fn floor(
    floor: &FloorSlab,
    cuts: &[Vec<DVec2>],
    floors: Option<&Floors>,
    elevation: Length,
    element: Option<Id>,
    colours: Colours<'_>,
) -> Vec<Part> {
    let level = elevation.in_metres();
    let bottom = level - floor.thickness.in_metres();
    let (mut upper_face, mut edge, mut under) = (Mesh::default(), Mesh::default(), Mesh::default());
    let raised = floors.map_or_else(Vec::new, Floors::raised);
    for (shape, offset) in heights(floor, cuts, &raised) {
        let top = level + offset;
        let thickness = top - bottom;
        // Lowered through the slab, which `validate` refuses: nothing left of it there.
        if thickness <= 0.0 {
            continue;
        }
        let triangles = triangles(&shape);
        let upper: Vec<DVec3> = triangles.points.iter().map(|&p| p.extend(top)).collect();
        upper_face.add_placed(&upper, &triangles.indices, DVec3::Z);
        let lower: Vec<DVec3> = triangles.points.iter().map(|&p| p.extend(bottom)).collect();
        let reversed = reversed(&triangles.indices);
        under.add_placed(&lower, &reversed, DVec3::NEG_Z);
        // The outline counter-clockwise and the holes clockwise: the material lies left of every edge.
        for contour in shape.contours() {
            for (i, &a) in contour.iter().enumerate() {
                let b = contour[(i + 1) % contour.len()];
                let length = a.distance(b);
                if length < 1e-9 {
                    continue;
                }
                let frame = Frame {
                    origin: a.extend(bottom),
                    along: ((b - a) / length).extend(0.0),
                    across: DVec3::Z,
                };
                let side = Shape {
                    outline: vec![
                        DVec2::ZERO,
                        DVec2::new(length, 0.0),
                        DVec2::new(length, thickness),
                        DVec2::new(0.0, thickness),
                    ],
                    holes: Vec::new(),
                };
                edge.add_shape(&frame, &side);
            }
        }
    }
    let materials = floor.materials;
    [
        (upper_face, SheetFace::Top, materials.top),
        (edge, SheetFace::Edge, materials.edge),
        (under, SheetFace::Under, materials.under),
    ]
    .into_iter()
    .filter(|(mesh, _, _)| !mesh.is_empty())
    .map(|(mesh, face, material)| Part {
        element,
        surface: Surface::Slab,
        colour: colours.of(material),
        material,
        slot: Some(MaterialSlot::Slab(face)),
        picture: None,
        mesh,
    })
    .collect()
}

/// The slab's outline less `cuts`, in pieces each at one height above the storey's floor, metres (journal/D-008,
/// R16): each of `raised`'s floors ([`Floors::raised`]: doorways, then rooms' zones from the highest down)
/// over what the ones before it left, the rest at the storey's floor. The whole of it at the storey's floor without
/// them.
fn heights(
    floor: &FloorSlab,
    cuts: &[Vec<DVec2>],
    raised: &[(Vec<Vec<DVec2>>, f64)],
) -> Vec<(Shape, f64)> {
    let outline = floor.outline.points().to_vec();
    let mut taken = cuts.to_vec();
    let mut pieces = Vec::new();
    for (contours, height) in raised {
        for part in intersection(contours, std::slice::from_ref(&outline)) {
            let mut away = taken.clone();
            away.extend(part.holes);
            pieces.extend(
                difference(&[part.outline], &away)
                    .into_iter()
                    .map(|shape| (shape, *height)),
            );
        }
        taken.extend(contours.iter().cloned());
    }
    pieces.extend(
        difference(&[outline], &taken)
            .into_iter()
            .map(|shape| (shape, 0.0)),
    );
    pieces
}

/// How far, metres, a room's floor lies over its slab's top: as a floor covering would, and enough for the depth
/// buffer to tell them apart at the distances the orbit fits a house to (D-008, R3).
pub(super) const FLOOR_OVER_SLAB: f64 = 0.005;

/// Under this area, square metres, what is left of a room's floor by its voids is a sliver of the booleans.
const SLIVER: f64 = 1e-6;

/// The floor of every room of `level`, whose floor stands at `elevation`: the room's polygon less `voids`, the level's
/// [`voids`], which go through the slab under it, just over the slab and facing up, at its floor offset.
pub(super) fn floors(
    level: &Level,
    voids: &[Vec<DVec2>],
    elevation: Length,
    colours: Colours<'_>,
) -> Vec<Part> {
    let level_z = elevation.in_metres() + FLOOR_OVER_SLAB;
    level
        .rooms
        .iter()
        .filter_map(|room| {
            // Raised or lowered within its storey (journal/D-005, R15).
            let z = level_z + room.floor_offset.in_metres();
            let mut mesh = Mesh::default();
            // The booleans also turn a room drawn clockwise, as LH3D draws some, counter-clockwise.
            let exact: Vec<DVec2> = room
                .outline
                .points()
                .iter()
                .chain(voids.iter().flatten())
                .copied()
                .collect();
            // A sliver the booleans leave where a room's edge runs along a void's is no floor.
            for shape in snapped(difference(&[room.outline.points().to_vec()], voids), &exact)
                .into_iter()
                .filter(|shape| shape.area() > SLIVER)
            {
                let triangles = triangles(&shape);
                let placed: Vec<DVec3> = triangles.points.iter().map(|p| p.extend(z)).collect();
                mesh.add_placed(&placed, &triangles.indices, DVec3::Z);
            }
            (!mesh.is_empty()).then_some(Part {
                element: Some(room.id),
                surface: Surface::Floor,
                colour: colours.of(room.floor),
                material: room.floor,
                slot: Some(MaterialSlot::Floor { room: room.id }),
                picture: None,
                mesh,
            })
        })
        .collect()
}
