//! Floor slabs in 3D (journal/D-008): a storey's floor outline less its slab openings, extruded down by its
//! thickness from the storey's floor; and rooms' floors over them, less the same openings.

use glam::{DVec2, DVec3};

use crate::model::{FloorSlab, Level, MaterialSlot, SheetFace, SlabOpening};
use crate::plan::Shape;
use crate::plan::shapes::difference;
use crate::units::Length;

use super::mesh::{Frame, Mesh, reversed, snapped, triangles};
use super::{Colours, Part, Surface};

/// The floor slab under a level whose floor stands at `elevation`, as its top, its edge and its underside, each in
/// its material; nothing when nothing is left of it. A slab opening of the level goes through it (a stair void).
pub(super) fn floor(
    floor: &FloorSlab,
    openings: &[SlabOpening],
    elevation: Length,
    colours: Colours<'_>,
) -> Vec<Part> {
    let top = elevation.in_metres();
    let thickness = floor.thickness.in_metres();
    let bottom = top - thickness;
    let cuts: Vec<Vec<DVec2>> = openings
        .iter()
        .map(|opening| opening.outline.points().to_vec())
        .collect();
    let (mut upper_face, mut edge, mut under) = (Mesh::default(), Mesh::default(), Mesh::default());
    for shape in difference(&[floor.outline.points().to_vec()], &cuts) {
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
        element: None,
        surface: Surface::Slab,
        colour: colours.of(material),
        material,
        slot: Some(MaterialSlot::Slab(face)),
        picture: None,
        mesh,
    })
    .collect()
}

/// How far, metres, a room's floor lies over its slab's top: as a floor covering would, and enough for the depth
/// buffer to tell them apart at the distances the orbit fits a house to (D-008, R3).
const FLOOR_OVER_SLAB: f64 = 0.005;

/// Under this area, square metres, what is left of a room's floor by its voids is a sliver of the booleans.
const SLIVER: f64 = 1e-6;

/// The floor of every room of `level`, whose floor stands at `elevation`: the room's polygon less the level's slab
/// openings, which go through the slab under it, just over the slab and facing up.
pub(super) fn floors(level: &Level, elevation: Length, colours: Colours<'_>) -> Vec<Part> {
    let z = elevation.in_metres() + FLOOR_OVER_SLAB;
    let voids: Vec<Vec<DVec2>> = level
        .slab_openings
        .iter()
        .map(|opening| opening.outline.points().to_vec())
        .collect();
    level
        .rooms
        .iter()
        .filter_map(|room| {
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
            for shape in snapped(
                difference(&[room.outline.points().to_vec()], &voids),
                &exact,
            )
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
