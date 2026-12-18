//! Roofs in 3D (journal/D-008): drawn from the faces LH3D computed while the roof keeps them (an imported shape,
//! journal/D-005), each planar polygon triangulated in its own plane, on both sides, LH3D's faces not all turning the
//! same way; generated from its outline and its sides otherwise (journal/D-008, R12).
//!
//! The generator gives each sloped side a plane rising inwards from its edge at its pitch; a gable side has none, the
//! planes of its neighbours running on over it. Over any simple outline the roof is their weighted straight skeleton
//! (`skeleton.rs`): from the outline, the gables at their eaves, inwards over it, the lowest of the planes over a convex
//! one; outwards, every edge moving on past its eaves, over the overhangs, the lower plane at a hip and the higher at a
//! valley; each side's face cut by the eaves, the outline pushed out by each side's overhang. The underside is the top's
//! faces under their planes lowered by each side's thickness, square to its slope, stepped where two sides of different
//! depths meet; an edge round the eaves closes them, cut plumb. A roof the skeleton does not define (two sides in line
//! of different pitches), whose solid would not close (a gable along a side the outline turns in from), or whose
//! overhangs turn an edge round, is not generated, and [`Refused`] says why.

use glam::{DVec2, DVec3};

use crate::geometry::Polygon;
use crate::model::{Level, MaterialSlot, Roof, RoofSide, RoofSideKind, SheetFace};
use crate::plan::Shape;
use crate::plan::shapes::{
    difference, intersection, shapes_less, shapes_within, signed_area, union, widened,
};
use crate::units::{Angle, Length};

use super::mesh::{Mesh, reversed, snapped, triangles};
use super::skeleton::{Banded, Change, Failed, Swept, banded, skeleton};
use super::{Colours, Part, Surface};

/// A face whose area is under this, square metres, draws nothing.
const NO_AREA: f64 = 1e-12;

/// A level's generated roofs, by their index among its roofs, each joined to those it crosses ([`joined`]): the
/// level's own but those the user hid, and the roofs of the other levels given; `None` for a roof keeping LH3D's faces,
/// or refused. What [`roofs`] and [`slope_windows`] draw, made once.
#[derive(Debug)]
pub(super) struct Joined(Vec<Option<Generated>>);

/// The generated roofs of `level`, whose floor stands at `elevation`, joined to each other and to `around`, the roofs
/// of the other levels, each with its level's elevation, metres above the ground (journal/D-008, R-new-roofsmeeting).
pub(super) fn joined_roofs(level: &Level, elevation: Length, around: &[(&Roof, f64)]) -> Joined {
    let made = Made::of(level, around);
    Joined(
        (0..level.roofs.len())
            .map(|k| made.joined(level, elevation, k))
            .collect(),
    )
}

/// The generated roofs a join reads: `level`'s own, by their index (`None` for a roof keeping LH3D's faces, or
/// refused), and those of the other levels, `around`, that cut, each with its level's elevation and its identifier.
struct Made {
    own: Vec<Option<Generated>>,
    others: Vec<(Generated, f64, crate::id::Id)>,
}

impl Made {
    fn of(level: &Level, around: &[(&Roof, f64)]) -> Self {
        let own = level
            .roofs
            .iter()
            .map(|roof| {
                roof.imported_faces
                    .is_empty()
                    .then(|| generated(roof).ok())
                    .flatten()
            })
            .collect();
        // The generated roofs that cut: LH3D's faces were not joined, and a refused roof draws nothing.
        let others = around
            .iter()
            .filter(|(roof, _)| roof.imported_faces.is_empty())
            .filter_map(|&(roof, at)| Some((generated(roof).ok()?, at, roof.id)))
            .collect();
        Self { own, others }
    }

    /// The roof of index `k` among `level`'s, whose floor stands at `elevation`, joined to the others: the level's own
    /// but those the user hid, and those of the other levels.
    fn joined(&self, level: &Level, elevation: Length, k: usize) -> Option<Generated> {
        let at = elevation.in_metres();
        let hidden = level.hidden_ids();
        let built = self.own.get(k)?.clone()?;
        // On a plane two roofs share, the one of the greater identifier yields: one order for all.
        let covers: Vec<Cover<'_>> = self
            .own
            .iter()
            .enumerate()
            .filter(|&(j, other)| j != k && other.is_some() && !hidden.contains(&level.roofs[j].id))
            .filter_map(|(j, other)| {
                Some((other.as_ref()?, at, level.roofs[j].id < level.roofs[k].id))
            })
            .chain(
                self.others
                    .iter()
                    .map(|(other, at, id)| (other, *at, *id < level.roofs[k].id)),
            )
            .collect();
        Some(joined(built, at, &covers))
    }
}

