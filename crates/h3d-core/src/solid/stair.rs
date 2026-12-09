//! Stairs in 3D (journal/D-008, R-new-stairs): each flight a solid of its steps over a waist, the sawtooth of its
//! treads and risers seen from its side, laid across its width; a landing a slab as thick as the waist, its top the
//! first flight's; their risers sharing the rise to the floor the stair reaches (journal/D-005).

use glam::{DVec2, DVec3};

use crate::id::Id;
use crate::model::{Level, MaterialSlot, Stair, StairFace};
use crate::plan::{FlightPlan, Shape, stair_layout};
use crate::units::Length;

use super::mesh::{Mesh, reversed, triangles};
use super::{Colours, Part, Surface};

/// The waist's thickness, metres: under a flight's steps, square to its slope; a landing's, plumb, a riser at least
/// ([`landing_depth`]).
const WAIST: f64 = 0.15;

/// How deep a landing is under its top, metres, its risers each `each` high: its edge is the riser climbing onto it,
/// so as deep as one at least, the flight's last tread meeting its underside.
fn landing_depth(each: f64) -> f64 {
    WAIST.max(each)
}

/// Closer than this, metres, two points of a flight's side are one.
const SAME: f64 = 1e-9;

/// What a face of a stair is, for its surface and its material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    /// A tread or a landing's top, walked on.
    Tread,
    /// A riser.
    Riser,
    /// The rest: the sides, the waist under the steps, a landing's edges and underside.
    Rest,
}

/// A stair's faces, by what they are.
#[derive(Debug, Default)]
struct Faces {
    treads: Mesh,
    risers: Mesh,
    rest: Mesh,
}

impl Faces {
    fn of(&mut self, face: Face) -> &mut Mesh {
        match face {
            Face::Tread => &mut self.treads,
            Face::Riser => &mut self.risers,
            Face::Rest => &mut self.rest,
        }
    }

