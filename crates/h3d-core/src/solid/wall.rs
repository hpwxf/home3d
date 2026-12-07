//! Walls in 3D (journal/D-008): each wall's joined footprint (journal/D-007) extruded from the level's floor to its
//! sloping top, less its openings. Each edge of the footprint rises as a vertical face; the two along the axis are
//! the wall's faces, the others its ends at the joins. An opening is clipped to the stretch of the axis both faces
//! cover, laid on each face by its distance along the axis, and closed by its reveals across the wall; where it
//! reaches the floor, the top or a square end, the bottom, the top or that end is cut instead.

use glam::{DVec2, DVec3};

use crate::model::{Level, Opening, Wall, WallFace};
use crate::plan::shapes::{difference, intersection, signed_area};
use crate::plan::{Footprint, Shape, footprints};
use crate::units::Length;

use super::mesh::{Frame, Mesh, reversed, snapped, triangles};
use super::{Part, Surface};

/// An edge shorter than this, metres, rises as no face: a footprint's corners may coincide (a cap of no width).
const DEGENERATE: f64 = 1e-9;

/// Closer than this, metres, a cut's edge lies on the floor, the top or a wall's end.
const ON: f64 = 1e-7;

/// Closer than this, metres, a coordinate the booleans computed is the given one it came from.
const SNAP: f64 = 1e-6;

/// How far, metres, a cut on an edge of a face runs past it.
const OVERSHOOT: f64 = 1.0;

/// Under this area, square metres, a cut collapsed onto an edge by the snap.
const COLLAPSED: f64 = 1e-12;

