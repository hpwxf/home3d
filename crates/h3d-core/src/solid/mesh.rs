//! A mesh of triangles in the project's frame, and the faces it is built from (journal/D-008).

use std::collections::HashMap;

use glam::{DVec2, DVec3};

use crate::plan::{Shape, Triangles};

/// Triangles with a normal per vertex. A face keeps its own vertices, so that each face has its own normal (hard
/// edges, as walls have).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// The vertices, metres: absolute `x`, `y` in plan, `z` up from the project's zero (the level's elevation
    /// applied).
    pub positions: Vec<DVec3>,
    /// A unit normal per vertex, pointing out of the solid.
    pub normals: Vec<DVec3>,
    /// Three indices per triangle, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
    /// Texture coordinates per vertex (journal/D-008, R9), `v` down the picture as textures are sampled: for a face
    /// the core derives, metres in the face's plane from the project's origin (see [`plane_uv`]), which the front
    /// end divides by its material's tile size; for a mesh read from a file, its own, a texture being one unit
    /// across; empty for a mesh read without any.
    pub uvs: Vec<DVec2>,
}

/// A plane in space and the two axes that lay it flat: a point `(u, v)` of the face is
/// `origin + u · along + v · across`. The face's outside is `along × across`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub(crate) origin: DVec3,
    pub(crate) along: DVec3,
    pub(crate) across: DVec3,
}

impl Frame {
    fn at(&self, point: DVec2) -> DVec3 {
        self.origin + self.along * point.x + self.across * point.y
    }

    fn normal(&self) -> DVec3 {
        self.along.cross(self.across).normalize_or_zero()
    }
}