    /// The flat face `a`, `b`, `c`, `d` (a convex quadrilateral) facing `normal`, whichever way round it is given.
    fn quad(&mut self, face: Face, corners: [DVec3; 4], normal: DVec3) {
        let [a, b, c, _] = corners;
        let indices: [u32; 6] = if (b - a).cross(c - a).dot(normal) >= 0.0 {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        self.of(face).add_placed(&corners, &indices, normal);
    }
}

/// The solids of `level`'s stairs, its floor at `elevation`, each climbing `rise` to the floor it reaches
/// ([`crate::model::Project::stair_rise`]) from the floor it stands on, a split level's
/// ([`crate::floors::stair_foot`]): its treads and landings, its risers, and the rest (sides and underside), each a
/// part in its material. A stair hidden is left out by the caller, as every element.
pub(super) fn stairs(
    level: &Level,
    elevation: Length,
    rise: Length,
    colours: Colours<'_>,
) -> Vec<Part> {
    level
        .stairs
        .iter()
        .flat_map(|stair| {
            let foot = crate::floors::stair_foot(level, stair);
            built(stair, (elevation + foot).in_metres(), rise - foot, colours)
        })
        .collect()
}

/// `stair`'s parts, from its floor at `floor` (metres) up `rise`; none when it climbs nothing.
fn built(stair: &Stair, floor: f64, rise: Length, colours: Colours<'_>) -> Vec<Part> {
    let risers = stair.risers();
    let rise = rise.in_metres();
    if risers == 0 || rise.is_nan() || rise <= 0.0 {
        return Vec::new();
    }
    let each = rise / f64::from(risers);
    let plan = stair_layout(stair);
    let mut faces = Faces::default();
    for flight in &plan.flights {
        flight_solid(&mut faces, flight, (plan.going, plan.width), floor, each);
    }
    if let (Some(landing), Some(first)) = (plan.landing, plan.flights.first()) {
        let top = floor + f64::from(first.risers) * each;
        prism(
            &mut faces,
            &landing,
            (top - landing_depth(each)).max(floor),
            top,
        );
    }
    let materials = stair.materials;
    [
        (
            faces.treads,
            Surface::Stair,
            StairFace::Treads,
            materials.treads,
        ),
        (
            faces.risers,
            Surface::Riser,
            StairFace::Risers,
            materials.risers,
        ),
        (
            faces.rest,
            Surface::Stair,
            StairFace::Sides,
            materials.sides,
        ),
    ]
    .into_iter()
    .filter(|(mesh, _, _, _)| !mesh.is_empty())
    .map(|(mesh, surface, face, material)| part(stair.id, (surface, face), material, mesh, colours))
    .collect()
}

/// One surface of the stair `id` as a part: the one place a stair's part is made, so that a field every part gains
/// (lot 9k's material slot) is given here once.
fn part(
    id: Id,
    (surface, face): (Surface, StairFace),
    material: Option<Id>,
    mesh: Mesh,
    colours: Colours<'_>,
) -> Part {
    Part {
        element: Some(id),
        surface,
        colour: colours.of(material),
        material,
        slot: Some(MaterialSlot::Stair { stair: id, face }),
        picture: None,
        mesh,
    }
}

/// The side of `flight`, as its points `(s, z)`, `s` metres up it from its first riser, `z` the height, each with
/// what the edge from it to the next is; clockwise seen from its right, which is the way it climbs: up its first
/// riser, along its treads and risers to its last tread, down its back, along its waist and its foot. Its foot stands on `zb`: the floor
/// for the first flight, the landing's underside for the next.
fn side(flight: &FlightPlan, going: f64, z0: f64, zb: f64, each: f64) -> Vec<(DVec2, Face)> {
    let mut points: Vec<(DVec2, Face)> = Vec::new();
    let mut push = |point: DVec2, face: Face| {
        if points
            .last()
            .is_none_or(|(last, _)| last.distance(point) > SAME)
        {
            points.push((point, face));
        } else if let Some(last) = points.last_mut() {
            last.1 = face;
        }
    };
    if zb < z0 - SAME {
        push(DVec2::new(0.0, zb), Face::Rest);
    }
    for k in 1..=flight.risers {
        let s = f64::from(k - 1) * going;
        let foot = z0 + f64::from(k - 1) * each;
        if k < flight.risers {
            push(DVec2::new(s, foot), Face::Riser);
            push(DVec2::new(s, foot + each), Face::Tread);
        } else {
            // Its last riser is the edge of the landing or the floor it climbs onto: none of its own, which would lie
            // in that edge's plane, facing the same way. From its last tread, its back goes down.
            push(DVec2::new(s, foot), Face::Rest);
        }
    }
    let run = flight.run;
    // The waist: parallel to the line through the treads' inner corners, `WAIST` under it square to the slope.
    let slope = each / going;
    let waist = |s: f64| z0 + s * slope - WAIST * slope.hypot(1.0);
    if waist(run) > zb + SAME {
        push(DVec2::new(run, waist(run)), Face::Rest);
        let reaches = ((zb - waist(0.0)) / slope).clamp(0.0, run);
        push(DVec2::new(reaches, zb), Face::Rest);
    } else {
        push(DVec2::new(run, zb), Face::Rest);
    }
    push(DVec2::new(0.0, zb), Face::Rest);
    // The last point closes back onto the first.
    if points.len() > 1 && points[0].0.distance(points[points.len() - 1].0) <= SAME {
        points.pop();
    }
    points
}

/// The solid of `flight` (its going and width given), its first riser standing on the floor at `floor` or on its
/// landing, its risers each `each` high: its side laid across its width, its two sides, its treads, risers and waist.
/// A flight of one riser runs nothing: its riser is the landing's edge, or nothing.
fn flight_solid(
    faces: &mut Faces,
    flight: &FlightPlan,
    (going, width): (f64, f64),
    floor: f64,
    each: f64,
) {
    if flight.run <= 0.0 {
        return;
    }
    let z0 = floor + f64::from(flight.below) * each;
    let zb = if flight.below == 0 {
        floor
    } else {
        (z0 - landing_depth(each)).max(floor)
    };
    let outline = side(flight, going, z0, zb, each);
    let half = width / 2.0;
    let at = |point: DVec2, across: f64| flight.at(point.x, across).extend(point.y);
    let up = flight.up.extend(0.0);
    let left = flight.left.extend(0.0);
    // Its sides: clockwise from its right is counter-clockwise from its left.
    let mut profile: Vec<DVec2> = outline.iter().map(|(point, _)| *point).collect();
    profile.reverse();
    let shape = Shape {
        outline: profile,
        holes: Vec::new(),
    };
    let triangles = triangles(&shape);
    for (across, normal) in [(-half, -left), (half, left)] {
        let placed: Vec<DVec3> = triangles.points.iter().map(|&p| at(p, across)).collect();
        // Counter-clockwise in `(s, z)` faces `up × z`, its right.
        let indices = if across < 0.0 {
            triangles.indices.clone()
        } else {
            reversed(&triangles.indices)
        };
        faces.rest.add_placed(&placed, &indices, normal);
    }
    for (index, &(a, face)) in outline.iter().enumerate() {
        let b = outline[(index + 1) % outline.len()].0;
        let along = b - a;
        // Clockwise, the outside lies left of each edge.
        let out = DVec2::new(-along.y, along.x).normalize_or_zero();
        let normal = up * out.x + DVec3::Z * out.y;
        faces.quad(
            face,
            [at(a, -half), at(b, -half), at(b, half), at(a, half)],
            normal,
        );
    }
}

/// A slab over `corners` (counter-clockwise in plan) from `bottom` to `top`: its top walked on, its edges and its
/// underside the rest.
fn prism(faces: &mut Faces, corners: &[DVec2; 4], bottom: f64, top: f64) {
    if top - bottom <= SAME {
        return;
    }
    let shape = Shape {
        outline: corners.to_vec(),
        holes: Vec::new(),
    };
    let triangles = triangles(&shape);
    let level = |z: f64| -> Vec<DVec3> { triangles.points.iter().map(|p| p.extend(z)).collect() };
    faces
        .treads
        .add_placed(&level(top), &triangles.indices, DVec3::Z);
    faces
        .rest
        .add_placed(&level(bottom), &reversed(&triangles.indices), DVec3::NEG_Z);
    for (index, &a) in corners.iter().enumerate() {
        let b = corners[(index + 1) % corners.len()];
        let along = b - a;
        // Counter-clockwise, the outside lies right of each edge.
        let normal = DVec2::new(along.y, -along.x)
            .normalize_or_zero()
            .extend(0.0);
        faces.quad(
            Face::Rest,
            [
                a.extend(bottom),
                b.extend(bottom),
                b.extend(top),
                a.extend(top),
            ],
            normal,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glam::{DVec2, DVec3};

    use crate::id::Id;
    use crate::library::Library;
    use crate::model::{Flight, Project, Stair, StairMaterials, StairShape, Turn};
    use crate::sample;
    use crate::solid::{Solids, Surface, project};
    use crate::units::{Angle, Length};

    /// A stair on the sample's ground floor, in its living room: from (1, 3) up `+x`, 0.9 m wide, a going of 0.25 m.
    fn stair(shape: StairShape, risers: &[u32]) -> Stair {
        Stair {
            id: Id::from_u128(0x5_7a1),
            name: "Stair".to_owned(),
            start: DVec2::new(1.0, 3.0),
            direction: Angle::ZERO,
            shape,
            flights: risers.iter().map(|&risers| Flight { risers }).collect(),
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: StairMaterials::default(),
        }
    }

    /// The sample with `stair` on its ground floor, and its solids.
    fn with(stair: Stair) -> (Project, Vec<Solids>) {
        let mut house = sample::house();
        house.storeys[0].level.stairs.push(stair);
        assert_eq!(house.validate(), Vec::new());
        let solids = project(&house, &BTreeMap::new(), &Library::default());
        (house, solids)
    }

    /// The heights, rounded to the millimetre, at which `stair`'s faces of `surface` facing `normal` lie.
    fn heights(solids: &Solids, stair: Id, surface: Surface, normal: DVec3) -> Vec<i64> {
        let mut heights: Vec<i64> = solids
            .of(stair)
            .filter(|part| part.surface == surface)
            .flat_map(|part| part.mesh.positions.iter().zip(&part.mesh.normals))
            .filter(|(_, n)| n.distance(normal) < 1e-9)
            .map(|(p, _)| {
                #[expect(clippy::cast_possible_truncation, reason = "heights of a few metres")]
                let millimetres = (p.z * 1000.0).round() as i64;
                millimetres
            })
            .collect();
        heights.sort_unstable();
        heights.dedup();
        heights
    }

    #[test]
    fn a_stair_s_parts_name_their_surfaces_for_the_materials_picker() {
        // Lot 9k's slots, given to 9m's stairs at landing: treads, risers and the rest, each its own part.
        use crate::model::{MaterialSlot, StairFace};
        let stair = stair(StairShape::Straight, &[15]);
        let id = stair.id;
        let (_, solids) = with(stair);
        let mut slots: Vec<MaterialSlot> = solids
            .iter()
            .flat_map(|solids| solids.of(id))
            .filter_map(|part| part.slot)
            .collect();
        slots.dedup();
        assert_eq!(
            slots,
            StairFace::ALL.map(|face| MaterialSlot::Stair { stair: id, face })
        );
    }

    #[test]
    fn a_straight_stair_s_risers_share_its_height() {
        // The ground floor rises 2.7 m to the first floor's: 15 risers of 0.18 m.
        let stair = stair(StairShape::Straight, &[15]);
        let (_, solids) = with(stair.clone());
        let ground = &solids[1];
        // Each riser faces back down the stair, from one tread's height to the next; the fifteenth, onto the first
        // floor, is its slab's edge.
        let risers = heights(ground, stair.id, Surface::Riser, DVec3::NEG_X);
        let expected: Vec<i64> = (0..15).map(|k| k * 180).collect();
        assert_eq!(risers, expected);
        // Each tread faces up, a riser over the one before.
        let treads = heights(ground, stair.id, Surface::Stair, DVec3::Z);
        let expected: Vec<i64> = (1..15).map(|k| k * 180).collect();
        assert_eq!(treads, expected);
        // One closed solid: its sides, its treads and its risers together.
        let mut whole = crate::solid::Mesh::default();
        for part in ground.of(stair.id) {
            whole.append(&part.mesh);
        }
        assert!(whole.is_closed(1e-9));
        assert!(whole.volume() > 0.0);
        // In plan it runs 14 goings from its first riser.
        let (low, high) = whole.bounds().unwrap();
        assert!(low.distance(DVec3::new(1.0, 2.55, 0.0)) < 1e-9, "{low}");
        assert!(high.distance(DVec3::new(4.5, 3.45, 2.52)) < 1e-9, "{high}");
    }

    /// The lowest and highest heights of the triangles of `parts` facing `normal` in the plane at `x`, across the first
    /// flight's width (their middle's `y` between 2.55 and 3.45), if any. The booleans place a slab's points within a
    /// micrometre.
    fn span_at(parts: &[&crate::solid::Part], x: f64, normal: DVec3) -> Option<(f64, f64)> {
        parts
            .iter()
            .flat_map(|part| {
                let mesh = &part.mesh;
                mesh.indices.as_chunks::<3>().0.iter().map(move |triangle| {
                    let corners = triangle.map(|i| mesh.positions[i as usize]);
                    (corners, mesh.normals[triangle[0] as usize])
                })
            })
            .filter(|(corners, n)| {
                let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
                corners.iter().all(|c| (c.x - x).abs() < 1e-6)
                    && middle.y > 2.55
                    && middle.y < 3.45
                    && n.distance(normal) < 1e-9
            })
            .flat_map(|(corners, _)| corners.map(|c| c.z))
            .fold(None, |span, z| match span {
                None => Some((z, z)),
                Some((low, high)) => Some((f64::min(low, z), f64::max(high, z))),
            })
    }

    #[test]
    fn a_flight_s_last_riser_is_the_edge_it_climbs_onto() {
        // Straight: no face of the stair where its last riser stands; the first floor's slab edge there, facing the
        // stair, is that riser, from its underside to the floor.
        let stair = stair(StairShape::Straight, &[15]);
        let (_, solids) = with(stair.clone());
        let own: Vec<_> = solids[1].of(stair.id).collect();
        assert_eq!(span_at(&own, 4.5, DVec3::NEG_X), None);
        let slab: Vec<_> = solids[2]
            .parts
            .iter()
            .filter(|part| part.surface == Surface::Slab)
            .collect();
        let (low, high) = span_at(&slab, 4.5, DVec3::NEG_X).unwrap();
        assert!(
            (low - 2.5).abs() < 1e-6 && (high - 2.7).abs() < 1e-6,
            "{low} {high}"
        );
        // L: the first flight's last riser is the landing's edge, a riser deep at least, nothing of the flight's in its
        // plane facing the same way.
        let stair = super::tests::stair(StairShape::L { turn: Turn::Left }, &[6, 9]);
        let (_, solids) = with(stair.clone());
        let parts: Vec<_> = solids[1].of(stair.id).collect();
        let risers: Vec<_> = parts
            .iter()
            .copied()
            .filter(|part| part.surface == Surface::Riser)
            .collect();
        assert_eq!(span_at(&risers, 2.25, DVec3::NEG_X), None);
        let (low, high) = span_at(&parts, 2.25, DVec3::NEG_X).unwrap();
        assert!(
            (low - 0.9).abs() < 1e-9 && (high - 1.08).abs() < 1e-9,
            "{low} {high}"
        );
    }

    #[test]
    fn an_l_and_a_u_climb_from_their_landing() {
        for shape in [
            StairShape::L { turn: Turn::Left },
            StairShape::U {
                turn: Turn::Right,
                gap: Length::metres(0.1),
            },
        ] {
            let stair = stair(shape, &[6, 9]);
            let (_, solids) = with(stair.clone());
            let ground = &solids[1];
            // The landing's top at the sixth riser's, among the treads.
            let treads = heights(ground, stair.id, Surface::Stair, DVec3::Z);
            let expected: Vec<i64> = (1..15).map(|k| k * 180).collect();
            assert_eq!(treads, expected, "{shape:?}");
            let mut whole = crate::solid::Mesh::default();
            for part in ground.of(stair.id) {
                whole.append(&part.mesh);
            }
            assert!(whole.is_closed(1e-9), "{shape:?}");
            assert!(
                (whole.bounds().unwrap().1.z - 2.52).abs() < 1e-9,
                "{shape:?}"
            );
        }
    }

    #[test]
    fn a_stair_opens_the_slab_above() {
        let stair = stair(StairShape::Straight, &[15]);
        let before = project(&sample::house(), &BTreeMap::new(), &Library::default());
        let (house, after) = with(stair.clone());
        // Derived, never stored: no slab opening added to the first floor.
        assert_eq!(
            house.storeys[1].level.slab_openings,
            sample::house().storeys[1].level.slab_openings
        );
        // Straight up through the middle of its flight, the first floor's slab and floors are open; beside it, not.
        let up = |solids: &Solids, at: DVec2| {
            solids
                .parts
                .iter()
                .filter(|part| matches!(part.surface, Surface::Slab | Surface::Floor))
                .filter_map(|part| part.mesh.hit(at.extend(1.0), DVec3::Z, true))
                .count()
        };
        let middle = DVec2::new(2.5, 3.0);
        assert!(up(&before[2], middle) > 0);
        assert_eq!(up(&after[2], middle), 0);
        assert_eq!(
            up(&after[2], DVec2::new(2.5, 2.0)),
            up(&before[2], DVec2::new(2.5, 2.0))
        );
        // The slab's top lost what the stair covers: 3.5 m by 0.9 m.
        let top = |solids: &Solids| {
            solids
                .parts
                .iter()
                .filter(|part| part.surface == Surface::Slab)
                .map(|part| part.mesh.vector_area().z.max(0.0))
                .sum::<f64>()
        };
        assert!((top(&before[2]) - top(&after[2]) - 3.5 * 0.9).abs() < 1e-6);
        // The ground floor's own slab, under the stair, is whole.
        assert!((top(&before[1]) - top(&after[1])).abs() < 1e-9);
    }
}
