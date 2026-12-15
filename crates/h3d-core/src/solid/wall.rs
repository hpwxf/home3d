//! Walls in 3D (journal/D-008, R4): each wall's joined footprint (journal/D-007) extruded from the level's floor to
//! its sloping top, less every opening of the level that crosses it, its own or a neighbour's, as the plan's merged
//! outline is cut (journal/D-007). The wall is built in horizontal bands, between the floor, the sills and heads of
//! the openings crossing it, and its top: in each band its plan is the footprint less the openings that span the
//! band, each a rectangle through the wall (the plan's cut), extruded as a closed prism. Bands meet face to face; the
//! faces between them lie inside the wall but where an opening is above or below (a head, a sill).

use glam::{DVec2, DVec3};

use crate::floors::Floors;
use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{Level, MaterialSlot, Opening, Wall, WallFace};
use crate::plan::shapes::{difference, intersection, signed_area};
use crate::plan::{Footprint, Shape, cut, flush, footprints};
use crate::units::Length;

use super::mesh::{Frame, Mesh, reversed, snapped, triangles};
use super::{Colours, Part, Surface};

/// An edge shorter than this, metres, rises as no face.
const DEGENERATE: f64 = 1e-9;

/// Heights closer than this, metres, are one: LH3D writes some sills a few hundredths of a micrometre off the floor.
const SAME_HEIGHT: f64 = 1e-6;

/// Closer than this, metres, an edge of a band lies on an edge of the footprint, and takes its surface.
const ON: f64 = 1e-6;

/// An opening crossing less of a footprint than this, square metres, does not cut it.
const NO_AREA: f64 = 1e-9;

/// An opening's cut: its box through its wall in plan, and its heights above the level's floor.
struct Cut {
    /// The wall the opening is in.
    wall: Id,
    /// Through its own wall, a little beyond both faces (the plan's cut), so that no edge of the cut lies along
    /// a face.
    plan: Vec<DVec2>,
    /// Between its own wall's faces, for the walls it reaches into: a neighbour's material in front of the
    /// opening goes (a long mitre's), a wall standing against a face keeps its end.
    flush: Vec<DVec2>,
    /// The plan's box of `plan`, to skip the walls it is far from.
    bounds: (DVec2, DVec2),
    sill: f64,
    head: f64,
}

/// A roof's underside a wall may rise to (journal/D-005, R-new-bound), as [`super::roof::underside_faces`] gives it,
/// its heights from the floor of the wall's level.
#[derive(Debug, Clone)]
pub(super) struct Under {
    /// The roof.
    pub(super) roof: Id,
    /// Its underside's faces: each region in plan, its height over the plan's origin and its rise per metre.
    pub(super) faces: Vec<(Shape, f64, DVec2)>,
}

/// The parts of every wall of `level`, whose floor stands at `elevation`: per wall, its two faces, its edges and
/// its reveals. A wall beside a lowered room of a split level, `floors`, goes down to its floor
/// ([`Floors::foot`]); a wall rising to one of the roofs `over` (of its level, or of the level above), up to its
/// underside where that lies over it.
pub(super) fn walls(
    level: &Level,
    elevation: Length,
    floors: Option<&Floors>,
    colours: Colours<'_>,
    over: &[Under],
) -> Vec<Part> {
    let cuts: Vec<Cut> = level
        .openings
        .iter()
        .filter_map(|opening| {
            let extent = opening.extent()?;
            let wall = level.wall(opening.wall)?;
            // Wholly past its wall's ends, it is in no wall (`validate` says so), and cuts none.
            if !opening.lies_along(wall) {
                return None;
            }
            let plan = cut(wall, opening)?;
            let flush = flush(wall, opening)?;
            let bounds = plan
                .iter()
                .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(l, h), &p| {
                    (l.min(p), h.max(p))
                });
            Some(Cut {
                wall: wall.id,
                plan,
                flush,
                bounds,
                // A doorway of a split level is the slab's, at its floor: its wall is open under it down to its
                // foot, so that no face of the wall lies on the doorway's floor.
                sill: match floors {
                    Some(floors) if floors.is_doorway(opening.id) => floors.foot(wall.id),
                    _ => extent.sill.in_metres(),
                },
                head: extent.head.in_metres(),
            })
        })
        .collect();
    let mut parts = Vec::new();
    for footprint in footprints(&level.walls) {
        let Some(wall) = level.wall(footprint.wall) else {
            continue;
        };
        let own: Vec<&Opening> = level
            .openings
            .iter()
            .filter(|o| o.wall == wall.id)
            .collect();
        let foot = floors.map_or(0.0, |floors| floors.foot(wall.id));
        let under = wall
            .roof
            .and_then(|roof| over.iter().find(|under| under.roof == roof));
        parts.extend(solid(
            wall,
            &footprint,
            (&cuts, &own),
            (elevation.in_metres(), foot),
            (colours, under),
        ));
    }
    parts
}

