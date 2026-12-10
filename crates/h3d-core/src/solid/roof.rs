//! Roofs in 3D (journal/D-008): drawn from the faces LH3D computed while the roof keeps them (an imported shape,
//! journal/D-005), each planar polygon triangulated in its own plane, on both sides, LH3D's faces not all turning the
//! same way; generated from its outline and its sides otherwise (journal/D-008, R12).
//!
//! The generator gives each sloped side a plane rising inwards from its edge at its pitch; a gable side has none, the
//! planes of its neighbours running on over it. Over a convex outline the roof is the lowest of the planes, as a
//! straight skeleton gives it. Over an outline whose corners are all right angles (an L, a T, a U…), it is the highest
//! of the roofs of its largest rectangles, each the lowest of the planes of the sides it lies on: a hip roof's ridges,
//! hips and valleys, a gable roof's crossing ridges; its sloped sides share one pitch, one overhang and one thickness,
//! its gables reaching out as they will. The outline is pushed out by each side's overhang first, the planes running
//! on down to the eaves. The underside is the same roof under its planes lowered by each side's thickness, square to
//! its slope; an edge closes them round the eaves, cut plumb. Any other outline or mix of sides, or a roof that would
//! not close (a gable along a side the outline turns in from), is not generated, and [`Refused`] says why. Over a
//! convex outline, sides in line of different pitches share their line: the gentler plane is the lower, and the
//! steeper side shows only past it, in no part of the roof.

use glam::{DVec2, DVec3};

use crate::geometry::Polygon;
use crate::model::{Level, MaterialSlot, Roof, RoofSide, RoofSideKind, SheetFace};
use crate::plan::Shape;
use crate::plan::shapes::{difference, signed_area};
use crate::units::{Angle, Length};

use super::mesh::{Mesh, reversed, snapped, triangles};
use super::{Colours, Part, Surface};

/// A face whose area is under this, square metres, draws nothing.
const NO_AREA: f64 = 1e-12;

/// The parts of every roof of `level`, whose floor stands at `elevation`: an imported roof's one per material its
/// faces name, a generated roof's one per surface (top, underside, edge) of each of its sides.
pub(super) fn roofs(level: &Level, elevation: Length, colours: Colours<'_>) -> Vec<Part> {
    let lift = DVec3::Z * elevation.in_metres();
    let mut parts = Vec::new();
    for roof in &level.roofs {
        // LH3D's faces while the roof keeps them, until it is edited (journal/D-005); ours otherwise, each side's
        // top, underside and edge in the side's materials, the front end's palette where it names none.
        if roof.imported_faces.is_empty() {
            // Refused, it draws nothing: a tool editing it says why (9l).
            if let Ok(generated) = generated(roof) {
                parts.extend(generated.pieces(elevation.in_metres()).into_iter().map(
                    |(side, face, mesh)| {
                        let materials = roof.sides[side].materials;
                        let material = match face {
                            SheetFace::Top => materials.top,
                            SheetFace::Under => materials.under,
                            SheetFace::Edge => materials.edge,
                        };
                        Part {
                            element: Some(roof.id),
                            surface: Surface::Roof,
                            colour: colours.of(material),
                            material,
                            slot: Some(MaterialSlot::RoofSide {
                                roof: roof.id,
                                side,
                                face,
                            }),
                            picture: None,
                            mesh,
                        }
                    },
                ));
            }
            continue;
        }
        let mut by_material: Vec<(Option<crate::id::Id>, Mesh)> = Vec::new();
        let windows: Vec<Vec<DVec3>> = roof
            .windows
            .iter()
            .map(|window| window.outline.iter().map(|&p| p + lift).collect())
            .collect();
        for face in &roof.imported_faces {
            let points: Vec<DVec3> = face.points.iter().map(|&p| p + lift).collect();
            let index = by_material
                .iter()
                .position(|(material, _)| *material == face.material)
                .unwrap_or_else(|| {
                    by_material.push((face.material, Mesh::default()));
                    by_material.len() - 1
                });
            both_sides(&mut by_material[index].1, &points, &windows);
        }
        parts.extend(
            by_material
                .into_iter()
                .filter(|(_, mesh)| !mesh.is_empty())
                .map(|(material, mesh)| Part {
                    element: Some(roof.id),
                    surface: Surface::Roof,
                    colour: colours.of(material),
                    material,
                    // An imported roof's faces keep LH3D's materials: the picker sets a generated roof's sides.
                    slot: None,
                    picture: None,
                    mesh,
                }),
        );
    }
    parts
}

/// The surfaces a generated roof draws over one of its sides, for the materials' picker (lot 9k).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideSurfaces {
    /// Those drawn, in [`SheetFace::ALL`]'s order: a slope's top, underside and edge; a gable's edge alone; a slope
    /// whose plane an earlier side's is (sides in line), its edge alone.
    pub faces: Vec<SheetFace>,
    /// The side, its index among the roof's sides, whose materials this side's slope takes: an earlier side in its
    /// plane; `None` for a slope of its own or a gable.
    pub slope_of: Option<usize>,
}

/// What the roof generated from `roof`'s outline and sides draws over each side, in the sides' order, whether or not
/// the roof still keeps LH3D's faces (which it draws instead until edited); `None` when it is not generated.
#[must_use]
pub fn roof_sides(roof: &Roof) -> Option<Vec<SideSurfaces>> {
    let generated = generated(roof).ok()?;
    let pieces = generated.pieces(0.0);
    let n = generated.sides.len();
    let mut out: Vec<SideSurfaces> = (0..n)
        .map(|side| SideSurfaces {
            faces: SheetFace::ALL
                .into_iter()
                .filter(|&face| pieces.iter().any(|(s, f, _)| (*s, *f) == (side, face)))
                .collect(),
            slope_of: None,
        })
        .collect();
    for (k, carrier) in generated.carriers.iter().enumerate() {
        if let Some(carrier) = *carrier
            && carrier != k
        {
            out[generated.sides[k]].slope_of = Some(generated.sides[carrier]);
        }
    }
    Some(out)
}

/// The side, its index among `roof`'s sides, whose generated top face holds `point` in plan: the slope a tap in the
/// plan lies on (sides in line, the first's); `None` on a line where the top faces of two different sides meet, off
/// the roof, over a window's hole (lot 9l), or when the roof is not generated. The one lookup of a roof's side at a
/// point, for the materials' picker (lot 9k) and the Roof tool (lot 9l); the latter also leaves a roof keeping LH3D's
/// faces out.
#[must_use]
pub fn roof_side_at(roof: &Roof, point: DVec2) -> Option<usize> {
    let generated = generated(roof).ok()?;
    let holding: Vec<usize> = holding(&generated, point)
        .map(|face| generated.sides[face.side])
        .collect();
    match holding[..] {
        [side, ..] if holding.iter().all(|&other| other == side) => Some(side),
        _ => None,
    }
}

/// The height of `roof`'s generated underside above its level's floor along the plan segment from `from` to `to`, as
/// points `(share, height)`: the share along the segment, from 0 at `from` to 1 at `to`, and the height there, at
/// every point where the underside changes plane, the segment's ends included; linear between them. What walls
/// closing a gable rise to (lot 10b). `None` when the roof is not generated, the segment has no length, or a point of
/// it lies under no face of the underside (past the eaves).
#[must_use]
pub fn underside_along(roof: &Roof, from: DVec2, to: DVec2) -> Option<Vec<DVec2>> {
    let generated = generated(roof).ok()?;
    let along = to - from;
    let length = along.length();
    if length < SAME {
        return None;
    }
    let share = |p: DVec2| (p - from).dot(along) / along.length_squared();
    let mut at: Vec<f64> = vec![0.0, 1.0];
    for face in &generated.underside {
        for contour in face.shape.contours() {
            for i in 0..contour.len() {
                let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
                // A corner of the face on the segment, or where one of its edges crosses it.
                if segment_distance(a, from, to) < ON {
                    at.push(share(a));
                }
                let (side_a, side_b) = (along.perp_dot(a - from), along.perp_dot(b - from));
                if side_a * side_b < 0.0 {
                    let crossing = a + (b - a) * (side_a / (side_a - side_b));
                    if segment_distance(crossing, from, to) < ON {
                        at.push(share(crossing));
                    }
                }
            }
        }
    }
    at.retain(|t| (0.0..=1.0).contains(t));
    at.sort_by(f64::total_cmp);
    at.dedup_by(|x, y| (*x - *y).abs() * length < SAME);
    at.into_iter()
        .map(|t| {
            let point = from + along * t;
            generated
                .underside
                .iter()
                .find(|face| {
                    face.height_on(point).is_some()
                        || Polygon::new(face.shape.outline.clone()).contains(point)
                })
                .map(|face| DVec2::new(t, face.plane.at(point)))
        })
        .collect()
}

/// The top faces of `generated` whose region holds `point`, its holes (a window's) left out.
fn holding(generated: &Generated, point: DVec2) -> impl Iterator<Item = &Face> {
    generated.top.iter().filter(move |face| {
        Polygon::new(face.shape.outline.clone()).contains(point)
            && !face
                .shape
                .holes
                .iter()
                .any(|hole| Polygon::new(hole.clone()).contains(point))
    })
}

/// The highest of `roof`'s imported faces (LH3D's, journal/D-005) over `point` in plan, as a slope: the roof's top
/// there, its underside and edges lying under it or standing upright (left out, as a face within [`UPRIGHT`] of
/// vertical). `None` off them, and over one of its windows seen from above, which the 3D view cuts out of its faces
/// (lot 9t: the user's panels on their imported roof).
fn imported_slope_at(roof: &Roof, point: DVec2) -> Option<Slope> {
    let over_a_window = roof.windows.iter().any(|window| {
        window.outline.len() >= 3
            && Polygon::new(window.outline.iter().map(|p| p.truncate()).collect()).contains(point)
    });
    if over_a_window {
        return None;
    }
    roof.imported_faces
        .iter()
        .filter(|face| face.points.len() >= 3)
        .filter_map(|face| {
            let normal = newell_of(&face.points).normalize_or_zero();
            if normal.z.abs() < UPRIGHT {
                return None;
            }
            let plan: Vec<DVec2> = face.points.iter().map(|p| p.truncate()).collect();
            if !Polygon::new(plan).contains(point) {
                return None;
            }
            // The plane through the face: its height at `point`, and how it rises along `x` and `y`.
            let rise = -normal.truncate() / normal.z;
            let origin = face.points[0];
            let height = origin.z + rise.dot(point - origin.truncate());
            Some((height, rise))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(height, rise)| Slope {
            height: Length::metres(height),
            pitch: Angle::radians(rise.length().atan()),
            down: if rise.length() > 0.0 {
                Angle::radians((-rise.y).atan2(-rise.x))
            } else {
                Angle::ZERO
            },
        })
}

/// Under this share of its normal's length upwards, a face stands upright: an edge, a gable's wall, no top to lay on.
const UPRIGHT: f64 = 0.05;

/// A roof's top where a point lies on it, as an object laid on it takes it (lot 9t, a solar panel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slope {
    /// The top's height there, above the level's floor.
    pub height: Length,
    /// How steeply it falls: zero on a flat roof.
    pub pitch: Angle,
    /// The way it falls in plan, counter-clockwise from the plan's `+x`; zero on a flat roof.
    pub down: Angle,
}

/// The top of `roof` at `point`, in plan: where an object laid on a slope goes (lot 9t). Its generated top, or for a
/// roof keeping LH3D's faces (drawn instead), the highest of them over the point ([`imported_slope_at`]). `None` off
/// the roof, over a window's hole, on a line where two different planes meet, or when the roof is not generated.
#[must_use]
pub fn slope_at(roof: &Roof, point: DVec2) -> Option<Slope> {
    if !roof.imported_faces.is_empty() {
        return imported_slope_at(roof, point);
    }
    let generated = generated(roof).ok()?;
    let mut planes = holding(&generated, point).map(|face| face.plane);
    let plane = planes.next()?;
    if !planes.all(|other| other.is(plane, point)) {
        return None;
    }
    let rise = plane.slope.length();
    let down = if rise > 0.0 {
        Angle::radians((-plane.slope.y).atan2(-plane.slope.x))
    } else {
        Angle::ZERO
    };
    Some(Slope {
        height: Length::metres(plane.at(point)),
        pitch: Angle::radians(rise.atan()),
        down,
    })
}