/// The parts of every roof of `level`, whose floor stands at `elevation`: an imported roof's one per material its
/// faces name, a generated roof's (`joined`'s) one per surface (top, underside, edge) of each of its sides.
pub(super) fn roofs(
    level: &Level,
    elevation: Length,
    joined: &Joined,
    colours: Colours<'_>,
) -> Vec<Part> {
    let lift = DVec3::Z * elevation.in_metres();
    let mut parts = Vec::new();
    for (roof, built) in level.roofs.iter().zip(&joined.0) {
        // LH3D's faces while the roof keeps them, until it is edited (journal/D-005); ours otherwise, each side's
        // top, underside and edge in the side's materials, the front end's palette where it names none.
        if roof.imported_faces.is_empty() {
            // Refused, it draws nothing: a tool editing it says why (9l).
            if let Some(generated) = built {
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

/// The side and the segment of `roof`, their indices among its sides and that side's segments from the eaves up (lot
/// 11g), whose generated top holds `point` in plan, as [`roof_side_at`] finds the side, but a side in line with an
/// earlier one is itself here, not the earlier one: the segment a tap on a slope chooses. `None` where
/// [`roof_side_at`] finds none, and over a flat roof, whose one face is every side's.
#[must_use]
pub fn roof_segment_at(roof: &Roof, point: DVec2) -> Option<(usize, usize)> {
    let generated = generated(roof).ok()?;
    let holding: Vec<Option<(usize, usize)>> = holding(&generated, point)
        .map(|face| generated.segment_of(face))
        .collect();
    match holding[..] {
        [first, ..] if holding.iter().all(|&other| other == first) => first,
        _ => None,
    }
}

/// The side and the segment of `roof` whose solid a tap met at `point`, in space (absolute `x`, `y`, `z` from the
/// project's zero), the roof's level's floor at `elevation` (lot 11g): a vertical segment's slab where the point lies in
/// it, else the segment whose top lies over the point in plan, as [`roof_segment_at`] finds it (a tap on the underside
/// or an edge takes the top's over it). `None` where neither holds.
#[must_use]
pub fn roof_segment_met(roof: &Roof, elevation: Length, point: DVec3) -> Option<(usize, usize)> {
    let generated = generated(roof).ok()?;
    let lift = elevation.in_metres();
    let flat = point.truncate();
    for slab in &generated.slabs {
        let across = slab.normal.dot(flat) - slab.offset;
        if !(-ON..=slab.thickness + ON).contains(&across) {
            continue;
        }
        // Within the slab's face out, along its line and up it.
        let [outer, _, _] = generated.slab_meshes(slab, lift);
        let along = slab.normal.perp();
        let (low, high) = outer.positions.iter().fold(
            (
                (f64::INFINITY, f64::INFINITY),
                (f64::NEG_INFINITY, f64::NEG_INFINITY),
            ),
            |((a, z), (b, w)), p| {
                let at = along.dot(p.truncate());
                ((a.min(at), z.min(p.z)), (b.max(at), w.max(p.z)))
            },
        );
        let at = along.dot(flat);
        if (low.0 - ON..=high.0 + ON).contains(&at) && (low.1 - ON..=high.1 + ON).contains(&point.z)
        {
            return Some((generated.sides[slab.edge], slab.segment));
        }
    }
    let holding: Vec<Option<(usize, usize)>> = holding(&generated, flat)
        .map(|face| generated.segment_of(face))
        .collect();
    match holding[..] {
        [first, ..] if holding.iter().all(|&other| other == first) => first,
        _ => None,
    }
}

/// `roof` alone, before another roof cuts it: what [`segment_mesh`] gives of it, for the tests of one roof. `None` when
/// the roof is not generated, or keeps LH3D's faces.
#[cfg(test)]
fn roof_segment(roof: &Roof, elevation: Length, side: usize, segment: usize) -> Option<Mesh> {
    if !roof.imported_faces.is_empty() {
        return None;
    }
    Some(segment_mesh(
        &generated(roof).ok()?,
        elevation,
        side,
        segment,
    ))
}

/// What [`segment_mesh`] gives of the roof of index `at` among `level`'s, whose floor stands at `elevation`, joined
/// as [`joined_roofs`] joins it to the others and to `around`, that roof alone joined: `None` as [`Joined`] says.
pub(super) fn joined_segment(
    level: &Level,
    elevation: Length,
    around: &[(&Roof, f64)],
    at: usize,
    side: usize,
    segment: usize,
) -> Option<Mesh> {
    let built = Made::of(level, around).joined(level, elevation, at)?;
    Some(segment_mesh(&built, elevation, side, segment))
}

/// What shows the segment `segment` of a roof's side `side`, from the eaves up (lot 11g): its top's faces, or a
/// vertical segment's face out, the triangles the roof's solid draws, `generated` (joined, as [`super::roof_segment`]
/// reads it), lifted by `elevation`, its level's floor's. Empty for a segment with no top (a gable, a hole); a flat
/// roof's one face for every side's first segment.
fn segment_mesh(generated: &Generated, elevation: Length, side: usize, segment: usize) -> Mesh {
    let lift = elevation.in_metres();
    let mut mesh = Mesh::default();
    // A flat roof's one face, every side's first segment.
    for face in generated.top.iter().filter(|face| {
        generated
            .segment_of(face)
            .map_or(segment == 0, |of| of == (side, segment))
    }) {
        face.add_to(&mut mesh, lift, true);
    }
    for slab in generated
        .slabs
        .iter()
        .filter(|slab| (generated.sides[slab.edge], slab.segment) == (side, segment))
    {
        let [outer, _, _] = generated.slab_meshes(slab, lift);
        mesh.append(&outer);
    }
    mesh
}

/// `roof`'s generated underside along the plan segment from `from` to `to`, stretch by stretch: each stretch's
/// shares of the segment at its ends (0 at `from`, 1 at `to`), and the heights there of the face over it, above the
/// roof's level's floor, `None` where no face is (past the eaves). Two stretches meeting where the underside steps give
/// each its own height there: what a wall's top follows, as its solid does (journal/D-008, R-new-walltop). `None`
/// for a roof keeping LH3D's faces, or not generated, or a segment of no length.
#[must_use]
pub fn underside_stretches(roof: &Roof, from: DVec2, to: DVec2) -> Option<Vec<Stretch>> {
    if !roof.imported_faces.is_empty() {
        return None;
    }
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
    Some(
        at.windows(2)
            .map(|stretch| {
                let (p, q) = (from + along * stretch[0], from + along * stretch[1]);
                let middle = p.midpoint(q);
                let over = generated
                    .underside
                    .iter()
                    .find(|face| {
                        Polygon::new(face.shape.outline.clone()).contains(middle)
                            && !face
                                .shape
                                .holes
                                .iter()
                                .any(|hole| Polygon::new(hole.clone()).contains(middle))
                    })
                    .map(|face| (face.plane.at(p), face.plane.at(q)));
                Stretch {
                    from: stretch[0],
                    to: stretch[1],
                    heights: over,
                }
            })
            .collect(),
    )
}

/// A stretch of a segment under a roof's underside ([`underside_stretches`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// Its start's share of the segment, 0 at the segment's start.
    pub from: f64,
    /// Its end's share of the segment, 1 at the segment's end.
    pub to: f64,
    /// The heights of the face over it at its start and its end, metres above the roof's level's floor; `None` where
    /// no face is.
    pub heights: Option<(f64, f64)>,
}

/// The faces of `roof`'s generated underside, each its region in plan and its plane: its height over the plan's
/// origin, metres above the roof's level's floor, and its rise per metre along `x` and `y`. What a wall rising to the
/// roof stands under (journal/D-008, R-new-walltop). `None` for a roof keeping LH3D's faces, or not generated.
pub(super) fn underside_faces(roof: &Roof) -> Option<Vec<(Shape, f64, DVec2)>> {
    if !roof.imported_faces.is_empty() {
        return None;
    }
    let generated = generated(roof).ok()?;
    Some(
        generated
            .underside
            .into_iter()
            .map(|face| (face.shape, face.plane.origin, face.plane.slope))
            .collect(),
    )
}

/// The height of `roof`'s generated underside above its level's floor along the plan segment from `from` to `to`, as
/// points `(share, height)`: the share along the segment, from 0 at `from` to 1 at `to`, and the height there, at
/// every point where the underside changes plane, the segment's ends included; linear between them, the higher
/// underside where it steps between two sides of different depths (within the thinner one's slab). What walls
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
            // Where the underside steps, two sides of different depths meeting, the higher: a wall closing a gable
            // runs on into the thinner side's slab rather than leaving a gap under it.
            generated
                .underside
                .iter()
                .filter(|face| {
                    face.height_on(point).is_some()
                        || Polygon::new(face.shape.outline.clone()).contains(point)
                })
                .map(|face| face.plane.at(point))
                .reduce(f64::max)
                .map(|height| DVec2::new(t, height))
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
pub const STEEPEST: Angle = Angle::radians(75.0 * std::f64::consts::PI / 180.0);

/// The gentlest pitch a sloped side may have but none (a flat roof): below, its plane runs over a hundred metres per
/// metre of height, and the wavefront's points as fast, their rounding past what the closure holds to the micrometre.
/// A flat roof drains on less, and is drawn flat.
const SHALLOWEST: Angle = Angle::radians(0.5 * std::f64::consts::PI / 180.0);

/// Closer than this, metres (or metres of height), two planes are one.
const SAME: f64 = 1e-9;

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
    /// The edge of the counter-clockwise outline whose line swept it, itself even for sides in line, and the segment
    /// of that edge's side it lies over, from the eaves up (lot 11g): what the front end shows as the segment chosen.
    segment: (usize, usize),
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

    /// Adds its triangles to `mesh`, lifted by `lift`, metres, facing up, or down for an underside's.
    fn add_to(&self, mesh: &mut Mesh, lift: f64, up: bool) {
        let triangles = triangles(&self.shape);
        let placed: Vec<DVec3> = triangles
            .points
            .iter()
            .map(|&p| p.extend(self.plane.at(p) + lift))
            .collect();
        if up {
            mesh.add_placed(&placed, &triangles.indices, self.plane.normal());
        } else {
            mesh.add_placed(&placed, &reversed(&triangles.indices), -self.plane.normal());
        }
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
    /// The top's edges inside the eaves where it does not run on, each with its face's underside: only where a band's
    /// line stays put over a side's first, the faces either side of it at different heights (a hole, a vertical side).
    ends: Vec<End>,
    /// The vertical sides of the roof's own.
    slabs: Vec<Slab>,
    /// Where another roof cut it ([`joined`]): the edges of the region it keeps that lie inside its eaves, each with
    /// the region on its left, as the eaves run.
    cuts: Vec<(DVec2, DVec2)>,
    /// The region in plan another roof took ([`joined`]): the windows on its slopes there are not drawn.
    dropped: Vec<Shape>,
}

/// An edge of a face of the top inside the eaves where no face runs on from it: its end, from its underside up.
#[derive(Debug, Clone, Copy, PartialEq)]
struct End {
    /// The side it belongs to, its edge's index in the counter-clockwise outline.
    side: usize,
    /// Its corners, heights above the level's floor: along the edge at the bottom, back at the top.
    points: [DVec3; 4],
    /// Out of the face.
    out: DVec3,
}

/// Whether `shape` is no region at all: thinner than [`ON`] across, its area less than that times its perimeter (a
/// strip's is half its width times its perimeter). The overlay rounds its points to a grid finer than [`ON`]: two
/// regions sharing a line part along it by such strips.
fn thin(shape: &Shape) -> bool {
    let perimeter: f64 = shape
        .contours()
        .map(|contour| {
            (0..contour.len())
                .map(|i| contour[i].distance(contour[(i + 1) % contour.len()]))
                .sum::<f64>()
        })
        .sum();
    shape.area().abs() < ON * perimeter
}

/// `shape` without the corners lying within [`ON`] of the line through their neighbours (or whose neighbours are one
/// point): the spikes of no width the overlay's rounding leaves where a cut runs along an edge, and points along
/// straight edges. `None` if its outline goes, or what is left is [`thin`].
fn tidied(shape: Shape) -> Option<Shape> {
    fn contour(mut points: Vec<DVec2>) -> Option<Vec<DVec2>> {
        let mut i = 0;
        while points.len() >= 3 && i < points.len() {
            let n = points.len();
            let (before, after) = (points[(i + n - 1) % n], points[(i + 1) % n]);
            let across = after - before;
            let off = if across.length() < ON {
                0.0
            } else {
                across.perp_dot(points[i] - before).abs() / across.length()
            };
            if off < ON {
                points.remove(i);
                i = i.saturating_sub(1);
            } else {
                i += 1;
            }
        }
        (points.len() >= 3).then_some(points)
    }
    let tidy = Shape {
        outline: contour(shape.outline)?,
        holes: shape.holes.into_iter().filter_map(contour).collect(),
    };
    (!thin(&tidy)).then_some(tidy)
}

/// How far, metres, the region a roof drops under another ([`cut_by`]) is widened: its pieces, of pairs of faces, each
/// rounded by the overlay, then overlap, and where they reach the eaves they reach past them, leaving no strip of the
/// rounding's width; well above what the solid closes to ([`ON`]), so that the corners the widening bevels are edges of
/// their own, and far below what a roof shows.
pub(super) const WIDENING: f64 = 10.0 * ON;

/// A roof another is joined to ([`joined`]): its solid, its level's elevation, metres above the ground, and whether the
/// roof joined yields to it where their faces lie in one plane (within [`SAME`]), one of the two then drawing that part
/// alone.
type Cover<'a> = (&'a Generated, f64, bool);

/// How many times at most [`settled`] lays a face's pieces again: once parts what tidying left running back along
/// itself; the rest only guards against a rounding that would not settle.
const SETTLINGS: usize = 3;

/// `own`, a roof of a level at `elevation` metres above the ground, joined to `covers`, other roofs each with its
/// level's elevation (journal/D-008, R-new-roofsmeeting), as [`cut_by`] makes it; itself if that would leave its solid
/// open where it was not, the two roofs then crossing as LH3D leaves them.
fn joined(own: Generated, elevation: f64, covers: &[Cover<'_>]) -> Generated {
    let cut = cut_by(&own, elevation, covers);
    if cut == own {
        return cut;
    }
    // Open only where the roof was: its windows' holes, which their linings close, drawn apart.
    let was = own.mesh(0.0).open_edges(ON);
    let holds = cut.mesh(0.0).open_edges(ON).iter().all(|edge| {
        was.iter()
            .any(|other| edge[0].distance(other[0]) < ON && edge[1].distance(other[1]) < ON)
    });
    if holds { cut } else { own }
}

/// `own` cut by `covers`: of each it crosses (somewhere one's top passes between the other's underside and top), it
/// drops the region in plan where its top lies under the other's ([`Generated::dropped`]), its top's and underside's
/// faces cut there, an edge along the cut closing it ([`Generated::cuts`]); its ends of a hole or a vertical side cut
/// there too, its slabs following the underside they rise to.
fn cut_by(own: &Generated, elevation: f64, covers: &[Cover<'_>]) -> Generated {
    let mut own = own.clone();
    let reach = bounds(&own.eaves);
    let mut dropped: Vec<Shape> = Vec::new();
    for &(other, other_elevation, yields) in covers {
        if !meet(reach, bounds(&other.eaves)) {
            continue;
        }
        // The other's heights in this roof's frame.
        let shift = other_elevation - elevation;
        let under = own.under(other, shift, yields);
        if under.is_empty() {
            continue;
        }
        if passes_through(&under, other, shift)
            || passes_through(&other.under(&own, -shift, !yields), &own, -shift)
        {
            dropped.extend(under.into_iter().map(|(shape, _)| shape));
        }
    }
    if dropped.is_empty() {
        return own;
    }
    let dropped = settled(widened(&shapes_less(&dropped, &[]), WIDENING));
    let boxes: Vec<[DVec2; 2]> = dropped.iter().map(|shape| bounds(&shape.outline)).collect();
    let eaves = Shape {
        outline: own.eaves.clone(),
        holes: Vec::new(),
    };
    // The region it keeps: each face cut by it, not by the region dropped, so that where that region reaches the eaves
    // no strip of the rounding's width is left along them.
    let kept = settled(shapes_less(&[eaves], &dropped));
    let cut = |faces: &[Face]| -> Vec<Face> {
        faces
            .iter()
            .flat_map(|face| {
                // A face the region does not reach is left as it is, its points not rounded again.
                let near = bounds(&face.shape.outline);
                if !boxes.iter().any(|&other| meet(near, other)) {
                    return vec![face.clone()];
                }
                settled(shapes_within(std::slice::from_ref(&face.shape), &kept))
                    .into_iter()
                    .map(|shape| Face {
                        shape,
                        ..face.clone()
                    })
                    .collect()
            })
            .collect()
    };
    own.top = cut(&own.top);
    own.underside = cut(&own.underside);
    own.ends = own
        .ends
        .iter()
        .flat_map(|end| clipped(end, &dropped))
        .collect();
    let m = own.eaves.len();
    let on_eaves = |p: DVec2, q: DVec2| {
        (0..m).any(|e| {
            let (a, b) = (own.eaves[e], own.eaves[(e + 1) % m]);
            segment_distance(p, a, b) < ON && segment_distance(q, a, b) < ON
        })
    };
    let mut cuts = Vec::new();
    for region in &kept {
        for contour in region.contours() {
            let n = contour.len();
            for i in 0..n {
                let (p, q) = (contour[i], contour[(i + 1) % n]);
                if p.distance(q) >= SAME && !on_eaves(p, q) {
                    cuts.push((p, q));
                }
            }
        }
    }
    own.cuts = cuts;
    own.dropped = dropped;
    own
}

/// Adds to `mesh` the edge whose corners are `corners`, counter-clockwise seen from `out`: a triangle where two
/// corners are one (within [`ON`]: the top meets the underside there), nothing where fewer than three are left.
fn add_edge(mesh: &mut Mesh, corners: [DVec3; 4], out: DVec3) {
    let mut kept: Vec<DVec3> = Vec::with_capacity(4);
    for corner in corners {
        if kept.last().is_none_or(|last| last.distance(corner) >= ON) {
            kept.push(corner);
        }
    }
    if kept.len() > 1 && kept[0].distance(kept[kept.len() - 1]) < ON {
        kept.pop();
    }
    match kept.len() {
        4 => mesh.add_placed(&kept, &[0, 1, 2, 0, 2, 3], out),
        3 => mesh.add_placed(&kept, &[0, 1, 2], out),
        _ => {}
    }
}

/// Whether two boxes, each its lower and upper corners, overlap, or touch within [`ON`].
fn meet(one: [DVec2; 2], other: [DVec2; 2]) -> bool {
    one[0].x <= other[1].x + ON
        && other[0].x <= one[1].x + ON
        && one[0].y <= other[1].y + ON
        && other[0].y <= one[1].y + ON
}

/// Whether `point` lies inside one of `shapes`, not in its holes.
fn inside(shapes: &[Shape], point: DVec2) -> bool {
    shapes.iter().any(|shape| {
        Polygon::new(shape.outline.clone()).contains(point)
            && !shape
                .holes
                .iter()
                .any(|hole| Polygon::new(hole.clone()).contains(point))
    })
}

/// The stretches of `end` outside `dropped`, each with its heights along it as `end`'s.
fn clipped(end: &End, dropped: &[Shape]) -> Vec<End> {
    let (p, q) = (end.points[0].truncate(), end.points[1].truncate());
    let along = q - p;
    if along.length() < SAME {
        return Vec::new();
    }
    let mut at: Vec<f64> = dropped
        .iter()
        .flat_map(Shape::contours)
        .flat_map(|contour| {
            (0..contour.len()).filter_map(move |i| {
                crossing((p, q), (contour[i], contour[(i + 1) % contour.len()]))
            })
        })
        .map(|point| (point - p).dot(along) / along.length_squared())
        .chain([0.0, 1.0])
        .collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|x, y| (*x - *y).abs() * along.length() < SAME);
    let [bottom_p, bottom_q, top_q, top_p] = end.points;
    at.windows(2)
        .filter(|stretch| !inside(dropped, p + along * f64::midpoint(stretch[0], stretch[1])))
        .map(|stretch| End {
            points: [
                bottom_p.lerp(bottom_q, stretch[0]),
                bottom_p.lerp(bottom_q, stretch[1]),
                top_p.lerp(top_q, stretch[1]),
                top_p.lerp(top_q, stretch[0]),
            ],
            ..*end
        })
        .collect()
}

/// `shapes` tidied ([`tidied`]), then laid again by the overlay until that changes nothing ([`SETTLINGS`] times at
/// most): a spike tidied away may leave a contour running out and back along one line, a bridge of no width, which the
/// overlay parts.
fn settled(shapes: Vec<Shape>) -> Vec<Shape> {
    let mut shapes: Vec<Shape> = shapes.into_iter().filter_map(tidied).collect();
    for _ in 0..SETTLINGS {
        let again: Vec<Shape> = shapes_less(&shapes, &[])
            .into_iter()
            .filter_map(tidied)
            .collect();
        if again == shapes {
            break;
        }
        shapes = again;
    }
    shapes
}

/// The region of `within` where `upper`, raised by `shift` metres, lies above `lower`, as a convex polygon; `None`
/// where it lies nowhere above.
fn above(lower: Plane, upper: Plane, shift: f64, within: [DVec2; 2]) -> Option<Shape> {
    let [low, high] = within;
    let rise = |p: DVec2| upper.at(p) + shift - lower.at(p);
    let corners = [
        low,
        DVec2::new(high.x, low.y),
        high,
        DVec2::new(low.x, high.y),
    ];
    // The rectangle clipped by the line where they meet, the two planes' difference being linear.
    let mut clipped = Vec::new();
    for i in 0..4 {
        let (p, q) = (corners[i], corners[(i + 1) % 4]);
        let (rp, rq) = (rise(p), rise(q));
        // Two planes within [`SAME`] of each other are one: neither lies above.
        if rp > SAME {
            clipped.push(p);
        }
        if (rp > SAME) != (rq > SAME) {
            clipped.push(p + (q - p) * ((rp - SAME) / (rp - rq)));
        }
    }
    let half = Shape {
        outline: clipped,
        holes: Vec::new(),
    };
    (half.outline.len() >= 3 && !thin(&half)).then_some(half)
}

/// Whether, among `under` (where a roof's top lies under `other`'s, [`Generated::under`]), that top lies anywhere
/// above `other`'s underside, raised by `shift` metres: between the other's underside and top.
fn passes_through(under: &[(Shape, Plane)], other: &Generated, shift: f64) -> bool {
    under.iter().any(|(piece, plane)| {
        let [low, high] = bounds(&piece.outline);
        other.underside.iter().any(|beneath| {
            above(beneath.plane, *plane, -shift, [low, high]).is_some_and(|half| {
                let both = shapes_within(std::slice::from_ref(piece), &[whole(beneath)]);
                shapes_within(&both, &[half])
                    .iter()
                    .any(|shape| !thin(shape))
            })
        })
    })
}

/// `face`'s region, its holes (its windows') filled.
fn whole(face: &Face) -> Shape {
    Shape {
        outline: face.shape.outline.clone(),
        holes: Vec::new(),
    }
}

/// The lower and upper corners of the box around `points`.
fn bounds<'a>(points: impl IntoIterator<Item = &'a DVec2>) -> [DVec2; 2] {
    points.into_iter().fold(
        [DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)],
        |[low, high], &p| [low.min(p), high.max(p)],
    )
}

impl Generated {
    /// Where its top lies under `other`'s, raised by `shift` metres, and if it `yields`, where the two lie in one
    /// plane: pieces of its faces, each with its face's plane. The faces are taken whole, their holes filled: a
    /// window's, which goes with the slope around it.
    fn under(&self, other: &Self, shift: f64, yields: bool) -> Vec<(Shape, Plane)> {
        let mut pieces = Vec::new();
        for face in &self.top {
            let [low, high] = bounds(&face.shape.outline);
            for over in &other.top {
                let [other_low, other_high] = bounds(&over.shape.outline);
                let within = [low.max(other_low), high.min(other_high)];
                if within[0].x >= within[1].x || within[0].y >= within[1].y {
                    continue;
                }
                // In one plane, the two would draw the same surface, flickering: the one that yields takes the other
                // as higher where it lies within [`SAME`] of it, the other as higher only past that, so that between
                // them one draws it.
                let margin = if yields { 2.0 * SAME } else { 0.0 };
                let Some(half) = above(face.plane, over.plane, shift + margin, within) else {
                    continue;
                };
                let both = shapes_within(&[whole(face)], &[whole(over)]);
                let part = shapes_within(&both, &[half]);
                pieces.extend(
                    part.into_iter()
                        .filter(|shape| !thin(shape))
                        .map(|shape| (shape, face.plane)),
                );
            }
        }
        pieces
    }

    /// The side, its index among the roof's sides, and the segment `face` lies over; `None` for a flat roof's, level,
    /// which is every side's.
    fn segment_of(&self, face: &Face) -> Option<(usize, usize)> {
        (face.plane.slope != DVec2::ZERO).then(|| (self.sides[face.segment.0], face.segment.1))
    }

    /// Its solid, lifted by `lift`, metres: the top facing up, the underside down, an edge round the eaves facing
    /// out, as one closed mesh.
    fn mesh(&self, lift: f64) -> Mesh {
        let mut mesh = Mesh::default();
        for (_, _, piece) in self.sheet(lift) {
            mesh.append(&piece);
        }
        mesh
    }

    /// Everything it draws, in pieces: each side's top, underside and edge (the side's index among the roof's sides),
    /// its vertical sides' slabs among them, those with no triangles left out.
    fn pieces(&self, lift: f64) -> Vec<(usize, SheetFace, Mesh)> {
        let mut pieces = self.sheet(lift);
        for (side, face, mesh) in self.slab_pieces(lift) {
            match pieces.iter_mut().find(|(s, f, _)| (*s, *f) == (side, face)) {
                Some((_, _, piece)) => piece.append(&mesh),
                None => pieces.push((side, face, mesh)),
            }
        }
        pieces.retain(|(_, _, mesh)| !mesh.is_empty());
        pieces
    }

    /// Its solid as [`Generated::mesh`] gives it, in pieces as [`Generated::pieces`]', the slabs left out.
    fn sheet(&self, lift: f64) -> Vec<(usize, SheetFace, Mesh)> {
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
                face.add_to(piece(&mut pieces, self.sides[face.side], face_of), lift, up);
            }
        }
        let n = self.eaves.len();
        // Round the eaves, each edge its side's, then along the cuts another roof made, each stretch the side of the
        // face it ends.
        let edges = (0..n)
            .map(|k| (self.eaves[k], self.eaves[(k + 1) % n], Some(self.sides[k])))
            .chain(self.cuts.iter().map(|&(p, q)| (p, q, None)));
        for (start, end, side) in edges {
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
                // The face over this stretch, the one along its middle: at its ends, two faces of different depths
                // may meet.
                let middle = p.midpoint(q);
                let over = |faces: &[Face]| {
                    faces
                        .iter()
                        .find(|face| face.height_on(middle).is_some())
                        .map(|face| (face.plane.at(p), face.plane.at(q), face.side))
                };
                let (Some((p_top, q_top, carrier)), Some((p_under, q_under, _))) =
                    (over(&self.top), over(&self.underside))
                else {
                    continue;
                };
                let side = side.unwrap_or(self.sides[carrier]);
                // Counter-clockwise seen from outside: along the eaves at the bottom, back along them at the top.
                add_edge(
                    piece(&mut pieces, side, SheetFace::Edge),
                    [
                        p.extend(p_under + lift),
                        q.extend(q_under + lift),
                        q.extend(q_top + lift),
                        p.extend(p_top + lift),
                    ],
                    out,
                );
            }
        }
        self.steps(lift, &mut |side, mesh| {
            piece(&mut pieces, self.sides[side], SheetFace::Edge).append(&mesh);
        });
        for end in &self.ends {
            let points = end.points.map(|p| p + DVec3::Z * lift);
            piece(&mut pieces, self.sides[end.side], SheetFace::Edge).add_placed(
                &points,
                &[0, 1, 2, 0, 2, 3],
                end.out,
            );
        }
        pieces.retain(|(_, _, mesh)| !mesh.is_empty());
        pieces
    }

    /// Where the top does not run on inside the eaves ([`End`]): along each top face's edge lying on one of the `still`
    /// lines (each its inward normal and `normal · x` along it), the stretches where no other face goes on at its
    /// heights. Taken before the windows cut their holes, the top and underside then one face for one.
    fn ends(&self, still: &[(DVec2, f64)]) -> Vec<End> {
        let on_still = |p: DVec2, q: DVec2| {
            still.iter().any(|&(normal, offset)| {
                (normal.dot(p) - offset).abs() < ON && (normal.dot(q) - offset).abs() < ON
            })
        };
        let on_eaves = |p: DVec2, q: DVec2| {
            let m = self.eaves.len();
            (0..m).any(|e| {
                let (a, b) = (self.eaves[e], self.eaves[(e + 1) % m]);
                segment_distance(p, a, b) < ON && segment_distance(q, a, b) < ON
            })
        };
        let mut ends = Vec::new();
        for (a, face) in self.top.iter().enumerate() {
            for contour in face.shape.contours() {
                let m = contour.len();
                for i in 0..m {
                    let (start, end) = (contour[i], contour[(i + 1) % m]);
                    let along = end - start;
                    if along.length() < SAME {
                        continue;
                    }
                    // Parted where any face's corner, or the eaves', lies on it.
                    let mut at: Vec<f64> = self
                        .top
                        .iter()
                        .flat_map(|other| other.shape.contours().flatten())
                        .chain(&self.eaves)
                        .filter(|&&p| segment_distance(p, start, end) < ON)
                        .map(|&p| (p - start).dot(along) / along.length_squared())
                        .filter(|t| *t > 0.0 && *t < 1.0)
                        .chain([0.0, 1.0])
                        .collect();
                    at.sort_by(f64::total_cmp);
                    at.dedup_by(|x, y| (*x - *y).abs() * along.length() < SAME);
                    let out = DVec3::new(along.y, -along.x, 0.0).normalize();
                    for stretch in at.windows(2) {
                        let (p, q) = (start + along * stretch[0], start + along * stretch[1]);
                        if on_eaves(p, q) || !on_still(p, q) {
                            continue;
                        }
                        let middle = p.midpoint(q);
                        let runs_on = self.top.iter().enumerate().any(|(b, other)| {
                            b != a
                                && [p, q].iter().all(|&point| {
                                    (other.plane.at(point) - face.plane.at(point)).abs() < ON
                                })
                                && other.shape.contours().any(|contour| {
                                    (0..contour.len()).any(|i| {
                                        let (from, to) =
                                            (contour[i], contour[(i + 1) % contour.len()]);
                                        [p, middle, q]
                                            .iter()
                                            .all(|&point| segment_distance(point, from, to) < ON)
                                    })
                                })
                        });
                        if runs_on {
                            continue;
                        }
                        let under = self.underside[a].plane;
                        ends.push(End {
                            side: face.side,
                            points: [
                                p.extend(under.at(p)),
                                q.extend(under.at(q)),
                                q.extend(face.plane.at(q)),
                                p.extend(face.plane.at(p)),
                            ],
                            out,
                        });
                    }
                }
            }
        }
        ends
    }

    /// The slabs of its vertical sides, lifted by `lift`, each in its side's materials: its face out the top's, its
    /// face in the underside's, the rest its edge's. Along each stretch of its line that an underside face's edge holds,
    /// from its foot up to that face, where the face lies above the foot; its face in carried square to the line by its
    /// thickness, up to the same face's plane there.
    fn slab_pieces(&self, lift: f64) -> Vec<(usize, SheetFace, Mesh)> {
        let mut pieces = Vec::new();
        for slab in &self.slabs {
            let [outer, inner, edge] = self.slab_meshes(slab, lift);
            let side = self.sides[slab.edge];
            pieces.push((side, SheetFace::Top, outer));
            pieces.push((side, SheetFace::Under, inner));
            pieces.push((side, SheetFace::Edge, edge));
        }
        pieces
    }

    /// `slab`'s faces, lifted by `lift`: out, in, and its edges.
    fn slab_meshes(&self, slab: &Slab, lift: f64) -> [Mesh; 3] {
        let on = |p: DVec2| (slab.normal.dot(p) - slab.offset).abs() < ON;
        let inwards = slab.normal * slab.thickness;
        let (mut outer, mut inner, mut edge) = (Mesh::default(), Mesh::default(), Mesh::default());
        for face in &self.underside {
            for contour in face.shape.contours() {
                let m = contour.len();
                for i in 0..m {
                    let (from, to) = (contour[i], contour[(i + 1) % m]);
                    if !(on(from) && on(to)) || from.distance(to) < SAME {
                        continue;
                    }
                    // Above the foot only: cut where the face comes down to it.
                    let (rise_from, rise_to) = (
                        face.plane.at(from) - slab.foot,
                        face.plane.at(to) - slab.foot,
                    );
                    if rise_from <= SAME && rise_to <= SAME {
                        continue;
                    }
                    let share = rise_from / (rise_from - rise_to);
                    let (from, to) = match (rise_from > SAME, rise_to > SAME) {
                        (true, false) => (from, from + (to - from) * share),
                        (false, true) => (from + (to - from) * share, to),
                        _ => (from, to),
                    };
                    let (from_in, to_in) = (from + inwards, to + inwards);
                    let foot = |p: DVec2| p.extend(slab.foot + lift);
                    let head = |p: DVec2| p.extend(face.plane.at(p).max(slab.foot) + lift);
                    let (out, inn) = (
                        [foot(from), foot(to), head(to), head(from)],
                        [foot(from_in), foot(to_in), head(to_in), head(from_in)],
                    );
                    let centre = (out.iter().chain(&inn).sum::<DVec3>()) / 8.0;
                    // Each quad turned to face out of the slab.
                    let quad = |mesh: &mut Mesh, points: [DVec3; 4]| {
                        let mut normal = newell_of(&points);
                        let middle = points.iter().sum::<DVec3>() / 4.0;
                        let indices = if normal.dot(middle - centre) >= 0.0 {
                            [0, 1, 2, 0, 2, 3]
                        } else {
                            normal = -normal;
                            [0, 2, 1, 0, 3, 2]
                        };
                        mesh.add_placed(&points, &indices, normal.normalize_or_zero());
                    };
                    quad(&mut outer, out);
                    quad(&mut inner, inn);
                    // Its head, its foot and its two ends, joining the face out to the face in.
                    quad(&mut edge, [out[3], out[2], inn[2], inn[3]]);
                    quad(&mut edge, [out[0], out[1], inn[1], inn[0]]);
                    quad(&mut edge, [out[0], out[3], inn[3], inn[0]]);
                    quad(&mut edge, [out[1], out[2], inn[2], inn[1]]);
                }
            }
        }
        [outer, inner, edge]
    }

    /// The underside's steps, lifted by `lift`: upright between two of its faces whose sides' depths differ, along
    /// the stretch they share, given to `add` with the side of the face whose underside lies lower, whose thickness
    /// the step shows: drawn as that side's edge.
    fn steps(&self, lift: f64, add: &mut dyn FnMut(usize, Mesh)) {
        for (a, face) in self.underside.iter().enumerate() {
            for contour in face.shape.contours() {
                let m = contour.len();
                for i in 0..m {
                    let (start, end) = (contour[i], contour[(i + 1) % m]);
                    let along = end - start;
                    if along.length() < SAME {
                        continue;
                    }
                    // Where any face's corner lies on this stretch: the step may change neighbour there.
                    let mut at: Vec<f64> = self
                        .underside
                        .iter()
                        .flat_map(|other| other.shape.contours().flatten())
                        .filter(|&&p| segment_distance(p, start, end) < ON)
                        .map(|&p| (p - start).dot(along) / along.length_squared())
                        .filter(|t| *t > 0.0 && *t < 1.0)
                        .chain([0.0, 1.0])
                        .collect();
                    at.sort_by(f64::total_cmp);
                    at.dedup_by(|x, y| (*x - *y).abs() * along.length() < SAME);
                    for stretch in at.windows(2) {
                        let (p, q) = (start + along * stretch[0], start + along * stretch[1]);
                        let middle = p.midpoint(q);
                        // Each pair of faces once, from the first: the one an edge of which holds the whole stretch
                        // (on a face of micrometres, a third may pass near its middle).
                        let Some(other) = self.underside[a + 1..].iter().find(|other| {
                            other.shape.contours().any(|contour| {
                                (0..contour.len()).any(|i| {
                                    let (from, to) = (contour[i], contour[(i + 1) % contour.len()]);
                                    [p, middle, q]
                                        .iter()
                                        .all(|&point| segment_distance(point, from, to) < ON)
                                })
                            })
                        }) else {
                            continue;
                        };
                        // Where the top ends between them (a hole, a vertical side), so does the underside.
                        if self.ends.iter().any(|end| {
                            segment_distance(
                                middle,
                                end.points[0].truncate(),
                                end.points[1].truncate(),
                            ) < ON
                        }) {
                            continue;
                        }
                        let (pa, qa, pb, qb) = (
                            face.plane.at(p),
                            face.plane.at(q),
                            other.plane.at(p),
                            other.plane.at(q),
                        );
                        // No step where their depths are one, to within what the solid closes to: a face cut by another
                        // roof has its corners rounded by the overlay (journal/D-008, R-new-roofsmeeting).
                        if (pa - pb).abs() < ON && (qa - qb).abs() < ON {
                            continue;
                        }
                        let lower = if pa + qa < pb + qb {
                            face.side
                        } else {
                            other.side
                        };
                        // Walked against the two faces' undersides along it (`face`'s walks `p` to `q` turned over,
                        // `other`'s `q` to `p`), it closes the solid and faces out of it: towards the higher one.
                        let points = [
                            p.extend(pa + lift),
                            q.extend(qa + lift),
                            q.extend(qb + lift),
                            p.extend(pb + lift),
                        ];
                        let mut mesh = Mesh::default();
                        mesh.add_placed(
                            &points,
                            &[0, 1, 2, 0, 2, 3],
                            newell_of(&points).normalize_or_zero(),
                        );
                        add(lower, mesh);
                    }
                }
            }
        }
    }
}