/// The wall's top, as a plane over the plan: the height above the level's floor at any point, the slope from
/// `height_start` to `height_end` carried along the axis and across it unchanged; or a roof's underside's.
#[derive(Clone)]
struct Top {
    start: DVec2,
    height: f64,
    /// The rise per metre along the plan, a horizontal vector.
    gradient: DVec2,
}

impl Top {
    fn of(wall: &Wall) -> Self {
        Self::through((wall.start, wall.height_start), (wall.end, wall.height_end))
    }

    /// The plane through two points of an axis at their heights, carried across it unchanged.
    fn through((start, height): (DVec2, Length), (end, other): (DVec2, Length)) -> Self {
        let length = start.distance(end);
        let rise = (other - height).in_metres();
        Self {
            start,
            height: height.in_metres(),
            gradient: (end - start).normalize_or_zero() * (rise / length),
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

/// What a wall's faces are, as they are built.
#[derive(Default)]
struct Faces {
    right: Mesh,
    left: Mesh,
    edges: Mesh,
    top: Mesh,
    reveals: Mesh,
}

impl Faces {
    fn of(&mut self, surface: Surface) -> &mut Mesh {
        match surface {
            Surface::WallFace(WallFace::Right) => &mut self.right,
            Surface::WallFace(WallFace::Left) => &mut self.left,
            Surface::Reveal => &mut self.reveals,
            Surface::WallTop => &mut self.top,
            _ => &mut self.edges,
        }
    }
}

/// The lid of a band's prism: level, or the wall's sloping top.
#[derive(Clone, Copy)]
enum Lid {
    Level(f64),
    Top,
}

/// One wall's solid: its bands, each a prism of the footprint less the cuts spanning it, from its `foot` (metres
/// above the level's `floor`, zero but beside a lowered room) to its top.
fn solid(
    wall: &Wall,
    footprint: &Footprint,
    (cuts, own): (&[Cut], &[&Opening]),
    (floor, foot): (f64, f64),
    (colours, under): (Colours<'_>, Option<&Under>),
) -> Vec<Part> {
    let outline = tagged(footprint);
    let points: Vec<DVec2> = outline.iter().map(|&(point, _)| point).collect();
    let mut faces = Faces::default();
    let mut lowest = f64::INFINITY;
    for (top, piece) in tops(wall, &points, under) {
        let low = bands(
            &mut faces,
            wall.id,
            (&top, &piece),
            cuts,
            (floor, foot),
            &outline,
        );
        lowest = lowest.min(low);
    }
    for opening in own {
        spandrels(&mut faces, wall, opening, (lowest, floor));
    }
    parts(wall, faces, colours)
}

/// The footprint `points` under each plane of the wall's top: under the roof it rises to, `under`, each piece under a
/// face of the roof's underside up to that face's plane, the rest as its stored top gives ([`halves`]); pieces side
/// by side, their sides inside the wall facing each other (journal/D-008, R-new-walltop).
fn tops(wall: &Wall, points: &[DVec2], under: Option<&Under>) -> Vec<(Top, Vec<DVec2>)> {
    let Some(under) = under.filter(|under| !under.faces.is_empty()) else {
        return halves(wall, points);
    };
    let footprint = vec![points.to_vec()];
    // The points the booleans would find a hair off: the footprint's, the faces', and where their edges cross.
    let mut exact: Vec<DVec2> = points.to_vec();
    for (shape, _, _) in &under.faces {
        for contour in shape.contours() {
            exact.extend(contour);
            for i in 0..contour.len() {
                let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
                for k in 0..points.len() {
                    if let Some(x) = crossing((a, b), (points[k], points[(k + 1) % points.len()])) {
                        exact.push(x);
                    }
                }
            }
        }
    }
    let mut pieces = Vec::new();
    for (shape, origin, slope) in &under.faces {
        let top = Top {
            start: DVec2::ZERO,
            height: *origin,
            gradient: *slope,
        };
        let within = snapped(
            intersection(&footprint, std::slice::from_ref(&shape.outline)),
            &exact,
        );
        let outlines: Vec<Vec<DVec2>> = within.into_iter().map(|piece| piece.outline).collect();
        for piece in snapped(difference(&outlines, &shape.holes), &exact) {
            if piece.area() > NO_AREA {
                pieces.push((top.clone(), piece.outline));
            }
        }
    }
    let covered: Vec<Vec<DVec2>> = under
        .faces
        .iter()
        .map(|(shape, _, _)| shape.outline.clone())
        .collect();
    for rest in snapped(difference(&footprint, &covered), &exact) {
        if rest.area() > NO_AREA {
            pieces.extend(halves(wall, &rest.outline));
        }
    }
    pieces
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

/// The footprint `points` under each plane of the wall's stored top: whole under one, or cut across the axis at the apex
/// into the half under the rise to it and the half under the fall from it (journal/D-005, R24). The cut's
/// sides, inside the wall, face each other.
fn halves(wall: &Wall, points: &[DVec2]) -> Vec<(Top, Vec<DVec2>)> {
    let Some(apex) = wall.apex_within() else {
        return vec![(Top::of(wall), points.to_vec())];
    };
    let direction = wall.direction();
    let along = apex.along.in_metres();
    let peak = wall.start + direction * along;
    let beyond = |p: DVec2| (p - wall.start).dot(direction) - along;
    [
        (
            Top::through((wall.start, wall.height_start), (peak, apex.height)),
            clip(points, |p| -beyond(p)),
        ),
        (
            Top::through((peak, apex.height), (wall.end, wall.height_end)),
            clip(points, beyond),
        ),
    ]
    .into_iter()
    .filter(|(_, piece)| piece.len() >= 3)
    .collect()
}

/// The part of the polygon `polygon` where `inside` is not negative, cut along the line where it is zero (linear in
/// the plan).
fn clip(polygon: &[DVec2], inside: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(polygon.len() + 2);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (fa, fb) = (inside(a), inside(b));
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa >= 0.0) != (fb >= 0.0) {
            out.push(a + (b - a) * (fa / (fa - fb)));
        }
    }
    out
}

/// The bands of the footprint `points` under one plane of the wall's top `top`, each a prism less the cuts spanning
/// it, from the `foot` up, put in `faces`; the lowest top over them, for the spandrels.
fn bands(
    faces: &mut Faces,
    wall: Id,
    (top, points): (&Top, &[DVec2]),
    cuts: &[Cut],
    (floor, foot): (f64, f64),
    outline: &[(DVec2, Surface)],
) -> f64 {
    let tops = points.iter().map(|&p| top.at(p));
    let (lowest, highest) = tops.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), t| {
        (l.min(t), h.max(t))
    });
    let (low, high) = points
        .iter()
        .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(l, h), &p| {
            (l.min(p), h.max(p))
        });
    // Each cut as it cuts this wall: its own through it, a neighbour's to that wall's faces.
    let crossing: Vec<(&Cut, &Vec<DVec2>)> = cuts
        .iter()
        .filter(|cut| cut.head > SAME_HEIGHT && cut.sill < highest - SAME_HEIGHT)
        .filter(|cut| cut.bounds.0.cmple(high).all() && cut.bounds.1.cmpge(low).all())
        .map(|cut| {
            (
                cut,
                if cut.wall == wall {
                    &cut.plan
                } else {
                    &cut.flush
                },
            )
        })
        .filter(|(_, rectangle)| {
            intersection(&[points.to_vec()], std::slice::from_ref(*rectangle))
                .iter()
                .map(Shape::area)
                .sum::<f64>()
                > NO_AREA
        })
        .collect();
    // The heights where the wall's plan changes, its foot first and its top last.
    let mut heights = vec![foot];
    let mut within: Vec<f64> = crossing
        .iter()
        .flat_map(|(cut, _)| [cut.sill, cut.head])
        .filter(|&z| z > foot + SAME_HEIGHT && z < highest - SAME_HEIGHT)
        .collect();
    within.sort_by(f64::total_cmp);
    for z in within {
        if heights.last().is_none_or(|&last| z - last > SAME_HEIGHT) {
            heights.push(z);
        }
    }
    heights.push(highest);