/// How far, metres, a window may lie off a roof face's plane and still open it. LH3D lays a window halfway through
/// its roof's thickness (its opening's `thickness`, split by `thicknessSplitRatio`): 7.5 to 10 cm from the top and
/// the underside on the user's roofs. Further, a face is another part of the roof: the eaves' underside, 33 cm
/// under a glazed bay pitched 15°, stays whole.
const WINDOW_REACH: f64 = 0.25;

/// How nearly parallel, the cosine between their normals, a window and a face must be for the window to open it.
const WINDOW_PARALLEL: f64 = 0.95;

/// A planar polygon in space, triangulated in its plane, once facing each way, less the `windows` lying in its
/// plane (journal/D-005, R5). The triangles keep the polygon's own points, so that faces sharing an edge share it
/// exactly, a face a hair off its plane included.
fn both_sides(mesh: &mut Mesh, points: &[DVec3], windows: &[Vec<DVec3>]) {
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
    let flatten = |p: DVec3| DVec2::new((p - origin).dot(along), (p - origin).dot(across));
    // The windows over this face, laid in its plane.
    let cuts: Vec<Vec<DVec2>> = windows
        .iter()
        .filter(|window| window.len() >= 3)
        .filter(|window| {
            let n = newell_of(window).normalize_or_zero();
            #[expect(clippy::cast_precision_loss, reason = "a window's handful of points")]
            let centre = window.iter().sum::<DVec3>() / window.len() as f64;
            n.dot(normal).abs() > WINDOW_PARALLEL
                && (centre - origin).dot(normal).abs() < WINDOW_REACH
        })
        .map(|window| window.iter().map(|&p| flatten(p)).collect())
        .collect();
    let shapes = if cuts.is_empty() {
        vec![Shape {
            outline: flat.clone(),
            holes: Vec::new(),
        }]
    } else {
        let exact: Vec<DVec2> = flat.iter().chain(cuts.iter().flatten()).copied().collect();
        snapped(difference(std::slice::from_ref(&flat), &cuts), &exact)
    };
    for shape in shapes {
        draw_both(
            mesh,
            &shape,
            (origin, along, across, normal),
            (&flat, points),
        );
    }
}

/// Newell's normal of a polygon in space: twice its area along its normal.
fn newell_of(points: &[DVec3]) -> DVec3 {
    let origin = points[0];
    (0..points.len())
        .map(|i| (points[i] - origin).cross(points[(i + 1) % points.len()] - origin))
        .sum()
}

/// A shape laid in a face's plane, triangulated and put back in space, once facing each way: on the face's own
/// points where it has them (`flat` laid, `points` in space).
fn draw_both(
    mesh: &mut Mesh,
    shape: &Shape,
    (origin, along, across, normal): (DVec3, DVec3, DVec3, DVec3),
    (flat, points): (&[DVec2], &[DVec3]),
) {
    let triangles = triangles(shape);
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

/// The steepest pitch a sloped side may have for its roof to be generated. The eaves are cut plumb while the
/// thickness is taken square to the slope: at 75° the edge is already 3.9 times the thickness (57 times at 89°); a
/// steeper side is a wall, or a gable.
const STEEPEST: Angle = Angle::radians(75.0 * std::f64::consts::PI / 180.0);

/// How much two sloped sides' rises (per metre) may differ and still be one: a pitch typed in degrees and read back
/// differs by far less.
const SAME_RISE: f64 = 1e-6;

/// How far, metres, a coordinate of an outline taken for one with right angles may lie off its line: LH3D leaves a
/// few micrometres of noise; a millimetre would be a wall askew.
const SQUARE: f64 = 1e-5;

/// Closer than this, metres (or metres of height), two lines of the rectangles' grid or two planes are one.
const SAME: f64 = 1e-9;

/// The most lines a rectilinear outline may give its grid along each axis: the largest rectangles are searched among
/// every rectangle of it, a number growing with its fourth power; a house's roof has a dozen.
const MOST_LINES: usize = 48;

/// How near, metres, a point must lie to a face's edge or to an eaves edge to be on it, and how near the faces must
/// meet for the roof to close.
const ON: f64 = 1e-6;

/// A plane over the plan: a height above the level's floor, metres, at each point of the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Plane {
    /// Its height over the plan's origin.
    origin: f64,
    /// How much it rises per metre along `x` and along `y`.
    slope: DVec2,
}

impl Plane {
    fn at(self, point: DVec2) -> f64 {
        self.origin + self.slope.dot(point)
    }

    /// Whether it is `other`, to within [`SAME`] over `near` (a point of the roof, the plan's origin being possibly
    /// far from it).
    fn is(self, other: Self, near: DVec2) -> bool {
        (self.slope - other.slope).length() < SAME && (self.at(near) - other.at(near)).abs() < SAME
    }

    /// The unit normal of its upper side.
    fn normal(self) -> DVec3 {
        DVec3::new(-self.slope.x, -self.slope.y, 1.0).normalize()
    }
}

/// A face of a generated roof: a region of the plan, holes included, lying in one plane.
#[derive(Debug, Clone, PartialEq)]
struct Face {
    /// Its region, in plan.
    shape: Shape,
    /// Its plane.
    plane: Plane,
    /// The first edge of the counter-clockwise outline whose plane it lies in: the side whose materials dress it.
    side: usize,
}

impl Face {
    /// Its outline in space: plan `x`, `y`, and height above the level's floor.
    #[cfg(test)]
    fn points(&self) -> Vec<DVec3> {
        self.shape
            .outline
            .iter()
            .map(|&p| p.extend(self.plane.at(p)))
            .collect()
    }

    /// Its plane's height at `point`, when `point` lies on one of its contours.
    fn height_on(&self, point: DVec2) -> Option<f64> {
        self.shape
            .contours()
            .any(|contour| {
                (0..contour.len()).any(|i| {
                    segment_distance(point, contour[i], contour[(i + 1) % contour.len()]) < ON
                })
            })
            .then(|| self.plane.at(point))
    }
}

/// A roof generated from its outline and its sides: its upper faces and its underside's, over its eaves.
#[derive(Debug, Clone, PartialEq)]
struct Generated {
    /// The faces on top, one per plane (or per piece of it), in plan coordinates.
    top: Vec<Face>,
    /// The underside's faces, as the top's.
    underside: Vec<Face>,
    /// The outline pushed out by the sides' overhangs, counter-clockwise.
    eaves: Vec<DVec2>,
    /// For each edge of the counter-clockwise outline (and of the eaves), its side's index among the roof's sides.
    sides: Vec<usize>,
    /// For each edge of the counter-clockwise outline, the first edge whose plane its own is (itself but for sides
    /// in line), whose side's materials its slope takes; `None` for a gable.
    carriers: Vec<Option<usize>>,
}

impl Generated {
    /// Its solid, lifted by `lift`, metres: the top facing up, the underside down, an edge round the eaves facing
    /// out, as one closed mesh.
    fn mesh(&self, lift: f64) -> Mesh {
        let mut mesh = Mesh::default();
        for (_, _, piece) in self.pieces(lift) {
            mesh.append(&piece);
        }
        mesh
    }

    /// Its solid as [`Generated::mesh`] gives it, in pieces: each side's top, underside and edge (the side's index
    /// among the roof's sides), those with no triangles left out.
    fn pieces(&self, lift: f64) -> Vec<(usize, SheetFace, Mesh)> {
        /// The mesh of `side`'s `face` among `pieces`, added empty if new.
        fn piece(
            pieces: &mut Vec<(usize, SheetFace, Mesh)>,
            side: usize,
            face: SheetFace,
        ) -> &mut Mesh {
            let at = pieces
                .iter()
                .position(|(s, f, _)| (*s, *f) == (side, face))
                .unwrap_or_else(|| {
                    pieces.push((side, face, Mesh::default()));
                    pieces.len() - 1
                });
            &mut pieces[at].2
        }
        let mut pieces: Vec<(usize, SheetFace, Mesh)> = Vec::new();
        for (faces, up) in [(&self.top, true), (&self.underside, false)] {
            for face in faces {
                let face_of = if up { SheetFace::Top } else { SheetFace::Under };
                let mesh = piece(&mut pieces, self.sides[face.side], face_of);
                let triangles = triangles(&face.shape);
                let placed: Vec<DVec3> = triangles
                    .points
                    .iter()
                    .map(|&p| p.extend(face.plane.at(p) + lift))
                    .collect();
                if up {
                    mesh.add_placed(&placed, &triangles.indices, face.plane.normal());
                } else {
                    mesh.add_placed(&placed, &reversed(&triangles.indices), -face.plane.normal());
                }
            }
        }
        let n = self.eaves.len();
        for k in 0..n {
            let (start, end) = (self.eaves[k], self.eaves[(k + 1) % n]);
            let along = end - start;
            // Every point of a face on this edge: where the top or the underside changes plane along it.
            let mut at: Vec<f64> = self
                .top
                .iter()
                .chain(&self.underside)
                .flat_map(|face| face.shape.contours().flatten())
                .filter(|&&p| segment_distance(p, start, end) < ON)
                .map(|&p| (p - start).dot(along) / along.length_squared())
                .filter(|t| *t > 0.0 && *t < 1.0)
                .chain([0.0, 1.0])
                .collect();
            at.sort_by(f64::total_cmp);
            at.dedup_by(|x, y| (*x - *y).abs() * along.length() < SAME);
            let out = DVec3::new(along.y, -along.x, 0.0).normalize();
            for step in at.windows(2) {
                let (p, q) = (start + along * step[0], start + along * step[1]);
                let height = |faces: &[Face], point: DVec2| {
                    faces.iter().find_map(|face| face.height_on(point))
                };
                let (Some(p_top), Some(q_top), Some(p_under), Some(q_under)) = (
                    height(&self.top, p),
                    height(&self.top, q),
                    height(&self.underside, p),
                    height(&self.underside, q),
                ) else {
                    continue;
                };
                // Counter-clockwise seen from outside: along the eaves at the bottom, back along them at the top.
                piece(&mut pieces, self.sides[k], SheetFace::Edge).add_placed(
                    &[
                        p.extend(p_under + lift),
                        q.extend(q_under + lift),
                        q.extend(q_top + lift),
                        p.extend(p_top + lift),
                    ],
                    &[0, 1, 2, 0, 2, 3],
                    out,
                );
            }
        }
        pieces.retain(|(_, _, mesh)| !mesh.is_empty());
        pieces
    }
}