/// Why a roof's outline and sides give no roof: the roof then draws nothing in 3D unless it keeps LH3D's faces, and the
/// edit that would leave it so is refused, naming this (journal/D-009, R29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// Its outline is not a simple polygon, its base not a number, or it has not one side per edge.
    #[error("its outline crosses itself or has a side too few or too many")]
    Outline,
    /// A side of LH3D's other kinds, a pitch neither 0 nor from [`SHALLOWEST`] to [`STEEPEST`], an overhang below 0, a
    /// thickness not above 0, or a value not a number; or a side at 0° beside one pitched (a flat roof is every slope
    /// at 0°).
    #[error(
        "a side is of a kind not built, pitched past 75° or under 0.5° but not flat, overhanging less than nothing or without a thickness, or flat beside a pitched one"
    )]
    Side,
    /// No side is sloped: nothing makes the roof rise.
    #[error("no side slopes: a flat roof is every side sloped at 0°")]
    NoSlope,
    /// The overhangs turn an edge round (a short edge, or a notch narrower than twice them), the gables' alone
    /// included, two edges in line reach out differently, or a corner is too sharp for its eaves to stay near it.
    #[error("its overhangs turn an edge round, or reach out past a corner too sharp")]
    Overhangs,
    /// Two sides in line slope differently, or a gable lies in line with a slope: the planes part there, and a
    /// vertical face would have to join them (two roofs, a wall between).
    #[error(
        "two sides in line slope differently: give them one pitch, or make two roofs with a wall between them"
    )]
    InLine,
    /// A gable lies within about 6° of in line with a slope beside it: its rake would meet the slope's eaves far off.
    #[error(
        "a gable lies nearly in line with a sloped side: make it slope, or take the corner between them away"
    )]
    NearGable,
    /// A part of the outline lies between gables alone: its roof would rise for ever.
    #[error("a part of it lies between gables alone and would rise for ever")]
    Unbounded,
    /// The faces do not close a solid: a gable along a side the outline turns in from steps the roof; or two sides
    /// nearly in line, or parallel and meeting as the roof rises, slope differently, where no roof holds.
    #[error(
        "its faces do not close: a gable along a side the outline turns in from steps it, or two sides in line slope differently"
    )]
    Open,
    /// A segment over a side's first is of a kind not built, pitched past 75° but not upright, flat, or a gable
    /// (closed by walls standing on the floor, a gable is only a side's first: over another, a vertical side is the
    /// roof's own, a slope at 90°); or it starts no higher than the one under it; or the roof is flat (journal/D-008,
    /// R-new-bands).
    #[error(
        "a segment over a side's first is flat, a gable, pitched past 75° but not upright, or not above the one under it"
    )]
    Segment,
    /// A window placed on a slope lies on a gable or past its side's face, top or underside, or over another window
    /// (lot 9l).
    #[error("a roof window must lie within its side's slope, apart from the others")]
    Window,
}

/// How a segment of a side shapes its band of the roof, in metres.
#[derive(Debug, Clone, Copy)]
struct Band {
    /// From how high above the roof's base it rises: 0 for a side's first.
    from: f64,
    /// How much its plane rises per metre inwards; `None` for a gable, a hole or a vertical side, whose line does not
    /// move while the band lasts.
    rise: Option<f64>,
    /// How far its underside lies below its top, vertically: its thickness, square to its slope, over the slope's
    /// cosine.
    depth: f64,
    /// A vertical side's thickness: a side of the roof's own, a slab standing on its line ([`Slab`]).
    upright: Option<f64>,
}

impl Band {
    /// `None` for a kind the generator does not know (LH3D's other kinds), a pitch neither 0, nor from [`SHALLOWEST`]
    /// to [`STEEPEST`], nor upright, a thickness of zero or less (top and underside would be one sheet), or a value
    /// that is not a number.
    fn of(kind: RoofSideKind, thickness: Length, from: f64) -> Option<Self> {
        let thickness = thickness.in_metres();
        if !(thickness.is_finite() && thickness > 0.0 && from.is_finite()) {
            return None;
        }
        let still = |upright| Self {
            from,
            rise: None,
            depth: 0.0,
            upright,
        };
        match kind {
            RoofSideKind::Slope { pitch } if pitch == RoofSideKind::UPRIGHT => {
                Some(still(Some(thickness)))
            }
            RoofSideKind::Slope { pitch } => {
                let pitch = pitch.in_radians();
                (pitch == 0.0 || (SHALLOWEST.in_radians()..=STEEPEST.in_radians()).contains(&pitch))
                    .then(|| Self {
                        from,
                        rise: Some(pitch.tan()),
                        depth: thickness / pitch.cos(),
                        upright: None,
                    })
            }
            // LH3D's hole, a gable no wall closes (lot 11c), as bundles before schema 13 keep it.
            RoofSideKind::Gable
            | RoofSideKind::Hole
            | RoofSideKind::Other {
                code: RoofSideKind::LH3D_HOLE,
            } => Some(still(None)),
            RoofSideKind::Other { .. } => None,
        }
    }

    /// How far its line moves per metre of height: none while it does not.
    fn speed(&self) -> f64 {
        self.rise.map_or(0.0, |rise| 1.0 / rise)
    }
}

/// How a side of the outline shapes the roof, in metres: its first segment's band, and those over it.
#[derive(Debug, Clone)]
struct Side {
    /// How much its first plane rises per metre inwards; `None` for a gable, a hole or a vertical side.
    rise: Option<f64>,
    /// How far the roof reaches past its edge.
    overhang: f64,
    /// How far its first underside lies below its top, vertically.
    depth: f64,
    /// Its first band, from the base.
    first: Band,
    /// The bands of its segments over the first, rising.
    above: Vec<Band>,
}

impl Side {
    /// Refused as [`Refused::Side`] for a first segment out of [`Band::of`]'s range or a negative overhang; as
    /// [`Refused::Segment`] for a segment over it out of that range, a gable there (a gable stands on the floor, closed
    /// by walls), a flat one, or one starting no higher than the one under it.
    fn of(side: &RoofSide) -> Result<Self, Refused> {
        let overhang = side.overhang.in_metres();
        // A vertical side stands over another segment only: as a side's first, its slab would stand on the base where
        // the walls under the roof are, and a gable is that side.
        let first = Band::of(side.kind, side.thickness, 0.0)
            .filter(|band| overhang.is_finite() && overhang >= 0.0 && band.upright.is_none())
            .ok_or(Refused::Side)?;
        let mut from = 0.0;
        let mut above = Vec::with_capacity(side.above.len());
        for segment in &side.above {
            let under = segment.under.in_metres();
            from += under;
            let band = Band::of(segment.kind, segment.thickness, from)
                .filter(|band| {
                    // Bands start apart, so that each line finds its own by where it took over ([`Side::segment_since`]).
                    under.is_finite()
                        && under > SAME
                        && band.rise != Some(0.0)
                        && first.rise != Some(0.0)
                        && segment.kind != RoofSideKind::Gable
                })
                .ok_or(Refused::Segment)?;
            above.push(band);
        }
        Ok(Self {
            rise: first.rise,
            overhang,
            depth: first.depth,
            first,
            above,
        })
    }
}

impl Side {
    /// Its band in force at `height` metres above the roof's base: the last starting there or below.
    fn band_at(&self, height: f64) -> &Band {
        self.above
            .iter()
            .rev()
            .find(|band| band.from <= height)
            .unwrap_or(&self.first)
    }

    /// Its segment, from the eaves up, whose band starts at `since` metres above the roof's base, the time its line
    /// took over: its first at 0.
    fn segment_since(&self, since: f64) -> Option<usize> {
        std::iter::once(&self.first)
            .chain(&self.above)
            .position(|band| (band.from - since).abs() < SAME)
    }

    /// The band of its segment `segment`, from the eaves up, one of its segments.
    fn band(&self, segment: usize) -> &Band {
        segment
            .checked_sub(1)
            .map_or(&self.first, |above| &self.above[above])
    }
}

/// A vertical side of the roof's own over a band of its side ([`RoofSideKind::UPRIGHT`]): a slab standing on the line
/// that stays put while the band lasts, from the band's start up to the underside over the line, the slab's
/// thickness inwards.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slab {
    /// The side it belongs to, its edge's index in the counter-clockwise outline.
    edge: usize,
    /// The line's inward unit normal.
    normal: DVec2,
    /// `normal · x` for the line's points `x`.
    offset: f64,
    /// Its foot, metres above the level's floor.
    foot: f64,
    /// How thick it is, metres.
    thickness: f64,
    /// The segment of its side it stands over, from the eaves up.
    segment: usize,
}

/// The roof `roof`'s outline and sides give, at least one side sloped, every side's values within [`Side::of`]'s, the
/// solid closed; else why not. Over any simple outline, the weighted straight skeleton of its planes (journal/D-008,
/// [`surface`]); flat, every sloped side at 0°, one face at the base.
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
    let sides: Vec<Side> = original
        .iter()
        .map(|&j| Side::of(&roof.sides[j]))
        .collect::<Result<_, _>>()?;
    if sides.iter().all(|side| side.rise.is_none()) {
        return Err(Refused::NoSlope);
    }
    // Flat: every sloped side at 0°; a side at 0° beside one pitched is refused.
    let level = sides.iter().any(|side| side.rise == Some(0.0));
    if level
        && sides
            .iter()
            .any(|side| side.rise.is_some_and(|rise| rise > 0.0))
    {
        return Err(Refused::Side);
    }
    if !level {
        joined_sides(&points, &sides)?;
    }
    let eaves = eaves(&points, &sides).ok_or(Refused::Overhangs)?;
    let near = points[0];
    let planes = |lowered: bool| planes(&points, &sides, base, lowered);
    let tops = planes(false);
    let carriers: Vec<Option<usize>> = (0..n)
        .map(|k| {
            let plane = tops[k]?;
            (0..=k).find(|&j| tops[j].is_some_and(|other| other.is(plane, near)))
        })
        .collect();
    let sheet = if level {
        if sides.iter().any(|side| !side.above.is_empty()) {
            return Err(Refused::Segment);
        }
        Sheet {
            top: flat(&eaves, &tops, &carriers),
            underside: flat(&eaves, &planes(true), &carriers),
            slabs: Vec::new(),
            still: Vec::new(),
        }
    } else {
        let unders = planes(true);
        sloped_sheet(
            &points,
            &sides,
            &eaves,
            base,
            &FirstBands {
                tops: &tops,
                unders: &unders,
                carriers: &carriers,
            },
        )?
    };
    let mut generated = Generated {
        top: sheet.top,
        underside: sheet.underside,
        eaves,
        sides: original,
        carriers,
        ends: Vec::new(),
        slabs: sheet.slabs,
        cuts: Vec::new(),
        dropped: Vec::new(),
    };
    generated.ends = generated.ends(&sheet.still);
    if generated.mesh(0.0).is_closed(ON) {
        // The windows placed on its slopes cut their holes (lot 9l).
        generated.cut(roof)
    } else {
        Err(Refused::Open)
    }
}

/// The planes of the sides' first bands, by edge of the counter-clockwise outline ([`planes`]): their tops', their
/// undersides', and the edge whose plane each top's is ([`Generated::carriers`]).
#[derive(Debug, Clone, Copy)]
struct FirstBands<'a> {
    tops: &'a [Option<Plane>],
    unders: &'a [Option<Plane>],
    carriers: &'a [Option<usize>],
}

