//! Floor slabs in 3D (journal/D-008): a storey's floor outline less its slab openings, extruded down by its
//! thickness from the storey's floor.

use glam::{DVec2, DVec3};

use crate::model::{FloorSlab, SlabOpening};
use crate::plan::Shape;
use crate::plan::shapes::difference;
use crate::units::Length;

use super::mesh::{Frame, Mesh, reversed, triangles};
use super::{Part, Surface};

/// The floor slab under a level whose floor stands at `elevation`, or `None` when nothing is left of it. A slab
/// opening of the level goes through it (a stair void).
pub(super) fn floor(
    floor: &FloorSlab,
    openings: &[SlabOpening],
    elevation: Length,
) -> Option<Part> {
    let top = elevation.in_metres();
    let thickness = floor.thickness.in_metres();
    let bottom = top - thickness;
    let cuts: Vec<Vec<DVec2>> = openings
        .iter()
        .map(|opening| opening.outline.points().to_vec())
        .collect();
    let mut mesh = Mesh::default();
    for shape in difference(&[floor.outline.points().to_vec()], &cuts) {
        let triangles = triangles(&shape);
        let upper: Vec<DVec3> = triangles.points.iter().map(|&p| p.extend(top)).collect();
        mesh.add_placed(&upper, &triangles.indices, DVec3::Z);
        let lower: Vec<DVec3> = triangles.points.iter().map(|&p| p.extend(bottom)).collect();
        let reversed = reversed(&triangles.indices);
        mesh.add_placed(&lower, &reversed, DVec3::NEG_Z);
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
                mesh.add_shape(&frame, &side);
            }
        }
    }
    (!mesh.is_empty()).then_some(Part {
        element: None,
        surface: Surface::Slab,
        mesh,
    })
}