/// Why a roof's outline and sides give no roof: the roof then draws nothing in 3D unless it keeps LH3D's faces, and the
/// edit that would leave it so is refused, naming this (journal/D-009, R29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// Its outline is not a simple polygon, its base not a number, or it has not one side per edge.
    #[error("its outline crosses itself or has a side too few or too many")]
    Outline,
    /// A side of LH3D's other kinds, a pitch below 0 or past [`STEEPEST`], an overhang below 0, a thickness not above 0,
    /// or a value not a number.
    #[error(
        "a side is of a kind not built, pitched past 75°, overhanging less than nothing or without a thickness"
    )]
    Side,
    /// No side is sloped: nothing makes the roof rise.
    #[error("no side slopes: a flat roof is every side sloped at 0°")]
    NoSlope,
    /// The outline is neither convex nor made of right angles.
    #[error("its outline is neither convex nor made of right angles")]
    Shape,
    /// Over right angles, the sloped sides differ in pitch, overhang or thickness.
    #[error("over right angles, its sloped sides must share one pitch, overhang and thickness")]
    UnevenSlopes,
    /// The overhangs turn an edge round (a short edge, or a notch narrower than twice them), two edges in line
    /// reach out differently, or a corner is too sharp for its eaves to stay near it.
    #[error("its overhangs turn an edge round, or reach out past a corner too sharp")]
    Overhangs,
    /// Over right angles, the outline gives more than [`MOST_LINES`] lines along an axis.
    #[error("its outline has too many corners")]
    TooManyLines,
    /// Over right angles, a part of the outline lies on gables alone: its roof would rise for ever.
    #[error("a part of it lies between gables alone and would rise for ever")]
    Unbounded,
    /// The faces do not close a solid: a gable along a side the outline turns in from steps the roof.
    #[error("its faces do not close: a gable along a side the outline turns in from steps it")]
    Open,
    /// A window placed on a slope lies on a gable or past its side's face, top or underside, or over another window
    /// (lot 9l).
    #[error("a roof window must lie within its side's slope, apart from the others")]
    Window,
}

/// How a side of the outline shapes the roof, in metres.
#[derive(Debug, Clone, Copy)]
struct Side {
    /// How much its plane rises per metre inwards; `None` for a gable.
    rise: Option<f64>,
    /// How far the roof reaches past its edge.
    overhang: f64,
    /// How far its underside lies below its top, vertically: its thickness, square to its slope, over the slope's
    /// cosine.
    depth: f64,
}

impl Side {
    /// `None` for a kind the generator does not know (LH3D's other kinds), a pitch past [`STEEPEST`] or below zero,
    /// a negative overhang, a thickness of zero or less (top and underside would be one sheet), or a value that is
    /// not a number.
    fn of(side: &RoofSide) -> Option<Self> {
        let (overhang, thickness) = (side.overhang.in_metres(), side.thickness.in_metres());
        if !(overhang.is_finite() && overhang >= 0.0 && thickness.is_finite() && thickness > 0.0) {
            return None;
        }
        match side.kind {
            RoofSideKind::Slope { pitch } => {
                let pitch = pitch.in_radians();
                (0.0..=STEEPEST.in_radians())
                    .contains(&pitch)
                    .then(|| Self {
                        rise: Some(pitch.tan()),
                        overhang,
                        depth: thickness / pitch.cos(),
                    })
            }
            RoofSideKind::Gable => Some(Self {
                rise: None,
                overhang,
                depth: 0.0,
            }),
            RoofSideKind::Other { .. } => None,
        }
    }

    /// Whether it shapes the roof as `other` does: rises within [`SAME_RISE`], lengths within [`SQUARE`], as the
    /// outline's points.
    fn is(self, other: Self) -> bool {
        let rises = match (self.rise, other.rise) {
            (Some(one), Some(other)) => (one - other).abs() < SAME_RISE,
            (None, None) => true,
            _ => false,
        };
        rises
            && (self.overhang - other.overhang).abs() < SQUARE
            && (self.depth - other.depth).abs() < SQUARE
    }
}

/// A convex region of the eaves the roof is computed over, and the outline's edges its sides lie on (the sloped
/// ones): the whole eaves of a convex outline, one of the largest rectangles of a rectilinear one.
#[derive(Debug, Clone)]
struct Cell {
    /// Its outline, counter-clockwise.
    outline: Vec<DVec2>,
    /// The indices of the sloped edges its sides lie on.
    edges: Vec<usize>,
}

/// A rotation of the plan: the frame whose `x` runs along `along`, a unit vector.
#[derive(Debug, Clone, Copy)]
struct Turn(DVec2);

impl Turn {
    /// A point of the plan in the turned frame.
    fn local(self, point: DVec2) -> DVec2 {
        DVec2::new(point.dot(self.0), point.dot(self.0.perp()))
    }

    /// A point of the turned frame back in the plan.
    fn plan(self, point: DVec2) -> DVec2 {
        self.0 * point.x + self.0.perp() * point.y
    }

    fn face(self, face: Face) -> Face {
        let turn = |contour: Vec<DVec2>| contour.into_iter().map(|p| self.plan(p)).collect();
        Face {
            shape: Shape {
                outline: turn(face.shape.outline),
                holes: face.shape.holes.into_iter().map(turn).collect(),
            },
            // Its height at a point of the plan is its height at the point turned back: the slope turns along.
            plane: Plane {
                origin: face.plane.origin,
                slope: self.plan(face.plane.slope),
            },
            side: face.side,
        }
    }
}

/// The roof `roof`'s outline and sides give: its outline convex, or with right angles only (in any direction), at
/// least one side sloped, every side's values within [`Side::of`]'s, the solid closed; else why not.
fn generated(roof: &Roof) -> Result<Generated, Refused> {
    let outline = roof.outline.points();
    let n = outline.len();
    let base = roof.base.in_metres();
    if n < 3 || roof.sides.len() != n || !base.is_finite() || !roof.outline.is_simple() {
        return Err(Refused::Outline);
    }
    // Counter-clockwise, each side still on its edge: reversed, edge `j` runs back along edge `n - 2 - j`.
    let counter_clockwise = roof.outline.signed_area() > 0.0;
    let original: Vec<usize> = (0..n)
        .map(|j| {
            if counter_clockwise {
                j
            } else {
                (2 * n - 2 - j) % n
            }
        })
        .collect();
    let points: Vec<DVec2> = if counter_clockwise {
        outline.to_vec()
    } else {
        outline.iter().rev().copied().collect()
    };
    let sides: Vec<&RoofSide> = original.iter().map(|&j| &roof.sides[j]).collect();
    let mut sides: Vec<Side> = sides
        .into_iter()
        .map(Side::of)
        .collect::<Option<_>>()
        .ok_or(Refused::Side)?;
    if sides.iter().all(|side| side.rise.is_none()) {
        return Err(Refused::NoSlope);
    }
    let convex = is_convex(&points);
    let (turn, points) = if convex {
        (Turn(DVec2::X), points)
    } else {
        // Over right angles, a rectangle's roof drops to its eaves along a side the outline turns in from, where a
        // neighbour's roof must meet it: only eaves standing level everywhere (and an underside as deep) make sure.
        let (turn, points) = squared(&points).ok_or(Refused::Shape)?;
        let first = *sides
            .iter()
            .find(|side| side.rise.is_some())
            .ok_or(Refused::NoSlope)?;
        if !sides
            .iter()
            .filter(|side| side.rise.is_some())
            .all(|side| side.is(first))
        {
            return Err(Refused::UnevenSlopes);
        }
        // One plane per direction: sides alike to rounding made the same.
        for side in sides.iter_mut().filter(|side| side.rise.is_some()) {
            *side = first;
        }
        (turn, points)
    };
    let eaves = eaves(&points, &sides).ok_or(Refused::Overhangs)?;
    let cells = if convex {
        vec![Cell {
            outline: eaves.clone(),
            edges: (0..n).filter(|&k| sides[k].rise.is_some()).collect(),
        }]
    } else {
        rectangles(&eaves, &sides)?
    };
    // Each sloped edge's plane, rising inwards from it; the underside's, lowered by the side's depth.
    let near = points[0];
    let planes = |lowered: bool| -> Vec<Option<Plane>> {
        (0..n)
            .map(|k| {
                let rise = sides[k].rise?;
                let inwards = (points[(k + 1) % n] - points[k]).normalize().perp();
                let slope = inwards * rise;
                let depth = if lowered { sides[k].depth } else { 0.0 };
                Some(Plane {
                    origin: base - slope.dot(points[k]) - depth,
                    slope,
                })
            })
            .collect()
    };
    let tops = planes(false);
    let carriers = (0..n)
        .map(|k| {
            let plane = tops[k]?;
            (0..=k).find(|&j| tops[j].is_some_and(|other| other.is(plane, near)))
        })
        .collect();
    let generated = Generated {
        top: envelope(&cells, &eaves, &tops, near)
            .into_iter()
            .map(|face| turn.face(face))
            .collect(),
        underside: envelope(&cells, &eaves, &planes(true), near)
            .into_iter()
            .map(|face| turn.face(face))
            .collect(),
        eaves: eaves.iter().map(|&p| turn.plan(p)).collect(),
        sides: original,
        carriers,
    };
    if generated.mesh(0.0).is_closed(ON) {
        // The windows placed on its slopes cut their holes (lot 9l).
        generated.cut(roof)
    } else {
        Err(Refused::Open)
    }
}

/// Whether `roof`'s outline and sides give a roof, holes cut for its windows on a slope; else why not (journal/D-009,
/// R29): the edit that would leave a roof without imported faces refused is refused itself.
///
/// # Errors
///
/// The generator's [`Refused`].
pub fn generates(roof: &Roof) -> Result<(), Refused> {
    generated(roof).map(|_| ())
}

/// How near two planes must be to be one side's: a rise within this per metre, a height within this times ten
/// thousand metres. The generator puts the outline of right angles exactly square (to [`SQUARE`]) and its sloped
/// sides alike (to [`SAME_RISE`]), so that its planes are a side's to these, not to [`SAME`].
const LOOSE: f64 = 1e-6;

/// Whether `one` and `other` are one plane near `at`, to [`LOOSE`].
fn near(one: Plane, other: Plane, at: DVec2) -> bool {
    (one.slope - other.slope).length() < LOOSE && (one.at(at) - other.at(at)).abs() < LOOSE * 1e4
}

/// The planes of `roof`'s side `side`, its top's and its underside's, from its slope's frame; `None` for a side with
/// none (a gable) or values out of the generator's range.
fn side_planes(roof: &Roof, side: usize) -> Option<(Plane, Plane)> {
    let frame = crate::roofing::frame(roof, side)?;
    let shaped = Side::of(&roof.sides[side])?;
    let run = frame.up.truncate();
    // The top rises `tan` per metre inwards: `up`'s rise over its run, along the run.
    let slope = run * (frame.up.z / run.length_squared());
    let origin = frame.origin.z - slope.dot(frame.origin.truncate());
    Some((
        Plane { origin, slope },
        Plane {
            origin: origin - shaped.depth,
            slope,
        },
    ))
}

/// The hole of a window on a slope, in plan.
#[derive(Debug, Clone)]
struct Hole {
    /// The side it lies on, its index among the roof's sides.
    side: usize,
    /// Where it opens the top face: its outline seen from above, counter-clockwise.
    top: Vec<DVec2>,
    /// Where it opens the underside: its outline carried square to the slope through the roof's thickness, seen from
    /// above, counter-clockwise.
    under: Vec<DVec2>,
}

/// The holes of `roof`'s windows on a slope; refused for one on a side with no slope or of no size.
fn window_holes(roof: &Roof) -> Result<Vec<Hole>, Refused> {
    let mut holes = Vec::new();
    for (side, window) in roof
        .sides
        .iter()
        .enumerate()
        .flat_map(|(k, side)| side.windows.iter().map(move |window| (k, window)))
    {
        let corners = crate::roofing::window_outline(roof, side, window).ok_or(Refused::Window)?;
        let frame = crate::roofing::frame(roof, side).ok_or(Refused::Window)?;
        let through = frame.out * roof.sides[side].thickness.in_metres();
        let top = Polygon::new(corners.iter().map(|p| p.truncate()).collect()).counter_clockwise();
        let under = Polygon::new(corners.iter().map(|&p| (p - through).truncate()).collect())
            .counter_clockwise();
        if !(window.size.is_finite()
            && window.size.min_element() > 0.0
            && window.offset.is_finite())
            || top.points().len() != 4
        {
            return Err(Refused::Window);
        }
        holes.push(Hole {
            side,
            top: top.points().to_vec(),
            under: under.points().to_vec(),
        });
    }
    Ok(holes)
}

/// How much area, square metres, a window's hole may leave outside its side's faces, or share with another: the
/// booleans' rounding over a roof's extent.
const HOLE_SLACK: f64 = 1e-6;