/// A sloped roof's faces, before its edges are drawn: its top's and its underside's, one for one, its vertical sides'
/// slabs, and the lines that stay put over a side's first band (a hole, a vertical side), each its inward normal and
/// `normal · x` along it: where the top may end inside the eaves ([`End`]), nowhere else (a roof that would step there
/// refused as before).
#[derive(Debug)]
struct Sheet {
    top: Vec<Face>,
    underside: Vec<Face>,
    slabs: Vec<Slab>,
    still: Vec<(DVec2, f64)>,
}

/// The faces of the sloped roof over the counter-clockwise `points` and their `sides`, out to `eaves`, standing at
/// `base`: each band's region of the skeleton ([`surface`]) under its plane, the first bands' planes `first` gives
/// (tops, undersides and their carriers, [`planes`]), those over them through where their lines took over. The
/// underside is the top's faces, each under its band's plane lowered by its depth: never above the top, and stepped
/// where two bands of different depths meet ([`Generated::pieces`]).
fn sloped_sheet(
    points: &[DVec2],
    sides: &[Side],
    eaves: &[DVec2],
    base: f64,
    first: &FirstBands<'_>,
) -> Result<Sheet, Refused> {
    let FirstBands {
        tops,
        unders,
        carriers,
    } = *first;
    let n = points.len();
    let mut sheet = Sheet {
        top: Vec::new(),
        underside: Vec::new(),
        slabs: Vec::new(),
        still: Vec::new(),
    };
    let (shapes, lines) = surface(points, sides, eaves)?;
    for (line, shape) in shapes {
        let swept = lines[line];
        let k = swept.edge;
        let (plane, under, side, segment) = if line < n {
            let (Some(plane), Some(under), Some(side)) = (tops[k], unders[k], carriers[k]) else {
                continue;
            };
            (plane, under, side, 0)
        } else {
            // A band over a side's first: its plane through where its line took over, rising as it moves.
            let Some(segment) = sides[k].segment_since(swept.since) else {
                continue;
            };
            let band = sides[k].band(segment);
            let Some(rise) = band.rise else {
                continue;
            };
            let plane = Plane {
                origin: base - rise * swept.offset,
                slope: swept.normal * rise,
            };
            let under = Plane {
                origin: plane.origin - band.depth,
                ..plane
            };
            (plane, under, k, segment)
        };
        let segment = (k, segment);
        sheet.underside.push(Face {
            shape: shape.clone(),
            plane: under,
            side,
            segment,
        });
        sheet.top.push(Face {
            shape,
            plane,
            side,
            segment,
        });
    }
    for swept in &lines {
        let side = &sides[swept.edge];
        let Some(segment) = side.segment_since(swept.since) else {
            continue;
        };
        let band = side.band(segment);
        if swept.since > 0.0 && band.rise.is_none() {
            sheet.still.push((swept.normal, swept.offset));
        }
        // The vertical sides of the roof's own, on the lines that stay put while their band lasts.
        if let Some(thickness) = band.upright {
            sheet.slabs.push(Slab {
                edge: swept.edge,
                normal: swept.normal,
                offset: swept.offset,
                foot: base + band.from,
                thickness,
                segment,
            });
        }
    }
    Ok(sheet)
}

/// Each sloped edge's plane of the counter-clockwise `points`, rising inwards from it at `base`; the underside's,
/// `lowered`, by the side's depth; `None` for a gable.
fn planes(points: &[DVec2], sides: &[Side], base: f64, lowered: bool) -> Vec<Option<Plane>> {
    let n = points.len();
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
}

/// Under this sine of the angle between them, two sides running the same way are in line: the vertex between two of
/// different pitches would run off along them at their speeds' difference over it, a million times the faster's and
/// more, the slower keeping a sliver under a micrometre per metre, below what the closure holds.
const IN_LINE: f64 = 1e-6;

/// Whether the counter-clockwise `points` and their `sides` join where they meet (journal/D-008): refused, two sides in
/// line ([`IN_LINE`]) of different pitches, or a gable beside a slope in line, where the planes part and a vertical
/// face would have to join them ([`Refused::InLine`]); and a gable within about 6° of in line with a slope (the sine
/// under the inverse of [`SHARPEST`]), whose rake would meet the slope's eaves far off ([`Refused::NearGable`]).
/// Refusals for now, the user's choice (2026-12-15), to be reworked rather than an algorithm covering them silently.
fn joined_sides(points: &[DVec2], sides: &[Side]) -> Result<(), Refused> {
    let n = points.len();
    let direction = |k: usize| (points[(k + 1) % n] - points[k]).normalize();
    for k in 0..n {
        let j = (k + 1) % n;
        let (along, sine) = (
            direction(k).dot(direction(j)) > 0.0,
            direction(k).perp_dot(direction(j)).abs(),
        );
        if !along {
            continue;
        }
        // Band by band (journal/D-008, R-new-bands): at each height a band of either side starts, the two bands in
        // force then.
        for from in std::iter::once(&sides[k].first)
            .chain(&sides[k].above)
            .chain(std::iter::once(&sides[j].first).chain(&sides[j].above))
            .map(|band| band.from)
        {
            let (one, other) = (sides[k].band_at(from), sides[j].band_at(from));
            if sine <= IN_LINE && one.speed().to_bits() != other.speed().to_bits() {
                return Err(Refused::InLine);
            }
            if one.rise.is_some() != other.rise.is_some() && SHARPEST * sine < 1.0 {
                return Err(Refused::NearGable);
            }
        }
    }
    Ok(())
}

/// Where the wavefront over the counter-clockwise `points` starts ([`surface`]): each sloped side's edge, where its
/// plane crosses the base, and each gable's eaves, its overhang out of its edge, which the slopes then run on over.
/// `None` as [`pushed`] says.
fn start(points: &[DVec2], sides: &[Side]) -> Option<Vec<DVec2>> {
    let out: Vec<f64> = sides
        .iter()
        .map(|side| {
            if side.rise.is_some() {
                0.0
            } else {
                side.overhang
            }
        })
        .collect();
    pushed(points, &out)
}

/// The regions of a roof's top, each with the index of the line that swept it among the lines the wavefront moved
/// ([`Swept`]), and those lines.
type Regions = (Vec<(usize, Shape)>, Vec<Swept>);

/// The regions of a sloped roof's top over the counter-clockwise `points`, its `eaves` pushed out by the sides'
/// overhangs, each with the edge whose plane it lies in: the weighted straight skeleton from the outline (and the
/// gables' eaves, [`start`]), inwards over the outline, outwards (every edge moving on together past its eaves) over the
/// overhangs, cut by the eaves. The outward pass keeps the planes meeting where they are one, the lower at a hip, the
/// higher at a valley, and an edge its neighbours close over before the eaves gone under them.
fn surface(points: &[DVec2], sides: &[Side], eaves: &[DVec2]) -> Result<Regions, Refused> {
    let n = points.len();
    let start = start(points, sides).ok_or(Refused::Overhangs)?;
    let speeds: Vec<f64> = sides.iter().map(|side| side.first.speed()).collect();
    let failed = |failed| match failed {
        Failed::Unbounded => Refused::Unbounded,
        Failed::Degenerate => Refused::Open,
    };
    // Each segment over a side's first moves its line at its own speed from its height on (journal/D-008,
    // R-new-bands).
    let changes: Vec<Change> = sides
        .iter()
        .enumerate()
        .flat_map(|(edge, side)| {
            side.above.iter().map(move |band| Change {
                time: band.from,
                edge,
                speed: band.speed(),
            })
        })
        .collect();
    let Banded {
        faces: regions,
        lines,
    } = banded(&start, &speeds, &changes, None).map_err(failed)?;
    let line_speeds: Vec<f64> = lines.iter().map(|line| line.speed).collect();
    // Outwards: the polygon walked the other way round, its edge `j` edge `n - 2 - j` of the polygon, every edge
    // moving on until each is past its eaves.
    let back = |j: usize| (2 * n - 2 - j) % n;
    let reversed: Vec<DVec2> = start.iter().rev().copied().collect();
    let outwards: Vec<f64> = (0..n).map(|j| speeds[back(j)]).collect();
    // Every edge moving on past its eaves. Where the faces then fall short of the eaves, an edge its neighbours
    // closed over before its eaves left them an overhang they reach only below the eaves: its overhangs turn it round.
    let past = (0..n)
        .filter(|&k| speeds[k] > 0.0)
        .map(|k| sides[k].overhang / speeds[k])
        .fold(0.0, f64::max);
    let outer = skeleton(&reversed, &outwards, Some(2.0 * past + SAME)).map_err(failed)?;
    let mut all = regions;
    for (j, faces) in outer.into_iter().enumerate() {
        all[back(j)].extend(faces);
    }
    Ok((
        cut(all, &line_speeds, eaves)?.ok_or(Refused::Overhangs)?,
        lines,
    ))
}

/// Each edge's `regions` joined and cut by the counter-clockwise `eaves`, its edge's index with each (none for an edge
/// that does not move, `speeds` saying which); `None` when they do not tile the eaves once.
///
/// # Errors
///
/// [`Refused::Open`] for a region round another's, which no skeleton makes.
fn cut(
    regions: Vec<Vec<Vec<DVec2>>>,
    speeds: &[f64],
    eaves: &[DVec2],
) -> Result<Option<Vec<(usize, Shape)>>, Refused> {
    // The points the booleans would find a few nanometres off: the skeleton's, the eaves', and where the faces'
    // edges cross the eaves.
    let mut exact: Vec<DVec2> = eaves.to_vec();
    exact.extend(regions.iter().flatten().flatten());
    let crossings: Vec<DVec2> = regions
        .iter()
        .flatten()
        .flat_map(|region| {
            (0..region.len()).flat_map(move |i| {
                let (a, b) = (region[i], region[(i + 1) % region.len()]);
                (0..eaves.len())
                    .filter_map(move |e| crossing((a, b), (eaves[e], eaves[(e + 1) % eaves.len()])))
            })
        })
        .collect();
    exact.extend(crossings);
    // One point each: the passes and the booleans reach a point a hair apart, and two faces snapped to two of its
    // copies would not meet.
    let mut one: Vec<DVec2> = Vec::with_capacity(exact.len());
    for point in exact {
        if one.iter().all(|kept| kept.distance(point) >= ON) {
            one.push(point);
        }
    }
    let exact = one;
    let mut faces = Vec::new();
    for (k, regions) in regions.into_iter().enumerate() {
        if speeds[k] == 0.0 {
            continue;
        }
        // Joined first (an intersection keeps its subject's pieces apart), then kept within the eaves.
        let mut joined = Vec::new();
        for shape in onto(union(&regions), &exact) {
            // A side's face round another's: none the skeleton makes.
            if !shape.holes.is_empty() {
                return Err(Refused::Open);
            }
            joined.push(shape.outline);
        }
        let shapes = onto(intersection(&joined, &[eaves.to_vec()]), &exact);
        faces.extend(
            shapes
                .into_iter()
                .filter(|shape| shape.area() > NO_AREA)
                .map(|shape| (k, shape)),
        );
    }
    // The faces tile the eaves once.
    let covered: f64 = faces.iter().map(|(_, shape)| shape.area()).sum();
    let area = signed_area(eaves);
    Ok(((covered - area).abs() <= ON * area.max(1.0)).then_some(faces))
}

/// How far, metres, a point the booleans give may lie from the exact one it stands for: their grid, a few
/// nanometres, divided by the sine of the angle two edges cross at, a face's edge grazing the eaves.
const GRAZING: f64 = 1e-5;

/// `shapes` the booleans gave, each point put back on the nearest of `exact` within [`GRAZING`].
fn onto(mut shapes: Vec<Shape>, exact: &[DVec2]) -> Vec<Shape> {
    for point in shapes.iter_mut().flat_map(|shape| {
        shape
            .outline
            .iter_mut()
            .chain(shape.holes.iter_mut().flatten())
    }) {
        if let Some(&nearest) = exact
            .iter()
            .filter(|exact| exact.distance(*point) < GRAZING)
            .min_by(|a, b| a.distance(*point).total_cmp(&b.distance(*point)))
        {
            *point = nearest;
        }
    }
    shapes
}

/// Where the segment `one` crosses the segment `other`, ends included; `None` when they do not, or run in line.
fn crossing(one: (DVec2, DVec2), other: (DVec2, DVec2)) -> Option<DVec2> {
    let (along, across) = (one.1 - one.0, other.1 - other.0);
    let det = along.perp_dot(across);
    if det == 0.0 {
        return None;
    }
    let gap = other.0 - one.0;
    let (on_one, on_other) = (gap.perp_dot(across) / det, gap.perp_dot(along) / det);
    ((0.0..=1.0).contains(&on_one) && (0.0..=1.0).contains(&on_other))
        .then(|| one.0 + along * on_one)
}