impl Mesh {
    /// The number of triangles.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Whether it holds no triangle.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// The volume enclosed, cubic metres: positive for a closed mesh whose triangles face out; meaningless for an
    /// open one.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.corners()
            .map(|[a, b, c]| a.dot(b.cross(c)) / 6.0)
            .sum()
    }

    /// The sum of the triangles' areas, each along its normal: zero for a closed mesh.
    #[must_use]
    pub fn vector_area(&self) -> DVec3 {
        self.corners()
            .map(|[a, b, c]| (b - a).cross(c - a) / 2.0)
            .sum()
    }

    /// Whether the triangles close a volume: each edge, cut at the points lying on it (a face meeting another
    /// face's corner mid-edge), is met as often one way as the other. Points closer than `tolerance`, metres, are
    /// one.
    #[must_use]
    pub fn is_closed(&self, tolerance: f64) -> bool {
        self.open_edges(tolerance).is_empty()
    }

    /// The edges that leave it open, as [`Mesh::is_closed`] cuts them, each its two ends as a triangle walks it: met
    /// more often that way than the other.
    #[must_use]
    pub fn open_edges(&self, tolerance: f64) -> Vec<[DVec3; 2]> {
        let mut points: Vec<DVec3> = Vec::new();
        let mut triangles = Vec::new();
        for corners in self.corners() {
            triangles.push(corners.map(|corner| {
                points
                    .iter()
                    .position(|point| point.distance(corner) < tolerance)
                    .unwrap_or_else(|| {
                        points.push(corner);
                        points.len() - 1
                    })
            }));
        }
        let mut edges: HashMap<(usize, usize), i64> = HashMap::new();
        for triangle in &triangles {
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
                if a == b {
                    continue;
                }
                let (from, along) = (points[a], points[b] - points[a]);
                let mut inside: Vec<(f64, usize)> = points
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| i != a && i != b)
                    .filter_map(|(i, &point)| {
                        let s = (point - from).dot(along) / along.length_squared();
                        (s > 0.0 && s < 1.0 && (from + along * s).distance(point) < tolerance)
                            .then_some((s, i))
                    })
                    .collect();
                inside.sort_by(|x, y| x.0.total_cmp(&y.0));
                let chain: Vec<usize> = std::iter::once(a)
                    .chain(inside.into_iter().map(|(_, i)| i))
                    .chain(std::iter::once(b))
                    .collect();
                for pair in chain.windows(2) {
                    *edges.entry((pair[0], pair[1])).or_default() += 1;
                }
            }
        }
        edges
            .iter()
            .filter(|&(&(a, b), &count)| count > edges.get(&(b, a)).copied().unwrap_or(0))
            .map(|(&(a, b), _)| [points[a], points[b]])
            .collect()
    }

    /// Whether each triangle turns the way its vertices' normals point: counter-clockwise seen from where they
    /// point. Triangles of no area are left out.
    #[must_use]
    pub fn normals_agree(&self) -> bool {
        self.indices.as_chunks::<3>().0.iter().all(|triangle| {
            let [a, b, c] = triangle.map(|index| self.positions[index as usize]);
            let normal = (b - a).cross(c - a);
            normal.length() < 1e-12
                || triangle
                    .iter()
                    .all(|&index| self.normals[index as usize].dot(normal) > 0.0)
        })
    }

    /// The corners of the box around it, or `None` when it holds no triangle.
    #[must_use]
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        if self.is_empty() {
            return None;
        }
        Some(self.positions.iter().fold(
            (DVec3::INFINITY, DVec3::NEG_INFINITY),
            |(low, high), &point| (low.min(point), high.max(point)),
        ))
    }

    /// How far a ray from `origin` along `direction` goes before it meets a triangle, in units of `direction`;
    /// `None` when it meets none ahead (Möller and Trumbore). A triangle met from its back counts only when
    /// `both_faces`: an opaque solid's back faces are culled, never seen.
    #[must_use]
    pub fn hit(&self, origin: DVec3, direction: DVec3, both_faces: bool) -> Option<f64> {
        self.corners()
            .filter_map(|[first, second, third]| {
                let (edge1, edge2) = (second - first, third - first);
                let normal = direction.cross(edge2);
                let det = edge1.dot(normal);
                // Positive when the ray meets the triangle's front, counter-clockwise seen from where it comes.
                if det.abs() < 1e-15 || (!both_faces && det < 0.0) {
                    return None;
                }
                let offset = origin - first;
                let along1 = offset.dot(normal) / det;
                let turn = offset.cross(edge1);
                let along2 = direction.dot(turn) / det;
                let at = edge2.dot(turn) / det;
                ((0.0..=1.0).contains(&along1)
                    && along2 >= 0.0
                    && along1 + along2 <= 1.0
                    && at > 0.0)
                    .then_some(at)
            })
            .min_by(f64::total_cmp)
    }

    /// Each triangle's three corners.
    pub fn corners(&self) -> impl Iterator<Item = [DVec3; 3]> + '_ {
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| triangle.map(|index| self.positions[index as usize]))
    }

    /// Adds a flat face: `shape` laid in `frame`, its outline counter-clockwise and its holes clockwise in the
    /// frame's axes.
    pub(crate) fn add_shape(&mut self, frame: &Frame, shape: &Shape) {
        let triangles = triangles(shape);
        self.add_triangles(frame, &triangles.points, &triangles.indices);
    }

    /// Adds a flat face from points in `frame` and their triangles, counter-clockwise in the frame's axes.
    pub(crate) fn add_triangles(&mut self, frame: &Frame, points: &[DVec2], indices: &[u32]) {
        let first = self.base();
        let normal = frame.normal();
        let axes = plane_axes(normal);
        for &point in points {
            let placed = frame.at(point);
            self.positions.push(placed);
            self.normals.push(normal);
            self.uvs.push(plane_uv(placed, axes));
        }
        self.indices
            .extend(indices.iter().map(|&index| first + index));
    }

    /// Adds triangles given in space, `points` already placed, all facing `normal`.
    pub(crate) fn add_placed(&mut self, points: &[DVec3], indices: &[u32], normal: DVec3) {
        let first = self.base();
        let axes = plane_axes(normal);
        self.uvs.extend(points.iter().map(|&p| plane_uv(p, axes)));
        self.positions.extend_from_slice(points);
        self.normals
            .extend(std::iter::repeat_n(normal, points.len()));
        self.indices
            .extend(indices.iter().map(|&index| first + index));
    }

    /// Appends another mesh's triangles, as one mesh of both.
    pub fn append(&mut self, other: &Mesh) {
        let first = self.base();
        self.positions.extend_from_slice(&other.positions);
        self.uvs.extend_from_slice(&other.uvs);
        self.normals.extend_from_slice(&other.normals);
        self.indices
            .extend(other.indices.iter().map(|&index| first + index));
    }

    fn base(&self) -> u32 {
        u32::try_from(self.positions.len())
            .expect("a level's part holds fewer than 4 billion vertices")
    }
}

/// Below this, the horizontal part of a unit normal is rounding: the plane is level, whatever direction the rounding
/// points.
const LEVEL: f64 = 1e-6;

/// Two unit axes laying a plane of `normal` flat: `along` level (on `x` for a level plane), `across` rising up its
/// slope, `along × across` the normal.
fn plane_axes(normal: DVec3) -> (DVec3, DVec3) {
    let normal = normal.normalize_or(DVec3::Z);
    let along = if normal.truncate().length() < LEVEL {
        if normal.z >= 0.0 {
            DVec3::X
        } else {
            DVec3::NEG_X
        }
    } else {
        DVec3::Z.cross(normal).normalize()
    };
    (along, normal.cross(along))
}

/// A point's texture coordinates in its plane (`axes`, from [`plane_axes`]), metres from the project's origin: `u`
/// along the plane's level, `v` down its slope, as a picture's rows run down. Every face of one plane shares them, so
/// that its texture runs on across its pieces (bands, openings, spandrels).
fn plane_uv(point: DVec3, (along, across): (DVec3, DVec3)) -> DVec2 {
    DVec2::new(point.dot(along), -point.dot(across))
}

