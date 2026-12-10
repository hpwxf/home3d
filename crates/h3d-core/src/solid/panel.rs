//! Panels in 3D (journal/D-008, R10): each a closed slab, its outer face, the same polygon set back by its
//! thickness, and its edges between.

use glam::{DVec2, DVec3};

use super::mesh::{Mesh, reversed, triangles};
use super::{Colours, Part, Surface};
use crate::model::Level;
use crate::plan::Shape;
use crate::units::Length;

/// Below this area, square metres, a panel's face is no face.
const NO_AREA: f64 = 1e-9;

/// The parts of every panel of `level`, whose floor stands at `elevation`: its face in its face's material, its back
/// and edges in the other.
pub(super) fn panels(level: &Level, elevation: Length, colours: Colours<'_>) -> Vec<Part> {
    let lift = DVec3::Z * elevation.in_metres();
    let mut parts = Vec::new();
    for panel in &level.panels {
        let face: Vec<DVec3> = panel.face.iter().map(|&p| p + lift).collect();
        let Some((front, rest)) = slab(&face, panel.thickness.in_metres()) else {
            continue;
        };
        for (mesh, material) in [(front, panel.materials.face), (rest, panel.materials.rest)] {
            parts.push(Part {
                element: Some(panel.id),
                surface: Surface::Panel,
                colour: colours.of(material),
                material,
                slot: None,
                picture: None,
                mesh,
            });
        }
    }
    parts
}

/// A slab of `face` (a planar polygon, counter-clockwise seen from outside) set back by `thickness`, metres: its
/// face, then its back and edges; `None` for a face of no area or a slab of no thickness.
fn slab(face: &[DVec3], thickness: f64) -> Option<(Mesh, Mesh)> {
    if face.len() < 3 || thickness <= 0.0 {
        return None;
    }
    let origin = face[0];
    let newell: DVec3 = (0..face.len())
        .map(|i| (face[i] - origin).cross(face[(i + 1) % face.len()] - origin))
        .sum();
    if newell.length() / 2.0 < NO_AREA {
        return None;
    }
    let normal = newell.normalize();
    let along = (face[1] - origin)
        .reject_from(normal)
        .normalize_or(normal.any_orthonormal_vector());
    let across = normal.cross(along);
    let flat: Vec<DVec2> = face
        .iter()
        .map(|&p| DVec2::new((p - origin).dot(along), (p - origin).dot(across)))
        .collect();
    let triangulated = triangles(&Shape {
        outline: flat.clone(),
        holes: Vec::new(),
    });
    // The triangulation's points back in space: the face's own where they are one, on its plane otherwise.
    let placed: Vec<DVec3> = triangulated
        .points
        .iter()
        .map(|p| {
            flat.iter()
                .position(|q| q == p)
                .map_or_else(|| origin + along * p.x + across * p.y, |i| face[i])
        })
        .collect();
    let mut front = Mesh::default();
    front.add_placed(&placed, &triangulated.indices, normal);
    let back = normal * -thickness;
    let mut rest = Mesh::default();
    let behind: Vec<DVec3> = placed.iter().map(|&p| p + back).collect();
    rest.add_placed(&behind, &reversed(&triangulated.indices), -normal);
    for i in 0..face.len() {
        let (a, b) = (face[i], face[(i + 1) % face.len()]);
        let Some(outward) = (b - a).cross(normal).try_normalize() else {
            continue;
        };
        rest.add_placed(&[a, b, b + back, a + back], &[0, 3, 2, 0, 2, 1], outward);
    }
    Some((front, rest))
}
