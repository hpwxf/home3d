//! Walls in 3D (journal/D-008): each wall's joined footprint (journal/D-007) extruded from the level's floor to its
//! sloping top. Each edge of the footprint rises as a vertical face; the two along the axis are the wall's faces,
//! the others its ends at the joins. The top is the footprint tilted onto the top's plane, the bottom the footprint
//! on the floor.

use glam::{DVec2, DVec3};

use crate::model::{Level, Wall, WallFace};
use crate::plan::{Footprint, Shape, footprints};
use crate::units::Length;

use super::mesh::{Frame, Mesh, reversed, triangles};
use super::{Part, Surface};

/// An edge shorter than this, metres, rises as no face: a footprint's corners may coincide (a cap of no width).
const DEGENERATE: f64 = 1e-9;

/// The parts of every wall of `level`, whose floor stands at `elevation`: per wall, its two faces and its edges.
pub(super) fn walls(level: &Level, elevation: Length) -> Vec<Part> {
    let mut parts = Vec::new();
    for footprint in footprints(&level.walls) {
        let Some(wall) = level.wall(footprint.wall) else {
            continue;
        };
        parts.extend(solid(wall, &footprint, elevation.in_metres()));
    }
    parts
}

/// The wall's top, as a plane over the plan: the height above the level's floor at any point, the slope from
/// `height_start` to `height_end` carried along the axis and across it unchanged.
struct Top {
    start: DVec2,
    height: f64,
    /// The rise per metre along the plan, a horizontal vector.
    gradient: DVec2,
}

impl Top {
    fn of(wall: &Wall) -> Self {
        let length = wall.length().in_metres();
        let rise = (wall.height_end - wall.height_start).in_metres();
        Self {
            start: wall.start,
            height: wall.height_start.in_metres(),
            gradient: wall.direction() * (rise / length),
        }
    }

    fn at(&self, point: DVec2) -> f64 {
        self.height + (point - self.start).dot(self.gradient)
    }

    /// The upward normal of the top's plane.
    fn normal(&self) -> DVec3 {
        DVec3::new(-self.gradient.x, -self.gradient.y, 1.0).normalize()
    }
}

/// One wall's solid: its right face, its left face, then its edges (ends, top and bottom).
fn solid(wall: &Wall, footprint: &Footprint, floor: f64) -> Vec<Part> {
    let top = Top::of(wall);
    // The outline, counter-clockwise, each point tagged with the surface of the edge leaving it.
    let mut outline = vec![
        (footprint.start.right, Surface::WallFace(WallFace::Right)),
        (footprint.end.right, Surface::WallEdge),
    ];
    outline.extend(
        footprint
            .end
            .centre
            .map(|centre| (centre, Surface::WallEdge)),
    );
    outline.push((footprint.end.left, Surface::WallFace(WallFace::Left)));
    outline.push((footprint.start.left, Surface::WallEdge));
    outline.extend(
        footprint
            .start
            .centre
            .map(|centre| (centre, Surface::WallEdge)),
    );

    let mut right = Mesh::default();
    let mut left = Mesh::default();
    let mut edges = Mesh::default();
    for (i, &(a, surface)) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()].0;
        let mesh = match surface {
            Surface::WallFace(WallFace::Right) => &mut right,
            Surface::WallFace(WallFace::Left) => &mut left,
            _ => &mut edges,
        };
        rise(mesh, a, b, &top, floor);
    }

    let points: Vec<DVec2> = outline.iter().map(|&(point, _)| point).collect();
    let triangles = triangles(&Shape {
        outline: points,
        holes: Vec::new(),
    });
    let lifted: Vec<DVec3> = triangles
        .points
        .iter()
        .map(|&p| p.extend(floor + top.at(p)))
        .collect();
    edges.add_placed(&lifted, &triangles.indices, top.normal());
    let ground: Vec<DVec3> = triangles.points.iter().map(|&p| p.extend(floor)).collect();
    let reversed = reversed(&triangles.indices);
    edges.add_placed(&ground, &reversed, DVec3::NEG_Z);

    [
        (Surface::WallFace(WallFace::Right), right),
        (Surface::WallFace(WallFace::Left), left),
        (Surface::WallEdge, edges),
    ]
    .into_iter()
    .filter(|(_, mesh)| !mesh.is_empty())
    .map(|(surface, mesh)| Part {
        element: Some(wall.id),
        surface,
        mesh,
    })
    .collect()
}

/// The vertical face over the footprint's edge from `a` to `b` (counter-clockwise, so the face looks out on its
/// right), from the floor to the top.
fn rise(mesh: &mut Mesh, a: DVec2, b: DVec2, top: &Top, floor: f64) {
    let length = a.distance(b);
    if length < DEGENERATE {
        return;
    }
    let frame = Frame {
        origin: a.extend(floor),
        along: ((b - a) / length).extend(0.0),
        across: DVec3::Z,
    };
    let face = Shape {
        outline: vec![
            DVec2::ZERO,
            DVec2::new(length, 0.0),
            DVec2::new(length, top.at(b)),
            DVec2::new(0.0, top.at(a)),
        ],
        holes: Vec::new(),
    };
    mesh.add_shape(&frame, &face);
}