/// The parts of every wall of `level`, whose floor stands at `elevation`: per wall, its two faces, its edges and
/// its reveals.
pub(super) fn walls(level: &Level, elevation: Length) -> Vec<Part> {
    let mut parts = Vec::new();
    for footprint in footprints(&level.walls) {
        let Some(wall) = level.wall(footprint.wall) else {
            continue;
        };
        let openings: Vec<&Opening> = level
            .openings
            .iter()
            .filter(|opening| opening.wall == wall.id)
            .collect();
        parts.extend(solid(wall, &footprint, &openings, elevation.in_metres()));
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

/// A side of the footprint along the axis, from its start's corner to its end's: where it lies at a distance along
/// the axis. A side narrowed to a thinner wall is not parallel to the axis.
struct Side {
    from: DVec2,
    to: DVec2,
    /// The distances of `from` and `to` along the axis.
    span: (f64, f64),
}

impl Side {
    fn new(from: DVec2, to: DVec2, wall: &Wall) -> Self {
        Self {
            from,
            to,
            span: (along(wall, from), along(wall, to)),
        }
    }

    /// The point of the side at `s` along the axis.
    fn at(&self, s: f64) -> DVec2 {
        let (s0, s1) = self.span;
        if (s1 - s0).abs() < DEGENERATE {
            return self.from;
        }
        self.from.lerp(self.to, (s - s0) / (s1 - s0))
    }
}

/// The distance of `point` along the wall's axis, from its start.
fn along(wall: &Wall, point: DVec2) -> f64 {
    (point - wall.start).dot(wall.direction())
}

/// Where a wall's openings are cut, along its axis `s` and up from the floor `z`.
#[derive(Default)]
struct Cuts {
    /// The cuts, `(s, z)`: their outlines counter-clockwise, the islands of wall they enclose clockwise, the void on
    /// the left of every edge.
    shapes: Vec<Shape>,
    /// Stretches `(s0, s1)` where a cut reaches the floor: the bottom opens there.
    floor: Vec<(f64, f64)>,
    /// Stretches where a cut reaches the top: the top opens there.
    top: Vec<(f64, f64)>,
    /// Heights `(z0, z1)` where a cut reaches the start's square end, and the end's.
    start: Vec<(f64, f64)>,
    end: Vec<(f64, f64)>,
}

/// One wall's solid: its right face, its left face, its edges (ends, top and bottom), its reveals.
fn solid(wall: &Wall, footprint: &Footprint, openings: &[&Opening], floor: f64) -> Vec<Part> {
    let top = Top::of(wall);
    let right = Side::new(footprint.start.right, footprint.end.right, wall);
    let left = Side::new(footprint.start.left, footprint.end.left, wall);
    let square = |end: &crate::plan::WallEnd, s: f64| {
        [end.left, end.right]
            .into_iter()
            .chain(end.centre)
            .all(|point| (along(wall, point) - s).abs() < ON)
    };
    let low = right.span.0.max(left.span.0);
    let high = right.span.1.min(left.span.1);
    let (start_square, end_square) = (square(&footprint.start, low), square(&footprint.end, high));
    let height = |s: f64| top.at(wall.start + wall.direction() * s);
    let mut reveals = Mesh::default();
    let cuts = cuts(openings, (low, high), &height);
    let cuts = classify(
        cuts,
        (low, high),
        (start_square, end_square),
        &height,
        |p, q| {
            reveal(&mut reveals, wall, (&right, &left), (p, q), floor);
        },
    );

    let outline = tagged(footprint);

    let mut right_face = Mesh::default();
    let mut left_face = Mesh::default();
    let mut edges = Mesh::default();
    for (i, &(a, surface)) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()].0;
        let length = a.distance(b);
        if length < DEGENERATE {
            continue;
        }
        let (sa, sb) = (along(wall, a), along(wall, b));
        let laid = if matches!(surface, Surface::WallFace(_)) && (sb - sa).abs() > DEGENERATE {
            Laid::on_face(&cuts, (sa, sb), length)
        } else if start_square && (sa - low).abs() < ON && (sb - low).abs() < ON {
            Laid::bands(&cuts.start, length)
        } else if end_square && (sa - high).abs() < ON && (sb - high).abs() < ON {
            Laid::bands(&cuts.end, length)
        } else {
            Laid::default()
        };
        let mesh = match surface {
            Surface::WallFace(WallFace::Right) => &mut right_face,
            Surface::WallFace(WallFace::Left) => &mut left_face,
            _ => &mut edges,
        };
        rise(mesh, (a, b), &top, floor, &laid);
    }

    let points: Vec<DVec2> = outline.iter().map(|&(point, _)| point).collect();
    top_and_bottom(
        wall,
        &mut edges,
        &points,
        &cuts,
        (&right, &left),
        &top,
        floor,
    );

    [
        (Surface::WallFace(WallFace::Right), right_face),
        (Surface::WallFace(WallFace::Left), left_face),
        (Surface::WallEdge, edges),
        (Surface::Reveal, reveals),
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

/// The footprint's outline, counter-clockwise, each point tagged with the surface of the edge leaving it.
fn tagged(footprint: &Footprint) -> Vec<(DVec2, Surface)> {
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
    outline
}

/// The top, tilted onto its plane, and the bottom: the footprint less the stretches where a cut opens them, across
/// the wall from its right side to its left.
fn top_and_bottom(
    wall: &Wall,
    edges: &mut Mesh,
    points: &[DVec2],
    cuts: &Cuts,
    (right, left): (&Side, &Side),
    top: &Top,
    floor: f64,
) {
    // Each stretch runs past both sides, for the reason a cut runs past the top in `solid`; the corners on the sides
    // are the points its crossings are put back on.
    let out = wall.direction().perp() * OVERSHOOT;
    let across = |stretches: &[(f64, f64)]| -> (Vec<Vec<DVec2>>, Vec<DVec2>) {
        let quads = stretches
            .iter()
            .map(|&(s0, s1)| {
                vec![
                    right.at(s0) - out,
                    right.at(s1) - out,
                    left.at(s1) + out,
                    left.at(s0) + out,
                ]
            })
            .collect();
        let corners = stretches
            .iter()
            .flat_map(|&(s0, s1)| [right.at(s0), right.at(s1), left.at(s1), left.at(s0)])
            .collect();
        (quads, corners)
    };
    let (quads, corners) = across(&cuts.top);
    for shape in flat(points, &quads, &corners) {
        let triangles = triangles(&shape);
        let lifted: Vec<DVec3> = triangles
            .points
            .iter()
            .map(|&p| p.extend(floor + top.at(p)))
            .collect();
        edges.add_placed(&lifted, &triangles.indices, top.normal());
    }
    let (quads, corners) = across(&cuts.floor);
    for shape in flat(points, &quads, &corners) {
        let triangles = triangles(&shape);
        let ground: Vec<DVec3> = triangles.points.iter().map(|&p| p.extend(floor)).collect();
        edges.add_placed(&ground, &reversed(&triangles.indices), DVec3::NEG_Z);
    }
}

/// The openings' outlines along the axis, `(s, z)`, clipped to the stretch `(low, high)` both faces cover and to the
/// wall's height, merged where they overlap.
fn cuts(
    openings: &[&Opening],
    (low, high): (f64, f64),
    height: &impl Fn(f64) -> f64,
) -> Vec<Shape> {
    if high - low < DEGENERATE || openings.is_empty() {
        return Vec::new();
    }
    let region = vec![
        DVec2::new(low, 0.0),
        DVec2::new(high, 0.0),
        DVec2::new(high, height(high)),
        DVec2::new(low, height(low)),
    ];
    let outlines: Vec<Vec<DVec2>> = openings
        .iter()
        .map(|opening| {
            let position = opening.position.in_metres();
            opening
                .outline
                .points()
                .iter()
                .map(|p| DVec2::new(position + p.x, p.y))
                .collect()
        })
        .collect();
    // The booleans move points by nanometres, and make new ones where an opening crosses the region's edge: each
    // coordinate is put back on the values it came from (an end of the stretch, a sill, a head, the floor, the top).
    let given: Vec<DVec2> = outlines.iter().flatten().chain(&region).copied().collect();
    let exact = |value: f64, of: fn(&DVec2) -> f64| {
        given
            .iter()
            .map(of)
            .filter(|exact| (exact - value).abs() < SNAP)
            .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
            .unwrap_or(value)
    };
    let fix = |contour: Vec<DVec2>| -> Option<Vec<DVec2>> {
        let mut contour: Vec<DVec2> = contour
            .into_iter()
            .map(|p| {
                // The region's edges first: an opening's sill a hair off the floor (LH3D writes some at a few
                // hundredths of a micrometre) is on it.
                let s = [low, high]
                    .into_iter()
                    .find(|end| (end - p.x).abs() < SNAP)
                    .unwrap_or_else(|| exact(p.x, |q| q.x));
                let z = [0.0, height(s)]
                    .into_iter()
                    .find(|edge| (edge - p.y).abs() < SNAP)
                    .unwrap_or_else(|| exact(p.y, |q| q.y));
                DVec2::new(s, z)
            })
            .collect();
        // A cut thinner than the snap collapses onto an edge: it cuts nothing.
        contour.dedup();
        while contour.len() > 1 && contour.first() == contour.last() {
            contour.pop();
        }
        (contour.len() >= 3 && signed_area(&contour).abs() > COLLAPSED).then_some(contour)
    };
    intersection(&outlines, std::slice::from_ref(&region))
        .into_iter()
        .filter_map(|shape| {
            Some(Shape {
                outline: fix(shape.outline)?,
                holes: shape.holes.into_iter().filter_map(fix).collect(),
            })
        })
        .collect()
}

/// Sorts the cuts' edges: those on the floor, the top or a square end open that face; every other one is a reveal,
/// handed to `reveal`.
fn classify(
    shapes: Vec<Shape>,
    (low, high): (f64, f64),
    (start_square, end_square): (bool, bool),
    height: &impl Fn(f64) -> f64,
    mut reveal: impl FnMut(DVec2, DVec2),
) -> Cuts {
    let mut cuts = Cuts::default();
    for contour in shapes.iter().flat_map(Shape::contours) {
        for (i, &p) in contour.iter().enumerate() {
            let q = contour[(i + 1) % contour.len()];
            let both = |test: &dyn Fn(DVec2) -> bool| test(p) && test(q);
            if both(&|x| x.y.abs() < ON) {
                cuts.floor.push((p.x.min(q.x), p.x.max(q.x)));
            } else if both(&|x| (x.y - height(x.x)).abs() < ON) {
                cuts.top.push((p.x.min(q.x), p.x.max(q.x)));
            } else if start_square && both(&|x| (x.x - low).abs() < ON) {
                cuts.start.push((p.y.min(q.y), p.y.max(q.y)));
            } else if end_square && both(&|x| (x.x - high).abs() < ON) {
                cuts.end.push((p.y.min(q.y), p.y.max(q.y)));
            } else {
                reveal(p, q);
            }
        }
    }
    cuts.shapes = shapes;
    cuts
}

/// The reveal under the cut's edge from `p` to `q` (`(s, z)`, the void on its left): across the wall from the right
/// face to the left one, facing the void.
fn reveal(
    mesh: &mut Mesh,
    wall: &Wall,
    (right, left): (&Side, &Side),
    (p, q): (DVec2, DVec2),
    floor: f64,
) {
    if p.distance(q) < DEGENERATE {
        return;
    }
    let corners = [
        right.at(p.x).extend(floor + p.y),
        right.at(q.x).extend(floor + q.y),
        left.at(q.x).extend(floor + q.y),
        left.at(p.x).extend(floor + p.y),
    ];
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    let void = wall.direction().extend(0.0) * -(q.y - p.y) + DVec3::Z * (q.x - p.x);
    let indices: [u32; 6] = if normal.dot(void) >= 0.0 {
        [0, 1, 2, 0, 2, 3]
    } else {
        [0, 2, 1, 0, 3, 2]
    };
    let normal = normal.normalize_or_zero() * normal.dot(void).signum();
    mesh.add_placed(&corners, &indices, normal);
}

/// The cut's outline, `(s, z)`, its points on the floor moved below it: along the edge that leaves the floor
/// there, so that edge keeps its line; straight down where both its edges lie on it.
fn below_floor(contour: &[DVec2]) -> Vec<DVec2> {
    let on = |p: DVec2| p.y.abs() < ON;
    let n = contour.len();
    (0..n)
        .map(|i| {
            let p = contour[i];
            if !on(p) {
                return p;
            }
            let (prev, next) = (contour[(i + n - 1) % n], contour[(i + 1) % n]);
            let leaving = match (on(prev), on(next)) {
                (true, true) => return DVec2::new(p.x, p.y - OVERSHOOT),
                (true, false) => p - next,
                (false, true) => p - prev,
                (false, false) => return p,
            };
            if leaving.y >= 0.0 {
                return p;
            }
            p + leaving * (OVERSHOOT / -leaving.y)
        })
        .collect()
}

/// The cuts laid on one vertical face, `(u, z)` with `u` along the face from its first corner.
#[derive(Default)]
struct Laid {
    /// The cuts' outlines, a cut on the floor reaching below it, so that no edge of the cut lies along the face's,
    /// which the booleans' integer grid could part by a sliver; on the top, `rise` levels the face instead.
    holes: Vec<Vec<DVec2>>,
    /// The islands of wall the cuts enclose: they stay on the face.
    islands: Vec<Vec<DVec2>>,
    /// The cuts' own points, where the booleans' crossings are put back.
    hints: Vec<DVec2>,
}

impl Laid {
    /// The cuts on a face along the axis, from `sa` to `sb` along it, `length` long.
    fn on_face(cuts: &Cuts, (sa, sb): (f64, f64), length: f64) -> Self {
        let on_face = |contour: &[DVec2]| -> Vec<DVec2> {
            contour
                .iter()
                .map(|p| DVec2::new((p.x - sa) / (sb - sa) * length, p.y))
                .collect()
        };
        Self {
            holes: cuts
                .shapes
                .iter()
                .map(|shape| on_face(&below_floor(&shape.outline)))
                .collect(),
            islands: cuts
                .shapes
                .iter()
                .flat_map(|shape| &shape.holes)
                .map(|hole| on_face(hole))
                .collect(),
            hints: cuts
                .shapes
                .iter()
                .flat_map(|shape| on_face(&shape.outline))
                .collect(),
        }
    }

    /// Bands across a square end's face `length` wide, from `z0` to `z1` each.
    fn bands(heights: &[(f64, f64)], length: f64) -> Self {
        Self {
            holes: bands(heights, length),
            ..Self::default()
        }
    }
}

/// Bands across a face `length` wide, from `z0` to `z1` each.
fn bands(heights: &[(f64, f64)], length: f64) -> Vec<Vec<DVec2>> {
    heights
        .iter()
        .map(|&(z0, z1)| {
            vec![
                DVec2::new(0.0, z0),
                DVec2::new(length, z0),
                DVec2::new(length, z1),
                DVec2::new(0.0, z1),
            ]
        })
        .collect()
}

/// The footprint less `cuts`, as shapes put back on the points given and on `hints`.
fn flat(footprint: &[DVec2], cuts: &[Vec<DVec2>], hints: &[DVec2]) -> Vec<Shape> {
    if cuts.is_empty() {
        return vec![Shape {
            outline: footprint.to_vec(),
            holes: Vec::new(),
        }];
    }
    let exact: Vec<DVec2> = footprint
        .iter()
        .chain(cuts.iter().flatten())
        .chain(hints)
        .copied()
        .collect();
    snapped(difference(&[footprint.to_vec()], cuts), &exact)
}

/// The vertical face over the footprint's edge from `a` to `b` (counter-clockwise, so the face looks out on its
/// right), from the floor to the top, less `holes` laid in it (`u` along from `a`, `z` up), plus the `islands` of
/// wall inside those holes.
fn rise(mesh: &mut Mesh, (a, b): (DVec2, DVec2), top: &Top, floor: f64, laid: &Laid) {
    let (holes, islands, hints) = (&laid.holes, &laid.islands, &laid.hints);
    let length = a.distance(b);
    let frame = Frame {
        origin: a.extend(floor),
        along: ((b - a) / length).extend(0.0),
        across: DVec3::Z,
    };
    let face = vec![
        DVec2::ZERO,
        DVec2::new(length, 0.0),
        DVec2::new(length, top.at(b)),
        DVec2::new(0.0, top.at(a)),
    ];
    if holes.is_empty() {
        mesh.add_shape(
            &frame,
            &Shape {
                outline: face,
                holes: Vec::new(),
            },
        );
        return;
    }
    // The booleans run with the face sheared so that its top is level, and the points on it exactly so: along a
    // sloping top, their integer grid would part a cut's edge from the top it lies on by a sliver, and recompute
    // where a head nearly parallel to the slope crosses it. A shear keeps lines straight.
    let slope = (top.at(b) - top.at(a)) / length;
    let level = top.at(a);
    let shear = |p: &DVec2| {
        if (p.y - (level + slope * p.x)).abs() < ON {
            DVec2::new(p.x, level)
        } else {
            DVec2::new(p.x, p.y - slope * p.x)
        }
    };
    let sheared: Vec<Vec<DVec2>> = holes
        .iter()
        .map(|hole| hole.iter().map(shear).collect())
        .collect();
    let face: Vec<DVec2> = face.iter().map(shear).collect();
    let exact: Vec<DVec2> = face
        .iter()
        .copied()
        .chain(sheared.iter().flatten().copied())
        .chain(hints.iter().map(shear))
        .collect();
    let unshear = |points: Vec<DVec2>| -> Vec<DVec2> {
        points
            .into_iter()
            .map(|p| DVec2::new(p.x, p.y + slope * p.x))
            .collect()
    };
    for shape in snapped(difference(&[face], &sheared), &exact) {
        let shape = Shape {
            outline: unshear(shape.outline),
            holes: shape.holes.into_iter().map(unshear).collect(),
        };
        mesh.add_shape(&frame, &shape);
    }
    for island in islands {
        let outline = if signed_area(island) < 0.0 {
            island.iter().rev().copied().collect()
        } else {
            island.clone()
        };
        mesh.add_shape(
            &frame,
            &Shape {
                outline,
                holes: Vec::new(),
            },
        );
    }
}