impl Generated {
    /// The roof with a hole cut for each of `roof`'s windows on a slope, in its side's top face and underside; refused
    /// when one lies on a gable, past its side's faces or over another window.
    fn cut(mut self, roof: &Roof) -> Result<Self, Refused> {
        let holes = window_holes(roof)?;
        if holes.is_empty() {
            return Ok(self);
        }
        for (k, hole) in holes.iter().enumerate() {
            for other in &holes[k + 1..] {
                let shared: f64 = crate::plan::shapes::intersection(
                    std::slice::from_ref(&hole.top),
                    std::slice::from_ref(&other.top),
                )
                .iter()
                .map(Shape::area)
                .sum();
                if shared > HOLE_SLACK {
                    return Err(Refused::Window);
                }
            }
        }
        for (up, faces) in [(true, &mut self.top), (false, &mut self.underside)] {
            for Hole { side, top, under } in &holes {
                let hole = if up { top } else { under };
                let (top_plane, under_plane) = side_planes(roof, *side).ok_or(Refused::Window)?;
                let plane = if up { top_plane } else { under_plane };
                let at = hole[0];
                let own: Vec<usize> = (0..faces.len())
                    .filter(|&f| near(faces[f].plane, plane, at))
                    .collect();
                let outlines: Vec<Vec<DVec2>> = own
                    .iter()
                    .map(|&f| faces[f].shape.outline.clone())
                    .collect();
                let left: f64 = difference(std::slice::from_ref(hole), &outlines)
                    .iter()
                    .map(Shape::area)
                    .sum();
                if left > HOLE_SLACK {
                    return Err(Refused::Window);
                }
                for f in own {
                    let face = &faces[f];
                    let cuts: Vec<Vec<DVec2>> =
                        face.shape.holes.iter().chain([hole]).cloned().collect();
                    let exact: Vec<DVec2> = face
                        .shape
                        .contours()
                        .flatten()
                        .chain(hole)
                        .copied()
                        .collect();
                    let shapes = snapped(
                        difference(std::slice::from_ref(&face.shape.outline), &cuts),
                        &exact,
                    );
                    let mut shapes = shapes.into_iter().filter(|shape| shape.area() > NO_AREA);
                    let Some(first) = shapes.next() else {
                        continue;
                    };
                    let rest: Vec<Face> = shapes
                        .map(|shape| Face {
                            shape,
                            ..faces[f].clone()
                        })
                        .collect();
                    faces[f].shape = first;
                    faces.extend(rest);
                }
            }
        }
        Ok(self)
    }
}

/// The parts of the windows placed on the slopes of `level`'s generated roofs, whose floor stands at `elevation`:
/// each built from our roof window kit in `library` (journal/D-011), carried onto its slope, and the lining of its
/// hole through the roof's thickness, square to the slope, in its side's edge material coloured after `colours`
/// (lots 9l and 9k). A roof the generator refuses draws none; a window naming a mesh draws its hole and lining only,
/// as an imported one's would without its mesh.
pub(super) fn slope_windows(
    level: &Level,
    elevation: Length,
    library: &crate::library::Library,
    colours: Colours<'_>,
) -> Vec<Part> {
    let lift = DVec3::Z * elevation.in_metres();
    let mut parts = Vec::new();
    for roof in level
        .roofs
        .iter()
        .filter(|roof| roof.imported_faces.is_empty())
    {
        if generated(roof).is_err() {
            continue;
        }
        for (side, window) in roof
            .sides
            .iter()
            .enumerate()
            .flat_map(|(k, side)| side.windows.iter().map(move |window| (k, window)))
        {
            let (Some(frame), Some(corners)) = (
                crate::roofing::frame(roof, side),
                crate::roofing::window_outline(roof, side, window),
            ) else {
                continue;
            };
            // The lining, each side of the hole facing into it: from the top face's corners down to the underside's.
            let through = frame.out * roof.sides[side].thickness.in_metres();
            let middle = corners.iter().sum::<DVec3>() / 4.0 + lift;
            let mut lining = Mesh::default();
            for k in 0..4 {
                let (a, b) = (corners[k] + lift, corners[(k + 1) % 4] + lift);
                let inwards = (middle - a).reject_from(b - a).normalize_or_zero();
                let quad = [a, b, b - through, a - through];
                // Counter-clockwise seen from the hole, whichever way the corners turn (a mirrored frame's turn back).
                let facing = (quad[1] - quad[0]).cross(quad[2] - quad[0]).dot(inwards) > 0.0;
                let indices = if facing {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                };
                lining.add_placed(&quad, &indices, inwards);
            }
            // The lining in the side's edge material, which the picker sets on the roof (lot 9k); a part of the
            // window's, it names no surface the picker lists for the window.
            let material = roof.sides[side].materials.edge;
            parts.push(Part {
                element: Some(window.id),
                surface: Surface::Roof,
                colour: colours.of(material),
                material,
                slot: None,
                picture: None,
                mesh: lining,
            });
            let Some(pieces) = super::meshes::slope_window_kit(window, library) else {
                continue;
            };
            let origin = frame.at(window.offset) + lift;
            let (along, up, out) = (frame.along, frame.up, frame.out);
            parts.extend(pieces.into_iter().map(|piece| {
                let mut mesh = piece.mesh;
                for p in &mut mesh.positions {
                    *p = origin + along * p.x + up * p.y + out * p.z;
                }
                for n in &mut mesh.normals {
                    *n = along * n.x + up * n.y + out * n.z;
                }
                // A mirrored frame turns the triangles inside out; turned back.
                if frame.mirrored() {
                    mesh.indices = super::mesh::reversed(&mesh.indices);
                }
                Part {
                    element: Some(window.id),
                    surface: Surface::Mesh,
                    colour: piece.colour,
                    material: piece.material,
                    slot: None,
                    picture: None,
                    mesh,
                }
            }));
        }
    }
    parts
}

/// Whether the counter-clockwise `points` turn left or run straight at every corner.
fn is_convex(points: &[DVec2]) -> bool {
    let n = points.len();
    (0..n).all(|k| {
        let (before, after) = (
            points[k] - points[(k + n - 1) % n],
            points[(k + 1) % n] - points[k],
        );
        before.perp_dot(after) >= -SAME * before.length() * after.length()
    })
}

/// The counter-clockwise `points` of an outline whose edges all run along one direction or square to it, within
/// [`SQUARE`], in the frame of its longest edge, each edge put exactly on its line there: with the turn back to the
/// plan. `None` when an edge runs askew.
fn squared(points: &[DVec2]) -> Option<(Turn, Vec<DVec2>)> {
    let n = points.len();
    let edge = |k: usize| points[(k + 1) % n] - points[k];
    let longest = (0..n).max_by(|&a, &b| edge(a).length().total_cmp(&edge(b).length()))?;
    let turn = Turn(edge(longest).normalize());
    let local: Vec<DVec2> = points.iter().map(|&p| turn.local(p)).collect();
    // Whether each edge runs along `x` (else along `y`).
    let level: Vec<bool> = (0..n)
        .map(|k| {
            let step = local[(k + 1) % n] - local[k];
            if step.y.abs() <= SQUARE {
                Some(true)
            } else if step.x.abs() <= SQUARE {
                Some(false)
            } else {
                None
            }
        })
        .collect::<Option<_>>()?;
    // Edges in line one after the other share their line: the mean of their points across it.
    let start = (0..n).find(|&k| level[k] != level[(k + n - 1) % n])?;
    let across = |k: usize, p: DVec2| if level[k] { p.y } else { p.x };
    let mut line = vec![0.0; n];
    let mut k = 0;
    while k < n {
        let first = (start + k) % n;
        let mut run = vec![first];
        while k + run.len() < n && level[(start + k + run.len()) % n] == level[first] {
            run.push((start + k + run.len()) % n);
        }
        let ends: Vec<f64> = run
            .iter()
            .flat_map(|&e| [across(first, local[e]), across(first, local[(e + 1) % n])])
            .collect();
        #[expect(clippy::cast_precision_loss, reason = "an outline's handful of points")]
        let mean = ends.iter().sum::<f64>() / ends.len() as f64;
        if ends.iter().any(|v| (v - mean).abs() > SQUARE) {
            return None;
        }
        for &e in &run {
            line[e] = mean;
        }
        k += run.len();
    }
    let squared = (0..n)
        .map(|k| {
            let (before, after) = ((k + n - 1) % n, k);
            match (level[before], level[after]) {
                (true, false) => DVec2::new(line[after], line[before]),
                (false, true) => DVec2::new(line[before], line[after]),
                (true, true) => DVec2::new(local[k].x, line[after]),
                (false, false) => DVec2::new(line[after], local[k].y),
            }
        })
        .collect();
    Some((turn, squared))
}

/// How far an eaves' corner may lie from its outline's corner, in the larger of the two edges' overhangs: a corner
/// sharper than about 11° between equal overhangs, or an overhang beside none at a corner sharper than about 6°,
/// would throw the eaves far out (hundreds of metres at a few hundredths of a degree), a spike no roof has, whose
/// far points the booleans cannot hold to the micrometre.
const SHARPEST: f64 = 10.0;

/// The counter-clockwise outline `points` with each edge pushed out by its side's overhang, its corners where the
/// pushed edges meet. `None` when two edges in line reach out differently, when the overhangs turn an edge round
/// or make the outline cross itself, or when a corner is so sharp that its eaves run out past [`SHARPEST`].
fn eaves(points: &[DVec2], sides: &[Side]) -> Option<Vec<DVec2>> {
    let n = points.len();
    let direction = |k: usize| (points[(k + 1) % n] - points[k]).normalize();
    let eaves: Vec<DVec2> = (0..n)
        .map(|k| {
            let (before, after) = ((k + n - 1) % n, k);
            let (inwards_before, inwards_after) =
                (direction(before).perp(), direction(after).perp());
            let (out_before, out_after) = (sides[before].overhang, sides[after].overhang);
            let det = inwards_before.perp_dot(inwards_after);
            if det.abs() < SAME {
                // In line: one line pushed out, if both reach as far.
                return ((out_before - out_after).abs() < SAME
                    && direction(before).dot(direction(after)) > 0.0)
                    .then(|| points[k] - inwards_after * out_after);
            }
            // The offset `s` from the corner with `inwards · s = -overhang` for both edges.
            let s = DVec2::new(
                -out_before * inwards_after.y + out_after * inwards_before.y,
                -inwards_before.x * out_after + inwards_after.x * out_before,
            ) / det;
            // Past a sharp corner, the eaves would run on far out: refused rather than drawn as a spike.
            (s.length() <= SHARPEST * out_before.max(out_after)).then_some(points[k] + s)
        })
        .collect::<Option<_>>()?;
    let kept =
        (0..n).all(|k| (eaves[(k + 1) % n] - eaves[k]).dot(points[(k + 1) % n] - points[k]) > 0.0);
    let polygon = Polygon::new(eaves.clone());
    (kept && polygon.points().len() == n && polygon.is_simple()).then_some(eaves)
}