/// The faces of a flat roof over the counter-clockwise `eaves` under `planes`: one, in the plane reaching lowest
/// (the top's are one; the underside's the deepest side's), dressed by the first side's.
fn flat(eaves: &[DVec2], planes: &[Option<Plane>], carriers: &[Option<usize>]) -> Vec<Face> {
    let lowest = (0..planes.len())
        .filter_map(|k| Some((k, planes[k]?)))
        .min_by(|(_, a), (_, b)| a.origin.total_cmp(&b.origin));
    lowest
        .and_then(|(k, plane)| {
            Some(Face {
                shape: Shape {
                    outline: eaves.to_vec(),
                    holes: Vec::new(),
                },
                plane,
                side: carriers[k]?,
                segment: (k, 0),
            })
        })
        .into_iter()
        .collect()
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
/// thousand metres: a window's frame, read back from a side's values, against the plane they give.
const LOOSE: f64 = 1e-6;

/// Whether `one` and `other` are one plane near `at`, to [`LOOSE`].
fn near(one: Plane, other: Plane, at: DVec2) -> bool {
    (one.slope - other.slope).length() < LOOSE && (one.at(at) - other.at(at)).abs() < LOOSE * 1e4
}

/// The planes of `roof`'s side `side`, its top's and its underside's, from its slope's frame; `None` for a side with
/// none (a gable) or values out of the generator's range.
fn side_planes(roof: &Roof, side: usize) -> Option<(Plane, Plane)> {
    let frame = crate::roofing::frame(roof, side)?;
    let shaped = Side::of(&roof.sides[side]).ok()?;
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
    joined: &Joined,
    library: &crate::library::Library,
    colours: Colours<'_>,
) -> Vec<Part> {
    let lift = DVec3::Z * elevation.in_metres();
    let mut parts = Vec::new();
    for (roof, built) in level.roofs.iter().zip(&joined.0) {
        let Some(built) = built else {
            continue;
        };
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
            // Where another roof took the slope (journal/D-008, R-new-roofsmeeting), its hole went with it.
            if inside(
                &built.dropped,
                (corners.iter().sum::<DVec3>() / 4.0).truncate(),
            ) {
                continue;
            }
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

/// How far an eaves' corner may lie from its outline's corner, in the larger of the two edges' overhangs: a corner
/// sharper than about 11° between equal overhangs, or an overhang beside none at a corner sharper than about 6°,
/// would throw the eaves far out (hundreds of metres at a few hundredths of a degree), a spike no roof has, whose
/// far points the booleans cannot hold to the micrometre.
const SHARPEST: f64 = 10.0;

/// The counter-clockwise outline `points` with each edge pushed out by its side's overhang, its corners where the
/// pushed edges meet; `None` as [`pushed`] says.
fn eaves(points: &[DVec2], sides: &[Side]) -> Option<Vec<DVec2>> {
    let overhangs: Vec<f64> = sides.iter().map(|side| side.overhang).collect();
    pushed(points, &overhangs)
}

/// The counter-clockwise outline `points` with each edge `k` pushed out by `by[k]` (in when negative), its corners
/// where the pushed edges meet. `None` when two edges in line are pushed differently, when the pushes turn an edge
/// round or make the outline cross itself, or when a corner is so sharp that it runs out past [`SHARPEST`].
fn pushed(points: &[DVec2], by: &[f64]) -> Option<Vec<DVec2>> {
    let n = points.len();
    let direction = |k: usize| (points[(k + 1) % n] - points[k]).normalize();
    let moved: Vec<DVec2> = (0..n)
        .map(|k| {
            let (before, after) = ((k + n - 1) % n, k);
            let (inwards_before, inwards_after) =
                (direction(before).perp(), direction(after).perp());
            let (out_before, out_after) = (by[before], by[after]);
            let det = inwards_before.perp_dot(inwards_after);
            if det.abs() < SAME {
                // In line: one line pushed, if both go as far.
                return ((out_before - out_after).abs() < SAME
                    && direction(before).dot(direction(after)) > 0.0)
                    .then(|| points[k] - inwards_after * out_after);
            }
            // The offset `s` from the corner with `inwards · s = -by` for both edges.
            let s = DVec2::new(
                -out_before * inwards_after.y + out_after * inwards_before.y,
                -inwards_before.x * out_after + inwards_after.x * out_before,
            ) / det;
            // Past a sharp corner, the corner would run on far out: refused rather than drawn as a spike.
            // (Pushes of nothing but rounding move nothing.)
            (s.length() <= SHARPEST * out_before.abs().max(out_after.abs()) + SAME)
                .then_some(points[k] + s)
        })
        .collect::<Option<_>>()?;
    let kept =
        (0..n).all(|k| (moved[(k + 1) % n] - moved[k]).dot(points[(k + 1) % n] - points[k]) > 0.0);
    let polygon = Polygon::new(moved.clone());
    (kept && polygon.points().len() == n && polygon.is_simple()).then_some(moved)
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

/// How far a roof's top must pass over a point of another roof's to hide it from above, metres: a millimetre, past the
/// micrometres the joins leave between two roofs at their valley, short of any roof's thickness (journal/D-014,
/// R-new-roofplan).
pub const HIDES: f64 = 1e-3;

/// A roof's top seen from above, its heights above the project's zero: what a roof plan draws (journal/D-014,
/// R-new-roofplan).
#[derive(Debug, Clone, PartialEq)]
pub struct RoofTop {
    /// The roof.
    pub roof: crate::id::Id,
    /// Its top as made alone: a generated roof's before any join; a roof keeping LH3D's faces, those not plumb over
    /// which none of its own lies higher.
    pub whole: Vec<TopFace>,
    /// Its top as drawn, joined to the roofs it crosses (journal/D-008, R-new-roofsmeeting): `whole` where none cut it.
    pub kept: Vec<TopFace>,
    /// The region in plan another roof took from it.
    pub dropped: Vec<Shape>,
}

/// A face of a roof's top: a region of the plan, holes included, in one plane.
#[derive(Debug, Clone, PartialEq)]
pub struct TopFace {
    /// Its region.
    pub shape: Shape,
    /// Its height over the plan's origin, metres above the project's zero.
    pub origin: f64,
    /// How much it rises per metre along `x` and along `y`.
    pub slope: DVec2,
}

impl TopFace {
    /// Its height over `point`, metres above the project's zero.
    #[must_use]
    pub fn at(&self, point: DVec2) -> f64 {
        self.origin + self.slope.dot(point)
    }

    /// Whether it lies in `other`'s plane, to within a nanometre over its own outline's first point (the plan's
    /// origin being possibly far from it).
    #[must_use]
    pub fn shares_plane(&self, other: &Self) -> bool {
        let near = self.shape.outline.first().copied().unwrap_or_default();
        (self.slope - other.slope).length() < SAME && (self.at(near) - other.at(near)).abs() < SAME
    }

    /// Whether `point` lies inside it, out of its holes.
    #[must_use]
    pub fn holds(&self, point: DVec2) -> bool {
        inside(std::slice::from_ref(&self.shape), point)
    }
}

/// What a roof plan reads of `level`'s roofs, its floor `elevation` metres above the project's zero: each roof's top
/// ([`RoofTop`]), `joined` as the 3D view draws them; the roofs the level hides left out, and those not generated.
pub(super) fn tops(level: &Level, elevation: f64, joined: &Joined) -> Vec<RoofTop> {
    let hidden = level.hidden_ids();
    let lifted = |face: &Face| TopFace {
        shape: face.shape.clone(),
        origin: face.plane.origin + elevation,
        slope: face.plane.slope,
    };
    level
        .roofs
        .iter()
        .zip(&joined.0)
        .filter(|(roof, _)| !hidden.contains(&roof.id))
        .filter_map(|(roof, built)| {
            if !roof.imported_faces.is_empty() {
                let faces = imported_top(roof, elevation);
                return Some(RoofTop {
                    roof: roof.id,
                    whole: faces.clone(),
                    kept: faces,
                    dropped: Vec::new(),
                });
            }
            let built = built.as_ref()?;
            let kept: Vec<TopFace> = built.top.iter().map(lifted).collect();
            // Made again alone only where another roof took a part of it.
            let whole = if built.dropped.is_empty() {
                kept.clone()
            } else {
                generated(roof).ok()?.top.iter().map(lifted).collect()
            };
            Some(RoofTop {
                roof: roof.id,
                whole,
                kept,
                dropped: built.dropped.clone(),
            })
        })
        .collect()
}

/// The top of a roof keeping LH3D's faces, lifted by `elevation`: its faces not plumb, over a point inside which none
/// of its own lies higher by [`HIDES`] (its underside lies under its top, a thickness lower).
fn imported_top(roof: &Roof, elevation: f64) -> Vec<TopFace> {
    let faces: Vec<TopFace> = roof
        .imported_faces
        .iter()
        .filter_map(|face| {
            let normal = newell_of(&face.points);
            let plan: Vec<DVec2> = face.points.iter().map(|point| point.truncate()).collect();
            let first = *face.points.first()?;
            // Plumb, it has no area in plan.
            if signed_area(&plan).abs() < NO_AREA || normal.z.abs() < SAME {
                return None;
            }
            let slope = DVec2::new(-normal.x / normal.z, -normal.y / normal.z);
            Some(TopFace {
                shape: Shape {
                    outline: plan,
                    holes: Vec::new(),
                },
                origin: first.z + elevation - slope.dot(first.truncate()),
                slope,
            })
        })
        .collect();
    faces
        .iter()
        .enumerate()
        .filter(|&(k, face)| {
            interior(&face.shape.outline).is_none_or(|point| {
                !faces.iter().enumerate().any(|(j, other)| {
                    j != k && other.holds(point) && other.at(point) > face.at(point) + HIDES
                })
            })
        })
        .map(|(_, face)| face.clone())
        .collect()
}

/// A point inside the polygon `points`: its corners' mean, else the mean of three corners in a row that lies inside;
/// `None` if neither does.
fn interior(points: &[DVec2]) -> Option<DVec2> {
    let polygon = Polygon::new(points.to_vec());
    let count = points.len();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a face has a handful of corners"
    )]
    let mean = points.iter().copied().sum::<DVec2>() / count as f64;
    std::iter::once(mean)
        .chain(
            (0..count)
                .map(|k| (points[k] + points[(k + 1) % count] + points[(k + 2) % count]) / 3.0),
        )
        .find(|&point| polygon.contains(point))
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
            above: Vec::new(),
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
            above: Vec::new(),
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
            let parts = roofs(
                &level,
                Length::ZERO,
                &super::joined_roofs(&level, Length::ZERO, &[]),
                Colours(&materials),
            );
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
        // A pitch of 80°, past the steepest; a thickness of 0; no slope; a notch narrower than twice the overhang; a gable along a side the outline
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
        // Neither convex nor of right angles, and sloped sides of two pitches over right angles: roofed since the
        // skeleton (lot 11a).
        assert_eq!(refused(&crooked, vec![sloped(30.0, 0.4, 0.2); 6]), None);
        let mut uneven = vec![sloped(30.0, 0.4, 0.2); 6];
        uneven[0] = sloped(35.0, 0.4, 0.2);
        assert_eq!(refused(&ell(), uneven), None);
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
    fn the_generator_refuses_the_pitches_no_roof_takes() {
        let rectangle = Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0));
        let refused = |outline: &Polygon, sides: Vec<RoofSide>| {
            generated(&roof(outline.clone(), sides)).err()
        };
        // A pitch under 0.5° but not flat; a side at 0° beside pitched ones (lot 11a).
        assert_eq!(
            refused(&rectangle, vec![sloped(0.3, 0.4, 0.2); 4]),
            Some(Refused::Side)
        );
        let mut beside = vec![sloped(30.0, 0.4, 0.2); 4];
        beside[1] = sloped(0.0, 0.4, 0.2);
        assert_eq!(refused(&rectangle, beside), Some(Refused::Side));
        // Two halves of a side in line, of different pitches: the planes part there (lot 11a, the user's choice).
        let halves = Polygon::new(
            [[0.0, 0.0], [4.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]]
                .map(DVec2::from)
                .to_vec(),
        );
        let mut differing = vec![sloped(30.0, 0.0, 0.2); 5];
        differing[1] = sloped(40.0, 0.0, 0.2);
        assert_eq!(refused(&halves, differing), Some(Refused::InLine));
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
        let drawn = roofs(
            &level,
            Length::ZERO,
            &super::joined_roofs(&level, Length::ZERO, &[]),
            Colours(&house.materials),
        );
        assert_eq!(drawn.len(), 1, "one part, of one material");
        for part in &drawn {
            assert!(part.mesh.positions.iter().all(|&p| holds(&imported, p)));
        }
        // Edited, it drops them (journal/D-005): generated from its outline and sides, a closed slab of other points.
        let mut edited = level;
        edited.roofs[0].imported_faces.clear();
        // One part per side's surface (lot 9k): two slopes' tops, undersides and edges, two gables' edges.
        let drawn = roofs(
            &edited,
            Length::ZERO,
            &super::joined_roofs(&edited, Length::ZERO, &[]),
            Colours(&house.materials),
        );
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

        /// Two walls a hair off straight (their bend from 1e-12 to 1e-2 rad), under sides of their own thickness, the
        /// outline turned and moved: built, as walls drawn by hand are (found at 11a's third review), the underside
        /// stepping between them. Of their own pitches too: built, or refused as two sides in line sloping differently
        /// where their vertex would run off thousands of times faster than they move.
        #[test]
        fn halves_a_hair_off_straight_take_sides_unlike(
            bend in -12.0f64..-2.0,
            split in 0.2f64..0.8,
            halves in proptest::array::uniform2((5.0f64..60.0, 0.05f64..0.4)),
            alike in proptest::bool::ANY,
            overhang in 0.0f64..0.6,
            turn in 0.0f64..std::f64::consts::TAU,
            shift in (-30.0f64..30.0, -30.0f64..30.0),
        ) {
            let along = DVec2::from_angle(turn);
            let place = |p: DVec2| along.rotate(p) + DVec2::from(shift);
            let outline = Polygon::new(
                [
                    DVec2::ZERO,
                    DVec2::new(10.0 * split, 0.0),
                    DVec2::new(10.0, 10.0 * (1.0 - split) * 10f64.powf(bend)),
                    DVec2::new(10.0, 6.0),
                    DVec2::new(0.0, 6.0),
                ]
                .map(place)
                .to_vec(),
            );
            prop_assume!(outline.points().len() == 5 && outline.is_simple());
            let mut sides = vec![sloped(30.0, overhang, 0.2); 5];
            let second = if alike { halves[0].0 } else { halves[1].0 };
            sides[0] = sloped(halves[0].0, overhang, halves[0].1);
            sides[1] = sloped(second, overhang, halves[1].1);
            let bent = roof(outline, sides);
            match generated(&bent) {
                Ok(built) => sound(&built, &bent),
                Err(Refused::Open | Refused::InLine) if !alike => {}
                Err(refused) => prop_assert!(false, "{refused:?} over {:?} with {:?}", bent.outline, bent.sides),
            }
        }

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
            (pitch, overhang, thickness) in (prop_oneof![Just(0.0), 0.5f64..60.0], 0.0f64..0.6, 0.05f64..0.4),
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
            sides in proptest::collection::vec((proptest::bool::weighted(0.75), prop_oneof![Just(0.0), 0.5f64..60.0], 0.0f64..0.6, 0.05f64..0.4), 9),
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
                roof.sides.iter().map(super::Side::of).collect::<Result<_, _>>().expect("sides in range");
            let generated = generated(&roof);
            // A side at 0° beside one pitched: refused (a flat roof is every slope at 0°).
            let rises: Vec<f64> = shaped.iter().filter_map(|side| side.rise).collect();
            let level = rises.iter().all(|&rise| rise == 0.0);
            if !level && rises.contains(&0.0) {
                prop_assert_eq!(generated.err(), Some(Refused::Side));
                return Ok(());
            }
            // Sides that do not join: refused by name.
            if !level && let Err(refused) = super::joined_sides(points, &shaped) {
                prop_assert_eq!(generated.err(), Some(refused));
                return Ok(());
            }
            // Or by the gables' alone, from which the slopes start.
            let starts = level || super::start(points, &shaped).is_some();
            if super::eaves(points, &shaped).is_none() || !starts {
                prop_assert_eq!(generated.err(), Some(Refused::Overhangs));
                return Ok(());
            }
            prop_assert!(generated.is_ok(), "no roof over {:?}: {:?}", roof.outline, generated.as_ref().err());
            let generated = generated.expect("asserted");
            for point in samples(points) {
                // The lowest of the sloped sides' planes.
                let expected = (0..n)
                    .filter_map(|k| {
                        let rise = shaped[k].rise?;
                        let (a, b) = (points[k], points[(k + 1) % n]);
                        let inside = (point - a).dot((b - a).normalize().perp());
                        Some(BASE + rise * inside)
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

    /// Checks `generated` as any roof must be (lot 11a): its solid closed; its top's faces covering its eaves once;
    /// its sloped sides alike, each face's points no lower than the eaves; its underside, face for face, below its top.
    fn sound(generated: &Generated, roof: &Roof) {
        assert!(
            generated.mesh(0.0).is_closed(1e-6),
            "an open solid over {:?}",
            roof.outline
        );
        let eaves = Polygon::new(generated.eaves.clone()).area();
        let faces: Vec<Vec<DVec2>> = generated
            .top
            .iter()
            .map(|face| face.shape.outline.clone())
            .collect();
        let sum: f64 = generated.top.iter().map(|face| face.shape.area()).sum();
        let covered: f64 = union(&faces).iter().map(crate::plan::Shape::area).sum();
        assert!(
            (sum - eaves).abs() < 1e-6 * eaves,
            "{sum} m² of faces over {eaves} m² of eaves"
        );
        assert!(
            (covered - eaves).abs() < 1e-6 * eaves,
            "{covered} m² covered of {eaves} m²"
        );
        let lowest = roof
            .sides
            .iter()
            .filter_map(|side| {
                let RoofSideKind::Slope { pitch } = side.kind else {
                    return None;
                };
                Some(BASE - side.overhang.in_metres() * pitch.in_radians().tan())
            })
            .fold(f64::INFINITY, f64::min);
        // Sides alike: nothing below the eaves. Unlike, a plane may cover an eaves corner past its own eaves' line,
        // the lowest there.
        let slopes: Vec<&RoofSide> = roof
            .sides
            .iter()
            .filter(|side| matches!(side.kind, RoofSideKind::Slope { .. }))
            .collect();
        if slopes.iter().all(|side| **side == *slopes[0]) {
            for face in &generated.top {
                assert!(
                    face.points().iter().all(|p| p.z >= lowest - 1e-6),
                    "{:?}",
                    face.points()
                );
            }
        }
        assert_eq!(generated.top.len(), generated.underside.len());
        for (top, under) in generated.top.iter().zip(&generated.underside) {
            for point in top.shape.contours().flatten() {
                assert!(
                    under.plane.at(*point) < top.plane.at(*point),
                    "the underside above the top at {point}"
                );
            }
        }
    }

    #[test]
    fn a_roof_over_an_outline_a_hair_off_straight_is_built() {
        // 10e's garage as the user's walls give it: its south side two walls a hair out of line (a jog of 3 cm), its
        // east side bent by 0.02°; a lean-to sloping from the north, gables elsewhere; and a hip roof over it.
        let bend = 0.02_f64.to_radians();
        let outline = Polygon::new(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(3.0, 0.0),
            DVec2::new(3.0, 0.03),
            DVec2::new(6.0, 0.03),
            DVec2::new(6.0, 2.0),
            DVec2::new(6.0 + 2.5 * bend.sin(), 2.0 + 2.5 * bend.cos()),
            DVec2::new(0.0, 4.5),
        ]);
        let lean_to = vec![
            gable(0.3),
            gable(0.3),
            gable(0.3),
            gable(0.3),
            gable(0.3),
            sloped(10.0, 0.3, 0.15),
            gable(0.3),
        ];
        let lean = roof(outline.clone(), lean_to);
        let built = generated(&lean).expect("a lean-to over walls a hair off straight");
        sound(&built, &lean);
        let hipped = roof(outline.clone(), vec![sloped(30.0, 0.4, 0.2); 7]);
        let built = generated(&hipped).expect("a hip roof over them");
        sound(&built, &hipped);
        // Sloping from the south instead, along the two walls and their jog (the user's garage over regions).
        let mut south = vec![gable(0.3); 7];
        for side in &mut south[..3] {
            *side = sloped(10.0, 0.3, 0.15);
        }
        let lean = roof(outline, south);
        sound(&generated(&lean).expect("sloping along the jog"), &lean);
    }

    #[test]
    fn outlines_a_hair_off_by_rounding_alone_are_built() {
        // Found at 11a's review: a point in the middle of an edge (a side split) on a rectangle turned and moved, its
        // two halves alike; an edge bent by 5e-7 rad; an edge of 20 µm in line with its neighbour.
        for i in 0..40 {
            let turn = DVec2::from_angle(f64::from(i) * 0.0157);
            let shift = DVec2::new(37.0, -23.0) * f64::from(i % 5);
            let corners = [
                [0.0, 0.0],
                [3.7, 0.0],
                [10.0, 0.0],
                [10.0, 6.0],
                [6.3, 6.0],
                [0.0, 6.0],
            ];
            let outline = Polygon::new(
                corners
                    .iter()
                    .map(|&c| turn.rotate(DVec2::from(c)) + shift)
                    .collect(),
            );
            let split = roof(outline, vec![sloped(35.0, 0.4, 0.2); 6]);
            sound(&generated(&split).expect("a side split"), &split);
        }
        let bent = roof(
            Polygon::new(vec![
                DVec2::ZERO,
                DVec2::new(5.0, 0.0),
                DVec2::new(10.0, 5e-7),
                DVec2::new(10.0, 6.0),
                DVec2::new(0.0, 6.0),
            ]),
            vec![sloped(30.0, 0.0, 0.2); 5],
        );
        sound(&generated(&bent).expect("bent by 5e-7 rad"), &bent);
        let stub = roof(
            Polygon::new(vec![
                DVec2::ZERO,
                DVec2::new(10.0, 0.0),
                DVec2::new(10.0, 0.00002),
                DVec2::new(10.0, 6.0),
                DVec2::new(0.0, 6.0),
            ]),
            vec![sloped(30.0, 0.4, 0.2); 5],
        );
        sound(&generated(&stub).expect("an edge of 20 µm"), &stub);
    }

    #[test]
    fn a_valley_between_sides_unlike_is_built_the_higher_plane_taking_its_corner() {
        // Found at 11a's review: on an L, the two sides meeting at its inner corner differ in pitch, overhang or
        // thickness; the valley's corner of the eaves is the higher plane's.
        let alike = sloped(30.0, 0.4, 0.2);
        for (two, three) in [
            (sloped(30.0, 0.4, 0.2), sloped(45.0, 0.4, 0.2)),
            (sloped(30.0, 0.2, 0.2), sloped(30.0, 0.4, 0.2)),
            (sloped(30.0, 0.4, 0.3), sloped(30.0, 0.4, 0.2)),
            (sloped(30.0, 0.0, 0.2), sloped(45.0, 0.0, 0.2)),
        ] {
            let mut sides = vec![alike.clone(); 6];
            sides[2] = two.clone();
            sides[3] = three.clone();
            let valley = roof(ell(), sides);
            let built = generated(&valley).expect("a valley");
            sound(&built, &valley);
            // The eaves' inner corner, out from (4, 4) by each side's overhang: side 2 along y = 4, side 3 along x = 4.
            let corner = DVec2::new(
                4.0 + three.overhang.in_metres(),
                4.0 + two.overhang.in_metres(),
            );
            let height = |side: &RoofSide, along: f64| {
                let RoofSideKind::Slope { pitch } = side.kind else {
                    unreachable!("sloped")
                };
                BASE - along * pitch.in_radians().tan()
            };
            // Each plane's height at the corner.
            let higher = height(&two, corner.y - 4.0).max(height(&three, corner.x - 4.0));
            let tops: Vec<DVec3> = built.top.iter().flat_map(super::Face::points).collect();
            assert!(
                holds(&tops, corner.extend(higher)),
                "{corner} at {higher} m: {tops:?}"
            );
        }
    }

    #[test]
    fn the_underside_stays_under_the_top_whatever_its_sides() {
        // Found at 11a's second review: seven corners, each side its own pitch, overhang and thickness; the underside,
        // generated apart from the top, rose 21 cm above it at (1.215, 1.521).
        let outline = Polygon::new(
            [
                [2.792_286_346_651_978, 4.833_766_027_749_356],
                [2.627_793_970_636_929_5, 4.947_176_338_018_185],
                [2.007_657_986_788_949, 3.974_185_171_248_169_7],
                [-4.355_602_959_928_182_5, 1.456_676_090_200_302_9],
                [-4.473_000_041_567_65, -4.961_243_931_075_657],
                [0.764_748_985_907_724_2, -1.933_716_779_163_776_6],
                [2.614_087_117_149_895, -2.616_525_043_565_157_5],
            ]
            .map(DVec2::from)
            .to_vec(),
        );
        let sides = [
            (0.35075, 0.19854, 0.27233),
            (0.67875, 0.22290, 0.16904),
            (0.82083, 0.25509, 0.39777),
            (0.28517, 0.02706, 0.06822),
            (0.34423, 0.16141, 0.13526),
            (0.63641, 0.44966, 0.23741),
            (0.96211, 0.35429, 0.35117),
        ]
        .map(|(pitch, overhang, thickness)| sloped(f64::to_degrees(pitch), overhang, thickness))
        .to_vec();
        let unlike = roof(outline, sides);
        let built = generated(&unlike).expect("a roof of sides unlike");
        sound(&built, &unlike);
    }

    #[test]
    fn walls_a_hair_off_straight_take_sides_unlike() {
        // Found at 11a's second review: an edge bent by 1e-3 rad down to 1e-11, its two sides differing in pitch or in
        // thickness: refused while the underside started from lines of its own. In line (under a micrometre a metre),
        // two pitches are refused by name; of one pitch, built.
        for bend in [1e-3, 1e-5, 1e-8, 1e-11] {
            for other in [sloped(35.0, 0.3, 0.2), sloped(30.0, 0.3, 0.3)] {
                let pitched = matches!(other.kind, RoofSideKind::Slope { pitch } if pitch != Angle::degrees(30.0));
                let mut sides = vec![sloped(30.0, 0.3, 0.2); 5];
                sides[1] = other;
                let bent = roof(
                    Polygon::new(vec![
                        DVec2::ZERO,
                        DVec2::new(5.0, 0.0),
                        DVec2::new(10.0, 5.0 * bend),
                        DVec2::new(10.0, 6.0),
                        DVec2::new(0.0, 6.0),
                    ]),
                    sides,
                );
                if pitched && bend < 1e-6 {
                    assert_eq!(generated(&bent).err(), Some(Refused::InLine), "{bend}");
                } else {
                    sound(&generated(&bent).expect("a hair off straight"), &bent);
                }
            }
        }
    }

    #[test]
    fn sides_that_do_not_join_are_refused_by_name() {
        // Found at 11a's third review, refused by the user's choice (2026-12-15): a gable a few degrees from in line
        // with a slope, its rake meeting the slope's eaves far off, and a gable or a slope in line with a slope of
        // another pitch, the planes parting there. A pentagon roofed as the Roof tool's Gable, its second wall turned by
        // 1.5° to 10°; a long side of two walls roofed as its Shed, the second wall turned by 0° to 2°.
        let pentagon = |degrees: f64| {
            let turn = degrees.to_radians();
            Polygon::new(vec![
                DVec2::ZERO,
                DVec2::new(5.0, 0.0),
                DVec2::new(5.0 + 5.0 * turn.cos(), 5.0 * turn.sin()),
                DVec2::new(10.0, 6.0),
                DVec2::new(0.0, 6.0),
            ])
        };
        let slope = sloped(35.0, 0.3, 0.2);
        let gabled = |degrees: f64| {
            roof(
                pentagon(degrees),
                vec![
                    slope.clone(),
                    gable(0.3),
                    gable(0.3),
                    slope.clone(),
                    gable(0.3),
                ],
            )
        };
        for degrees in [1.5, 2.0, 4.0, 5.5] {
            assert_eq!(
                generated(&gabled(degrees)).err(),
                Some(Refused::NearGable),
                "{degrees}°"
            );
        }
        // Past about 6°, a gable as any other.
        for degrees in [6.0, 10.0] {
            let roof = gabled(degrees);
            sound(&generated(&roof).expect("a gable turned enough"), &roof);
        }
        for (degrees, refused) in [
            (0.0, Refused::InLine),
            (1e-6, Refused::InLine),
            (0.02, Refused::NearGable),
            (0.5, Refused::NearGable),
            (2.0, Refused::NearGable),
        ] {
            let turn = f64::to_radians(degrees);
            let long = Polygon::new(vec![
                DVec2::ZERO,
                DVec2::new(9.5, 0.0),
                DVec2::new(9.5 + 0.5 * turn.cos(), 0.5 * turn.sin()),
                DVec2::new(10.0, 6.0),
                DVec2::new(5.0, 6.0),
                DVec2::new(0.0, 6.0),
            ]);
            let mut sides = vec![gable(0.3); 6];
            sides[0] = sloped(20.0, 0.3, 0.15);
            assert_eq!(
                generated(&roof(long.clone(), sides.clone())).err(),
                Some(refused),
                "{degrees}°"
            );
            // Both walls sloping as one: built.
            sides[1] = sides[0].clone();
            let shed = roof(long, sides);
            sound(&generated(&shed).expect("the long side sloping"), &shed);
        }
    }

    #[test]
    fn the_underside_steps_where_depths_differ() {
        // A saltbox: 25° and 50° of one thickness, their undersides 22 and 31 cm under their tops; the step along the
        // ridge is the 50° side's edge, its underside the lower. A hip roof of sides alike has none.
        let trapezium = Polygon::new(vec![
            DVec2::ZERO,
            DVec2::new(10.0, 0.0),
            DVec2::new(9.0, 7.0),
            DVec2::new(1.0, 7.0),
        ]);
        let saltbox = roof(
            trapezium.clone(),
            vec![
                sloped(25.0, 0.4, 0.2),
                gable(0.3),
                sloped(50.0, 0.4, 0.2),
                gable(0.3),
            ],
        );
        let built = generated(&saltbox).expect("a saltbox");
        let mut steps = Vec::new();
        built.steps(0.0, &mut |side, mesh| steps.push((side, mesh)));
        assert_ne!(steps.len(), 0, "steps along the ridge");
        for (side, mesh) in &steps {
            assert_eq!(*side, 2, "the 50° side's");
            assert!(
                mesh.normals
                    .iter()
                    .all(|n| n.z.abs() < 1e-9 && n.length() > 0.5)
            );
        }
        let hipped = roof(trapezium, vec![sloped(30.0, 0.5, 0.2); 4]);
        let mut none = Vec::new();
        generated(&hipped)
            .expect("a hip roof")
            .steps(0.0, &mut |side, mesh| none.push((side, mesh)));
        assert!(none.is_empty(), "{} steps", none.len());
    }

    #[test]
    fn a_gable_wall_rises_to_the_higher_underside_where_it_steps() {
        // Found at 11a's third review: a rectangle sloped 30° (40 cm thick) and 45° (20 cm), gabled at its ends; along
        // the east gable the underside steps at the ridge. The profile a wall closing it rises to takes the higher
        // underside there, under the top everywhere, over the underside everywhere.
        let rectangle = Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 6.0));
        let unlike = roof(
            rectangle,
            vec![
                sloped(30.0, 0.3, 0.4),
                gable(0.2),
                sloped(45.0, 0.3, 0.2),
                gable(0.2),
            ],
        );
        let built = generated(&unlike).expect("two slopes unlike");
        let (from, to) = (DVec2::new(10.0, 0.0), DVec2::new(10.0, 6.0));
        let profile = super::underside_along(&unlike, from, to).expect("under the roof");
        let height = |share: f64| {
            let k = profile
                .partition_point(|p| p.x < share)
                .clamp(1, profile.len() - 1);
            let (a, b) = (profile[k - 1], profile[k]);
            a.y + (b.y - a.y) * (share - a.x) / (b.x - a.x)
        };
        for k in 0..=60 {
            let share = f64::from(k) / 60.0;
            let point = from + (to - from) * share;
            let faces = |faces: &[super::Face]| -> Vec<f64> {
                faces
                    .iter()
                    .filter(|face| {
                        face.height_on(point).is_some()
                            || Polygon::new(face.shape.outline.clone()).contains(point)
                    })
                    .map(|face| face.plane.at(point))
                    .collect()
            };
            let top = faces(&built.top).into_iter().fold(f64::INFINITY, f64::min);
            let under = faces(&built.underside)
                .into_iter()
                .fold(f64::NEG_INFINITY, f64::max);
            let wall = height(share);
            assert!(
                wall >= under - 1e-9 && wall < top,
                "{share}: {wall} m between {under} and {top}"
            );
        }
    }

    #[test]
    fn a_convex_roof_of_sides_unlike_is_built_without_overhangs() {
        // Found at 11a's review: a chamfered rectangle, two sides at 10° and 30 cm thick, the others at 45° and 15 cm,
        // no overhang: refused before, by the underside's start turning the chamfer round.
        let chamfered = Polygon::new(vec![
            DVec2::ZERO,
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 5.7),
            DVec2::new(9.7, 6.0),
            DVec2::new(0.0, 6.0),
        ]);
        let mut sides = vec![sloped(45.0, 0.0, 0.15); 5];
        sides[1] = sloped(10.0, 0.0, 0.3);
        sides[3] = sloped(10.0, 0.0, 0.3);
        let built = roof(chamfered, sides);
        sound(&generated(&built).expect("a chamfered roof"), &built);
    }

    #[test]
    fn an_l_at_95_degrees_is_roofed() {
        // An L-shaped garage whose wing leaves at 95°: refused before the skeleton (neither convex nor of right
        // angles), a hip roof and a roof with gable ends now.
        let turn = 95_f64.to_radians();
        let along = DVec2::new(turn.cos(), turn.sin());
        let across = along.perp();
        let outline = Polygon::new(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 4.0),
            DVec2::new(4.0, 4.0) + along * 0.0,
            DVec2::new(4.0, 4.0) + along * 6.0,
            DVec2::new(4.0, 4.0) + along * 6.0 + across * 4.0,
        ]);
        assert!(outline.is_simple());
        let hipped = roof(outline.clone(), vec![sloped(35.0, 0.4, 0.2); 6]);
        sound(&generated(&hipped).expect("a hip roof"), &hipped);
        let slope = sloped(35.0, 0.4, 0.2);
        let ends = roof(
            outline,
            vec![
                slope.clone(),
                gable(0.2),
                slope.clone(),
                slope.clone(),
                gable(0.2),
                slope,
            ],
        );
        sound(&generated(&ends).expect("gable ends"), &ends);
    }

    #[test]
    fn a_saltbox_and_a_lean_to_on_any_outline() {
        // A trapezium: two slopes of 25° and 50° meeting off the middle (a saltbox), gables at its ends; then a
        // lean-to over a pentagon turning in at one corner, one slope and four gables.
        let trapezium = Polygon::new(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(9.0, 7.0),
            DVec2::new(1.0, 7.0),
        ]);
        let saltbox = roof(
            trapezium,
            vec![
                sloped(25.0, 0.4, 0.2),
                gable(0.3),
                sloped(50.0, 0.4, 0.2),
                gable(0.3),
            ],
        );
        let built = generated(&saltbox).expect("a saltbox");
        sound(&built, &saltbox);
        assert_eq!(built.top.len(), 2, "two slopes");
        // The ridge where the planes meet: 25° over 7 m against 50°, nearer the steeper side.
        let (gentle, steep) = (25_f64.to_radians().tan(), 50_f64.to_radians().tan());
        let ridge = BASE + 7.0 * gentle * steep / (gentle + steep);
        let highest = built
            .top
            .iter()
            .flat_map(super::Face::points)
            .map(|p| p.z)
            .fold(f64::MIN, f64::max);
        assert!(
            (highest - ridge).abs() < 1e-9,
            "{highest} m, the ridge at {ridge} m"
        );
        let pentagon = Polygon::new(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(6.0, 0.0),
            DVec2::new(7.0, 4.0),
            DVec2::new(3.0, 2.5),
            DVec2::new(-1.0, 4.0),
        ]);
        let lean_to = roof(
            pentagon,
            vec![
                sloped(15.0, 0.3, 0.15),
                gable(0.2),
                gable(0.2),
                gable(0.2),
                gable(0.2),
            ],
        );
        let built = generated(&lean_to).expect("a lean-to");
        sound(&built, &lean_to);
        assert_eq!(built.top.len(), 1);
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

        /// Over any simple outline (corners round a point at random distances, a star), whatever its turn and way
        /// round, sides sloped at one pitch, overhang and thickness, with gables among them or not, or each its own,
        /// give a roof whose solid closes and whose top covers its eaves once, each face on its side's plane (by
        /// construction: its heights are the plane's); or a refusal named: overhangs that turn an edge round, or a part
        /// between gables alone.
        #[test]
        fn a_roof_over_any_simple_outline_is_closed_and_its_faces_planar(
            corners in proptest::collection::vec((0.0f64..1.0, 2.0f64..9.0), 3..14),
            gables in proptest::collection::vec(proptest::bool::weighted(0.25), 14),
            (pitch, overhang, thickness) in (5.0f64..60.0, 0.0f64..0.6, 0.05f64..0.4),
            own in proptest::collection::vec((5.0f64..60.0, 0.0f64..0.6, 0.05f64..0.4), 14),
            clockwise in proptest::bool::ANY,
        ) {
            let mut corners = corners;
            corners.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut points: Vec<DVec2> = corners
                .iter()
                .map(|&(turn, reach)| DVec2::from_angle(turn * std::f64::consts::TAU) * reach)
                .collect();
            if clockwise {
                points.reverse();
            }
            let outline = Polygon::new(points);
            prop_assume!(outline.points().len() >= 3 && outline.is_simple());
            let n = outline.points().len();
            let sides: Vec<RoofSide> = (0..n)
                .map(|k| if gables[k] { gable(overhang) } else { sloped(pitch, overhang, thickness) })
                .collect();
            prop_assume!(sides.iter().any(|side| matches!(side.kind, RoofSideKind::Slope { .. })));
            let mixed = roof(outline, sides);
            // Refused for its overhangs only where they turn an edge round: the eaves' lines, or the gables' from
            // which the slopes start.
            let turned = |roof: &Roof| {
                let ccw = roof.outline.signed_area() > 0.0;
                let n = roof.sides.len();
                let shaped: Vec<super::Side> = (0..n)
                    .map(|j| super::Side::of(&roof.sides[if ccw { j } else { (2 * n - 2 - j) % n }]))
                    .collect::<Result<_, _>>()
                    .expect("in range");
                let points: Vec<DVec2> = roof.outline.clone().counter_clockwise().points().to_vec();
                super::joined_sides(&points, &shaped).is_err()
                    || super::eaves(&points, &shaped).is_none()
                    || super::start(&points, &shaped).is_none()
            };
            match generated(&mixed) {
                Ok(built) => sound(&built, &mixed),
                Err(Refused::Overhangs | Refused::InLine | Refused::NearGable) => {
                    prop_assert!(turned(&mixed), "over {:?}", mixed.outline);
                }
                // A gable along a side the outline turns in from, or a part between gables alone.
                Err(refused) => prop_assert!(
                    matches!(refused, Refused::Unbounded | Refused::Open)
                        && mixed.sides.iter().any(|side| side.kind == RoofSideKind::Gable),
                    "{refused:?} over {:?}",
                    mixed.outline
                ),
            }
            // All sloped alike: never refused but for overhangs turning an edge round.
            let hipped = roof(mixed.outline.clone(), vec![sloped(pitch, overhang, thickness); n]);
            match generated(&hipped) {
                Ok(built) => sound(&built, &hipped),
                Err(refused) => {
                    prop_assert_eq!(refused, Refused::Overhangs, "over {:?}", hipped.outline);
                    prop_assert!(turned(&hipped));
                }
            }
            // Each side its own pitch, overhang and thickness: the same, or two sides moving in line at different
            // speeds as the roof rises (parallel, the edge between them gone), where no roof is defined.
            let unlike: Vec<RoofSide> = (0..n).map(|k| sloped(own[k].0, own[k].1, own[k].2)).collect();
            let unlike = roof(mixed.outline.clone(), unlike);
            match generated(&unlike) {
                Ok(built) => sound(&built, &unlike),
                // Or an edge the overhangs close over before its eaves (its neighbours' faces not reaching them), which
                // the pushed lines alone do not show: refused for its overhangs too.
                Err(Refused::Overhangs | Refused::InLine) => {}
                Err(refused) => prop_assert_eq!(refused, Refused::Open, "over {:?}", unlike.outline),
            }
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
            for part in roofs(
                &level,
                Length::ZERO,
                &super::joined_roofs(&level, Length::ZERO, &[]),
                Colours(&[]),
            ) {
                whole.append(&part.mesh);
            }
            assert!(
                !whole.is_closed(1e-6),
                "clockwise {clockwise}: the roof has its hole"
            );
            let windows = super::slope_windows(
                &level,
                Length::ZERO,
                &super::joined_roofs(&level, Length::ZERO, &[]),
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

    /// `side` with `above` stacked over it: each `(height of the segment under it, kind, thickness)`.
    fn stacked(mut side: RoofSide, above: &[(f64, RoofSideKind)]) -> RoofSide {
        side.above = above
            .iter()
            .map(|&(under, kind)| crate::model::RoofSegment {
                under: Length::metres(under),
                kind,
                thickness: Length::metres(0.2),
            })
            .collect();
        side
    }

    fn slope(degrees: f64) -> RoofSideKind {
        RoofSideKind::Slope {
            pitch: Angle::degrees(degrees),
        }
    }

    /// A 10 × 8 rectangle, counter-clockwise from the origin: sides 0 and 2 the long ones.
    fn ten_by_eight(sides: &[RoofSide; 4]) -> Roof {
        roof(
            Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 8.0)),
            sides.to_vec(),
        )
    }

    fn assert_top(generated: &Generated, point: [f64; 2], height: f64, what: &str) {
        let top = top_at(generated, DVec2::from(point)).expect("a face over the point");
        assert!(
            (top - (BASE + height)).abs() < 1e-6,
            "{what} at {point:?}: {top} for {}",
            BASE + height
        );
    }

    #[test]
    fn a_segment_is_found_where_tapped_and_drawn_alone() {
        use super::{roof_segment, roof_segment_at, roof_segment_met};
        use crate::model::SheetFace;

        let tan = |degrees: f64| degrees.to_radians().tan();
        // A gambrel: the long sides 60° for 1.5 m, then 30°; gables at the ends.
        let long = stacked(sloped(60.0, 0.0, 0.2), &[(1.5, slope(30.0))]);
        let gambrel = ten_by_eight(&[long.clone(), gable(0.0), long, gable(0.0)]);
        let bend = 1.5 / tan(60.0);
        assert_eq!(
            roof_segment_at(&gambrel, DVec2::new(5.0, 0.5)),
            Some((0, 0))
        );
        assert_eq!(
            roof_segment_at(&gambrel, DVec2::new(5.0, 2.0)),
            Some((0, 1))
        );
        assert_eq!(
            roof_segment_at(&gambrel, DVec2::new(5.0, 7.5)),
            Some((2, 0))
        );
        assert_eq!(
            roof_segment_at(&gambrel, DVec2::new(5.0, 9.0)),
            None,
            "off the roof"
        );

        // Each band drawn alone, over its own stretch, with the very points the solid's side draws.
        let elevation = Length::metres(3.0);
        let lower = roof_segment(&gambrel, elevation, 0, 0).expect("generated");
        let upper = roof_segment(&gambrel, elevation, 0, 1).expect("generated");
        assert!(!lower.is_empty() && !upper.is_empty());
        assert!(
            lower.positions.iter().all(|p| p.y <= bend + 1e-9),
            "{lower:?}"
        );
        assert!(
            upper.positions.iter().all(|p| p.y >= bend - 1e-9),
            "{upper:?}"
        );
        let pieces = generated(&gambrel).expect("a gambrel").pieces(3.0);
        let (_, _, top) = pieces
            .iter()
            .find(|(side, face, _)| (*side, *face) == (0, SheetFace::Top))
            .expect("side 0's top");
        assert!(
            lower
                .positions
                .iter()
                .chain(&upper.positions)
                .all(|p| top.positions.contains(p)),
            "drawn again over the solid's own, exactly"
        );
        // A gable, a segment past the last: nothing to draw.
        assert!(
            roof_segment(&gambrel, elevation, 1, 0)
                .expect("generated")
                .is_empty()
        );
        assert!(
            roof_segment(&gambrel, elevation, 0, 2)
                .expect("generated")
                .is_empty()
        );

        // Met in space: the band whose top lies over the tap.
        assert_eq!(
            roof_segment_met(&gambrel, elevation, DVec3::new(5.0, 2.0, 0.0)),
            Some((0, 1))
        );
    }

    #[test]
    fn a_vertical_or_a_flat_roof_s_segment_is_found_and_drawn() {
        use super::{roof_segment, roof_segment_at, roof_segment_met};
        use crate::model::RoofFace;

        let tan = |degrees: f64| degrees.to_radians().tan();
        let elevation = Length::metres(3.0);
        // A Dutch gable's upright segment: its slab's face out, on the line where it took over.
        let end = stacked(
            sloped(35.0, 0.0, 0.2),
            &[(
                1.0,
                RoofSideKind::Slope {
                    pitch: RoofSideKind::UPRIGHT,
                },
            )],
        );
        let long = sloped(35.0, 0.0, 0.2);
        let dutch = ten_by_eight(&[long.clone(), end.clone(), long, end]);
        let upright = roof_segment(&dutch, elevation, 1, 1).expect("generated");
        let line = 10.0 - 1.0 / tan(35.0);
        assert!(!upright.is_empty());
        assert!(
            upright.positions.iter().all(|p| (p.x - line).abs() < 1e-9),
            "{upright:?}"
        );

        // Met in space: its slab where the tap falls in it.
        assert_eq!(
            roof_segment_met(
                &dutch,
                elevation,
                DVec3::new(line - 0.05, 4.0, 3.0 + BASE + 1.2)
            ),
            Some((1, 1))
        );

        // A flat roof's one face is every side's first segment, none found under a tap.
        let level = ten_by_eight(&[
            sloped(0.0, 0.3, 0.2),
            sloped(0.0, 0.3, 0.2),
            sloped(0.0, 0.3, 0.2),
            sloped(0.0, 0.3, 0.2),
        ]);
        for side in 0..4 {
            assert!(
                !roof_segment(&level, elevation, side, 0)
                    .expect("flat")
                    .is_empty()
            );
        }
        assert_eq!(roof_segment_at(&level, DVec2::new(5.0, 4.0)), None);

        // A roof keeping LH3D's faces draws those: no segment of ours.
        let mut imported = dutch;
        imported.imported_faces = vec![RoofFace {
            points: vec![DVec3::ZERO, DVec3::X, DVec3::Y],
            material: None,
        }];
        assert_eq!(roof_segment(&imported, elevation, 0, 0), None);
    }

    #[test]
    fn a_gambrel_a_mansard_a_jerkinhead_and_a_dutch_gable_are_generated() {
        let tan = |degrees: f64| degrees.to_radians().tan();
        // A gambrel: the long sides 60° for 1.5 m, then 30°; gables at the ends.
        let long = stacked(sloped(60.0, 0.0, 0.2), &[(1.5, slope(30.0))]);
        let gambrel = ten_by_eight(&[long.clone(), gable(0.0), long, gable(0.0)]);
        let built = generated(&gambrel).expect("a gambrel");
        sound(&built, &gambrel);
        let bend = 1.5 / tan(60.0);
        assert_top(
            &built,
            [5.0, 0.5],
            0.5 * tan(60.0),
            "the gambrel's lower slope",
        );
        assert_top(
            &built,
            [5.0, 2.0],
            1.5 + (2.0 - bend) * tan(30.0),
            "its upper slope",
        );
        // The two bands meet at their height, all along the bend.
        for x in [0.5, 5.0, 9.5] {
            let below = top_at(&built, DVec2::new(x, bend - 1e-4)).expect("below the bend");
            let above = top_at(&built, DVec2::new(x, bend + 1e-4)).expect("above it");
            assert!((below - (BASE + 1.5)).abs() < 1e-3 && (above - (BASE + 1.5)).abs() < 1e-3);
        }

        // A mansard: every side 70° for 2 m, then 20°.
        let side = stacked(sloped(70.0, 0.3, 0.2), &[(2.0, slope(20.0))]);
        let mansard = ten_by_eight(&[side.clone(), side.clone(), side.clone(), side]);
        let built = generated(&mansard).expect("a mansard");
        sound(&built, &mansard);
        assert_top(
            &built,
            [5.0, 0.5],
            0.5 * tan(70.0),
            "the mansard's lower slope",
        );
        assert_top(
            &built,
            [5.0, 2.0],
            2.0 + (2.0 - 2.0 / tan(70.0)) * tan(20.0),
            "its upper slope",
        );

        // A jerkinhead: the long sides 40°, the ends gables for 2 m, then hips at 40°.
        let end = stacked(gable(0.0), &[(2.0, slope(40.0))]);
        let long = sloped(40.0, 0.0, 0.2);
        let jerkinhead = ten_by_eight(&[long.clone(), end.clone(), long, end]);
        let built = generated(&jerkinhead).expect("a jerkinhead");
        sound(&built, &jerkinhead);
        assert_top(
            &built,
            [9.5, 4.0],
            2.0 + 0.5 * tan(40.0),
            "the jerkinhead's small hip",
        );
        assert_top(
            &built,
            [5.0, 4.0 - 1e-3],
            (4.0 - 1e-3) * tan(40.0),
            "its ridge",
        );
        assert_eq!(built.slabs, Vec::new(), "its gables are walls'");

        // A Dutch gable: every side 35° for 1 m, then the ends upright, the roof's own.
        let end = stacked(
            sloped(35.0, 0.0, 0.2),
            &[(
                1.0,
                RoofSideKind::Slope {
                    pitch: RoofSideKind::UPRIGHT,
                },
            )],
        );
        let long = sloped(35.0, 0.0, 0.2);
        let dutch = ten_by_eight(&[long.clone(), end.clone(), long, end]);
        let built = generated(&dutch).expect("a Dutch gable");
        sound(&built, &dutch);
        assert_top(&built, [9.5, 4.0], 0.5 * tan(35.0), "the Dutch gable's hip");
        assert_top(
            &built,
            [8.0, 4.0 - 1e-3],
            (4.0 - 1e-3) * tan(35.0),
            "its rakes over the gable",
        );
        assert_eq!(
            built.slabs.len(),
            2,
            "a vertical side of its own at each end"
        );
        let slabs = built.slab_pieces(0.0);
        assert!(slabs.iter().all(|(side, _, _)| [1, 3].contains(side)));
        // Each slab stands from the band's start up to the underside over its line, the rakes'.
        let (low, high) = slabs
            .iter()
            .flat_map(|(_, _, mesh)| &mesh.positions)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| {
                (low.min(p.z), high.max(p.z))
            });
        assert!((low - (BASE + 1.0)).abs() < 1e-9, "its foot at {low}");
        assert!(
            high < BASE + 4.0 * tan(35.0) && high > BASE + 2.0,
            "its head at {high}"
        );
    }

    #[test]
    fn a_hole_segment_leaves_its_band_open() {
        // A Dutch gable whose small gables are left open: no slab, the faces round the opening ending at it.
        let end = stacked(sloped(35.0, 0.0, 0.2), &[(1.0, RoofSideKind::Hole)]);
        let long = sloped(35.0, 0.0, 0.2);
        let open = ten_by_eight(&[long.clone(), end.clone(), long, end]);
        let built = generated(&open).expect("a Dutch gable left open");
        sound(&built, &open);
        assert_eq!(built.slabs, Vec::new());
        // The hip's top edge at the opening, and the rakes' over it, end there (both ends of the roof).
        let line = 1.0 / 35_f64.to_radians().tan();
        let at_line = |end: &super::End| {
            end.points
                .iter()
                .all(|p| (p.x - line).abs() < 1e-6 || (p.x - (10.0 - line)).abs() < 1e-6)
        };
        assert!(built.ends.len() >= 6, "{:?}", built.ends);
        assert!(built.ends.iter().all(at_line));
        assert!(built.ends.iter().any(|end| [1, 3].contains(&end.side)));
        assert!(built.ends.iter().any(|end| [0, 2].contains(&end.side)));
    }

    #[test]
    fn a_side_s_segments_out_of_range_are_refused() {
        let long = sloped(40.0, 0.0, 0.2);
        for (what, end) in [
            (
                "a gable over a slope",
                stacked(sloped(40.0, 0.0, 0.2), &[(1.0, RoofSideKind::Gable)]),
            ),
            ("a flat segment", stacked(gable(0.0), &[(1.0, slope(0.0))])),
            (
                "a segment of no height under it",
                stacked(gable(0.0), &[(0.0, slope(30.0))]),
            ),
            (
                "a segment at 80°",
                stacked(gable(0.0), &[(1.0, slope(80.0))]),
            ),
        ] {
            let roof = ten_by_eight(&[long.clone(), end.clone(), long.clone(), end]);
            assert_eq!(generated(&roof).err(), Some(Refused::Segment), "{what}");
        }
        // A flat roof takes none.
        let flat = stacked(sloped(0.0, 0.0, 0.2), &[(1.0, slope(30.0))]);
        let roof = ten_by_eight(&[flat.clone(), flat.clone(), flat.clone(), flat]);
        assert_eq!(generated(&roof).err(), Some(Refused::Segment));
        // A vertical side stands over another segment only: a side's first, it would be a gable.
        let mut upright = gable(0.0);
        upright.kind = slope(90.0);
        let roof = ten_by_eight(&[long.clone(), upright.clone(), long, upright]);
        assert_eq!(generated(&roof).err(), Some(Refused::Side));
    }

    #[test]
    fn sides_in_line_whose_upper_bands_differ_are_refused_by_name() {
        // The long south side split at its middle (lot 11d), one half given a gentler segment from a metre up: the
        // two lines part there, as sides in line of different pitches do (journal/D-008, R-new-skeleton).
        let outline = |off: f64| {
            Polygon::new(
                [[0.0, 0.0], [5.0, off], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0]]
                    .map(DVec2::from)
                    .to_vec(),
            )
        };
        let long = sloped(45.0, 0.0, 0.2);
        let sides = vec![
            stacked(long.clone(), &[(1.0, slope(20.0))]),
            long.clone(),
            long.clone(),
            long.clone(),
            long.clone(),
        ];
        for off in [0.0, 1e-9] {
            assert_eq!(
                generated(&roof(outline(off), sides.clone())).err(),
                Some(Refused::InLine),
                "the corner {off} m off the line"
            );
        }
        // Alike all the way up, they are one side.
        let both = stacked(long.clone(), &[(1.0, slope(20.0))]);
        let sides = vec![both.clone(), both, long.clone(), long.clone(), long];
        assert_eq!(generated(&roof(outline(0.0), sides)).err(), None);
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

        /// Over any simple outline (a star, as above), every side a mansard's, a slope of one pitch up to a height and a
        /// gentler or steeper one over it: built, closed, its top covering its eaves once, never below the lowest of
        /// its first bands' planes; or refused for overhangs that turn an edge round (the bands meeting at their heights
        /// is `a_gambrel_a_mansard_a_jerkinhead_and_a_dutch_gable_are_generated`'s). Each side its own second segment, or none, or a
        /// hole or a vertical side over its first: built as sound, or refused where the bands' lines run in line, or
        /// nearly, at different speeds (by name, `InLine`, `NearGable`) or enclose a part that never closes
        /// (journal/D-008, R-new-bands).
        #[test]
        fn a_roof_of_segments_over_any_simple_outline_is_closed(
            corners in proptest::collection::vec((0.0f64..1.0, 2.0f64..9.0), 3..12),
            (lower, upper, height) in (20.0f64..70.0, 5.0f64..60.0, 0.2f64..3.0),
            own in proptest::collection::vec((0u8..4, 5.0f64..60.0, 0.2f64..3.0), 12),
            overhang in 0.0f64..0.5,
        ) {
            let mut corners = corners;
            corners.sort_by(|a, b| a.0.total_cmp(&b.0));
            let points: Vec<DVec2> = corners
                .iter()
                .map(|&(turn, reach)| DVec2::from_angle(turn * std::f64::consts::TAU) * reach)
                .collect();
            let outline = Polygon::new(points);
            prop_assume!(outline.points().len() >= 3 && outline.is_simple());
            let n = outline.points().len();
            let mansard = roof(
                outline.clone(),
                vec![stacked(sloped(lower, overhang, 0.2), &[(height, slope(upper))]); n],
            );
            match generated(&mansard) {
                Ok(built) => {
                    sound(&built, &mansard);
                    // Wherever the top lies at the band's height, both bands give it there.
                    for point in samples(&built.eaves) {
                        if let Some(top) = top_at(&built, point) {
                            prop_assert!(top >= BASE - overhang * lower.to_radians().tan() - 1e-6);
                        }
                    }
                }
                Err(refused) => prop_assert_eq!(refused, Refused::Overhangs, "over {:?}", outline),
            }
            let sides: Vec<RoofSide> = (0..n)
                .map(|k| {
                    let (kind, pitch, height) = own[k];
                    let first = sloped(lower, overhang, 0.2);
                    match kind {
                        0 => first,
                        1 => stacked(first, &[(height, slope(pitch))]),
                        2 => stacked(first, &[(height, RoofSideKind::Hole)]),
                        _ => stacked(first, &[(height, RoofSideKind::Slope { pitch: RoofSideKind::UPRIGHT })]),
                    }
                })
                .collect();
            let mixed = roof(outline.clone(), sides);
            match generated(&mixed) {
                Ok(built) => sound(&built, &mixed),
                Err(refused) => prop_assert!(
                    matches!(
                        refused,
                        Refused::Overhangs
                            | Refused::Open
                            | Refused::Unbounded
                            | Refused::InLine
                            | Refused::NearGable
                    ),
                    "{refused:?} over {:?}",
                    outline
                ),
            }
        }
    }

    #[test]
    fn a_line_changing_speed_sweeps_a_face_of_its_own() {
        // A square of 4 m, every edge moving at 1 until 1, then at 2 (a mansard's gentler slope over a steeper):
        // eight faces, the four first ones trapezia 1 m deep, the four others the triangles inside them.
        let square: Vec<DVec2> = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]
            .map(DVec2::from)
            .to_vec();
        let changes: Vec<super::Change> = (0..4)
            .map(|edge| super::Change {
                time: 1.0,
                edge,
                speed: 2.0,
            })
            .collect();
        let banded = super::banded(&square, &[1.0; 4], &changes, None).expect("a square");
        assert_eq!(banded.lines.len(), 8);
        let areas: Vec<f64> = banded
            .faces
            .iter()
            .map(|faces| {
                faces
                    .iter()
                    .map(|face| crate::plan::shapes::signed_area(face))
                    .sum()
            })
            .collect();
        for k in 0..4 {
            assert!(
                (areas[k] - 3.0).abs() < 1e-9,
                "a trapezium of 3 m²: {}",
                areas[k]
            );
            assert!(
                (areas[4 + k] - 1.0).abs() < 1e-9,
                "a triangle of 1 m²: {}",
                areas[4 + k]
            );
            assert_eq!(
                (banded.lines[4 + k].edge, banded.lines[4 + k].since),
                (k, 1.0)
            );
        }
    }

    /// How far from where two roofs meet a join cuts them, metres: the region dropped is widened, its bevelled corners
    /// by up to twice that.
    const CUT: f64 = 2.0 * super::WIDENING;

    /// A roof over the rectangle from `low` to `high`, of `shape` at `degrees`, its base `base` above its level's floor,
    /// overhanging 0.4 m, 0.25 m thick, its ridges left as the template makes them.
    fn template(
        low: [f64; 2],
        high: [f64; 2],
        shape: crate::roofing::RoofShape,
        degrees: f64,
        base: f64,
    ) -> Roof {
        crate::roofing::over(
            Id::from_u128(1),
            Polygon::rectangle(DVec2::from(low), DVec2::from(high) - DVec2::from(low)),
            Length::metres(base),
            &crate::roofing::RoofSettings {
                shape,
                pitch: Angle::degrees(degrees),
                overhang: Length::metres(0.4),
                thickness: Length::metres(0.25),
                turned: false,
                level_ridges: false,
            },
        )
    }

    /// Each of two roofs, of levels at `elevations`, joined to the other.
    fn joined_pair(a: &Roof, b: &Roof, elevations: [f64; 2]) -> (Generated, Generated) {
        let (first, second) = (generated(a).expect("built"), generated(b).expect("built"));
        (
            super::joined(
                first.clone(),
                elevations[0],
                &[(&second, elevations[1], false)],
            ),
            super::joined(second, elevations[1], &[(&first, elevations[0], true)]),
        )
    }

    /// Whether a face of `faces` holds `point` inside it.
    fn covered(faces: &[super::Face], point: DVec2) -> bool {
        faces.iter().any(|face| {
            Polygon::new(face.shape.outline.clone()).contains(point)
                && !face
                    .shape
                    .holes
                    .iter()
                    .any(|hole| Polygon::new(hole.clone()).contains(point))
        })
    }

    /// Every corner of `faces`.
    fn corners(faces: &[super::Face]) -> Vec<DVec2> {
        faces
            .iter()
            .flat_map(|face| face.shape.contours().flatten().copied())
            .collect()
    }

    /// Whether its solid closes, and its parts (its slabs among them) turn their triangles as their normals.
    fn closed(roof: &Generated) -> bool {
        let mut parts = super::Mesh::default();
        for (_, _, piece) in roof.pieces(0.0) {
            parts.append(&piece);
        }
        roof.mesh(0.0).is_closed(super::ON) && parts.normals_agree()
    }

    #[test]
    fn a_wing_s_roof_running_into_the_main_slope_stops_at_their_valley() {
        use crate::roofing::RoofShape;
        // A main gable roof over 10 by 8 m, its ridge along `x`; a wing 4 m wide running north from inside it, its
        // ridge along `y`, lower: its slopes meet the main north slope along y = 11 - x and y = x + 1.
        let main = template([0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, BASE);
        let wing = template([3.0, 4.0], [7.0, 14.0], RoofShape::Gable, 35.0, BASE);
        let (main_joined, wing_joined) = joined_pair(&main, &wing, [0.0, 0.0]);
        assert!(closed(&main_joined) && closed(&wing_joined));
        // The wing stops at the valley, its ridge running into the main slope at (5, 6).
        for corner in corners(&wing_joined.top) {
            assert!(
                corner.y > (11.0 - corner.x).max(corner.x + 1.0) - CUT,
                "{corner}"
            );
        }
        assert!(
            corners(&wing_joined.top)
                .iter()
                .any(|c| c.distance(DVec2::new(5.0, 6.0)) < CUT)
        );
        // The main slope gives way to the wing beyond the valley, and stays elsewhere.
        assert!(!covered(&main_joined.top, DVec2::new(5.0, 7.5)));
        assert!(covered(&main_joined.top, DVec2::new(5.0, 5.0)));
        assert!(covered(&main_joined.top, DVec2::new(1.0, 7.5)));
        // The two tops meet: the valley's points are both roofs'.
        assert!(
            corners(&main_joined.top)
                .iter()
                .any(|c| c.distance(DVec2::new(5.0, 6.0)) < CUT)
        );
    }

    #[test]
    fn a_porch_roof_under_higher_eaves_is_cut_by_them() {
        use crate::roofing::RoofShape;
        // A main gable roof whose south eaves, 0.4 m past y = 0, stand from about 2.92 to 3.22 m; a lean-to porch
        // south of it rising north at 10°, reaching 2.96 m at those eaves: it runs into them and stops there.
        let main = template([0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, 3.5);
        let porch = template([3.0, -3.0], [7.0, 0.0], RoofShape::Shed, 10.0, BASE);
        let (main_joined, porch_joined) = joined_pair(&main, &porch, [0.0, 0.0]);
        assert!(closed(&main_joined) && closed(&porch_joined));
        for corner in corners(&porch_joined.top) {
            assert!(corner.y < -0.4 + CUT, "{corner}");
        }
        assert!(covered(&porch_joined.top, DVec2::new(5.0, -1.0)));
        assert_eq!(main_joined, generated(&main).unwrap());
        // On levels of their own: the porch's a storey lower, its base as high above the ground.
        let lower = template([3.0, -3.0], [7.0, 0.0], RoofShape::Shed, 10.0, BASE - 2.0);
        let (_, porch_joined) = joined_pair(&main, &lower, [0.0, 2.0]);
        assert!(corners(&porch_joined.top).iter().all(|c| c.y < -0.4 + CUT));
    }

    #[test]
    fn roofs_apart_are_untouched() {
        use crate::roofing::RoofShape;
        let main = template([0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, BASE);
        // Apart in plan.
        let shed = template([20.0, 0.0], [24.0, 3.0], RoofShape::Shed, 10.0, BASE);
        // Over the main roof, wholly above its top (a cupola's), and wholly under its underside (in its attic).
        let cupola = template([4.0, 3.0], [6.0, 5.0], RoofShape::Hip, 35.0, 6.0);
        let attic = template([4.0, 3.0], [6.0, 5.0], RoofShape::Hip, 20.0, 0.5);
        for other in [&shed, &cupola, &attic] {
            let (main_joined, other_joined) = joined_pair(&main, other, [0.0, 0.0]);
            assert_eq!(main_joined, generated(&main).unwrap());
            assert_eq!(other_joined, generated(other).unwrap());
        }
    }

    #[test]
    fn every_template_joined_to_a_main_roof_stays_closed() {
        use crate::roofing::RoofShape;
        // Found at 11i's review: the overlay's rounding left bridges of no width along the eaves, and edges of no height.
        // A join that would not close falls back to the roofs crossing (`joined`): rare, checked as such.
        let (mut joins, mut fallbacks) = (0, 0);
        for main_shape in RoofShape::ALL {
            let main = template([0.0, 0.0], [10.0, 8.0], main_shape, 35.0, BASE);
            let Ok(main_built) = generated(&main) else {
                continue;
            };
            for shape in RoofShape::ALL {
                for (low, size, base) in [
                    ([3.0, 4.0], [4.0, 10.0], 2.5),
                    ([2.0, 5.0], [3.0, 6.0], 2.0),
                    ([-2.0, 2.0], [5.0, 4.0], 2.8),
                    ([6.5, -3.0], [4.0, 6.0], 1.5),
                    ([3.0, -3.0], [4.0, 3.0], 3.0),
                    ([1.0, 1.0], [8.0, 6.0], 3.2),
                    ([8.0, 6.0], [5.0, 5.0], 2.2),
                ] {
                    for pitch in [20.0, 35.0, 50.0] {
                        let high = [low[0] + size[0], low[1] + size[1]];
                        let other = template(low, high, shape, pitch, base);
                        let Ok(other_built) = generated(&other) else {
                            continue;
                        };
                        for (own, cover, yields) in [
                            (&main_built, &other_built, false),
                            (&other_built, &main_built, true),
                        ] {
                            let cut = super::cut_by(own, 0.0, &[(cover, 0.0, yields)]);
                            if cut != *own {
                                joins += 1;
                                let made = super::joined(own.clone(), 0.0, &[(cover, 0.0, yields)]);
                                assert!(
                                    closed(&made),
                                    "{main_shape:?} and {shape:?} at {low:?}, {size:?}, {pitch}°"
                                );
                                if made == *own {
                                    fallbacks += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(joins > 1000, "{joins} joins");
        // One in 2,739 when written: a sliver along a hip, its corners two micrometres apart.
        assert!(
            fallbacks * 200 < joins,
            "{fallbacks} of {joins} joins not made"
        );
    }

    #[test]
    fn a_roof_crossing_two_roofs_is_cut_by_both() {
        use crate::roofing::RoofShape;
        // A long porch under the eaves of two main roofs side by side, apart: cut along both eaves, whole between.
        let west = template([0.0, 0.0], [8.0, 8.0], RoofShape::Gable, 35.0, 3.5);
        let east = template([12.0, 0.0], [20.0, 8.0], RoofShape::Gable, 35.0, 3.5);
        let porch = template([2.0, -3.0], [18.0, 0.0], RoofShape::Shed, 10.0, BASE);
        let [west, east, porch] =
            [&west, &east, &porch].map(|roof| generated(roof).expect("built"));
        let cut = super::joined(
            porch.clone(),
            0.0,
            &[(&west, 0.0, false), (&east, 0.0, false)],
        );
        assert!(closed(&cut));
        assert!(!covered(&cut.top, DVec2::new(4.0, 0.0)));
        assert!(!covered(&cut.top, DVec2::new(16.0, 0.0)));
        assert!(covered(&cut.top, DVec2::new(10.0, 0.0)));
        assert!(covered(&cut.top, DVec2::new(4.0, -1.0)));
    }

    #[test]
    fn a_window_on_a_slope_another_roof_took_is_not_drawn() {
        use crate::roofing::RoofShape;
        // The porch of `a_porch_roof_under_higher_eaves_is_cut_by_them`, a window high on its slope, under the eaves.
        let main = template([0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, 3.5);
        let mut porch = template([3.0, -3.0], [7.0, 0.0], RoofShape::Shed, 10.0, BASE);
        // From 2.75 m up its slope, its outline's edge at y = -3: from about y = -0.29 to 0.10, past the eaves at -0.4.
        porch.sides[0].windows.push(crate::model::SlopeWindow {
            id: Id::from_u128(9),
            name: String::new(),
            offset: DVec2::new(1.5, 2.75),
            size: DVec2::new(0.6, 0.4),
            asset: None,
        });
        assert!(
            super::generated(&porch).is_ok(),
            "the window lies on the slope"
        );
        let level = crate::model::Level {
            roofs: vec![main, porch],
            ..crate::model::Level::default()
        };
        let drawn = super::slope_windows(
            &level,
            Length::ZERO,
            &super::joined_roofs(&level, Length::ZERO, &[]),
            &roof_window_kit(),
            Colours(&[]),
        );
        assert_eq!(drawn.len(), 0);
        let alone = crate::model::Level {
            roofs: vec![level.roofs[1].clone()],
            ..crate::model::Level::default()
        };
        let drawn = super::slope_windows(
            &alone,
            Length::ZERO,
            &super::joined_roofs(&alone, Length::ZERO, &[]),
            &roof_window_kit(),
            Colours(&[]),
        );
        assert_ne!(drawn.len(), 0);
    }

    #[test]
    fn an_end_partly_under_another_roof_is_cut_with_it() {
        use crate::roofing::RoofShape;
        // Found at 11i's review: a Dutch gable's ends (its gable standing on its hip) crossing the main roof's eaves.
        let main = template([0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, BASE);
        let wing = template([8.0, 6.0], [13.0, 11.0], RoofShape::DutchGable, 20.0, 2.2);
        let (main, wing) = (generated(&main).unwrap(), generated(&wing).unwrap());
        assert!(!wing.ends.is_empty(), "a Dutch gable has ends");
        let cut = super::cut_by(&wing, 0.0, &[(&main, 0.0, false)]);
        assert_ne!(cut, wing);
        assert!(closed(&cut));
        for end in &cut.ends {
            let middle = end.points[0].truncate().midpoint(end.points[1].truncate());
            assert!(!super::inside(&cut.dropped, middle), "{end:?}");
        }
    }

    #[test]
    fn roofs_sharing_a_slope_draw_it_once() {
        use crate::roofing::RoofShape;
        // The user's check of 11i: two hipped roofs of one level, their south sides on one line at one pitch, the
        // slope they share drawn by both, flickering in the 3D view. Where their faces lie in one plane, one yields.
        let west = template([-5.0, -3.0], [0.0, 3.0], RoofShape::Hip, 35.0, BASE);
        let east = template([-2.0, -3.0], [5.0, 0.0], RoofShape::Hip, 35.0, BASE);
        let (west, east) = joined_pair(&west, &east, [0.0, 0.0]);
        assert!(closed(&west) && closed(&east));
        // On the slope they share, one of them only.
        for point in [DVec2::new(-1.0, -3.2), DVec2::new(-1.0, -2.6)] {
            assert!(
                covered(&west.top, point) != covered(&east.top, point),
                "{point}: west {}, east {}",
                covered(&west.top, point),
                covered(&east.top, point)
            );
        }
        // Elsewhere, each its own.
        assert!(covered(&west.top, DVec2::new(-4.0, 0.0)));
        assert!(covered(&east.top, DVec2::new(4.0, -1.5)));
    }

    /// A hipped roof at 35° over the rectangle from `low` to `high`, its base [`BASE`] up, named `id`.
    fn hipped(low: [f64; 2], high: [f64; 2], id: u128) -> Roof {
        let mut roof = template(low, high, crate::roofing::RoofShape::Hip, 35.0, BASE);
        roof.id = Id::from_u128(id);
        roof
    }

    #[test]
    fn the_roof_yielding_a_shared_slope_yields_it_with_a_window_on_it() {
        // Found at the review of the fix: a roof with a window on a slope, open where the window's lining is drawn
        // apart, was never joined.
        let west = hipped([-5.0, -3.0], [0.0, 3.0], 1);
        let mut east = hipped([-2.0, -3.0], [5.0, 0.0], 2);
        east.sides[0].windows.push(crate::model::SlopeWindow {
            id: Id::from_u128(9),
            name: String::new(),
            offset: DVec2::new(5.0, 0.6),
            size: DVec2::new(0.6, 0.8),
            asset: None,
        });
        let level = crate::model::Level {
            roofs: vec![east, west],
            ..crate::model::Level::default()
        };
        let joined = super::joined_roofs(&level, Length::ZERO, &[]);
        let [east, west] = [0, 1].map(|k| joined.0[k].clone().expect("built"));
        assert!(
            !covered(&east.top, DVec2::new(-1.0, -2.6)),
            "the greater identifier yields"
        );
        assert!(covered(&west.top, DVec2::new(-1.0, -2.6)));
        assert!(covered(&east.top, DVec2::new(4.0, -1.5)));
    }

    #[test]
    fn three_roofs_sharing_a_slope_leave_it_to_one() {
        // Found at the review of the fix: yielding by order on a level and by identifier across levels let three
        // roofs all yield. By identifier alone, one draws it.
        let a = hipped([-5.0, -3.0], [0.0, 3.0], 3);
        let b = hipped([-2.0, -3.0], [5.0, 0.0], 1);
        let c = hipped([-3.0, -3.0], [1.0, 2.0], 2);
        let one = crate::model::Level {
            roofs: vec![a.clone(), b.clone()],
            ..crate::model::Level::default()
        };
        let other = crate::model::Level {
            roofs: vec![c.clone()],
            ..crate::model::Level::default()
        };
        let first = super::joined_roofs(&one, Length::ZERO, &[(&c, 0.0)]);
        let second = super::joined_roofs(&other, Length::ZERO, &[(&a, 0.0), (&b, 0.0)]);
        let tops: Vec<&Generated> = first.0.iter().chain(&second.0).flatten().collect();
        assert_eq!(tops.len(), 3);
        for point in [DVec2::new(-1.0, -2.9), DVec2::new(-0.5, -3.2)] {
            let drawing = tops.iter().filter(|roof| covered(&roof.top, point)).count();
            assert_eq!(drawing, 1, "{point}");
        }
    }

    #[test]
    fn slopes_a_hair_apart_are_drawn_once() {
        // Found at the review of the fix: two pitches a ten-millionth of a degree apart, neither one plane nor one
        // above the other, were drawn by both.
        let west = hipped([-5.0, -3.0], [0.0, 3.0], 1);
        let mut east = hipped([-2.0, -3.0], [5.0, 0.0], 2);
        east = crate::roofing::over(
            east.id,
            east.outline.clone(),
            east.base,
            &crate::roofing::RoofSettings {
                shape: crate::roofing::RoofShape::Hip,
                pitch: Angle::degrees(35.0 + 1e-7),
                overhang: Length::metres(0.4),
                thickness: Length::metres(0.25),
                turned: false,
                level_ridges: false,
            },
        );
        let level = crate::model::Level {
            roofs: vec![west, east],
            ..crate::model::Level::default()
        };
        let joined = super::joined_roofs(&level, Length::ZERO, &[]);
        let tops: Vec<&Generated> = joined.0.iter().flatten().collect();
        for x in [-1.5, -1.0, -0.5] {
            for y in [-3.3, -3.0, -2.8, -2.6] {
                let point = DVec2::new(x, y);
                let drawing = tops.iter().filter(|roof| covered(&roof.top, point)).count();
                assert_eq!(drawing, 1, "{point}");
            }
        }
    }
}
