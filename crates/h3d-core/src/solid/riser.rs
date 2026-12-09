//! The risers of a split level in 3D (journal/D-008, R-new-split): where floors of two heights meet off the walls,
//! an upright face from the lower floor to the higher, standing over the slab's step as a room's floor stands over
//! the slab's top ([`super::slab::FLOOR_OVER_SLAB`]), facing the lower floor.

use glam::{DVec2, DVec3};

use crate::floors::Floors;
use crate::plan::Shape;
use crate::units::Length;

use super::mesh::{Frame, Mesh};
use super::slab::FLOOR_OVER_SLAB;
use super::{Part, Surface};

/// The risers of a level's `floors`, whose floor stands at `elevation`, as [`Floors::risers`] finds them: one part
/// each, of its room, coloured by the front end's palette.
pub(super) fn risers(floors: &Floors, elevation: Length) -> Vec<Part> {
    floors
        .risers()
        .into_iter()
        .filter_map(|riser| {
            let length = riser.from.distance(riser.to);
            let rise = (riser.high - riser.low).in_metres();
            if length <= 0.0 || rise <= 0.0 {
                return None;
            }
            let along = (riser.to - riser.from) / length;
            // The lower floor on the right, which the face looks at: `along` × up.
            let lower = DVec2::new(along.y, -along.x);
            let base = elevation.in_metres() + riser.low.in_metres() + FLOOR_OVER_SLAB;
            let frame = Frame {
                origin: (riser.from + lower * FLOOR_OVER_SLAB).extend(base),
                along: along.extend(0.0),
                across: DVec3::Z,
            };
            let mut mesh = Mesh::default();
            mesh.add_shape(
                &frame,
                &Shape {
                    outline: vec![
                        DVec2::ZERO,
                        DVec2::new(length, 0.0),
                        DVec2::new(length, rise),
                        DVec2::new(0.0, rise),
                    ],
                    holes: Vec::new(),
                },
            );
            Some(Part {
                element: Some(riser.room),
                surface: Surface::Riser,
                colour: None,
                material: None,
                // No surface the materials' picker sets (lot 9k): coloured by the palette.
                slot: None,
                picture: None,
                mesh,
            })
        })
        .collect()
}