/// The largest rectangles within the rectilinear `eaves` (in their own frame: edges along `x` or `y`), each with the
/// sloped edges its sides lie on; refused when the outline gives too many lines, or a rectangle lies on no sloped edge
/// (its roof would rise for ever).
fn rectangles(eaves: &[DVec2], sides: &[Side]) -> Result<Vec<Cell>, Refused> {
    let n = eaves.len();
    let lines = |coordinate: fn(DVec2) -> f64| {
        let mut values: Vec<f64> = eaves.iter().map(|&p| coordinate(p)).collect();
        values.sort_by(f64::total_cmp);
        values.dedup_by(|a, b| (*a - *b).abs() < SAME);
        values
    };
    let (xs, ys) = (lines(|p| p.x), lines(|p| p.y));
    if xs.len() > MOST_LINES || ys.len() > MOST_LINES {
        return Err(Refused::TooManyLines);
    }
    let (columns, rows) = (xs.len() - 1, ys.len() - 1);
    let polygon = Polygon::new(eaves.to_vec());
    // How many of the grid's cells below and left of each line's crossing lie inside.
    let mut inside = vec![vec![0_usize; rows + 1]; columns + 1];
    for i in 0..columns {
        for j in 0..rows {
            let middle = DVec2::new(
                f64::midpoint(xs[i], xs[i + 1]),
                f64::midpoint(ys[j], ys[j + 1]),
            );
            inside[i + 1][j + 1] =
                usize::from(polygon.contains(middle)) + inside[i][j + 1] + inside[i + 1][j]
                    - inside[i][j];
        }
    }
    // Whether the cells from column `i0` to `i1` and row `j0` to `j1`, all included, lie inside.
    let full = |i0: usize, i1: usize, j0: usize, j1: usize| {
        inside[i1 + 1][j1 + 1] + inside[i0][j0] - inside[i0][j1 + 1] - inside[i1 + 1][j0]
            == (i1 + 1 - i0) * (j1 + 1 - j0)
    };
    let mut cells = Vec::new();
    for i0 in 0..columns {
        for i1 in i0..columns {
            for j0 in 0..rows {
                for j1 in j0..rows {
                    if !full(i0, i1, j0, j1) {
                        break;
                    }
                    let grows = (i0 > 0 && full(i0 - 1, i0 - 1, j0, j1))
                        || (i1 + 1 < columns && full(i1 + 1, i1 + 1, j0, j1))
                        || (j0 > 0 && full(i0, i1, j0 - 1, j0 - 1))
                        || (j1 + 1 < rows && full(i0, i1, j1 + 1, j1 + 1));
                    if grows {
                        continue;
                    }
                    let (low, high) = (
                        DVec2::new(xs[i0], ys[j0]),
                        DVec2::new(xs[i1 + 1], ys[j1 + 1]),
                    );
                    let edges: Vec<usize> = (0..n)
                        .filter(|&k| sides[k].rise.is_some())
                        .filter(|&k| bounds(eaves[k], eaves[(k + 1) % n], low, high))
                        .collect();
                    if edges.is_empty() {
                        return Err(Refused::Unbounded);
                    }
                    cells.push(Cell {
                        outline: vec![
                            low,
                            DVec2::new(high.x, low.y),
                            high,
                            DVec2::new(low.x, high.y),
                        ],
                        edges,
                    });
                }
            }
        }
    }
    Ok(cells)
}

/// Whether the edge from `a` to `b` of a counter-clockwise outline (along `x` or `y`) lies along a side of the
/// rectangle from `low` to `high` inside it, over some length: the rectangle on its inner side.
fn bounds(a: DVec2, b: DVec2, low: DVec2, high: DVec2) -> bool {
    let overlaps =
        |(p, q): (f64, f64), (from, to): (f64, f64)| p.min(q).max(from) + SAME < p.max(q).min(to);
    let step = b - a;
    if step.y.abs() < SAME {
        // Along `x`: running towards +x, the inside lies above it, so it bounds the rectangle's bottom.
        let y = if step.x > 0.0 { low.y } else { high.y };
        (a.y - y).abs() < SAME && overlaps((a.x, b.x), (low.x, high.x))
    } else {
        let x = if step.y > 0.0 { high.x } else { low.x };
        (a.x - x).abs() < SAME && overlaps((a.y, b.y), (low.y, high.y))
    }
}

/// The faces of the roof over `cells` (tiling `eaves`) under `planes` (one per edge, `None` for a gable): over each
/// cell the lowest of its edges' planes, over the whole the highest of the cells'; the planes that are one merged
/// (`near`, a point of the roof, to compare them).
fn envelope(cells: &[Cell], eaves: &[DVec2], planes: &[Option<Plane>], near: DVec2) -> Vec<Face> {
    // The distinct planes, and each edge's.
    let mut distinct: Vec<Plane> = Vec::new();
    let of: Vec<Option<usize>> = planes
        .iter()
        .map(|plane| {
            let plane = (*plane)?;
            Some(
                distinct
                    .iter()
                    .position(|d| d.is(plane, near))
                    .unwrap_or_else(|| {
                        distinct.push(plane);
                        distinct.len() - 1
                    }),
            )
        })
        .collect();
    // Each distinct plane's first edge, whose side dresses it.
    let first: Vec<usize> = (0..distinct.len())
        .map(|k| {
            of.iter()
                .position(|&d| d == Some(k))
                .expect("a distinct plane is an edge's")
        })
        .collect();
    // Each cell's pieces: where each of its planes is its lowest.
    let pieces: Vec<(usize, Vec<DVec2>)> = cells
        .iter()
        .flat_map(|cell| {
            let mut own: Vec<usize> = cell.edges.iter().filter_map(|&k| of[k]).collect();
            own.sort_unstable();
            own.dedup();
            own.iter()
                .map(|&k| {
                    let piece = own
                        .iter()
                        .filter(|&&m| m != k)
                        .fold(cell.outline.clone(), |piece, &m| {
                            clip(&piece, |p| distinct[k].at(p) - distinct[m].at(p))
                        });
                    (k, piece)
                })
                .filter(|(_, piece)| signed_area(piece) > NO_AREA)
                .collect::<Vec<_>>()
        })
        .collect();
    let mut faces = Vec::new();
    for (k, &plane) in distinct.iter().enumerate() {
        let regions: Vec<Vec<DVec2>> = pieces
            .iter()
            .filter(|(j, _)| *j == k)
            .map(|(_, piece)| piece.clone())
            .collect();
        let shapes = if cells.len() == 1 {
            // One cell: its pieces tile it, as they are.
            regions
                .into_iter()
                .map(|outline| Shape {
                    outline,
                    holes: Vec::new(),
                })
                .collect()
        } else {
            // Less where another cell's roof stands higher.
            let cuts: Vec<Vec<DVec2>> = pieces
                .iter()
                .filter(|(j, _)| *j != k)
                .map(|(j, piece)| clip(piece, |p| plane.at(p) - distinct[*j].at(p)))
                .filter(|cut| signed_area(cut) > NO_AREA)
                .collect();
            // The booleans' points put back on the pieces' and the cells', where they are theirs: the eaves' corners
            // in (as the rectangles cross there), the ends of ridges, hips and valleys.
            let exact: Vec<DVec2> = pieces
                .iter()
                .map(|(_, piece)| piece)
                .chain(&cuts)
                .chain(cells.iter().map(|cell| &cell.outline))
                .flatten()
                .chain(eaves)
                .copied()
                .collect();
            snapped(difference(&regions, &cuts), &exact)
        };
        faces.extend(
            shapes
                .into_iter()
                .filter(|shape| shape.area() > NO_AREA)
                .map(|shape| Face {
                    shape,
                    plane,
                    side: first[k],
                }),
        );
    }
    faces
}

/// The part of the convex `polygon` where `f`, an affine function of the plan, is not positive (Sutherland and
/// Hodgman).
fn clip(polygon: &[DVec2], f: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let n = polygon.len();
    let mut kept = Vec::with_capacity(n + 1);
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        if fa <= 0.0 {
            kept.push(a);
        }
        if (fa < 0.0 && fb > 0.0) || (fa > 0.0 && fb < 0.0) {
            kept.push(a + (b - a) * (fa / (fa - fb)));
        }
    }
    // A line through a corner, to rounding, gives it twice.
    kept.dedup_by(|a, b| a.distance(*b) < SAME);
    while kept.len() > 1 && kept[0].distance(kept[kept.len() - 1]) < SAME {
        kept.pop();
    }
    kept
}