    let sloping = highest - lowest > SAME_HEIGHT;
    for band in heights.windows(2) {
        let (z0, z1) = (band[0], band[1]);
        let mut spanning: Vec<Vec<DVec2>> = crossing
            .iter()
            .filter(|(cut, _)| cut.sill <= z0 + SAME_HEIGHT && cut.head >= z1 - SAME_HEIGHT)
            .map(|(_, rectangle)| (*rectangle).clone())
            .collect();
        // Where the top is over the band, its lid is level; where the top crosses the band, the top is its lid.
        let mut level = spanning.clone();
        level.extend(half(top, z1, points, false));
        let lid = if (z1 - highest).abs() < SAME_HEIGHT && !sloping {
            Lid::Top
        } else {
            Lid::Level(z1)
        };
        for shape in exact_difference(points, &level) {
            prism(faces, &shape, (z0, lid), (top, floor), outline);
        }
        if sloping && lowest < z1 {
            spanning.extend(half(top, z1, points, true));
            spanning.extend(half(top, z0, points, false));
            for shape in exact_difference(points, &spanning) {
                prism(faces, &shape, (z0, Lid::Top), (top, floor), outline);
            }
        }
    }

    lowest
}

/// A wall's parts, each surface in its material.
fn parts(wall: &Wall, faces: Faces, colours: Colours<'_>) -> Vec<Part> {
    let materials = wall.materials;
    [
        (
            Surface::WallFace(WallFace::Right),
            faces.right,
            materials.right,
        ),
        (
            Surface::WallFace(WallFace::Left),
            faces.left,
            materials.left,
        ),
        (Surface::WallEdge, faces.edges, materials.ends),
        (Surface::WallTop, faces.top, materials.top),
        // An opening's reveals in the wall's left face's material, LH3D's openings naming none of their own read.
        (Surface::Reveal, faces.reveals, materials.left),
    ]
    .into_iter()
    .filter(|(_, mesh, _)| !mesh.is_empty())
    .map(|(surface, mesh, material)| Part {
        element: Some(wall.id),
        surface,
        colour: colours.of(material),
        material,
        // The reveals take the left face's material: a tap on one sets it.
        slot: match surface {
            Surface::WallFace(face) => Some(MaterialSlot::WallFace {
                wall: wall.id,
                face,
            }),
            Surface::Reveal => Some(MaterialSlot::WallFace {
                wall: wall.id,
                face: WallFace::Left,
            }),
            Surface::WallTop => Some(MaterialSlot::WallTop { wall: wall.id }),
            _ => None,
        },
        picture: None,
        mesh,
    })
    .collect()
}