/// The same triangles turned the other way: a face seen from its back.
pub(crate) fn reversed(indices: &[u32]) -> Vec<u32> {
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[a, b, c]| [a, c, b])
        .collect()
}

/// Farther than this, metres, from every exact point, a point computed by the booleans or the triangulation is
/// their own and stays.
const SNAP: f64 = 1e-6;

/// `point` put back on the nearest of `exact` within [`SNAP`].
fn snap<'a>(point: &mut DVec2, exact: impl Iterator<Item = &'a DVec2>) {
    if let Some(&nearest) = exact
        .filter(|exact| exact.distance(*point) < SNAP)
        .min_by(|a, b| a.distance(*point).total_cmp(&b.distance(*point)))
    {
        *point = nearest;
    }
}

/// The triangles filling `shape`, their points put back exactly on the shape's own: the triangulation works on
/// integers (journal/D-007) and moves them by nanometres, which would leave the faces around a solid a hair apart.
pub(crate) fn triangles(shape: &Shape) -> Triangles {
    let mut triangles = shape.triangles();
    for point in &mut triangles.points {
        snap(point, shape.contours().flatten());
    }
    triangles
}

/// The shapes a boolean gave, their points put back exactly on `exact` (the points the boolean was given, or
/// computed beside it), for the same reason as [`triangles`].
pub(crate) fn snapped(mut shapes: Vec<Shape>, exact: &[DVec2]) -> Vec<Shape> {
    for shape in &mut shapes {
        for point in shape
            .outline
            .iter_mut()
            .chain(shape.holes.iter_mut().flatten())
        {
            snap(point, exact.iter());
        }
    }
    shapes
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};

    use super::{Frame, Mesh};
    use crate::plan::Shape;

    /// A unit cube, each face laid flat in its own frame.
    fn cube() -> Mesh {
        let square = Shape {
            outline: vec![DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y],
            holes: Vec::new(),
        };
        let mut mesh = Mesh::default();
        for (origin, along, across) in [
            (DVec3::ZERO, DVec3::Y, DVec3::X),
            (DVec3::Z, DVec3::X, DVec3::Y),
            (DVec3::ZERO, DVec3::X, DVec3::Z),
            (DVec3::Y, DVec3::Z, DVec3::X),
            (DVec3::ZERO, DVec3::Z, DVec3::Y),
            (DVec3::X, DVec3::Y, DVec3::Z),
        ] {
            mesh.add_shape(
                &Frame {
                    origin,
                    along,
                    across,
                },
                &square,
            );
        }
        mesh
    }

    #[test]
    fn a_cube_holds_its_volume_and_closes() {
        let cube = cube();
        assert_eq!(cube.triangles(), 12);
        assert!((cube.volume() - 1.0).abs() < 1e-12);
        assert!(cube.vector_area().length() < 1e-12);
        let (low, high) = cube.bounds().expect("a cube has triangles");
        assert_eq!((low, high), (DVec3::ZERO, DVec3::ONE));
    }

    #[test]
    fn an_open_mesh_has_an_area_left() {
        let mut open = cube();
        open.indices.truncate(10 * 3);
        assert!(open.vector_area().length() > 0.5);
        assert!(!open.is_closed(1e-9));
    }

    #[test]
    fn two_opposite_faces_missing_leave_it_open() {
        let mut open = cube();
        // The bottom and the top, first and second: their areas cancel, their edges do not.
        open.indices.drain(..4 * 3);
        assert!(open.vector_area().length() < 1e-12);
        assert!(cube().is_closed(1e-9));
        assert!(!open.is_closed(1e-9));
    }

    #[test]
    fn a_face_meeting_a_corner_mid_edge_still_closes() {
        // A cube whose top is two rectangles: the side faces' top edges hold no point at the middle, the top's do.
        let mut mesh = cube();
        mesh.indices.drain(6..12);
        let half = |x0: f64| Shape {
            outline: vec![
                DVec2::new(x0, 0.0),
                DVec2::new(x0 + 0.5, 0.0),
                DVec2::new(x0 + 0.5, 1.0),
                DVec2::new(x0, 1.0),
            ],
            holes: Vec::new(),
        };
        let top = Frame {
            origin: DVec3::Z,
            along: DVec3::X,
            across: DVec3::Y,
        };
        mesh.add_shape(&top, &half(0.0));
        mesh.add_shape(&top, &half(0.5));
        assert!(mesh.is_closed(1e-9));
        assert!(mesh.normals_agree());
    }

    #[test]
    fn a_face_turned_inside_out_disagrees_with_its_normals() {
        let mut mesh = cube();
        assert!(mesh.normals_agree());
        mesh.indices.swap(0, 1);
        assert!(!mesh.normals_agree());
    }

    #[test]
    fn normals_face_out() {
        let cube = cube();
        let centre = DVec3::splat(0.5);
        for (&position, &normal) in cube.positions.iter().zip(&cube.normals) {
            assert!((position - centre).dot(normal) > 0.0);
        }
    }
}