/// How far `point` lies from the segment from `a` to `b`.
fn segment_distance(point: DVec2, a: DVec2, b: DVec2) -> f64 {
    let along = b - a;
    let t = if along.length_squared() > 0.0 {
        ((point - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(a + along * t)
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};
    use proptest::prelude::*;

    use super::{Generated, Refused, generated, roofs};
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{Roof, RoofSide, RoofSideKind};
    use crate::plan::shapes::{difference, union};
    use crate::sample;
    use crate::solid::Colours;
    use crate::units::{Angle, Length};

    /// The base of the roofs below, metres above their level's floor.
    const BASE: f64 = 2.5;

    fn sloped(degrees: f64, overhang: f64, thickness: f64) -> RoofSide {
        RoofSide {
            kind: RoofSideKind::Slope {
                pitch: Angle::degrees(degrees),
            },
            overhang: Length::metres(overhang),
            thickness: Length::metres(thickness),
            materials: crate::model::RoofSideMaterials::default(),
            panels: None,
            windows: Vec::new(),
        }
    }

    fn gable(overhang: f64) -> RoofSide {
        RoofSide {
            kind: RoofSideKind::Gable,
            overhang: Length::metres(overhang),
            thickness: Length::metres(0.2),
            materials: crate::model::RoofSideMaterials::default(),
            panels: None,
            windows: Vec::new(),
        }
    }

    fn roof(outline: Polygon, sides: Vec<RoofSide>) -> Roof {
        Roof {
            id: Id::from_u128(7),
            name: String::new(),
            outline,
            base: Length::metres(BASE),
            sides,
            imported_faces: Vec::new(),
            windows: Vec::new(),
        }
    }

    /// An L from the origin: 10 m along `x`, 10 m along `y`, its wings 4 m wide, counter-clockwise.
    fn ell() -> Polygon {
        Polygon::new(
            [
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 4.0],
                [4.0, 4.0],
                [4.0, 10.0],
                [0.0, 10.0],
            ]
            .map(DVec2::from)
            .to_vec(),
        )
    }

    /// Whether `points` hold `point`, within a micrometre.
    fn holds(points: &[DVec3], point: DVec3) -> bool {
        points.iter().any(|p| p.distance(point) < 1e-6)
    }

    fn highest(points: &[DVec3]) -> f64 {
        points.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max)
    }

    /// The top's height over `point`, from the one face holding it; `None` outside, or within a micrometre of a
    /// face's edge, where either face may hold it.
    fn top_at(generated: &Generated, point: DVec2) -> Option<f64> {
        let near_edge = generated.top.iter().any(|face| {
            face.shape.contours().any(|contour| {
                (0..contour.len()).any(|i| {
                    super::segment_distance(point, contour[i], contour[(i + 1) % contour.len()])
                        < 1e-6
                })
            })
        });
        let holding: Vec<f64> = generated
            .top
            .iter()
            .filter(|face| {
                Polygon::new(face.shape.outline.clone()).contains(point)
                    && !face
                        .shape
                        .holes
                        .iter()
                        .any(|hole| Polygon::new(hole.clone()).contains(point))
            })
            .map(|face| face.plane.at(point))
            .collect();
        match holding.as_slice() {
            [height] if !near_edge => Some(*height),
            _ => None,
        }
    }

    /// Points of a 12 × 12 grid over the box of `outline`, those inside it.
    fn samples(outline: &[DVec2]) -> Vec<DVec2> {
        let polygon = Polygon::new(outline.to_vec());
        let (low, high) = polygon.bounds().expect("an outline");
        (0..144)
            .map(|k| {
                let (i, j) = (f64::from(k % 12), f64::from(k / 12));
                low + (high - low) * DVec2::new((i + 0.5) / 12.0, (j + 0.5) / 12.0)
            })
            .filter(|&p| polygon.contains(p))
            .collect()
    }

    #[test]
    fn a_roof_of_two_sloped_sides_and_two_gables_meets_at_one_ridge() {
        // Sloped along `x`, gables at both ends, reaching 40 cm past the eaves and 30 cm past the gables.
        let slope = sloped(35.0, 0.4, 0.25);
        let roof = roof(
            Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0)),
            vec![slope.clone(), gable(0.3), slope, gable(0.3)],
        );
        let generated = generated(&roof).expect("a gable roof");
        assert_eq!(generated.top.len(), 2, "two slopes");
        let rise = 35_f64.to_radians().tan();
        let ridge = BASE + 3.5 * rise;
        for face in &generated.top {
            let points = face.points();
            // Each slope rises from its eaves, 40 cm out and as far below the base, to the ridge, from gable to gable.
            assert!((highest(&points) - ridge).abs() < 1e-9, "{points:?}");
            assert!(holds(&points, DVec3::new(-0.3, 3.5, ridge)), "{points:?}");
            assert!(holds(&points, DVec3::new(9.3, 3.5, ridge)), "{points:?}");
            let lowest = points.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
            assert!((lowest - (BASE - 0.4 * rise)).abs() < 1e-9, "{points:?}");
        }
        let mesh = generated.mesh(0.0);
        assert!(mesh.is_closed(1e-6), "a closed slab");
        assert!(mesh.volume() > 0.0);
    }

    #[test]
    fn a_generated_roof_s_sides_take_their_materials() {
        use crate::model::{Colour, Level, Material, MaterialSlot, SheetFace};
        let material = |n: u16| Material {
            id: Id::from_u128(u128::from(n)),
            name: format!("material {n}"),
            colour: Colour::linear([f32::from(n) / 10.0, 0.2, 0.3, 1.0]),
            texture: None,
        };
        let materials: Vec<Material> = (1..=4).map(material).collect();
        let id = |n: u128| Some(Id::from_u128(n));
        for clockwise in [false, true] {
            let mut points = [[0.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]].map(DVec2::from);
            if clockwise {
                points.reverse();
            }
            // Side `k` along the edge from `points[k]`: sloped, gable, sloped, gable either way.
            let slope = sloped(35.0, 0.4, 0.25);
            let mut sides = vec![slope.clone(), gable(0.3), slope, gable(0.3)];
            sides[0].materials = crate::model::RoofSideMaterials {
                top: id(1),
                under: id(2),
                edge: id(3),
            };
            sides[1].materials.edge = id(4);
            let roof = roof(Polygon::new(points.to_vec()), sides);
            let level = Level {
                roofs: vec![roof.clone()],
                ..Level::default()
            };
            let parts = roofs(&level, Length::ZERO, Colours(&materials));
            let mut whole = super::Mesh::default();
            for part in &parts {
                whole.append(&part.mesh);
            }
            assert!(whole.is_closed(1e-6), "the sides' parts close the roof");
            let of = |side: usize, face: SheetFace| {
                parts
                    .iter()
                    .filter(|part| {
                        part.slot
                            == Some(MaterialSlot::RoofSide {
                                roof: roof.id,
                                side,
                                face,
                            })
                    })
                    .collect::<Vec<_>>()
            };
            assert!(
                parts.iter().all(|part| part.element == Some(roof.id)
                    && matches!(part.slot, Some(MaterialSlot::RoofSide { roof: r, .. }) if r == roof.id)),
                "every part a side's surface of its roof"
            );
            // Side 0's top faces away from its edge, out and up, in its material and colour.
            let out = (points[0] + points[1]) / 2.0 - DVec2::new(4.5, 3.5);
            let top = of(0, SheetFace::Top);
            assert!(!top.is_empty(), "clockwise {clockwise}");
            for part in &top {
                assert_eq!(
                    (part.material, part.colour),
                    (id(1), Some(materials[0].colour))
                );
                for normal in &part.mesh.normals {
                    assert!(
                        normal.z > 0.0 && normal.truncate().dot(out) > 0.0,
                        "{normal}"
                    );
                }
            }
            for part in of(0, SheetFace::Under) {
                assert_eq!(part.material, id(2));
                assert!(part.mesh.normals.iter().all(|n| n.z < 0.0));
            }
            assert!(of(0, SheetFace::Edge).iter().all(|p| p.material == id(3)));
            assert_ne!(of(0, SheetFace::Edge).len(), 0);
            // A gable has no slope of its own, its edge only.
            assert_eq!(of(1, SheetFace::Top).len(), 0);
            let gable_edge = of(1, SheetFace::Edge);
            assert!(!gable_edge.is_empty() && gable_edge.iter().all(|p| p.material == id(4)));
            // A side naming none: the palette's.
            assert!(
                of(2, SheetFace::Top)
                    .iter()
                    .all(|p| p.material.is_none() && p.colour.is_none())
            );
        }
    }

    #[test]
    fn a_tap_in_plan_names_the_slope_under_it() {
        use super::{SideSurfaces, roof_side_at, roof_sides};
        use crate::model::SheetFace;
        // Sloped along `x`, gables at both ends: a tap a metre from the west gable lies on the south slope.
        let slope = sloped(35.0, 0.4, 0.25);
        let gabled = roof(
            Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0)),
            vec![slope.clone(), gable(0.3), slope.clone(), gable(0.3)],
        );
        assert_eq!(roof_side_at(&gabled, DVec2::new(1.0, 3.0)), Some(0));
        assert_eq!(roof_side_at(&gabled, DVec2::new(8.0, 4.0)), Some(2));
        // Off the roof, none.
        assert_eq!(roof_side_at(&gabled, DVec2::new(20.0, 3.0)), None);
        let all = SheetFace::ALL.to_vec();
        let edge = vec![SheetFace::Edge];
        assert_eq!(
            roof_sides(&gabled),
            Some(vec![
                SideSurfaces {
                    faces: all.clone(),
                    slope_of: None
                },
                SideSurfaces {
                    faces: edge.clone(),
                    slope_of: None
                },
                SideSurfaces {
                    faces: all.clone(),
                    slope_of: None
                },
                SideSurfaces {
                    faces: edge.clone(),
                    slope_of: None
                },
            ])
        );
        // Two sides in line on the south: the second's slope is the first's.
        let split = roof(
            Polygon::new(
                [[0.0, 0.0], [4.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]]
                    .map(DVec2::from)
                    .to_vec(),
            ),
            vec![slope.clone(), slope.clone(), gable(0.3), slope, gable(0.3)],
        );
        let sides = roof_sides(&split).expect("a roof");
        assert_eq!(
            sides[1],
            SideSurfaces {
                faces: edge,
                slope_of: Some(0)
            }
        );
        assert_eq!(sides[0].faces, all);
        assert_eq!(roof_side_at(&split, DVec2::new(6.0, 1.0)), Some(0));
    }

    #[test]
    fn a_hip_roof_s_faces_meet_at_its_top() {
        // On a square, the four slopes are triangles meeting at one point over its middle.
        let slope = sloped(30.0, 0.5, 0.2);
        let square = roof(
            Polygon::rectangle(DVec2::ZERO, DVec2::splat(8.0)),
            vec![slope.clone(); 4],
        );
        let hipped = generated(&square).expect("a hip roof");
        let rise = 30_f64.to_radians().tan();
        let top = DVec3::new(4.0, 4.0, BASE + 4.0 * rise);
        assert_eq!(hipped.top.len(), 4);
        for face in &hipped.top {
            let points = face.points();
            assert_eq!(points.len(), 3, "{points:?}");
            assert!(holds(&points, top), "{points:?}");
        }
        assert!(hipped.mesh(0.0).is_closed(1e-6));
        // On an L, each of the six slopes reaches the ridges, 2 m in from the eaves, and its hips and valley meet them.
        let ell = generated(&roof(ell(), vec![slope; 6])).expect("a hip roof on an L");
        assert_eq!(ell.top.len(), 6);
        for face in &ell.top {
            let points = face.points();
            assert!(
                (highest(&points) - (BASE + 2.0 * rise)).abs() < 1e-9,
                "{points:?}"
            );
        }
        assert!(ell.mesh(0.0).is_closed(1e-6));
    }

    #[test]
    fn an_l_with_gable_ends_has_crossing_ridges() {
        // Each wing ends in a gable, reaching 20 cm past it; the eaves 50 cm past the walls. Four slopes: the outer
        // two meet at a hip over the corner, the inner two in a valley, every one reaching the ridges 2 m in.
        let (slope, gable) = (sloped(40.0, 0.5, 0.3), gable(0.2));
        let sides = vec![
            slope.clone(),
            gable.clone(),
            slope.clone(),
            slope.clone(),
            gable,
            slope,
        ];
        let generated = generated(&roof(ell(), sides)).expect("a roof of crossing gables");
        assert_eq!(generated.top.len(), 4);
        let ridge = BASE + 2.0 * 40_f64.to_radians().tan();
        for face in &generated.top {
            let points = face.points();
            assert!((highest(&points) - ridge).abs() < 1e-9, "{points:?}");
        }
        // The ridges run on to the gables' overhangs.
        let points: Vec<DVec3> = generated.top.iter().flat_map(super::Face::points).collect();
        assert!(holds(&points, DVec3::new(10.2, 2.0, ridge)));
        assert!(holds(&points, DVec3::new(2.0, 10.2, ridge)));
        assert!(generated.mesh(0.0).is_closed(1e-6));
    }

    #[test]
    fn a_clockwise_outline_gives_the_same_roof() {
        // An L gabled at both ends and a rectangle of four different sides, given clockwise: each side still on its
        // edge, the same faces, the same heights.
        let rectangle = Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0));
        let (slope, gabled) = (sloped(40.0, 0.5, 0.3), gable(0.2));
        let cases = [
            (
                ell(),
                vec![
                    slope.clone(),
                    gabled.clone(),
                    slope.clone(),
                    slope.clone(),
                    gabled,
                    slope,
                ],
            ),
            (
                rectangle,
                vec![
                    sloped(30.0, 0.4, 0.2),
                    gable(0.3),
                    sloped(45.0, 0.2, 0.2),
                    sloped(20.0, 0.6, 0.1),
                ],
            ),
        ];
        for (outline, sides) in cases {
            let points = outline.points();
            let n = points.len();
            let reversed: Vec<DVec2> = points.iter().rev().copied().collect();
            // Each edge of the reversed outline takes the side of the edge between the same two points.
            let reversed_sides: Vec<RoofSide> = (0..n)
                .map(|j| {
                    let (a, b) = (reversed[j], reversed[(j + 1) % n]);
                    let k = (0..n)
                        .find(|&k| points[k] == b && points[(k + 1) % n] == a)
                        .expect("the same edge");
                    sides[k].clone()
                })
                .collect();
            let forwards = generated(&roof(outline.clone(), sides)).expect("counter-clockwise");
            let backwards =
                generated(&roof(Polygon::new(reversed), reversed_sides)).expect("clockwise");
            assert_eq!(forwards.top.len(), backwards.top.len());
            assert!(backwards.mesh(0.0).is_closed(1e-6));
            let mut compared = 0;
            for point in samples(&forwards.eaves) {
                if let (Some(one), Some(other)) =
                    (top_at(&forwards, point), top_at(&backwards, point))
                {
                    assert!((one - other).abs() < 1e-9, "{point}: {one} and {other}");
                    compared += 1;
                }
            }
            assert!(compared > 50, "{compared} points compared");
        }
    }

    #[test]
    fn what_the_generator_refuses_it_names() {
        // A pitch of 80°, past the steepest; a thickness of 0; no slope; a crooked outline; sloped sides of two
        // pitches over right angles; a notch narrower than twice the overhang; a gable along a side the outline
        // turns in from (the long sides of a T's bar, gabled beside its stem).
        let rectangle = Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0));
        let refused = |outline: &Polygon, sides: Vec<RoofSide>| {
            generated(&roof(outline.clone(), sides)).err()
        };
        assert_eq!(
            refused(&rectangle, vec![sloped(80.0, 0.4, 0.2); 4]),
            Some(Refused::Side)
        );
        assert_eq!(
            refused(&rectangle, vec![sloped(30.0, 0.4, 0.0); 4]),
            Some(Refused::Side)
        );
        assert_eq!(
            refused(&rectangle, vec![gable(0.3); 4]),
            Some(Refused::NoSlope)
        );
        let crooked = Polygon::new(
            [
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 4.0],
                [5.0, 3.0],
                [4.0, 10.0],
                [0.0, 10.0],
            ]
            .map(DVec2::from)
            .to_vec(),
        );
        assert_eq!(
            refused(&crooked, vec![sloped(30.0, 0.4, 0.2); 6]),
            Some(Refused::Shape)
        );
        let mut uneven = vec![sloped(30.0, 0.4, 0.2); 6];
        uneven[0] = sloped(35.0, 0.4, 0.2);
        assert_eq!(refused(&ell(), uneven), Some(Refused::UnevenSlopes));
        let notched = Polygon::new(
            [
                [0.0, 0.0],
                [12.0, 0.0],
                [12.0, 8.0],
                [6.3, 8.0],
                [6.3, 6.0],
                [5.7, 6.0],
                [5.7, 8.0],
                [0.0, 8.0],
            ]
            .map(DVec2::from)
            .to_vec(),
        );
        assert_eq!(
            refused(&notched, vec![sloped(30.0, 0.4, 0.2); 8]),
            Some(Refused::Overhangs)
        );
        // A corner of 5°, its eaves 9.2 m out for overhangs of 0.4 m: a spike, refused; at 20°, 2.3 m out, kept.
        let sharp = |degrees: f64| {
            let turn = degrees.to_radians();
            Polygon::new(vec![
                DVec2::ZERO,
                DVec2::new(10.0, 0.0),
                DVec2::new(10.0 * turn.cos(), 10.0 * turn.sin()),
            ])
        };
        assert_eq!(
            refused(&sharp(5.0), vec![sloped(30.0, 0.4, 0.2); 3]),
            Some(Refused::Overhangs)
        );
        assert_eq!(refused(&sharp(20.0), vec![sloped(30.0, 0.4, 0.2); 3]), None);
        let tee = Polygon::new(
            [
                [0.0, 0.0],
                [12.0, 0.0],
                [12.0, 4.0],
                [8.0, 4.0],
                [8.0, 10.0],
                [4.0, 10.0],
                [4.0, 4.0],
                [0.0, 4.0],
            ]
            .map(DVec2::from)
            .to_vec(),
        );
        let slope = sloped(30.0, 0.4, 0.2);
        let sides = vec![
            gable(0.4),
            slope.clone(),
            gable(0.4),
            slope.clone(),
            slope.clone(),
            slope.clone(),
            gable(0.4),
            slope,
        ];
        assert_eq!(refused(&tee, sides), Some(Refused::Open));
    }

    #[test]
    fn a_flat_roof_is_one_face_at_its_base() {
        // Every side sloped at 0°, 30 cm past the outline: one face over the L and its overhang.
        let generated =
            generated(&roof(ell(), vec![sloped(0.0, 0.3, 0.2); 6])).expect("a flat roof");
        assert_eq!(generated.top.len(), 1);
        let face = &generated.top[0];
        assert!(face.points().iter().all(|p| (p.z - BASE).abs() < 1e-12));
        // 64 m², 40 m round, five corners out and one in: 64 + 40 × 0.3 + (5 − 1) × 0.3².
        let area = 64.0 + 40.0 * 0.3 + 4.0 * 0.09;
        assert!(
            (face.shape.area() - area).abs() < 1e-9,
            "{}",
            face.shape.area()
        );
        let mesh = generated.mesh(0.0);
        assert!(mesh.is_closed(1e-6));
        assert!(
            (mesh.volume() - area * 0.2).abs() < 1e-9,
            "{}",
            mesh.volume()
        );
    }

    #[test]
    fn an_imported_roof_keeps_its_faces() {
        // The sample's roof keeps LH3D's faces (its stand-ins): every point drawn is one of theirs.
        let house = sample::house();
        let level = house
            .levels()
            .find(|level| !level.roofs.is_empty())
            .expect("the sample's roof")
            .clone();
        let imported: Vec<DVec3> = level.roofs[0]
            .imported_faces
            .iter()
            .flat_map(|face| face.points.clone())
            .collect();
        let drawn = roofs(&level, Length::ZERO, Colours(&house.materials));
        assert_eq!(drawn.len(), 1, "one part, of one material");
        for part in &drawn {
            assert!(part.mesh.positions.iter().all(|&p| holds(&imported, p)));
        }
        // Edited, it drops them (journal/D-005): generated from its outline and sides, a closed slab of other points.
        let mut edited = level;
        edited.roofs[0].imported_faces.clear();
        // One part per side's surface (lot 9k): two slopes' tops, undersides and edges, two gables' edges.
        let drawn = roofs(&edited, Length::ZERO, Colours(&house.materials));
        assert_eq!(drawn.len(), 8);
        let mut whole = super::Mesh::default();
        for part in &drawn {
            whole.append(&part.mesh);
        }
        assert!(whole.is_closed(1e-6));
        assert!(!whole.positions.iter().all(|&p| holds(&imported, p)));
    }

    /// The outline of the cells of a 3 × 3 grid that `mask` sets, columns `widths` wide and rows `heights` high,
    /// when it is one polygon without holes.
    fn cells(mask: u16, widths: [f64; 3], heights: [f64; 3]) -> Option<Polygon> {
        let (mut xs, mut ys) = ([0.0; 4], [0.0; 4]);
        for k in 0..3 {
            xs[k + 1] = xs[k] + widths[k];
            ys[k + 1] = ys[k] + heights[k];
        }
        let rectangles: Vec<Vec<DVec2>> = (0..9)
            .filter(|bit| mask & (1 << bit) != 0)
            .map(|bit| {
                let (i, j) = (bit % 3, bit / 3);
                Polygon::rectangle(DVec2::new(xs[i], ys[j]), DVec2::new(widths[i], heights[j]))
                    .points()
                    .to_vec()
            })
            .collect();
        let shapes = union(&rectangles);
        let [shape] = shapes.as_slice() else {
            return None;
        };
        let outline = Polygon::new(shape.outline.clone()).simplified();
        (shape.holes.is_empty() && outline.is_simple()).then_some(outline)
    }

    /// The area an outline with right angles covers once each edge is pushed out by its overhang: its own, a strip
    /// along each edge, a square more at each corner out and less at each corner in.
    fn grown_area(outline: &[DVec2], overhangs: &[f64]) -> f64 {
        let n = outline.len();
        let area = Polygon::new(outline.to_vec()).area();
        (0..n)
            .map(|k| {
                let (before, after) = ((k + n - 1) % n, k);
                let turn =
                    (outline[k] - outline[before]).perp_dot(outline[(k + 1) % n] - outline[k]);
                outline[k].distance(outline[(k + 1) % n]) * overhangs[k]
                    + turn.signum() * overhangs[before] * overhangs[after]
            })
            .sum::<f64>()
            + area
    }

    /// The counter-clockwise outline with right angles `outline`, each edge pushed out by `overhang`.
    fn grown(outline: &[DVec2], overhang: f64) -> Vec<DVec2> {
        let n = outline.len();
        let inwards = |k: usize| (outline[(k + 1) % n] - outline[k]).normalize().perp();
        (0..n)
            .map(|k| outline[k] - (inwards((k + n - 1) % n) + inwards(k)) * overhang)
            .collect()
    }

    /// How far `point`, inside the outline with edges along `x` and `y` `outline`, lies from it, measured as the
    /// largest of the distances along `x` and along `y` (the L∞ distance): the wavefront of a roof of one pitch over
    /// right angles keeps such squares inside.
    fn square_distance(outline: &[DVec2], point: DVec2) -> f64 {
        let n = outline.len();
        (0..n)
            .map(|k| {
                let (a, b) = (outline[k], outline[(k + 1) % n]);
                let (low, high) = (a.min(b), a.max(b));
                let dx = (low.x - point.x).max(0.0).max(point.x - high.x);
                let dy = (low.y - point.y).max(0.0).max(point.y - high.y);
                dx.max(dy)
            })
            .fold(f64::INFINITY, f64::min)
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 64,
            // Most masks of the grid make no simple polygon (cells apart, or touching at a corner).
            max_global_rejects: 4096,
            ..ProptestConfig::default()
        })]

        /// Whatever its shape (cells of a grid), turn, place and way round, and its sides' pitch, overhang and
        /// thickness, a roof over an outline with right angles covers it and its overhangs once, its faces closing a
        /// slab, its top as high as its eaves plus the pitch over the distance to them (L∞, in the outline's frame).
        #[test]
        fn a_rectilinear_roof_s_faces_cover_its_outline_and_overhang(
            mask in 1u16..512,
            widths in proptest::array::uniform3(2.0f64..6.0),
            heights in proptest::array::uniform3(2.0f64..6.0),
            turn in 0.0f64..std::f64::consts::TAU,
            shift in (-30.0f64..30.0, -30.0f64..30.0),
            (pitch, overhang, thickness) in (0.0f64..60.0, 0.0f64..0.6, 0.05f64..0.4),
            clockwise in proptest::bool::ANY,
        ) {
            let local = cells(mask, widths, heights);
            prop_assume!(local.is_some(), "the cells make no simple polygon");
            let local = local.expect("assumed").counter_clockwise();
            let along = DVec2::from_angle(turn);
            let place = |p: DVec2| along.rotate(p) + DVec2::from(shift);
            let mut outline: Vec<DVec2> = local.points().iter().map(|&p| place(p)).collect();
            if clockwise {
                outline.reverse();
            }
            let n = outline.len();
            let roof = roof(Polygon::new(outline.clone()), vec![sloped(pitch, overhang, thickness); n]);
            let Ok(generated) = generated(&roof) else {
                panic!("no roof over {:?} with {:?}", roof.outline, roof.sides);
            };
            let eaves = grown(local.points(), overhang);
            let rise = pitch.to_radians().tan();
            let mut sampled = 0;
            for point in samples(&eaves) {
                if let Some(height) = top_at(&generated, place(point)) {
                    let expected = BASE - overhang * rise + rise * square_distance(&eaves, point);
                    prop_assert!((height - expected).abs() < 1e-6, "{point}: {height} m, {expected} m expected");
                    sampled += 1;
                }
            }
            prop_assert!(sampled > 10, "{sampled} points sampled");
            let faces: Vec<Vec<DVec2>> = generated
                .top
                .iter()
                .map(|face| face.shape.outline.clone())
                .collect();
            let expected = grown_area(&local.points().iter().map(|&p| place(p)).collect::<Vec<_>>(), &vec![overhang; n]);
            let sum: f64 = generated.top.iter().map(|face| face.shape.area()).sum();
            prop_assert!((sum - expected).abs() < 1e-6 * expected, "{sum} m², {expected} expected");
            let covered: f64 = union(&faces).iter().map(crate::plan::Shape::area).sum();
            prop_assert!((covered - expected).abs() < 1e-6 * expected, "{covered} m² covered");
            let left: f64 = difference(&[outline], &faces).iter().map(crate::plan::Shape::area).sum();
            prop_assert!(left < 1e-6, "{left} m² of the outline left out");
            prop_assert!(generated.mesh(0.0).is_closed(1e-6));
        }

        /// Over a convex outline, any mix of sloped sides and gables, each its own pitch, overhang and thickness,
        /// gives a roof covering the outline whose solid closes, its top the lowest of the sloped sides' planes.
        #[test]
        fn a_convex_roof_closes_whatever_its_sides(
            corners in proptest::collection::vec((0.0f64..1.0, 3.0f64..8.0), 3..9),
            sides in proptest::collection::vec((proptest::bool::weighted(0.75), 0.0f64..60.0, 0.0f64..0.6, 0.05f64..0.4), 9),
        ) {
            // Corners round an ellipse, in order: a convex outline.
            let mut turns: Vec<f64> = corners.iter().map(|(turn, _)| turn * std::f64::consts::TAU).collect();
            turns.sort_by(f64::total_cmp);
            let outline = Polygon::new(
                turns
                    .iter()
                    .map(|&turn| DVec2::new(6.0 * turn.cos(), 4.0 * turn.sin()))
                    .collect(),
            );
            prop_assume!(outline.is_simple() && outline.points().len() >= 3);
            let n = outline.points().len();
            let sides: Vec<RoofSide> = (0..n)
                .map(|k| {
                    let (sloping, pitch, overhang, thickness) = sides[k];
                    if sloping { sloped(pitch, overhang, thickness) } else { gable(overhang) }
                })
                .collect();
            prop_assume!(sides.iter().any(|side| matches!(side.kind, RoofSideKind::Slope { .. })));
            let roof = roof(outline.clone(), sides);
            // A short edge between overhangs that differ may be turned round by them: only then is the roof refused.
            let points = roof.outline.points();
            let shaped: Vec<super::Side> =
                roof.sides.iter().map(super::Side::of).collect::<Option<_>>().expect("sides in range");
            let generated = generated(&roof);
            if super::eaves(points, &shaped).is_none() {
                prop_assert_eq!(generated.err(), Some(Refused::Overhangs));
                return Ok(());
            }
            prop_assert!(generated.is_ok(), "no roof over {:?}", roof.outline);
            let generated = generated.expect("asserted");
            for point in samples(points) {
                let expected = (0..n)
                    .filter_map(|k| {
                        let RoofSideKind::Slope { pitch } = roof.sides[k].kind else {
                            return None;
                        };
                        let (a, b) = (points[k], points[(k + 1) % n]);
                        let inside = (point - a).dot((b - a).normalize().perp());
                        Some(BASE + pitch.in_radians().tan() * inside)
                    })
                    .fold(f64::INFINITY, f64::min);
                if let Some(height) = top_at(&generated, point) {
                    prop_assert!((height - expected).abs() < 1e-9, "{point}: {height} m, {expected} m expected");
                }
            }
            let faces: Vec<Vec<DVec2>> =
                generated.top.iter().map(|face| face.shape.outline.clone()).collect();
            let left: f64 = difference(&[points.to_vec()], &faces)
                .iter()
                .map(crate::plan::Shape::area)
                .sum();
            prop_assert!(left < 1e-6, "{left} m² of the outline left out");
            prop_assert!(generated.mesh(0.0).is_closed(1e-6));
        }
    }

    /// A gable roof over 8 by 6 m, sloped along `y = 0` and `y = 6`, stored either way round, with `windows` on its
    /// side along `y = 0` (its first side counter-clockwise, its third clockwise).
    fn windowed(clockwise: bool, windows: Vec<crate::model::SlopeWindow>) -> (Roof, usize) {
        let mut points = [[0.0, 0.0], [8.0, 0.0], [8.0, 6.0], [0.0, 6.0]]
            .map(DVec2::from)
            .to_vec();
        let slope = sloped(35.0, 0.4, 0.25);
        let mut sides = vec![slope.clone(), gable(0.3), slope, gable(0.3)];
        let mut side = 0;
        if clockwise {
            // Edge `k` reversed runs back along edge `n - 2 - k`: the side along `y = 0` is the third, from (8, 0).
            points.reverse();
            side = 2;
        }
        sides[side].windows = windows;
        (roof(Polygon::new(points), sides), side)
    }

    fn window(id: u128, offset: [f64; 2]) -> crate::model::SlopeWindow {
        crate::model::SlopeWindow {
            id: Id::from_u128(id),
            name: String::new(),
            offset: DVec2::from(offset),
            size: DVec2::new(0.78, 1.18),
            asset: None,
        }
    }

    /// The repository's roof window kit, alone in a library.
    fn roof_window_kit() -> crate::library::Library {
        crate::library::Library::read([
            (
                "openings/roof-window-kit.glb".to_owned(),
                include_bytes!("../../../../assets/openings/roof-window-kit.glb").to_vec(),
            ),
            (
                "openings/roof-window-kit.png".to_owned(),
                include_bytes!("../../../../assets/openings/roof-window-kit.png").to_vec(),
            ),
        ])
        .0
    }

    #[test]
    fn a_window_on_a_slope_opens_its_roof_and_stands_in_the_hole() {
        for clockwise in [false, true] {
            // Measured from the stored edge's first point: (0, 0) counter-clockwise, (8, 0) clockwise.
            let along = if clockwise { 8.0 - 2.0 - 0.78 } else { 2.0 };
            let (roof, side) = windowed(clockwise, vec![window(40, [along, 1.0])]);
            let level = crate::model::Level {
                roofs: vec![roof.clone()],
                ..crate::model::Level::default()
            };
            let mut whole = super::Mesh::default();
            for part in roofs(&level, Length::ZERO, Colours(&[])) {
                whole.append(&part.mesh);
            }
            assert!(
                !whole.is_closed(1e-6),
                "clockwise {clockwise}: the roof has its hole"
            );
            let windows = super::slope_windows(
                &level,
                Length::ZERO,
                &roof_window_kit(),
                super::Colours(&[]),
            );
            let lining: Vec<_> = windows
                .iter()
                .filter(|part| part.surface == super::Surface::Roof)
                .collect();
            assert_eq!(lining.len(), 1);
            whole.append(&lining[0].mesh);
            assert!(
                whole.is_closed(1e-6),
                "clockwise {clockwise}: closed by the hole's lining"
            );
            assert!(whole.normals_agree() && whole.volume() > 0.0);
            // The window's hole lies 2 m along the edge from x = 0, 1 m up the slope from it, its lining square to
            // the slope through the roof's 25 cm, its foot further in.
            let (sin, cos) = 35f64.to_radians().sin_cos();
            let (low, high) = lining[0].mesh.bounds().expect("a lining");
            assert!(
                (low.x - 2.0).abs() < 1e-6 && (high.x - 2.78).abs() < 1e-6,
                "{low} {high}"
            );
            assert!((low.y - cos).abs() < 1e-6, "{low}");
            assert!((high.y - (2.18 * cos + 0.25 * sin)).abs() < 1e-6, "{high}");
            // The kit, built, in it: out of the roof's top face over the hole, its glass among its parts.
            let kit: Vec<_> = windows
                .iter()
                .filter(|part| part.surface == super::Surface::Mesh)
                .collect();
            assert!(!kit.is_empty(), "built from the kit");
            let (low, high) = kit
                .iter()
                .filter_map(|part| part.mesh.bounds())
                .reduce(|(l, h), (a, b)| (l.min(a), h.max(b)))
                .expect("the kit's parts");
            assert!(
                low.x > 1.99 && high.x < 2.79,
                "within the hole along the edge: {low} {high}"
            );
            for part in &kit {
                assert_eq!(part.element, Some(Id::from_u128(40)));
                assert!(
                    part.mesh.normals_agree(),
                    "clockwise {clockwise}: the kit's faces out"
                );
            }
            // A tap over the slope finds its side; over the hole, nothing.
            assert_eq!(super::roof_side_at(&roof, DVec2::new(5.0, 1.0)), Some(side));
            assert_eq!(super::roof_side_at(&roof, DVec2::new(2.4, 1.0)), None);
        }
    }

    #[test]
    fn a_window_off_its_slope_is_refused() {
        // Past the side's face (over the ridge at y = 3), on a gable, over another window.
        let (roof, _) = windowed(false, vec![window(40, [2.0, 3.0])]);
        assert_eq!(generated(&roof).err(), Some(Refused::Window));
        let (mut roof, _) = windowed(false, Vec::new());
        roof.sides[1].windows.push(window(40, [1.0, 0.0]));
        assert_eq!(generated(&roof).err(), Some(Refused::Window));
        let (roof, _) = windowed(false, vec![window(40, [2.0, 1.0]), window(41, [2.5, 1.5])]);
        assert_eq!(generated(&roof).err(), Some(Refused::Window));
        // Side by side, each on its slope: kept.
        let (roof, _) = windowed(false, vec![window(40, [2.0, 1.0]), window(41, [3.0, 1.0])]);
        assert!(generated(&roof).is_ok());
        assert_eq!(super::generates(&roof), Ok(()));
    }

    #[test]
    fn a_slope_under_a_point_gives_its_height_pitch_and_way_down() {
        use super::slope_at;
        // Sloped along `x`, gables at both ends, the eaves 0.4 m out: the south slope falls towards `-y`, the north
        // one towards `+y`, each at 35°, the top a metre in from the south wall at its pitch's rise over the base.
        let slope = sloped(35.0, 0.4, 0.25);
        let gabled = roof(
            Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0)),
            vec![slope.clone(), gable(0.3), slope.clone(), gable(0.3)],
        );
        let south = slope_at(&gabled, DVec2::new(3.0, 1.0)).expect("the south slope");
        assert!((south.pitch.in_degrees() - 35.0).abs() < 1e-9, "{south:?}");
        assert!((south.down.in_degrees() + 90.0).abs() < 1e-9, "{south:?}");
        let generated = super::generated(&gabled).unwrap();
        let top = top_at(&generated, DVec2::new(3.0, 1.0)).unwrap();
        assert!(
            (south.height.in_metres() - top).abs() < 1e-9,
            "{south:?} {top}"
        );
        assert!(top > BASE, "above the walls' top a metre in");
        let north = slope_at(&gabled, DVec2::new(3.0, 6.0)).expect("the north slope");
        assert!((north.down.in_degrees() - 90.0).abs() < 1e-9, "{north:?}");
        // Off the roof, none.
        assert_eq!(slope_at(&gabled, DVec2::new(20.0, 3.0)), None);
        // A flat roof: no pitch, at its base.
        let flat = roof(
            Polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 4.0)),
            vec![sloped(0.0, 0.0, 0.2); 4],
        );
        let on = slope_at(&flat, DVec2::new(2.0, 2.0)).expect("the flat roof");
        assert!(on.pitch.in_radians().abs() < 1e-12, "{on:?}");
    }

    #[test]
    fn a_slope_is_read_on_an_imported_roof_s_faces() {
        use super::slope_at;
        use crate::model::RoofFace;
        // An imported lean-to, 4 × 3 m: its top rising 0.5 m per metre towards `+y` from 2.5 m, its underside 0.2 m
        // under it, wound the other way, and an upright edge along `y = 0`; as LH3D's faces come, in space.
        let top = |dz: f64| {
            [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
                .map(|[x, y]| DVec3::new(x, y, 2.5 + 0.5 * y + dz))
                .to_vec()
        };
        let mut under = top(-0.2);
        under.reverse();
        let edge = vec![
            DVec3::new(0.0, 0.0, 2.3),
            DVec3::new(4.0, 0.0, 2.3),
            DVec3::new(4.0, 0.0, 2.5),
            DVec3::new(0.0, 0.0, 2.5),
        ];
        let mut imported = roof(
            Polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 3.0)),
            vec![gable(0.0); 4],
        );
        imported.imported_faces = [top(0.0), under, edge]
            .into_iter()
            .map(|points| RoofFace {
                points,
                material: None,
            })
            .collect();
        let on = slope_at(&imported, DVec2::new(1.0, 2.0)).expect("its top");
        assert!((on.height.in_metres() - 3.5).abs() < 1e-9, "{on:?}");
        assert!(
            (on.pitch.in_radians() - 0.5f64.atan()).abs() < 1e-9,
            "{on:?}"
        );
        assert!(
            (on.down.in_degrees() + 90.0).abs() < 1e-9,
            "down towards -y: {on:?}"
        );
        assert_eq!(slope_at(&imported, DVec2::new(5.0, 2.0)), None);
        // Over one of its windows, which the 3D view cuts out of its faces, none.
        imported.windows.push(crate::model::RoofWindow {
            id: Id::from_u128(9),
            name: String::new(),
            outline: [[0.5, 1.5], [1.5, 1.5], [1.5, 2.5], [0.5, 2.5]]
                .map(|[x, y]| DVec3::new(x, y, 2.5 + 0.5 * y))
                .to_vec(),
            asset: None,
        });
        assert_eq!(slope_at(&imported, DVec2::new(1.0, 2.0)), None);
        assert!(slope_at(&imported, DVec2::new(3.0, 2.0)).is_some());
    }
}