/// The footprint less `cuts`, its points put back on the footprint's, the cuts', and where their edges cross,
/// computed here: the booleans move them by nanometres, which bands computed apart would not share.
fn exact_difference(footprint: &[DVec2], cuts: &[Vec<DVec2>]) -> Vec<Shape> {
    let edges: Vec<(DVec2, DVec2)> = std::iter::once(footprint)
        .chain(cuts.iter().map(Vec::as_slice))
        .flat_map(|contour| {
            (0..contour.len()).map(move |i| (contour[i], contour[(i + 1) % contour.len()]))
        })
        .collect();
    let mut exact: Vec<DVec2> = edges.iter().map(|&(a, _)| a).collect();
    for (i, &(a, b)) in edges.iter().enumerate() {
        for &(c, d) in &edges[i + 1..] {
            let (r, s) = (b - a, d - c);
            let denominator = r.perp_dot(s);
            if denominator.abs() < 1e-15 {
                continue;
            }
            let t = (c - a).perp_dot(s) / denominator;
            let u = (c - a).perp_dot(r) / denominator;
            if (-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u) {
                exact.push(a + r * t);
            }
        }
    }
    snapped(difference(&[footprint.to_vec()], cuts), &exact)
}

/// What an opening whose outline is no rectangle (an arch) leaves of its box, which the bands cut whole: the
/// spandrels, in the wall's plane, put back as prisms across the wall between its faces, under its lowest top.
fn spandrels(faces: &mut Faces, wall: &Wall, opening: &Opening, (lowest, floor): (f64, f64)) {
    let (Some(extent), Some((min, max))) = (opening.extent(), opening.outline.bounds()) else {
        return;
    };
    if (max - min).x * (max - min).y - opening.outline.area() < NO_AREA {
        return;
    }
    let along = |x: f64| opening.position.in_metres() + x;
    let outline: Vec<DVec2> = opening
        .outline
        .points()
        .iter()
        .map(|p| DVec2::new(along(p.x), p.y))
        .collect();
    let top = extent.head.in_metres().min(lowest);
    let bottom = extent.sill.in_metres().max(0.0);
    if top <= bottom {
        return;
    }
    let corner = DVec2::new(along(min.x), bottom);
    let whole = Polygon::rectangle(corner, DVec2::new(max.x - min.x, top - bottom))
        .points()
        .to_vec();
    let half = wall.thickness.in_metres() / 2.0;
    let direction = wall.direction().extend(0.0);
    let across = wall.direction().perp().extend(0.0);
    let origin = wall.start.extend(floor);
    for shape in difference(&[whole], &[outline]) {
        // The right face looks to `-across`, `direction × z`; the left one to `+across`, `z × direction`.
        faces.right.add_shape(
            &Frame {
                origin: origin - across * half,
                along: direction,
                across: DVec3::Z,
            },
            &shape,
        );
        let swap = |contour: &Vec<DVec2>| -> Vec<DVec2> {
            contour.iter().rev().map(|p| DVec2::new(p.y, p.x)).collect()
        };
        faces.left.add_shape(
            &Frame {
                origin: origin + across * half,
                along: DVec3::Z,
                across: direction,
            },
            &Shape {
                outline: swap(&shape.outline),
                holes: shape.holes.iter().map(swap).collect(),
            },
        );
        // Its sides, across the wall: the spandrel on the left of each edge, the side facing its right.
        for contour in shape.contours() {
            for (i, &a) in contour.iter().enumerate() {
                let b = contour[(i + 1) % contour.len()];
                let length = a.distance(b);
                if length < DEGENERATE {
                    continue;
                }
                // From the left face to the right one, so that `along × across` looks out of the spandrel.
                let frame = Frame {
                    origin: origin + direction * a.x + DVec3::Z * a.y + across * half,
                    along: (direction * (b.x - a.x) + DVec3::Z * (b.y - a.y)) / length,
                    across: -across,
                };
                let side = Shape {
                    outline: vec![
                        DVec2::ZERO,
                        DVec2::new(length, 0.0),
                        DVec2::new(length, 2.0 * half),
                        DVec2::new(0.0, 2.0 * half),
                    ],
                    holes: Vec::new(),
                };
                faces.reveals.add_shape(&frame, &side);
            }
        }
    }
}

