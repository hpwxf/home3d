//! Roofs in 3D (journal/D-008): drawn from the faces LH3D computed (an imported shape, journal/D-005) until our roof
//! generator exists, each planar polygon triangulated in its own plane, on both sides, LH3D's faces not all turning
//! the same way.

use glam::{DVec2, DVec3};

use crate::model::Level;
use crate::plan::Shape;
use crate::units::Length;

use super::mesh::{Mesh, reversed, triangles};
use super::{Part, Surface};

/// A face whose area is under this, square metres, draws nothing.
const NO_AREA: f64 = 1e-12;

/// The parts of every roof of `level`, whose floor stands at `elevation`.
pub(super) fn roofs(level: &Level, elevation: Length) -> Vec<Part> {
    let lift = DVec3::Z * elevation.in_metres();
    level
        .roofs
        .iter()
        .filter_map(|roof| {
            let mut mesh = Mesh::default();
            for face in &roof.imported_faces {
                let points: Vec<DVec3> = face.iter().map(|&p| p + lift).collect();
                both_sides(&mut mesh, &points);
            }
            (!mesh.is_empty()).then_some(Part {
                element: Some(roof.id),
                surface: Surface::Roof,
                colour: None,
                mesh,
            })
        })
        .collect()
}

/// A planar polygon in space, triangulated in its plane, once facing each way. The triangles keep the polygon's own
/// points, so that faces sharing an edge share it exactly, a face a hair off its plane included.
fn both_sides(mesh: &mut Mesh, points: &[DVec3]) {
    if points.len() < 3 {
        return;
    }
    let origin = points[0];
    // Newell's normal, about the first point: twice the area along the normal, whatever the polygon's shape, and
    // free of the rounding absolute coordinates far from the project's origin would bring.
    let newell: DVec3 = (0..points.len())
        .map(|i| (points[i] - origin).cross(points[(i + 1) % points.len()] - origin))
        .sum();
    if newell.length() / 2.0 < NO_AREA {
        return;
    }
    let normal = newell.normalize();
    let along = (points[1] - origin)
        .reject_from(normal)
        .normalize_or(normal.any_orthonormal_vector());
    let across = normal.cross(along);
    let flat: Vec<DVec2> = points
        .iter()
        .map(|&p| DVec2::new((p - origin).dot(along), (p - origin).dot(across)))
        .collect();
    let triangles = triangles(&Shape {
        outline: flat.clone(),
        holes: Vec::new(),
    });
    // Each point of the triangulation back in space: the polygon's own where it is one (the triangulation puts
    // them back exactly), on the face's plane otherwise.
    let placed: Vec<DVec3> = triangles
        .points
        .iter()
        .map(|p| {
            flat.iter()
                .position(|q| q == p)
                .map_or_else(|| origin + along * p.x + across * p.y, |i| points[i])
        })
        .collect();
    mesh.add_placed(&placed, &triangles.indices, normal);
    mesh.add_placed(&placed, &reversed(&triangles.indices), -normal);
}