/// The part of the plan, around the footprint `points`, where the top is above `z` (`above`), or below it: a
/// half-plane, as a polygon reaching well past the footprint; nothing when the whole footprint is on the other side.
fn half(top: &Top, z: f64, points: &[DVec2], above: bool) -> Option<Vec<DVec2>> {
    let (low, high) = points
        .iter()
        .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(l, h), &p| {
            (l.min(p), h.max(p))
        });
    let reach = (high - low).length() + 1.0;
    let centre = (low + high) / 2.0;
    let side = |p: DVec2| {
        let over = top.at(p) - z;
        if above { over } else { -over }
    };
    // All of the footprint on one side, the polygon is all or nothing: a line far off would stretch the booleans'
    // grid, which spans every polygon they are given, and coarsen it.
    if points.iter().all(|&p| side(p) <= SAME_HEIGHT) {
        return None;
    }
    let gradient = top.gradient;
    if points.iter().all(|&p| side(p) > SAME_HEIGHT) || gradient.length() < 1e-12 {
        return Some(
            Polygon::rectangle(centre - DVec2::splat(reach), DVec2::splat(2.0 * reach))
                .points()
                .to_vec(),
        );
    }
    let up = gradient.normalize();
    let along = up.perp();
    // The line where the top is at `z`, through the point of it nearest the footprint's centre: within the
    // footprint's box, since the footprint lies on both sides.
    let on = centre + up * ((z - top.at(centre)) / gradient.length());
    let out = if above { up } else { -up };
    Some(vec![
        on - along * reach,
        on + along * reach,
        on + along * reach + out * reach,
        on - along * reach + out * reach,
    ])
}

/// A closed prism over `shape`: its bottom at `z0` above the floor, its lid level or the wall's top, and its sides,
/// each taking the surface of the footprint's edge it lies on, or a reveal's where it lies on a cut.
fn prism(
    faces: &mut Faces,
    shape: &Shape,
    (z0, lid): (f64, Lid),
    (top, floor): (&Top, f64),
    outline: &[(DVec2, Surface)],
) {
    let height = |p: DVec2| match lid {
        Lid::Level(z) => z,
        Lid::Top => top.at(p),
    };
    let triangles = triangles(shape);
    let bottom: Vec<DVec3> = triangles
        .points
        .iter()
        .map(|p| p.extend(floor + z0))
        .collect();
    let under = if z0.abs() < SAME_HEIGHT {
        Surface::WallEdge
    } else {
        Surface::Reveal
    };
    faces
        .of(under)
        .add_placed(&bottom, &reversed(&triangles.indices), DVec3::NEG_Z);
    let lid_points: Vec<DVec3> = triangles
        .points
        .iter()
        .map(|&p| p.extend(floor + height(p)))
        .collect();
    let (over, normal) = match lid {
        Lid::Top => (Surface::WallTop, top.normal()),
        Lid::Level(_) => (Surface::Reveal, DVec3::Z),
    };
    faces
        .of(over)
        .add_placed(&lid_points, &triangles.indices, normal);
    for contour in shape.contours() {
        for (i, &a) in contour.iter().enumerate() {
            let b = contour[(i + 1) % contour.len()];
            let length = a.distance(b);
            if length < DEGENERATE {
                continue;
            }
            let frame = Frame {
                origin: a.extend(floor),
                along: ((b - a) / length).extend(0.0),
                across: DVec3::Z,
            };
            // Not `Polygon::new`, whose 0.01 mm merge would drop the side of an edge a few micrometres long (an
            // opening's edge a hair from a corner), nor the triangulator, whose integer grid drops a side a few
            // nanometres wide: the bottom and the lid keep such an edge, and the solid would be left open. Only
            // corners closer than `DEGENERATE`, where the top meets the bottom, are dropped; a side whose top is
            // below its bottom (signed area) faces in and is skipped.
            let mut corners = vec![
                DVec2::new(0.0, z0),
                DVec2::new(length, z0),
                DVec2::new(length, height(b)),
                DVec2::new(0.0, height(a)),
            ];
            corners.dedup_by(|p, q| p.distance(*q) < DEGENERATE);
            if corners.len() > 1 && corners[0].distance(corners[corners.len() - 1]) < DEGENERATE {
                corners.pop();
            }
            if corners.len() < 3 || signed_area(&corners) < DEGENERATE * DEGENERATE {
                continue;
            }
            // Convex, counter-clockwise in the frame: a fan from its first corner is exact at any scale.
            let fan: &[u32] = if corners.len() == 4 {
                &[0, 1, 2, 0, 2, 3]
            } else {
                &[0, 1, 2]
            };
            faces
                .of(surface_of((a, b), outline))
                .add_triangles(&frame, &corners, fan);
        }
    }
}

/// The surface of the footprint's edge that the edge from `a` to `b` lies on; a reveal's when it lies on none.
fn surface_of((a, b): (DVec2, DVec2), outline: &[(DVec2, Surface)]) -> Surface {
    let on = |point: DVec2, (p, q): (DVec2, DVec2)| {
        let along = q - p;
        let t = ((point - p).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        point.distance(p + along * t) < ON
    };
    outline
        .iter()
        .enumerate()
        .find(|&(i, _)| {
            let edge = (outline[i].0, outline[(i + 1) % outline.len()].0);
            edge.0.distance(edge.1) > DEGENERATE && on(a, edge) && on(b, edge)
        })
        .map_or(Surface::Reveal, |(_, &(_, surface))| surface)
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
