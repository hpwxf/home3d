//! A roof's gables closed by walls (lot 10b): walls rising to the roof's underside along each gable, so that a door
//! or a window goes in a gable as in any wall (the user's choice, rather than LH3D's gable of the roof's own,
//! `docs/research/lh3d-roofs.md`).

use std::fmt::Write as _;

use glam::DVec2;

use crate::edit::EditError;
use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{Apex, Closing, Level, Raised, RoofSideKind, Wall, WallMaterials};
use crate::units::Length;

/// Under this height, metres, a gable's wall stops: near the eaves the underside comes down to the roof's base.
const LOWEST: f64 = 0.01;

/// A centimetre, the plan's precision where walls meet a gable: how far along a gable's edge a wall must stand under it
/// to close it, how near two points are one, how far off a wall's axis a point still lies on it.
const ON_EDGE: f64 = 0.01;

/// Within this, metres, two heights or two places along an edge are one.
const SAME: f64 = 1e-6;

/// Closes the gables of the roof `roof` of `level` with walls (lot 10b, journal/D-009): along each gable side's edge,
/// the walls standing there (their footprint within the side's thickness of the edge, lot 11c) rise to the roof's
/// underside, never lowered, those passing its top left as they are, one running past the gable's ends by more than its
/// thickness cut there and raised only under it (the parts past it free for another roof's gable); where none
/// stands, walls are put, their outer face on the edge, the side's thickness, from the level's floor up to the
/// underside, stopping where it comes within a centimetre of the floor, and only over the storey's floor slab `floor`
/// when it has one (the user's check of 11e: a gable pulled past the walls stays open there). A wall's top turns once
/// at most, at an apex (journal/D-005, R24), under the ridge: where the underside turns more, the wall is cut there.
/// New walls take their identifiers from `fresh` on. Refused for a roof keeping LH3D's faces or not generated, one
/// without a gable, one whose gables are closed already or lie off the floor slab, and where a wall to cut has an
/// opening there.
pub(super) fn close_gables(
    level: &mut Level,
    floor: Option<&Polygon>,
    roof: Id,
    fresh: Id,
) -> Result<String, EditError> {
    let roof = level
        .roofs
        .iter()
        .find(|r| r.id == roof)
        .ok_or(EditError::NoElement(roof))?
        .clone();
    if !roof.imported_faces.is_empty() || crate::solid::generates(&roof).is_err() {
        return Err(EditError::RoofNotGenerated);
    }
    let edges = gables(&roof);
    if edges.is_empty() {
        return Err(EditError::NoGable);
    }
    let mut next = fresh.as_u128();
    let depth = depth(&roof);
    let (mut raised, mut put, mut reached, mut others, mut off) = (0, 0, false, 0, false);
    for (k, edge, length) in edges {
        let under: Vec<DVec2> =
            crate::solid::underside_along(&roof, edge.from, edge.from + edge.direction * length)
                .ok_or(EditError::RoofNotGenerated)?
                .into_iter()
                .map(|point| DVec2::new(point.x * length, point.y))
                .collect();
        let standing: Vec<Id> = level
            .walls
            .iter()
            .filter(|wall| edge.holds(wall, length, roof.sides[k].thickness))
            .map(|wall| wall.id)
            .collect();
        reached |= under.iter().any(|point| point.y > LOWEST) || !standing.is_empty();
        let mut covered = Vec::new();
        for id in standing {
            let wall = level.wall(id).expect("a wall of the level").clone();
            // A wall another roof's closing raised or bound is that roof's: left, said. One it only cut off past its
            // gable is free.
            let another = !marked(&wall)
                && wall.closes.is_some_and(|closing| {
                    closing.roof != roof.id && level.roofs.iter().any(|r| r.id == closing.roof)
                });
            if another {
                let (s0, s1) = edge.span(&wall);
                covered.push((s0.max(0.0), s1.min(length)));
                others += 1;
                continue;
            }
            // Cut past the gable's ends only when it rises under it: a wall up to the roof already, or one the roof
            // leans against, is left whole.
            let wall = if rises(&wall, (&edge, length), &under) {
                past(level, &wall, (&edge, length), (roof.id, &mut next))?
            } else {
                wall
            };
            let (s0, s1) = edge.span(&wall);
            covered.push((s0.max(0.0), s1.min(length)));
            if raise(level, (&wall, roof.id), &edge, (&under, depth), &mut next)? {
                raised += 1;
            }
        }
        let (count, left) = put_walls(
            level,
            (&edge, length),
            &under,
            (&covered, roof.sides[k].thickness, floor),
            (roof.id, &mut next),
        );
        put += count;
        off |= left;
    }
    if raised + put == 0 {
        return Err(if others > 0 {
            EditError::GablesOfAnother
        } else if off {
            EditError::GablesOffFloor
        } else if reached {
            EditError::GablesClosed
        } else {
            EditError::GablesUnderFloor
        });
    }
    let walls = |count: usize| if count == 1 { "wall" } else { "walls" };
    let mut name = match (put, raised) {
        (put, 0) => format!("close the gables with {put} {}", walls(put)),
        (0, raised) => format!("close the gables, {raised} {} raised", walls(raised)),
        (put, raised) => format!(
            "close the gables with {put} {}, {raised} raised",
            walls(put)
        ),
    };
    if others > 0 {
        let _ = write!(
            name,
            ", {others} {} closing another roof's gable left",
            walls(others)
        );
    }
    if off {
        name.push_str(", open off the floor");
    }
    Ok(name)
}

/// How far, metres, `roof`'s top lies above its underside at most, plumb: a wall passing that is one the roof leans
/// against.
fn depth(roof: &crate::model::Roof) -> f64 {
    roof.sides
        .iter()
        .flat_map(|side| {
            std::iter::once((side.kind, side.thickness)).chain(
                side.above
                    .iter()
                    .map(|segment| (segment.kind, segment.thickness)),
            )
        })
        .filter_map(|(kind, thickness)| match kind {
            // A vertical side's slab stands on its line, its top no deeper over its underside than the slopes beside.
            RoofSideKind::Slope { pitch } if pitch != RoofSideKind::UPRIGHT => {
                Some(thickness.in_metres() / pitch.in_radians().cos())
            }
            _ => None,
        })
        .fold(0.0, f64::max)
}

/// Puts walls along `edge`, `length` long, up to the underside `under`, where the spans `covered` (the walls standing
/// there) leave it free and no wall's footprint covers it, over the floor slab `floor` if any, `thickness` thick;
/// identifiers from `next` on. How many, and whether a wall was left out, or shortened, off the floor slab.
fn put_walls(
    level: &mut Level,
    (edge, length): (&Edge, f64),
    under: &[DVec2],
    (covered, thickness, floor): (&[(f64, f64)], Length, Option<&Polygon>),
    (roof, next): (Id, &mut u128),
) -> (usize, bool) {
    // What the level's walls cover of the band the new walls stand on already, joined: a wall square to the gable,
    // the corners of the walls under the eaves, a corner jutting into the band past its axis (lot 11c). A new wall
    // stops at their faces.
    let band = vec![
        edge.from,
        edge.from + edge.direction * length,
        edge.from + edge.direction * length + edge.inward * thickness.in_metres(),
        edge.from + edge.inward * thickness.in_metres(),
    ];
    let mut taken = covered.to_vec();
    for footprint in crate::plan::footprints(&level.walls) {
        taken.extend(spans_over(edge, &band, footprint.outline().points()));
    }
    // Off the floor slab, where the band does not overlap it, nothing stands.
    let off_floor = floor.map_or_else(Vec::new, |floor| {
        uncovered((0.0, length), &spans_over(edge, &band, floor.points()))
    });
    let gaps = uncovered((0.0, length), &taken);
    let (mut put, mut off) = (0, false);
    for gap in gaps {
        // Neither a wall nor a cut within a thickness of a stretch's ends: no stub.
        let long = |(from, to): &(f64, f64)| to - from >= thickness.in_metres();
        for whole in above(under, gap).into_iter().filter(long) {
            let on = uncovered(whole, &off_floor);
            off |= on.len() != 1 || on[0].0 - whole.0 > ON_EDGE || whole.1 - on[0].1 > ON_EDGE;
            for stretch in on.into_iter().filter(long) {
                let line = trimmed(&within(under, stretch), thickness.in_metres());
                for (start, apex, end) in pieces(&line) {
                    let at = |point: DVec2| {
                        edge.from
                            + edge.direction * point.x
                            + edge.inward * (thickness.in_metres() / 2.0)
                    };
                    level.walls.push(Wall {
                        id: Id::from_u128(*next),
                        start: at(start),
                        end: at(end),
                        thickness,
                        height_start: Length::metres(start.y),
                        height_end: Length::metres(end.y),
                        materials: WallMaterials::default(),
                        apex: apex.map(|apex| Apex {
                            along: Length::metres(apex.x - start.x),
                            height: Length::metres(apex.y),
                        }),
                        closes: Some(Closing { roof, raised: None }),
                        // Rising to the roof since (journal/D-009, R-new-bind).
                        roof: Some(roof),
                    });
                    *next += 1;
                    put += 1;
                }
            }
        }
    }
    (put, off)
}

/// Where along `edge` its band `band` overlaps the polygon `over`: each piece of their intersection's extent along it,
/// those shorter than [`SAME`] left.
fn spans_over(edge: &Edge, band: &[DVec2], over: &[DVec2]) -> Vec<(f64, f64)> {
    crate::plan::shapes::intersection(std::slice::from_ref(&band.to_vec()), &[over.to_vec()])
        .iter()
        .filter_map(|shape| {
            let along = shape.contours().flatten().map(|point| edge.along(*point));
            let (low, high) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), s| {
                (low.min(s), high.max(s))
            });
            (high - low > SAME).then_some((low, high))
        })
        .collect()
}

/// The gables of `roof`: each side's index, its edge, and its length, metres.
fn gables(roof: &crate::model::Roof) -> Vec<(usize, Edge, f64)> {
    let points = roof.outline.points();
    let n = points.len();
    let counter_clockwise = roof.outline.signed_area() > 0.0;
    (0..n)
        .filter(|&k| {
            roof.sides
                .get(k)
                .is_some_and(|side| side.kind == RoofSideKind::Gable)
        })
        .map(|k| {
            let (from, to) = (points[k], points[(k + 1) % n]);
            let length = from.distance(to);
            let direction = (to - from) / length;
            let inward = if counter_clockwise {
                direction.perp()
            } else {
                -direction.perp()
            };
            (
                k,
                Edge {
                    from,
                    direction,
                    inward,
                },
                length,
            )
        })
        .collect()
}

/// `wall`, standing along `edge`, `length` long, cut where it runs past the edge's ends by more than its thickness
/// (the user's check of 11c: a wall under two roofs side by side): the part under the gable, returned, to be raised;
/// those past it keep their top, each noted as given back to the wall it was cut from when the gable opens again, free
/// for another roof's gable. New walls' identifiers from `next` on.
fn past(
    level: &mut Level,
    wall: &Wall,
    (edge, length): (&Edge, f64),
    (roof, next): (Id, &mut u128),
) -> Result<Wall, EditError> {
    let (s0, s1) = edge.span(wall);
    let reach = wall.thickness.in_metres();
    let along = |s: f64| (edge.from + edge.direction * s - wall.start).dot(wall.direction());
    let mut cuts: Vec<f64> = Vec::new();
    if s0 < -reach {
        cuts.push(along(0.0));
    }
    if s1 > length + reach {
        cuts.push(along(length));
    }
    if cuts.is_empty() {
        return Ok(wall.clone());
    }
    // From the wall's end back: the first part keeps the wall's identifier.
    cuts.sort_by(|a, b| b.total_cmp(a));
    let origin = wall
        .closes
        .filter(|closing| closing.roof == roof)
        .and_then(|closing| closing.raised)
        .map_or(wall.id, |raised| raised.from);
    let mut parts = vec![wall.id];
    for at in cuts {
        let new = Id::from_u128(*next);
        *next += 1;
        super::walls::split_wall(level, wall.id, Length::metres(at), new)?;
        parts.push(new);
    }
    let mut under = wall.clone();
    for id in parts {
        let part = level
            .walls
            .iter_mut()
            .find(|w| w.id == id)
            .expect("a part just cut");
        // Every part noted as cut from the wall, the one under the gable too: whichever kept the identifier, they
        // merge back when the gable opens.
        if part.closes.is_none_or(|closing| closing.roof != roof) {
            part.closes = Some(Closing {
                roof,
                raised: Some(Raised {
                    from: origin,
                    height_start: part.height_start,
                    height_end: part.height_end,
                    apex: part.apex,
                    roof: part.roof,
                }),
            });
        }
        if (0.0..=length).contains(&edge.along((part.start + part.end) / 2.0)) {
            under = part.clone();
        }
    }
    Ok(under)
}

/// Whether `wall`, standing along `edge`, `length` long, lies under the underside `under` somewhere along the edge:
/// whether Close the gables raises it there.
fn rises(wall: &Wall, (edge, length): (&Edge, f64), under: &[DVec2]) -> bool {
    let (s0, s1) = edge.span(wall);
    let (low, high) = (s0.max(0.0), s1.min(length));
    let mut at = vec![low, high];
    at.extend(under.iter().map(|p| p.x).filter(|&x| x > low && x < high));
    if let Some(apex) = wall.apex_within() {
        let s = edge.along(wall.start + wall.direction() * apex.along.in_metres());
        if s > low && s < high {
            at.push(s);
        }
    }
    let along = |s: f64| {
        Length::metres((edge.from + edge.direction * s - wall.start).dot(wall.direction()))
    };
    at.into_iter()
        .any(|s| height(under, s) - wall.top_at(along(s)).in_metres() >= 1e-3)
}

/// Whether `wall` is only a part a closing cut off past a gable's end ([`past`]): noted, its top, its apex and the roof
/// it rises to as they were, unlike a wall the closing raised or bound.
fn marked(wall: &Wall) -> bool {
    wall.closes
        .and_then(|closing| closing.raised)
        .is_some_and(|raised| {
            raised.height_start == wall.height_start
                && raised.height_end == wall.height_end
                && raised.apex == wall.apex
                && raised.roof == wall.roof
        })
}

/// A gable's edge of a roof's outline, in plan: from its first point along `direction`, `inward` into the roof.
#[derive(Debug, Clone, Copy)]
struct Edge {
    from: DVec2,
    direction: DVec2,
    inward: DVec2,
}

impl Edge {
    /// Where `point` lies along the edge, metres from its first point.
    fn along(&self, point: DVec2) -> f64 {
        (point - self.from).dot(self.direction)
    }

    /// The span of `wall`'s axis along the edge, the lower first.
    fn span(&self, wall: &Wall) -> (f64, f64) {
        let (a, b) = (self.along(wall.start), self.along(wall.end));
        (a.min(b), a.max(b))
    }

    /// Whether `wall` stands under the edge, `length` long, of a gable `thickness` thick: along it, over part of it,
    /// its footprint within the gable's thickness of the edge, either side, at both its ends. A face on it, the roof
    /// over the walls' outer faces or over a room's inner ones; or the edge a few centimetres off, on its axis or
    /// beyond its outer face, or turned a degree, as LH3D's roofs drawn by hand lie (lot 11c).
    fn holds(&self, wall: &Wall, length: f64, thickness: Length) -> bool {
        let half = wall.thickness.in_metres() / 2.0;
        let inside = |point: DVec2| (point - self.from).dot(self.inward);
        let near = |point: DVec2| inside(point).abs() - half < thickness.in_metres();
        let (s0, s1) = self.span(wall);
        near(wall.start) && near(wall.end) && s1.min(length) - s0.max(0.0) > ON_EDGE
    }
}

/// The height of the polyline `profile` (points along the edge, their heights) at `s`, carried straight past its ends.
fn height(profile: &[DVec2], s: f64) -> f64 {
    let at = profile
        .windows(2)
        .position(|pair| s <= pair[1].x)
        .unwrap_or(profile.len().saturating_sub(2));
    let (a, b) = (profile[at], profile[(at + 1).min(profile.len() - 1)]);
    if (b.x - a.x).abs() < SAME {
        a.y
    } else {
        a.y + (b.y - a.y) * (s - a.x) / (b.x - a.x)
    }
}

/// The polyline `profile` from `a` to `b`, its points within and its height at both ends.
fn within(profile: &[DVec2], (a, b): (f64, f64)) -> Vec<DVec2> {
    let mut out = vec![DVec2::new(a, height(profile, a))];
    out.extend(
        profile
            .iter()
            .copied()
            .filter(|p| p.x > a + SAME && p.x < b - SAME),
    );
    out.push(DVec2::new(b, height(profile, b)));
    out
}

/// The parts of `[a, b]` where `profile` stands higher than [`LOWEST`].
fn above(profile: &[DVec2], (from, to): (f64, f64)) -> Vec<(f64, f64)> {
    let line = within(profile, (from, to));
    let mut parts = Vec::new();
    let mut opened = (line[0].y > LOWEST).then_some(from);
    for pair in line.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        if (before.y > LOWEST) != (after.y > LOWEST) {
            let crossing =
                before.x + (after.x - before.x) * (LOWEST - before.y) / (after.y - before.y);
            match opened.take() {
                Some(start) => parts.push((start, crossing)),
                None => opened = Some(crossing),
            }
        }
    }
    if let Some(start) = opened {
        parts.push((start, to));
    }
    parts.retain(|(start, end)| end - start > ON_EDGE);
    parts
}

/// The parts of `[a, b]` none of the spans `covered` holds, wider than [`ON_EDGE`].
fn uncovered((a, b): (f64, f64), covered: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut spans = covered.to_vec();
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = Vec::new();
    let mut at = a;
    for (s, e) in spans {
        if s > at + ON_EDGE {
            out.push((at, s.min(b)));
        }
        at = at.max(e);
    }
    if b > at + ON_EDGE {
        out.push((at, b));
    }
    out
}

/// The polyline `line` without its inner points within `reach` of either end: a wall's top turning there would be cut
/// into a stub. The top then runs straight from the end to the next point kept, a hair over the underside at most.
fn trimmed(line: &[DVec2], reach: f64) -> Vec<DVec2> {
    let (first, last) = (line[0], line[line.len() - 1]);
    let mut out = vec![first];
    out.extend(
        line[1..line.len() - 1]
            .iter()
            .copied()
            .filter(|p| p.x - first.x >= reach && last.x - p.x >= reach),
    );
    out.push(last);
    out
}

/// The polyline `line` without the points where it runs on straight.
fn turns(line: &[DVec2]) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::with_capacity(line.len());
    for &point in line {
        if let Some(last) = out.last()
            && (point.x - last.x).abs() < SAME
        {
            continue;
        }
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            if (b - a).perp_dot(point - b).abs() < SAME * (point - a).length() {
                out.pop();
            }
        }
        out.push(point);
    }
    out
}

/// The walls a polyline top takes: one per stretch, its ends and its apex, the stretch cut where the top turns a
/// second time or turns up (a top turns once, at an apex, down from it: a ridge).
fn pieces(line: &[DVec2]) -> Vec<(DVec2, Option<DVec2>, DVec2)> {
    let line = turns(line);
    let mut out = Vec::new();
    let mut start = line[0];
    let mut apex: Option<DVec2> = None;
    for at in 1..line.len().saturating_sub(1) {
        let (before, point, after) = (line[at - 1], line[at], line[at + 1]);
        let down = (point - before).perp_dot(after - point) < 0.0;
        if down && apex.is_none() {
            apex = Some(point);
        } else {
            out.push((start, apex, point));
            start = point;
            apex = None;
        }
    }
    out.push((start, apex, line[line.len() - 1]));
    out
}

/// Whether a cut of `level`'s wall `wall` at `at` along it clears its openings (lot 11g): none spans it, a cut within
/// [`super::walls::ONTO_SIDE`] of an opening's side taken onto it, as `split_wall` does.
fn clear_of_openings(level: &Level, wall: Id, at: Length) -> bool {
    let at = at.in_metres();
    !level
        .openings
        .iter()
        .filter(|opening| opening.wall == wall)
        .filter_map(crate::model::Opening::extent)
        .any(|extent| {
            extent.start.in_metres() < at - super::walls::ONTO_SIDE
                && (extent.start + extent.width).in_metres() > at + super::walls::ONTO_SIDE
        })
}

/// The piece of `walls`, cut from `profile`, that the part of a wall from `low` to `high` along the edge takes: the
/// nearest (a cut a millimetre from an opening's side was taken onto it, `split_wall`); a part over several, a cut
/// through an opening left out (lot 11g), its ends on the profile and its highest turn between them as its apex.
fn piece_of(
    walls: &[(DVec2, Option<DVec2>, DVec2)],
    profile: &[DVec2],
    (low, high): (f64, f64),
) -> (DVec2, Option<DVec2>, DVec2) {
    let over = walls
        .iter()
        .filter(|(start, _, end)| (low..high).contains(&start.midpoint(*end).x))
        .count();
    if over > 1 {
        return whole(profile, (low, high));
    }
    let gap = |(start, _, end): &(DVec2, Option<DVec2>, DVec2)| {
        (start.x - low).abs() + (end.x - high).abs()
    };
    walls
        .iter()
        .min_by(|x, y| gap(x).total_cmp(&gap(y)))
        .copied()
        .expect("one piece per part")
}

/// The wall a part left whole over several of the `profile`'s pieces takes, from `low` to `high` along the edge: its
/// ends on the profile, and its highest turn between them as its apex.
fn whole(profile: &[DVec2], (low, high): (f64, f64)) -> (DVec2, Option<DVec2>, DVec2) {
    let apex = profile
        .iter()
        .filter(|p| p.x > low + SAME && p.x < high - SAME)
        .max_by(|p, q| p.y.total_cmp(&q.y))
        .copied();
    (
        DVec2::new(low, height(profile, low)),
        apex,
        DVec2::new(high, height(profile, high)),
    )
}

/// Binds the wall `wall` of `level`, up to the roof `roof`'s underside already and not past its top, to that roof,
/// its top as it was (lot 11c), what to give back kept as a raised wall's; whether it was bound: not when this roof
/// holds it already, nor when it rises to another roof (Up to the roof), which draws it.
fn bind(level: &mut Level, wall: Id, roof: Id) -> bool {
    let part = level
        .walls
        .iter_mut()
        .find(|w| w.id == wall)
        .expect("the wall standing under the edge");
    if part.roof.is_some_and(|other| other != roof)
        || (part.roof == Some(roof) && part.closes.is_some_and(|closing| closing.roof == roof))
    {
        return false;
    }
    if part.closes.is_none_or(|closing| closing.roof != roof) {
        let from = if marked(part) {
            part.closes
                .and_then(|closing| closing.raised)
                .map_or(wall, |raised| raised.from)
        } else {
            wall
        };
        part.closes = Some(Closing {
            roof,
            raised: Some(Raised {
                from,
                height_start: part.height_start,
                height_end: part.height_end,
                apex: part.apex,
                roof: part.roof,
            }),
        });
    }
    part.roof = Some(roof);
    true
}

/// Raises `wall`, standing under `edge`, to the roof's underside `under` (along the edge) where it lies lower, never
/// lowering it: its top the higher of the two, cut where that turns past what one apex holds; new walls' identifiers
/// from `next` on. Bound to the roof either way, a wall up to the underside already as it was (lot 11c), unless it
/// passes the roof's top, `depth` (metres) over the underside at most, somewhere. Whether it rose or was bound.
fn raise(
    level: &mut Level,
    (wall, roof): (&Wall, Id),
    edge: &Edge,
    (under, depth): (&[DVec2], f64),
    next: &mut u128,
) -> Result<bool, EditError> {
    let (s0, s1) = edge.span(wall);
    // The wall the closing first cut this one from, when it closed this roof before.
    // Or that another roof's cut off past its gable, which keeps the link.
    let origin = wall
        .closes
        .filter(|closing| closing.roof == roof || marked(wall))
        .and_then(|closing| closing.raised)
        .map_or(wall.id, |raised| raised.from);
    // The wall's top along the edge: `along` its axis from its start, `s` along the edge.
    let reversed = edge.direction.dot(wall.direction()) < 0.0;
    let along = |s: f64| {
        let along = (edge.from + edge.direction * s - wall.start).dot(wall.direction());
        Length::metres(along)
    };
    let top = |s: f64| wall.top_at(along(s)).in_metres();
    // Every place the higher of the two may turn: the underside's turns, the wall's apex, where they cross.
    let mut at: Vec<f64> = vec![s0, s1];
    at.extend(under.iter().map(|p| p.x).filter(|&x| x > s0 && x < s1));
    if let Some(apex) = wall.apex_within() {
        let point = wall.start + wall.direction() * apex.along.in_metres();
        at.push(edge.along(point));
    }
    at.sort_by(f64::total_cmp);
    let mut crossings = Vec::new();
    for pair in at.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (da, db) = (height(under, a) - top(a), height(under, b) - top(b));
        if da * db < 0.0 {
            crossings.push(a + (b - a) * da / (da - db));
        }
    }
    at.extend(crossings);
    at.sort_by(f64::total_cmp);
    at.dedup_by(|x, y| (*x - *y).abs() < SAME);
    let higher: Vec<DVec2> = at
        .iter()
        .map(|&s| DVec2::new(s, height(under, s).max(top(s))))
        .collect();
    if higher.iter().all(|p| p.y - top(p.x) < 1e-3) {
        // Passing the roof's top somewhere: the roof leans against it (a house's wall over a lean-to), left as it is
        // rather than cut down to the underside (11c's review).
        if at.iter().any(|&s| top(s) - height(under, s) > depth + SAME) {
            return Ok(false);
        }
        return Ok(bind(level, wall.id, roof));
    }
    // No cut within a thickness of the wall's ends: a stub there would be a wall shorter than it is thick.
    let walls = pieces(&trimmed(&higher, wall.thickness.in_metres()));
    // Cut from the wall's end back, each cut measured from its start: the first part keeps the wall's identifier. Not
    // through an opening (a gambrel's ridge over a gable's window, its bends either side, lot 11g): the wall left whole
    // there, bound, its solid following the underside all the same, its stored top through the highest turn.
    let mut cuts: Vec<f64> = walls[1..]
        .iter()
        .map(|(start, _, _)| start.x)
        .filter(|&s| clear_of_openings(level, wall.id, along(s)))
        .collect();
    if !reversed {
        cuts.reverse();
    }
    let mut parts = vec![wall.id];
    for s in cuts {
        let new = Id::from_u128(*next);
        *next += 1;
        super::walls::split_wall(level, wall.id, along(s), new)?;
        parts.push(new);
    }
    for id in parts {
        let part = level
            .walls
            .iter_mut()
            .find(|w| w.id == id)
            .expect("a part just cut");
        let (a, b) = (edge.along(part.start), edge.along(part.end));
        let (start, apex, end) = piece_of(&walls, &higher, (a.min(b), a.max(b)));
        let (first, last) = if reversed { (end, start) } else { (start, end) };
        // Its top as it was, kept the first time only: closed again, a wall keeps what it was before the first, its
        // parts cut now going back to the wall the first closing cut (a record naming a roof gone is none).
        match &mut part.closes {
            Some(closing) if closing.roof == roof => {
                if let Some(raised) = &mut closing.raised {
                    raised.from = origin;
                }
            }
            _ => {
                part.closes = Some(Closing {
                    roof,
                    raised: Some(Raised {
                        from: origin,
                        height_start: part.height_start,
                        height_end: part.height_end,
                        apex: part.apex,
                        roof: part.roof,
                    }),
                });
            }
        }
        part.height_start = Length::metres(first.y);
        part.height_end = Length::metres(last.y);
        part.apex = apex.map(|apex| Apex {
            along: Length::metres((apex.x - first.x).abs()),
            height: Length::metres(apex.y),
        });
        // Rising to the roof since (journal/D-009, R-new-bind), its stored top where the roof does not reach.
        part.roof = Some(roof);
    }
    Ok(true)
}

/// Puts `roof` in `level` (lot 11e, journal/D-009, R-new-outline): where walls close its gables and some gable's edge
/// is gone or new (a side made a slope or a gable, a corner moved, added or removed at a gable), the closing follows in
/// the same edit: the walls along the gables gone given back ([`reopen`]'s rules, the parts cut of one wall with them),
/// the roof put, its new gables closed over the floor slab `floor` ([`close_gables`]), new walls' identifiers from
/// `fresh` on. The walls of a gable whose edge stays are left as they are, a door in one kept, as are all of them when
/// no edge changes (a pitch, an overhang); so is a wall the closing raised that still stands under the roof by a gable
/// (the user's check of 11e: a gable pulled out past the walls keeps the wall under it, rising to it), while one no
/// longer under the roof, or by a gable made a slope, is given back (that fix's review).
pub(super) fn put_roof(
    level: &mut Level,
    floor: Option<&Polygon>,
    roof: crate::model::Roof,
    fresh: Id,
) -> Result<String, EditError> {
    let id = roof.id;
    let closed = level
        .walls
        .iter()
        .any(|wall| wall.closes.is_some_and(|closing| closing.roof == id));
    let old = level.roofs.iter().find(|old| old.id == id).cloned();
    let (gone, new) = old.map_or((Vec::new(), false), |old| changed_gables(&old, &roof));
    let raised = |wall: &Wall| {
        wall.closes
            .is_some_and(|closing| closing.roof == id && closing.raised.is_some())
    };
    let left = level
        .walls
        .iter()
        .any(|wall| raised(wall) && !under(&roof, wall));
    if !closed || (gone.is_empty() && !new && !left) {
        return Ok(super::elements::put(level, super::Element::Roof(roof)));
    }
    let counts = reopen_where(level, id, |wall| {
        let held = gone
            .iter()
            .any(|(edge, length, thickness)| edge.holds(wall, *length, *thickness));
        if !raised(wall) {
            held
        } else if under(&roof, wall) {
            held && !by_gable(&roof, wall)
        } else {
            true
        }
    })?;
    let name = super::elements::put(level, super::Element::Roof(roof));
    // The gables left another roof's, closed already, off the floor, or none: nothing more to close.
    match close_gables(level, floor, id, fresh) {
        Ok(_)
        | Err(
            EditError::GablesClosed
            | EditError::GablesUnderFloor
            | EditError::GablesOffFloor
            | EditError::GablesOfAnother
            | EditError::NoGable,
        ) => {}
        Err(error) => return Err(error),
    }
    Ok(format!(
        "{name}, the walls closing its gables following{}",
        reopened(counts)
    ))
}

/// Whether `wall` stands under `roof`: both ends of its axis within its outline, or within half its thickness of it (a
/// roof drawn on the walls' axes, LH3D's), as its middle, and its axis crossing no edge of it between (a notch pushed
/// in past it).
fn under(roof: &crate::model::Roof, wall: &Wall) -> bool {
    let half = wall.thickness.in_metres() / 2.0;
    let within = |point: DVec2| {
        roof.outline.contains(point)
            || roof
                .outline
                .closest(point)
                .is_some_and(|closest| closest.distance(point) <= half)
    };
    let (start, axis) = (wall.start, wall.end - wall.start);
    let length = axis.length();
    let crosses = roof.outline.edges().any(|(a, b)| {
        let edge = b - a;
        let across = axis.perp_dot(edge);
        if across.abs() <= SAME * length * edge.length() {
            return false;
        }
        let t = (a - start).perp_dot(edge) / across;
        let u = (a - start).perp_dot(axis) / across;
        (0.0..=1.0).contains(&u) && t * length > half && (1.0 - t) * length > half
    });
    within(wall.start) && within(wall.start.midpoint(wall.end)) && within(wall.end) && !crosses
}

/// Whether the side of `roof` nearest `wall`'s middle is a gable: the wall under it closes it.
fn by_gable(roof: &crate::model::Roof, wall: &Wall) -> bool {
    let middle = wall.start.midpoint(wall.end);
    let distance = |(a, b): (DVec2, DVec2)| {
        let along = (b - a).length_squared();
        let t = if along > 0.0 {
            ((middle - a).dot(b - a) / along).clamp(0.0, 1.0)
        } else {
            0.0
        };
        middle.distance(a + (b - a) * t)
    };
    roof.outline
        .edges()
        .enumerate()
        .min_by(|(_, a), (_, b)| distance(*a).total_cmp(&distance(*b)))
        .is_some_and(|(k, _)| {
            roof.sides
                .get(k)
                .is_some_and(|side| side.kind == RoofSideKind::Gable)
        })
}

/// The gables of `old` whose edge `new` no longer has (each with its edge, its length and its side's thickness), and
/// whether `new` has a gable along an edge `old` had none on.
fn changed_gables(
    old: &crate::model::Roof,
    new: &crate::model::Roof,
) -> (Vec<(Edge, f64, Length)>, bool) {
    let ends = |edge: &Edge, length: f64| (edge.from, edge.from + edge.direction * length);
    let same = |(a0, a1): (DVec2, DVec2), (b0, b1): (DVec2, DVec2)| {
        a0.distance(b0) <= SAME && a1.distance(b1) <= SAME
    };
    let (before, after) = (gables(old), gables(new));
    let gone = before
        .iter()
        .filter(|(_, edge, length)| {
            !after
                .iter()
                .any(|(_, other, l)| same(ends(edge, *length), ends(other, *l)))
        })
        .map(|&(k, edge, length)| (edge, length, old.sides[k].thickness))
        .collect();
    let new = after.iter().any(|(_, edge, length)| {
        !before
            .iter()
            .any(|(_, other, l)| same(ends(edge, *length), ends(other, *l)))
    });
    (gone, new)
}

/// Turns the roof `roof` of `level` a quarter ([`crate::roofing::quarter_turned`], lot 10d, any template's since 11h), the walls
/// closing its gables following ([`Wall::closes`]): those Close the gables put go, those it raised get their top back
/// and the parts it cut of one wall are merged again, then the new gables are closed, new walls' identifiers from
/// `fresh` on, over the floor slab `floor` ([`close_gables`]). No other wall is touched. Refused for a roof keeping
/// LH3D's faces, one whose outline is not of four sides, and one the generator would not build once turned.
pub(super) fn turn_quarter(
    level: &mut Level,
    floor: Option<&Polygon>,
    roof: Id,
    fresh: Id,
) -> Result<String, EditError> {
    let index = level
        .roofs
        .iter()
        .position(|r| r.id == roof)
        .ok_or(EditError::NoElement(roof))?;
    let old = level.roofs[index].clone();
    if !old.imported_faces.is_empty() {
        return Err(EditError::RoofNotGenerated);
    }
    let turned = crate::roofing::quarter_turned(&old).ok_or(EditError::NoQuarterTurn)?;
    crate::solid::generates(&turned).map_err(EditError::RoofNotBuilt)?;
    let closed = level
        .walls
        .iter()
        .any(|wall| wall.closes.is_some_and(|closing| closing.roof == roof));
    let (gone, above) = if closed { reopen(level, roof)? } else { (0, 0) };
    level.roofs[index] = turned;
    if !closed {
        return Ok("turn a quarter".to_owned());
    }
    match close_gables(level, floor, roof, fresh) {
        Ok(_)
        | Err(EditError::GablesClosed | EditError::GablesUnderFloor | EditError::GablesOffFloor) => {
        }
        Err(error) => return Err(error),
    }
    Ok(format!(
        "turn a quarter, the walls closing its gables following{}",
        reopened((gone, above))
    ))
}

/// What became of the openings when walls closing gables were given back ([`reopen`]'s counts), said after an edit's
/// name: those gone with the walls the closing put, those left above their wall's top; nothing when none.
pub(super) fn reopened((gone, above): (usize, usize)) -> String {
    let plural = |count: usize| if count == 1 { "" } else { "s" };
    let mut said = String::new();
    if gone > 0 {
        let _ = write!(
            said,
            ", {gone} door{} or window{} in the walls it had put removed",
            plural(gone),
            plural(gone)
        );
    }
    if above > 0 {
        let (s, its) = (plural(above), if above == 1 { "its" } else { "their" });
        let _ = write!(said, ", {above} opening{s} above {its} wall now");
    }
    said
}

/// The walls closing the gables of the roof `roof` in `level` given back as they were before Close the gables: those
/// it put removed with their openings, those it raised their top back, the parts it cut of one wall merged again. How
/// many openings went with the walls removed, and how many of those left now rise above their wall's top.
pub(super) fn reopen(level: &mut Level, roof: Id) -> Result<(usize, usize), EditError> {
    reopen_where(level, roof, |_| true)
}

/// The walls of `level` closing `roof` that `along` takes, and the parts cut of the same walls as those, each with
/// what it keeps of the closing.
fn closing_along(level: &Level, roof: Id, along: impl Fn(&Wall) -> bool) -> Vec<(Id, Closing)> {
    let of_roof = |wall: &Wall| wall.closes.filter(|closing| closing.roof == roof);
    let cut_from: Vec<Id> = level
        .walls
        .iter()
        .filter(|wall| along(wall))
        .filter_map(|wall| Some(of_roof(wall)?.raised?.from))
        .collect();
    level
        .walls
        .iter()
        .filter_map(|wall| {
            let closing = of_roof(wall)?;
            let part = closing
                .raised
                .is_some_and(|raised| cut_from.contains(&raised.from));
            (along(wall) || part).then_some((wall.id, closing))
        })
        .collect()
}

/// As [`reopen`], for the walls closing `roof` that `along` takes, and the parts cut of the same walls as those.
fn reopen_where(
    level: &mut Level,
    roof: Id,
    along: impl Fn(&Wall) -> bool,
) -> Result<(usize, usize), EditError> {
    let closing = closing_along(level, roof, along);
    let mut gone = 0;
    let mut parts: Vec<(Id, Id)> = Vec::new();
    for &(id, closing) in &closing {
        match closing.raised {
            None => {
                gone += level.openings.iter().filter(|o| o.wall == id).count();
                super::elements::remove(level, id)?;
            }
            Some(raised) => {
                let wall = level
                    .walls
                    .iter_mut()
                    .find(|w| w.id == id)
                    .expect("a wall of the level");
                wall.height_start = raised.height_start;
                wall.height_end = raised.height_end;
                wall.apex = raised.apex;
                wall.roof = raised.roof;
                wall.closes = None;
                parts.push((raised.from, id));
            }
        }
    }
    // Where the apex of each wall as it was lies in plan, its height: given back once its parts are merged.
    let apexes: Vec<(Id, DVec2, Length)> = parts
        .iter()
        .filter_map(|&(from, id)| {
            let wall = level.wall(id)?;
            let apex = wall.apex_within()?;
            Some((
                from,
                wall.start + wall.direction() * apex.along.in_metres(),
                apex.height,
            ))
        })
        .collect();
    // The parts of one wall merged again, the one keeping its identifier first, each pair tried once; forced, their
    // tops turning at the joint or at an apex being the wall's own.
    let mut tried: Vec<(Id, Id)> = Vec::new();
    loop {
        let pair = parts.iter().find_map(|&(from, a)| {
            let first = level.wall(a)?;
            parts.iter().find_map(|&(other_from, b)| {
                let second = level.wall(b)?;
                let meets = b != a
                    && other_from == from
                    && (first.end.distance(second.start) < ON_EDGE
                        || first.start.distance(second.end) < ON_EDGE);
                let pair = if b == from { (b, a) } else { (a, b) };
                (meets && !tried.contains(&pair)).then_some(pair)
            })
        });
        let Some((keep, other)) = pair else { break };
        tried.push((keep, other));
        // Refused (an opening's mesh turning round), the parts stay apart.
        let _ = super::walls::merge_walls(level, keep, other, true);
    }
    for (from, point, height) in apexes {
        for &(_, id) in parts.iter().filter(|(of, _)| *of == from) {
            if let Some(wall) = level.walls.iter_mut().find(|w| w.id == id) {
                let along = (point - wall.start).dot(wall.direction());
                let off = wall.direction().perp_dot(point - wall.start).abs();
                if off < ON_EDGE && along > ON_EDGE && along < wall.length().in_metres() - ON_EDGE {
                    wall.apex = Some(Apex {
                        along: Length::metres(along),
                        height,
                    });
                }
            }
        }
    }
    let above = closing
        .iter()
        .filter_map(|&(id, _)| level.wall(id))
        .map(|wall| {
            level
                .openings
                .iter()
                .filter(|opening| opening.wall == wall.id)
                .filter_map(crate::model::Opening::extent)
                .filter(|extent| {
                    extent.head
                        > wall
                            .top_at(extent.start)
                            .min(wall.top_at(extent.start + extent.width))
                })
                .count()
        })
        .sum();
    Ok((gone, above))
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{close_gables, reopen};
    use crate::edit::EditError;
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{Apex, FillingKind, Level, Opening, RoofSideKind, Wall, WallMaterials};
    use crate::roofing::{RoofSettings, RoofShape, over};
    use crate::units::{Angle, Length};

    /// The pitch of the roofs here, 35°: its tangent, and how far its underside lies under its top, plumb, for a
    /// thickness of 25 cm.
    const PITCH: f64 = 35.0;
    const THICKNESS: f64 = 0.25;

    fn tan() -> f64 {
        PITCH.to_radians().tan()
    }

    fn plumb() -> f64 {
        THICKNESS / PITCH.to_radians().cos()
    }

    /// A gable roof over `outline`, its base `base` above the level's floor: over an 8 by 6 m rectangle, its sides
    /// along `x` slope, those along `y` are gables.
    fn gable_roof(outline: Polygon, base: f64) -> crate::model::Roof {
        over(
            Id::from_u128(0x500),
            outline,
            Length::metres(base),
            &RoofSettings {
                shape: RoofShape::Gable,
                pitch: Angle::degrees(PITCH),
                overhang: Length::metres(0.4),
                thickness: Length::metres(THICKNESS),
                turned: false,
                level_ridges: true,
            },
        )
    }

    /// Four walls 20 cm thick and 2.5 m high round a rectangle of 8 by 6 m on their axes, the west one from
    /// (0, 6) to (0, 0).
    fn four_walls() -> Level {
        let corners = [[0.0, 0.0], [8.0, 0.0], [8.0, 6.0], [0.0, 6.0]].map(DVec2::from);
        Level {
            walls: (0..4_u8)
                .map(|k| Wall {
                    id: Id::from_u128(u128::from(k) + 1),
                    start: corners[usize::from(k)],
                    end: corners[usize::from(k + 1) % 4],
                    thickness: Length::metres(0.2),
                    height_start: Length::metres(2.5),
                    height_end: Length::metres(2.5),
                    materials: WallMaterials::default(),
                    apex: None,
                    closes: None,
                    roof: None,
                })
                .collect(),
            ..Level::default()
        }
    }

    /// The walls of `level` whose axis lies at `x`, along `y`.
    fn at_x(level: &Level, x: f64) -> Vec<&Wall> {
        level
            .walls
            .iter()
            .filter(|wall| (wall.start.x - x).abs() < 1e-9 && (wall.end.x - x).abs() < 1e-9)
            .collect()
    }

    /// A wall's top at `y`, along a wall running along `y`.
    fn top_at(wall: &Wall, y: f64) -> f64 {
        wall.top_at(Length::metres((y - wall.start.y).abs()))
            .in_metres()
    }

    #[test]
    fn closing_a_gable_on_a_level_without_walls_puts_walls_up_to_the_underside() {
        // A roof drawn on its level's floor over 8 by 6 m, as on a storey of its own: its top rises from y = 0 and
        // y = 6 to its ridge at y = 3; its underside meets the floor `plumb / tan` in from each eave.
        let roof = gable_roof(Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)), 0.0);
        let mut level = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        // A wall per gable, the side's thickness, its outer face on the outline, its top turning at an apex under the
        // ridge.
        assert_eq!(level.walls.len(), 2);
        for (x, name) in [(THICKNESS / 2.0, "west"), (8.0 - THICKNESS / 2.0, "east")] {
            let walls = at_x(&level, x);
            assert_eq!(walls.len(), 1, "{name}");
            let wall = walls[0];
            assert!((wall.thickness.in_metres() - THICKNESS).abs() < 1e-12);
            let apex = wall.apex_within().expect("an apex");
            let ridge = wall.start + wall.direction() * apex.along.in_metres();
            assert!(
                (ridge.y - 3.0).abs() < 1e-9,
                "{name}: under the ridge, {ridge}"
            );
            let (low, high) = (wall.start.y.min(wall.end.y), wall.start.y.max(wall.end.y));
            for y in [
                low,
                f64::midpoint(low, 3.0),
                3.0,
                f64::midpoint(3.0, high),
                high,
            ] {
                let under = y.min(6.0 - y) * tan() - plumb();
                assert!(
                    (top_at(wall, y) - under).abs() < 1e-6,
                    "{name} at {y}: {}",
                    top_at(wall, y)
                );
            }
            assert!(
                (wall.height_start.in_metres() - 0.01).abs() < 1e-9,
                "a centimetre at the eaves"
            );
        }
        assert!(level.walls.iter().all(|w| {
            w.closes
                .is_some_and(|c| c.roof == roof.id && c.raised.is_none())
        }));
        // Closed already: nothing to do, said.
        assert_eq!(
            close_gables(&mut level, None, roof.id, Id::from_u128(0x910)),
            Err(EditError::GablesClosed)
        );
    }

    #[test]
    fn a_jerkinhead_s_gable_is_closed_by_a_wall_bound_to_it() {
        // The gable roof's ends gables for 1.2 m, small hips over them (journal/D-005, R-new-segments): Close the
        // gables raises the west wall and puts the east ones as over a gable roof, bound to the roof, their tops under
        // the small hip, below where the ridge would have taken them.
        let mut level = four_walls();
        let outline = Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2));
        let mut roof = gable_roof(outline, 2.5);
        let plain = roof.clone();
        for side in &mut roof.sides {
            if side.kind == RoofSideKind::Gable {
                side.above = vec![crate::model::RoofSegment {
                    under: Length::metres(1.2),
                    kind: RoofSideKind::Slope {
                        pitch: Angle::degrees(PITCH),
                    },
                    thickness: Length::metres(THICKNESS),
                }];
            }
        }
        crate::solid::generates(&roof).expect("a jerkinhead");
        level.roofs.push(roof.clone());
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        let closing: Vec<&Wall> = level
            .walls
            .iter()
            .filter(|wall| wall.closes.is_some_and(|c| c.roof == roof.id))
            .collect();
        assert!(
            closing
                .iter()
                .any(|wall| wall.start.x.abs() < 1e-9 && wall.end.x.abs() < 1e-9)
        );
        assert!(
            closing.iter().all(|wall| wall.roof == Some(roof.id)),
            "{closing:?}"
        );
        let solids = crate::solid::level(
            &level,
            Length::ZERO,
            None,
            &std::collections::BTreeMap::new(),
            &[],
            &crate::library::Library::default(),
        );
        let highest = |x: f64| {
            solids
                .parts
                .iter()
                .filter(|part| {
                    closing.iter().any(|wall| {
                        part.element == Some(wall.id) && (wall.start.x - x).abs() < 1e-9
                    })
                })
                .filter_map(|part| part.mesh.bounds())
                .map(|(_, high)| high.z)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        // Along the wall's inner face, where the hip rising inwards takes its top highest.
        let under = |roof: &crate::model::Roof| {
            crate::solid::underside_along(roof, DVec2::new(0.1, -0.1), DVec2::new(0.1, 6.1))
                .expect("under the roof")
                .iter()
                .map(|p| p.y)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let (hip, ridge) = (under(&roof), under(&plain));
        assert!(
            hip < ridge - 0.3,
            "the hip's underside {hip} m, the ridge's {ridge} m"
        );
        assert!(
            (highest(0.0) - hip).abs() < 0.05,
            "the west wall up to {} m, the hip's underside {hip} m",
            highest(0.0)
        );
    }

    #[test]
    fn a_cut_a_hair_into_an_opening_is_taken_onto_its_side() {
        // As `split_wall` takes it: a cut within a millimetre of an opening's side clears the opening.
        let mut level = four_walls();
        let west = at_x(&level, 0.0)[0].clone();
        let window = Opening::new(
            Id::from_u128(0x990),
            &west,
            FillingKind::Window,
            west.length() / 2.0,
        );
        let extent = window.extent().expect("a window of a width");
        level.openings.push(window);
        let (start, end) = (extent.start, extent.start + extent.width);
        for (at, clear) in [
            (start + Length::metres(0.0005), true),
            (end - Length::metres(0.0005), true),
            (start + Length::metres(0.01), false),
            (start - Length::metres(0.01), true),
        ] {
            assert_eq!(
                super::clear_of_openings(&level, west.id, at),
                clear,
                "{at:?}"
            );
        }
    }

    #[test]
    fn a_gambrel_s_gable_wall_with_a_window_under_its_ridge_is_left_whole() {
        // The gable roof's slopes each 60° for 1 m, then 30° (lot 11g): the underside along a gable turns at both bends
        // and at the ridge, where a wall takes one apex. The west wall's window under the ridge: the wall is not cut
        // through it, left whole and bound, its stored top through the ridge's underside.
        let mut level = four_walls();
        let outline = Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2));
        let mut roof = gable_roof(outline, 2.5);
        for side in &mut roof.sides {
            if let RoofSideKind::Slope { pitch } = &mut side.kind {
                *pitch = Angle::degrees(60.0);
                side.above = vec![crate::model::RoofSegment {
                    under: Length::metres(1.0),
                    kind: RoofSideKind::Slope {
                        pitch: Angle::degrees(30.0),
                    },
                    thickness: Length::metres(THICKNESS),
                }];
            }
        }
        crate::solid::generates(&roof).expect("a gambrel");
        level.roofs.push(roof.clone());
        let west = at_x(&level, 0.0)[0].clone();
        let window = Opening::new(
            Id::from_u128(0x990),
            &west,
            FillingKind::Window,
            west.length() / 2.0,
        );
        level.openings.push(window);
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        let west_parts = at_x(&level, 0.0);
        let holding = west_parts
            .iter()
            .find(|wall| wall.id == west.id)
            .expect("the wall holding the window");
        assert_eq!(holding.roof, Some(roof.id));
        assert!(
            (holding.length() - west.length()).in_metres().abs() < 1e-9,
            "left whole: {west_parts:?}"
        );
        let apex = holding.apex.expect("its top turning under the ridge");
        assert!((apex.along.in_metres() - 3.0).abs() < 1e-6, "{apex:?}");
    }

    #[test]
    fn closing_the_gables_binds_its_walls() {
        // Raised or put, the walls closing the gables rise to the roof since (journal/D-009, R-new-bind): the 3D view
        // builds them under its underside, a pitch lowered later carrying them down. The gables opened again, each
        // wall is given back what it rose to before: the west wall risen to the roof already, the east one to none.
        let mut level = four_walls();
        let outline = Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2));
        let roof = gable_roof(outline, 2.5);
        level.roofs.push(roof.clone());
        let west = at_x(&level, 0.0)[0].id;
        level.walls.iter_mut().find(|w| w.id == west).unwrap().roof = Some(roof.id);
        let mut on_level = level.clone();
        on_level.roofs.clear();
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        let closing: Vec<&Wall> = level
            .walls
            .iter()
            .filter(|wall| wall.closes.is_some_and(|c| c.roof == roof.id))
            .collect();
        assert_ne!(closing.len(), 0, "walls closing the gables");
        for wall in &closing {
            assert_eq!(wall.roof, Some(roof.id), "{wall:?}");
        }
        // The pitch lowered: the walls' solids come down with the underside, their stored tops as Close set them.
        let mut lowered = level.clone();
        for side in &mut lowered.roofs[0].sides {
            if let crate::model::RoofSideKind::Slope { pitch } = &mut side.kind {
                *pitch = crate::units::Angle::degrees(20.0);
            }
        }
        let height = |level: &Level| {
            let solids = crate::solid::level(
                level,
                Length::ZERO,
                None,
                &std::collections::BTreeMap::new(),
                &[],
                &crate::library::Library::default(),
            );
            solids
                .parts
                .iter()
                .filter(|part| closing.iter().any(|wall| part.element == Some(wall.id)))
                .filter_map(|part| part.mesh.bounds())
                .map(|(_, high)| high.z)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        assert!(
            height(&lowered) < height(&level) - 0.3,
            "{} m, {} m",
            height(&lowered),
            height(&level)
        );
        let ridge = crate::solid::underside_along(
            &lowered.roofs[0],
            DVec2::new(-0.1, -0.1),
            DVec2::new(-0.1, 6.1),
        )
        .expect("under the roof")
        .iter()
        .map(|p| p.y)
        .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (height(&lowered) - ridge).abs() < 0.05,
            "{} m, the ridge's underside {ridge} m",
            height(&lowered)
        );
        super::reopen(&mut level, roof.id).expect("the gables opened");
        for wall in &level.walls {
            let expected = (wall.id == west).then_some(roof.id);
            assert_eq!(wall.roof, expected, "{wall:?}");
        }
    }

    #[test]
    fn closing_a_gable_raises_the_walls_under_it_to_the_underside() {
        // The roof over the walls' outer faces, on their top: the west wall's outer face lies on its gable.
        let mut level = four_walls();
        let outline = Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2));
        let roof = gable_roof(outline, 2.5);
        level.roofs.push(roof.clone());
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        // No wall added: the west wall cut where the underside rises past its top, its middle part turning at an
        // apex under the ridge, never lowered.
        let west = at_x(&level, 0.0);
        assert_eq!(west.len(), 3, "{west:?}");
        assert_eq!(at_x(&level, 8.0).len(), 3);
        assert_eq!(level.walls.len(), 2 + 3 + 3);
        assert_eq!(west.iter().filter(|w| w.apex_within().is_some()).count(), 1);
        for wall in west {
            for y in [
                wall.start.y,
                wall.end.y,
                f64::midpoint(wall.start.y, wall.end.y),
            ] {
                let under = 2.5 + (y + 0.1).min(6.1 - y) * tan() - plumb();
                assert!(
                    (top_at(wall, y) - under.max(2.5)).abs() < 1e-6,
                    "at {y}: {}",
                    top_at(wall, y)
                );
            }
        }
        // The sloped sides' walls stay as they were.
        assert!(
            level
                .walls
                .iter()
                .filter(|w| (w.start.y - w.end.y).abs() < 1e-9)
                .all(|w| {
                    w.height_start == Length::metres(2.5) && w.height_end == Length::metres(2.5)
                })
        );
    }

    #[test]
    fn a_roof_over_a_room_raises_the_walls_under_its_gables() {
        // The outline on the walls' inner faces: the walls' inner face lies on each gable.
        let mut level = four_walls();
        let roof = gable_roof(
            Polygon::rectangle(DVec2::splat(0.1), DVec2::new(7.8, 5.8)),
            2.5,
        );
        level.roofs.push(roof.clone());
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        assert_eq!(at_x(&level, 0.0).len(), 3, "raised, not doubled");
        assert_eq!(level.walls.len(), 2 + 3 + 3);
        assert!(
            level
                .walls
                .iter()
                .all(|w| w.thickness == Length::metres(0.2))
        );
    }

    #[test]
    fn a_roof_a_little_off_its_walls_raises_them_rather_than_doubling_them() {
        // LH3D's roofs, drawn by hand, lie a few centimetres off the walls under their gables (lot 11c): the outline
        // on the walls' axes, or 8 cm beyond their outer faces. Each wall within the gable's thickness of its edge,
        // either side, stands under it: raised, never doubled by a wall put beside it.
        for (low, size) in [(0.0, [8.0, 6.0]), (-0.18, [8.36, 6.36])] {
            let mut level = four_walls();
            let roof = gable_roof(
                Polygon::rectangle(DVec2::splat(low), DVec2::from(size)),
                2.5,
            );
            level.roofs.push(roof.clone());
            close_gables(&mut level, None, roof.id, Id::from_u128(0x900))
                .expect("two gables closed");
            assert_eq!(
                at_x(&level, 0.0).len(),
                3,
                "raised, not doubled: {:#?}",
                level.walls
            );
            assert_eq!(at_x(&level, 8.0).len(), 3);
            assert!(
                level
                    .walls
                    .iter()
                    .all(|w| w.thickness == Length::metres(0.2)),
                "no wall put"
            );
        }
    }

    #[test]
    fn a_wall_up_to_the_roof_already_is_bound_to_it_one_past_its_top_left() {
        // The west wall up to the underside already, its top within the roof's slab (lot 11c): bound to the roof, its
        // top as it was, so that it follows the roof; closed again, nothing more to close.
        let mut level = four_walls();
        let roof = gable_roof(
            Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2)),
            2.5,
        );
        level.roofs.push(roof.clone());
        let index = level
            .walls
            .iter()
            .position(|wall| wall.start.x.abs() < 1e-9 && wall.end.x.abs() < 1e-9)
            .expect("the west wall");
        let mut west = level.walls[index].clone();
        let under =
            crate::solid::underside_along(&roof, west.start, west.end).expect("under the roof");
        let ridge = under
            .iter()
            .copied()
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .expect("points");
        assert_eq!(under.len(), 3, "two planes over the wall: {under:?}");
        let up = 0.05;
        west.height_start = Length::metres(under[0].y + up);
        west.height_end = Length::metres(under[2].y + up);
        west.apex = Some(Apex {
            along: Length::metres(ridge.x * west.length().in_metres()),
            height: Length::metres(ridge.y + up),
        });
        level.walls[index] = west.clone();
        let mut closed = level.clone();
        close_gables(&mut closed, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        let bound = at_x(&closed, 0.0);
        assert_eq!(bound.len(), 1, "not cut: {bound:?}");
        assert_eq!(bound[0].roof, Some(roof.id));
        assert_eq!(bound[0].closes.map(|closing| closing.roof), Some(roof.id));
        assert_eq!(bound[0].height_start, west.height_start);
        assert_eq!(bound[0].apex, west.apex);
        assert_eq!(
            close_gables(&mut closed, None, roof.id, Id::from_u128(0x950)),
            Err(EditError::GablesClosed)
        );
        // 6 m high, past the roof's top: a wall the roof leans against, left as it is, not cut down to the underside
        // (11c's review); none put beside it.
        level.walls[index].height_start = Length::metres(6.0);
        level.walls[index].height_end = Length::metres(6.0);
        level.walls[index].apex = None;
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900))
            .expect("the east gable closed");
        let left = at_x(&level, 0.0);
        assert_eq!(left.len(), 1, "{left:?}");
        assert_eq!(left[0].roof, None);
        assert_eq!(left[0].closes, None);
        assert_eq!(left[0].height_start, Length::metres(6.0));
    }

    /// A wall along `y` from `start` to `end`, 20 cm thick, `height` high.
    fn wall_along(id: u128, start: [f64; 2], end: [f64; 2], height: f64) -> Wall {
        Wall {
            id: Id::from_u128(id),
            start: start.into(),
            end: end.into(),
            thickness: Length::metres(0.2),
            height_start: Length::metres(height),
            height_end: Length::metres(height),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        }
    }

    /// A lean-to `id` over `x` from `low` to `high` and `y` from -0.1 to 6.1, low on the north: its south side a gable
    /// as high all along, its others gables.
    fn lean_to(id: u128, low: f64, high: f64) -> crate::model::Roof {
        let mut roof = over(
            Id::from_u128(id),
            Polygon::rectangle(DVec2::new(low, -0.1), DVec2::new(high - low, 6.2)),
            Length::metres(2.5),
            &RoofSettings {
                shape: RoofShape::Gable,
                pitch: Angle::degrees(PITCH),
                overhang: Length::metres(0.4),
                thickness: Length::metres(THICKNESS),
                turned: false,
                level_ridges: true,
            },
        );
        let points = roof.outline.points().to_vec();
        let north = points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
        for (k, side) in roof.sides.iter_mut().enumerate() {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            side.kind = if (a.y - north).abs() < 1e-9 && (b.y - north).abs() < 1e-9 {
                RoofSideKind::Slope {
                    pitch: Angle::degrees(PITCH),
                }
            } else {
                RoofSideKind::Gable
            };
        }
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        roof
    }

    /// The walls of `level` along `y` = 0, by where they start along `x`.
    fn south(level: &Level) -> Vec<Wall> {
        let mut walls: Vec<Wall> = level
            .walls
            .iter()
            .filter(|wall| wall.start.y.abs() < 1e-9 && wall.end.y.abs() < 1e-9)
            .cloned()
            .collect();
        walls.sort_by(|a, b| a.start.x.min(a.end.x).total_cmp(&b.start.x.min(b.end.x)));
        walls
    }

    #[test]
    fn a_wall_running_past_a_gable_rises_under_it_only() {
        // Two rooms side by side under two lean-tos, the south wall running under both (the user's check of 11c), drawn
        // either way: the west roof's gable raises it only where it runs under it, the rest left for the east roof's;
        // given back whole.
        for reversed in [false, true] {
            let (start, end) = if reversed {
                ([10.0, 0.0], [0.0, 0.0])
            } else {
                ([0.0, 0.0], [10.0, 0.0])
            };
            let mut level = Level {
                walls: vec![
                    wall_along(1, start, end, 2.5),
                    wall_along(2, [10.0, 0.0], [10.0, 6.0], 2.5),
                    wall_along(3, [10.0, 6.0], [0.0, 6.0], 2.5),
                    wall_along(4, [0.0, 6.0], [0.0, 0.0], 2.5),
                    wall_along(5, [4.0, 0.0], [4.0, 6.0], 2.5),
                ],
                ..Level::default()
            };
            let west = lean_to(0x500, -0.1, 4.1);
            level.roofs.push(west.clone());
            let before = level.clone();
            close_gables(&mut level, None, west.id, Id::from_u128(0x900)).expect("closed");
            let parts = south(&level);
            assert_eq!(parts.len(), 2, "cut at the gable's end: {parts:?}");
            assert_eq!(parts[0].roof, Some(west.id), "{parts:?}");
            assert!(parts[0].height_start > Length::metres(5.0), "{parts:?}");
            assert_eq!(parts[1].roof, None, "{parts:?}");
            assert_eq!(parts[1].height_start, Length::metres(2.5));
            assert_eq!(parts[1].height_end, Length::metres(2.5));
            let mut reopened = level.clone();
            reopen(&mut reopened, west.id).expect("reopened");
            assert_eq!(south(&reopened), south(&before), "reversed: {reversed}");
            // The east roof's gable closes what is left of it; both opened again, in either order, it stands as it was,
            // in two walls where the east roof took its part.
            let east = lean_to(0x600, 3.9, 10.1);
            level.roofs.push(east.clone());
            close_gables(&mut level, None, east.id, Id::from_u128(0x950)).expect("closed");
            let parts = south(&level);
            assert_eq!(
                parts.iter().map(|part| part.roof).collect::<Vec<_>>(),
                [Some(west.id), Some(east.id)],
                "{parts:?}"
            );
            for order in [[west.id, east.id], [east.id, west.id]] {
                let mut reopened = level.clone();
                for roof in order {
                    reopen(&mut reopened, roof).expect("reopened");
                }
                for part in south(&reopened) {
                    assert_eq!(
                        (part.height_start, part.height_end, part.roof, part.closes),
                        (Length::metres(2.5), Length::metres(2.5), None, None),
                        "{part:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_wall_running_past_both_ends_of_a_gable_is_cut_twice_and_merged_back() {
        let mut level = Level {
            walls: vec![wall_along(1, [0.0, 0.0], [10.0, 0.0], 2.5)],
            roofs: vec![lean_to(0x500, 2.0, 8.0)],
            ..Level::default()
        };
        let before = level.clone();
        close_gables(&mut level, None, Id::from_u128(0x500), Id::from_u128(0x900)).expect("closed");
        let parts = south(&level);
        assert_eq!(
            parts
                .iter()
                .map(|part| part.roof.is_some())
                .collect::<Vec<_>>(),
            [false, true, false],
            "{parts:?}"
        );
        reopen(&mut level, Id::from_u128(0x500)).expect("reopened");
        assert_eq!(south(&level), south(&before));
    }

    #[test]
    fn a_wall_a_lean_to_leans_against_is_not_cut() {
        // A house's wall, 9 m high, running past both ends of a lean-to's high gable: left whole, as it was.
        let mut level = Level {
            walls: vec![wall_along(1, [0.0, 0.0], [10.0, 0.0], 9.0)],
            roofs: vec![lean_to(0x500, 2.0, 8.0)],
            ..Level::default()
        };
        let before = level.clone();
        let _ = close_gables(&mut level, None, Id::from_u128(0x500), Id::from_u128(0x900));
        assert_eq!(south(&level), south(&before));
    }

    #[test]
    fn an_lh3d_hole_is_left_open() {
        // LH3D's hole (lot 11c): the generator builds it as a gable's shape, left open; Close the gables puts no wall
        // on it, only on the gable.
        let mut roof = gable_roof(
            Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2)),
            2.5,
        );
        let points = roof.outline.points().to_vec();
        let west = (0..points.len())
            .find(|&k| {
                roof.sides[k].kind == RoofSideKind::Gable
                    && points[k].x < 0.0
                    && points[(k + 1) % points.len()].x < 0.0
            })
            .expect("a gable on the west");
        roof.sides[west].kind = RoofSideKind::Other {
            code: RoofSideKind::LH3D_HOLE,
        };
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        let mut level = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900))
            .expect("the east gable closed");
        assert_ne!(level.walls.len(), 0);
        assert!(
            level
                .walls
                .iter()
                .all(|wall| wall.start.x > 4.0 && wall.end.x > 4.0),
            "on the east gable only: {:?}",
            level.walls
        );
    }

    #[test]
    fn a_wall_put_beside_a_corner_overlaps_none() {
        // A lean-to against the house's north wall, wider than the house (lot 11c): its high side a gable 5 cm north
        // of the wall's axis, which stands under it and is raised; past the house's east
        // corner, a wall put along that gable, its axis off every footprint, its face against the corner's: it starts
        // at the corner's outer face, overlapping no wall.
        let mut level = four_walls();
        let outline = Polygon::rectangle(DVec2::new(-0.1, 6.05), DVec2::new(9.1, 2.95));
        let mut roof = over(
            Id::from_u128(0x500),
            outline,
            Length::metres(2.5),
            &RoofSettings {
                shape: RoofShape::Gable,
                pitch: Angle::degrees(PITCH),
                overhang: Length::metres(0.4),
                thickness: Length::metres(THICKNESS),
                turned: false,
                level_ridges: true,
            },
        );
        let points = roof.outline.points().to_vec();
        for (k, side) in roof.sides.iter_mut().enumerate() {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            side.kind = if (a.y - 9.0).abs() < 1e-9 && (b.y - 9.0).abs() < 1e-9 {
                crate::model::RoofSideKind::Slope {
                    pitch: Angle::degrees(PITCH),
                }
            } else {
                crate::model::RoofSideKind::Gable
            };
        }
        level.roofs.push(roof.clone());
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("the gables closed");
        let footprints: Vec<Vec<DVec2>> = crate::plan::footprints(&level.walls)
            .iter()
            .map(|footprint| footprint.outline().points().to_vec())
            .collect();
        for (a, one) in footprints.iter().enumerate() {
            for other in &footprints[a + 1..] {
                let area: f64 = crate::plan::shapes::intersection(
                    std::slice::from_ref(one),
                    std::slice::from_ref(other),
                )
                .iter()
                .map(crate::plan::shapes::Shape::area)
                .sum();
                assert!(area < 1e-9, "{area} m² overlapping: {:#?}", level.walls);
            }
        }
        let put: Vec<&Wall> = level
            .walls
            .iter()
            .filter(|wall| wall.closes.is_some_and(|closing| closing.raised.is_none()))
            .filter(|wall| {
                [wall.start.y, wall.end.y]
                    .iter()
                    .all(|y| (6.1..6.5).contains(y))
            })
            .collect();
        assert_eq!(
            put.len(),
            1,
            "{:?}",
            level
                .walls
                .iter()
                .map(|w| (w.start, w.end, w.closes.map(|c| c.raised.is_some())))
                .collect::<Vec<_>>()
        );
        // To the booleans' precision, which the footprints cut at.
        assert!(
            (put[0].start.x.min(put[0].end.x) - 8.1).abs() < 1e-6,
            "{:?}",
            put[0]
        );
    }

    #[test]
    fn a_gable_s_new_walls_stop_at_the_walls_across_them() {
        // Knee walls along the eaves only, 1 m high, the roof on them: the gables' walls stop at their faces.
        let mut level = four_walls();
        level.walls.retain(|w| (w.start.y - w.end.y).abs() < 1e-9);
        for wall in &mut level.walls {
            (wall.height_start, wall.height_end) = (Length::metres(1.0), Length::metres(1.0));
        }
        let roof = gable_roof(
            Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2)),
            1.0,
        );
        level.roofs.push(roof.clone());
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("two gables closed");
        let new: Vec<&Wall> = level.walls.iter().filter(|w| w.apex.is_some()).collect();
        assert_eq!(new.len(), 2);
        for wall in new {
            let (low, high) = (wall.start.y.min(wall.end.y), wall.start.y.max(wall.end.y));
            assert!(
                (low - 0.1).abs() < 1e-6 && (high - 5.9).abs() < 1e-6,
                "{low} to {high}"
            );
        }
    }

    #[test]
    fn closing_turning_and_closing_again_leaves_no_stub_at_the_corners() {
        // Walls 2.3 m high round 9 by 7 m, 25 cm thick, under a roof on their outer faces at 2.5 m (the user's
        // glitch: stubs of 2.5 cm cut at the corners, then walls of 6 cm put there).
        let corners = [[0.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]].map(DVec2::from);
        let mut level = Level {
            walls: (0..4_u8)
                .map(|k| Wall {
                    id: Id::from_u128(u128::from(k) + 1),
                    start: corners[usize::from(k)],
                    end: corners[usize::from(k + 1) % 4],
                    thickness: Length::metres(0.25),
                    height_start: Length::metres(2.3),
                    height_end: Length::metres(2.3),
                    materials: WallMaterials::default(),
                    apex: None,
                    closes: None,
                    roof: None,
                })
                .collect(),
            ..Level::default()
        };
        let roof = gable_roof(
            Polygon::rectangle(DVec2::splat(-0.125), DVec2::new(9.25, 7.25)),
            2.5,
        );
        level.roofs.push(roof.clone());
        let no_stub = |level: &Level| {
            for wall in &level.walls {
                assert!(
                    wall.length() >= wall.thickness,
                    "a stub: {wall:?}, among {:#?}",
                    level.walls
                );
            }
        };
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        no_stub(&level);
        let turned = crate::roofing::quarter_turned(&roof).expect("a gable roof");
        level.roofs = vec![turned.clone()];
        close_gables(&mut level, None, turned.id, Id::from_u128(0x910)).expect("closed again");
        no_stub(&level);
        assert!(
            level
                .walls
                .iter()
                .all(|w| w.thickness == Length::metres(0.25))
        );
        assert_eq!(
            level
                .walls
                .iter()
                .filter(|w| w.apex_within().is_some())
                .count(),
            4,
            "the four walls under the gables, each turning once"
        );
    }

    #[test]
    fn the_walls_closing_the_gables_follow_the_quarter_turned() {
        // Walls 2.3 m high under a roof at 2.5 m, its gables closed, then its ridge turned: the walls of the former
        // gables come back to 2.3 m, one wall each again; the new gables are closed.
        let corners = [[0.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]].map(DVec2::from);
        let walls: Vec<Wall> = (0..4_u8)
            .map(|k| Wall {
                id: Id::from_u128(u128::from(k) + 1),
                start: corners[usize::from(k)],
                end: corners[usize::from(k + 1) % 4],
                thickness: Length::metres(0.25),
                height_start: Length::metres(2.3),
                height_end: Length::metres(2.3),
                materials: WallMaterials::default(),
                apex: None,
                closes: None,
                roof: None,
            })
            .collect();
        let roof = gable_roof(
            Polygon::rectangle(DVec2::splat(-0.125), DVec2::new(9.25, 7.25)),
            2.5,
        );
        let mut level = Level {
            walls: walls.clone(),
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        super::turn_quarter(&mut level, None, roof.id, Id::from_u128(0x910)).expect("turned");
        let turned = &level.roofs[0];
        assert_eq!(Some(turned.clone()), crate::roofing::quarter_turned(&roof));
        // The walls along x, under the eaves now: back to one wall each, 2.3 m high, no apex.
        for x in [0.0, 9.0] {
            let along: Vec<&Wall> = at_x(&level, x);
            assert_eq!(along.len(), 1, "at x = {x}: {along:#?}");
            assert_eq!(along[0].apex, None);
            assert_eq!(along[0].tops(), (Length::metres(2.3), Length::metres(2.3)));
        }
        // The walls along y, under the gables now: closed, each turning at an apex.
        let across: Vec<&Wall> = level
            .walls
            .iter()
            .filter(|w| w.apex_within().is_some())
            .collect();
        assert_eq!(across.len(), 2);
        assert!(across.iter().all(|w| (w.start.y - w.end.y).abs() < 1e-9));
        // On a level without walls, the walls Close put go, and new ones close the new gables.
        let roof = gable_roof(Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)), 0.0);
        let mut bare = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        close_gables(&mut bare, None, roof.id, Id::from_u128(0x900)).expect("closed");
        super::turn_quarter(&mut bare, None, roof.id, Id::from_u128(0x910)).expect("turned");
        assert_eq!(bare.walls.len(), 2);
        assert!(
            bare.walls
                .iter()
                .all(|w| (w.start.y - w.end.y).abs() < 1e-9)
        );
        // A roof whose gables were not closed turns alone.
        let mut open = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        super::turn_quarter(&mut open, None, roof.id, Id::from_u128(0x910)).expect("turned");
        assert_eq!(open.walls, Vec::new());
    }

    /// The user's house: walls 2.3 m high round 9 by 7 m on their axes, 25 cm thick, under a gable roof over their
    /// outer faces at `base`, `thickness` thick.
    fn house(base: f64, thickness: f64) -> (Level, crate::model::Roof) {
        let corners = [[0.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]].map(DVec2::from);
        let walls = (0..4_u8)
            .map(|k| Wall {
                id: Id::from_u128(u128::from(k) + 1),
                start: corners[usize::from(k)],
                end: corners[usize::from(k + 1) % 4],
                thickness: Length::metres(0.25),
                height_start: Length::metres(2.3),
                height_end: Length::metres(2.3),
                materials: WallMaterials::default(),
                apex: None,
                closes: None,
                roof: None,
            })
            .collect();
        let mut roof = gable_roof(
            Polygon::rectangle(DVec2::splat(-0.125), DVec2::new(9.25, 7.25)),
            base,
        );
        for side in &mut roof.sides {
            side.thickness = Length::metres(thickness);
        }
        let level = Level {
            walls,
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        (level, roof)
    }

    #[test]
    fn turning_the_ridge_gives_back_only_the_walls_the_closing_changed() {
        // A thin roof, or one set higher: Close raises the walls' very ends. Four turns give the house back.
        for (base, thickness) in [(2.5, 0.15), (2.8, 0.25), (2.5, 0.25)] {
            let (mut level, roof) = house(base, thickness);
            let walls = level.walls.clone();
            close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
            for turn in 0..4_u128 {
                super::turn_quarter(
                    &mut level,
                    None,
                    roof.id,
                    Id::from_u128(0x1000 * (turn + 2)),
                )
                .expect("turned");
                // The house's own walls all there, none shorter than it is thick.
                for wall in &walls {
                    assert!(
                        level.wall(wall.id).is_some(),
                        "base {base}, turn {turn}: {:#?}",
                        level.walls
                    );
                }
                assert!(level.walls.iter().all(|w| w.length() >= w.thickness));
            }
            super::reopen(&mut level, roof.id).unwrap();
            assert_eq!(level.walls, walls, "base {base}, thickness {thickness}");
        }
        // The user's own walls along a gable, two in line of different materials, and an apex typed by hand on a
        // wall Close never touched: left as they are.
        let (mut level, roof) = house(2.5, 0.25);
        let west = level
            .walls
            .iter()
            .position(|w| w.start.x < 1e-9 && w.end.x < 1e-9)
            .unwrap();
        let mut half = level.walls[west].clone();
        level.walls[west].end = DVec2::new(0.0, 3.0);
        half.id = Id::from_u128(0x50);
        half.start = DVec2::new(0.0, 3.0);
        half.materials.left = Some(Id::from_u128(0x51));
        level.walls.push(half);
        let fence = Wall {
            id: Id::from_u128(0x60),
            start: DVec2::new(12.0, 0.0),
            end: DVec2::new(12.0, 7.0),
            apex: Some(Apex {
                along: Length::metres(3.5),
                height: Length::metres(4.0),
            }),
            ..level.walls[0].clone()
        };
        level.walls.push(fence.clone());
        let walls = level.walls.clone();
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        super::turn_quarter(&mut level, None, roof.id, Id::from_u128(0x2000)).expect("turned");
        super::reopen(&mut level, roof.id).unwrap();
        let sorted = |mut walls: Vec<Wall>| {
            walls.sort_by_key(|w| w.id.as_u128());
            walls
        };
        assert_eq!(sorted(level.walls.clone()), sorted(walls));
    }

    #[test]
    fn turning_the_ridge_says_what_became_of_the_openings() {
        // On a level without walls: a window in a wall Close put goes with it, said.
        let roof = gable_roof(Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)), 0.0);
        let mut bare = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        close_gables(&mut bare, None, roof.id, Id::from_u128(0x900)).expect("closed");
        let wall = bare.walls[0].clone();
        let mut window = Opening::new(
            Id::from_u128(0x990),
            &wall,
            FillingKind::Window,
            wall.length() / 2.0,
        );
        window.outline = Polygon::rectangle(DVec2::new(0.0, 0.3), DVec2::new(0.6, 0.6));
        bare.openings.push(window);
        let name =
            super::turn_quarter(&mut bare, None, roof.id, Id::from_u128(0x910)).expect("turned");
        assert!(
            name.contains("1 door or window in the walls it had put removed"),
            "{name}"
        );
        assert_eq!(bare.openings, Vec::new());
        // The elevation changed after closing: the walls it put still go.
        let mut raised = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        close_gables(&mut raised, None, roof.id, Id::from_u128(0x900)).expect("closed");
        raised.roofs[0].base = Length::metres(0.5);
        super::turn_quarter(&mut raised, None, roof.id, Id::from_u128(0x910)).expect("turned");
        assert!(
            raised
                .walls
                .iter()
                .all(|w| (w.start.y - w.end.y).abs() < 1e-9),
            "{:#?}",
            raised.walls
        );
        // A window high in a raised gable wall, above its wall once it comes back down: said.
        let (mut level, roof) = house(2.5, 0.25);
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        let gable = level
            .walls
            .iter()
            .find(|w| w.apex_within().is_some())
            .unwrap()
            .clone();
        let apex = gable.apex_within().unwrap().along;
        let mut high = Opening::new(Id::from_u128(0x991), &gable, FillingKind::Window, apex);
        high.outline = Polygon::rectangle(DVec2::new(0.0, 2.8), DVec2::new(0.6, 0.6));
        level.openings.push(high);
        let name =
            super::turn_quarter(&mut level, None, roof.id, Id::from_u128(0x910)).expect("turned");
        assert!(name.contains("1 opening above its wall now"), "{name}");
        // A turned roof the generator refuses: refused, closed or not, saying why.
        let mut wide = gable_roof(Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)), 0.0);
        wide.sides[0].windows.push(crate::model::SlopeWindow {
            id: Id::from_u128(0x992),
            name: String::new(),
            offset: DVec2::new(0.5, 1.0),
            size: DVec2::new(7.0, 1.0),
            asset: None,
        });
        let mut closed = Level {
            roofs: vec![wide.clone()],
            ..Level::default()
        };
        close_gables(&mut closed, None, wide.id, Id::from_u128(0x900)).expect("closed");
        assert!(matches!(
            super::turn_quarter(&mut closed, None, wide.id, Id::from_u128(0x910)),
            Err(EditError::RoofNotBuilt(_))
        ));
    }

    #[test]
    fn removing_a_roof_gives_back_the_walls_closing_its_gables() {
        // The user's house, its gables closed: the roof removed, its walls as they were, alone or among several.
        let (mut level, roof) = house(2.5, 0.25);
        let walls = level.walls.clone();
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        let name = super::super::elements::remove(&mut level, roof.id).expect("removed");
        assert_eq!(
            name,
            "remove a roof, the walls closing its gables given back"
        );
        assert_eq!(level.walls, walls);
        assert_eq!(level.roofs, Vec::new());
        // On a level without walls: the walls it put go with it.
        let bare_roof = gable_roof(Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)), 0.0);
        let mut bare = Level {
            roofs: vec![bare_roof.clone()],
            ..Level::default()
        };
        close_gables(&mut bare, None, bare_roof.id, Id::from_u128(0x900)).expect("closed");
        let wall = bare.walls[0].clone();
        let mut window = Opening::new(
            Id::from_u128(0x990),
            &wall,
            FillingKind::Window,
            wall.length() / 2.0,
        );
        window.outline = Polygon::rectangle(DVec2::new(0.0, 0.3), DVec2::new(0.6, 0.6));
        bare.openings.push(window);
        let name = super::super::elements::remove(&mut bare, bare_roof.id).expect("removed");
        assert!(
            name.contains("1 door or window in the walls it had put removed"),
            "{name}"
        );
        assert_eq!(bare, Level::default());
    }

    /// The west wall of [`house`]'s level, the one along x = 0 from its north end.
    fn west(level: &Level) -> Vec<Wall> {
        let mut walls: Vec<Wall> = at_x(level, 0.0).into_iter().cloned().collect();
        walls.sort_by(|a, b| b.start.y.total_cmp(&a.start.y));
        walls
    }

    #[test]
    fn what_the_user_did_to_the_walls_closing_a_gable_stays() {
        // A cut made after closing stays when the gables open, each part's top given back.
        let (mut level, roof) = house(2.5, 0.25);
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        let middle = west(&level)
            .into_iter()
            .find(|w| w.apex_within().is_some())
            .unwrap();
        super::super::walls::split_wall(
            &mut level,
            middle.id,
            Length::metres(1.0),
            Id::from_u128(0x77),
        )
        .unwrap();
        super::reopen(&mut level, roof.id).unwrap();
        let parts = west(&level);
        assert_eq!(parts.len(), 2, "{parts:#?}");
        assert!(
            parts
                .iter()
                .all(|w| w.tops() == (Length::metres(2.3), Length::metres(2.3)))
        );
        // A wall with an apex of its own, under a gable: whole again, its apex where it was.
        let (mut level, roof) = house(2.5, 0.25);
        let index = level
            .walls
            .iter()
            .position(|w| w.start.x < 1e-9 && w.end.x < 1e-9)
            .unwrap();
        level.walls[index].apex = Some(Apex {
            along: Length::metres(3.5),
            height: Length::metres(2.6),
        });
        let walls = level.walls.clone();
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        super::reopen(&mut level, roof.id).unwrap();
        assert_eq!(level.walls, walls);
        // A top the user set on a raised wall: no longer the closing's to give back.
        let (mut level, roof) = house(2.5, 0.25);
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        let mut middle = west(&level)
            .into_iter()
            .find(|w| w.apex_within().is_some())
            .unwrap();
        middle.apex = Some(Apex {
            height: Length::metres(5.0),
            ..middle.apex.unwrap()
        });
        super::super::elements::put(
            &mut level,
            crate::edit::Element::Wall(Box::new(middle.clone())),
        );
        assert_eq!(level.wall(middle.id).unwrap().closes, None);
        super::reopen(&mut level, roof.id).unwrap();
        assert_eq!(level.wall(middle.id).unwrap().apex, middle.apex);
        // A second roof over the same walls: they close the first's gables, left to it, said.
        let (mut level, roof) = house(2.5, 0.25);
        close_gables(&mut level, None, roof.id, Id::from_u128(0x900)).expect("closed");
        let other = crate::model::Roof {
            id: Id::from_u128(0x501),
            ..roof.clone()
        };
        level.roofs.push(other.clone());
        assert_eq!(
            close_gables(&mut level, None, other.id, Id::from_u128(0x910)),
            Err(EditError::GablesOfAnother)
        );
    }

    #[test]
    fn removing_a_roof_and_its_walls_together_does_not_hang_on_their_order() {
        let (level, roof) = house(2.5, 0.25);
        let mut project = crate::sample::bundle().project;
        project.storeys[1].level = level;
        let at = crate::edit::LevelRef::Storey(project.storeys[1].id);
        close_gables(
            &mut project.storeys[1].level,
            None,
            roof.id,
            Id::from_u128(0x900),
        )
        .expect("closed");
        let middle = west(&project.storeys[1].level)
            .into_iter()
            .find(|w| w.apex_within().is_some())
            .unwrap()
            .id;
        let mut results = Vec::new();
        for order in [[(at, roof.id), (at, middle)], [(at, middle), (at, roof.id)]] {
            let mut copy = project.clone();
            super::super::elements::remove_several(&mut copy, &order).expect("removed");
            results.push(copy.storeys[1].level.clone());
        }
        assert_eq!(results[0], results[1]);
        assert!(results[0].wall(middle).is_none(), "the wall given went");
    }

    #[test]
    fn a_door_goes_in_a_gable_s_wall() {
        let mut project = crate::sample::bundle().project;
        let roof = gable_roof(Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)), 0.0);
        let attic = crate::model::Storey {
            id: Id::from_u128(0xA771C),
            name: "Attic".to_owned(),
            elevation: Length::metres(5.2),
            height: Length::metres(2.0),
            floor: None,
            level: Level {
                roofs: vec![roof.clone()],
                ..Level::default()
            },
        };
        project.storeys.push(attic);
        let level = crate::edit::LevelRef::Storey(Id::from_u128(0xA771C));
        crate::edit::apply(
            &mut project,
            &crate::edit::Edit::CloseGables {
                level,
                roof: roof.id,
                fresh: Id::from_u128(0x900),
            },
        )
        .expect("closed");
        let walls = &project.storeys[2].level.walls;
        // A door 0.9 m wide and 1.2 m high, centred under the ridge, across the apex of the west gable's wall.
        let wall = walls
            .iter()
            .find(|w| w.start.x < 1.0)
            .expect("the west gable's wall")
            .clone();
        let apex = wall.apex_within().expect("an apex").along;
        let mut door = Opening::new(Id::from_u128(0x990), &wall, FillingKind::Door, apex);
        door.position = apex - Length::metres(0.45);
        door.outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(0.9, 1.2));
        // Under the wall's top at both its sides, the top falling 0.70 m a metre from the apex's 1.79 m.
        for side in [door.position, door.position + Length::metres(0.9)] {
            assert!(wall.top_at(side) > Length::metres(1.2), "{side:?}");
        }
        crate::edit::apply(
            &mut project,
            &crate::edit::Edit::Put {
                level,
                element: crate::edit::Element::Opening(door),
            },
        )
        .expect("a door in the gable's wall, as in any wall");
        assert_eq!(project.storeys[2].level.openings.len(), 1);
    }

    /// The sample with an attic holding a gable roof over 8 by 6 m on its floor, its gables closed by walls Close the
    /// gables put; the attic's level.
    fn attic_closed() -> (
        crate::model::Project,
        crate::edit::LevelRef,
        crate::model::Roof,
    ) {
        let mut project = crate::sample::bundle().project;
        let roof = gable_roof(Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)), 0.0);
        project.storeys.push(crate::model::Storey {
            id: Id::from_u128(0xA771C),
            name: "Attic".to_owned(),
            elevation: Length::metres(5.2),
            height: Length::metres(2.0),
            floor: None,
            level: Level {
                roofs: vec![roof.clone()],
                ..Level::default()
            },
        });
        let level = crate::edit::LevelRef::Storey(Id::from_u128(0xA771C));
        crate::edit::apply(
            &mut project,
            &crate::edit::Edit::CloseGables {
                level,
                roof: roof.id,
                fresh: Id::from_u128(0x900),
            },
        )
        .expect("closed");
        (project, level, roof)
    }

    /// `roof` put in `level` of `project`, as the side panel puts it.
    fn put_roof(
        project: &mut crate::model::Project,
        level: crate::edit::LevelRef,
        roof: crate::model::Roof,
    ) -> Result<String, EditError> {
        crate::edit::apply(
            project,
            &crate::edit::Edit::Put {
                level,
                element: crate::edit::Element::Roof(roof),
            },
        )
    }

    /// The walls of the attic closing its roof: their ends, `x` and `y` rounded to the centimetre.
    fn closing(project: &crate::model::Project) -> Vec<[i64; 4]> {
        #[expect(clippy::cast_possible_truncation, reason = "centimetres of a house")]
        let cm = |v: f64| (v * 100.0).round() as i64;
        let mut ends: Vec<[i64; 4]> = project.storeys[2]
            .level
            .walls
            .iter()
            .filter(|wall| wall.closes.is_some() && wall.roof.is_some())
            .map(|wall| {
                [
                    cm(wall.start.x),
                    cm(wall.start.y),
                    cm(wall.end.x),
                    cm(wall.end.y),
                ]
            })
            .collect();
        ends.sort_unstable();
        ends
    }

    #[test]
    fn a_slope_made_a_gable_is_closed_like_the_others() {
        // Lot 11e: the south slope made a gable, its wall is put as Close the gables would; the others stay.
        let (mut project, level, roof) = attic_closed();
        let before = closing(&project);
        assert_eq!(before.len(), 2, "{before:?}");
        let mut shed = roof.clone();
        shed.sides[0].kind = RoofSideKind::Gable;
        put_roof(&mut project, level, shed).expect("a shed roof");
        let after = closing(&project);
        assert_eq!(after.len(), 3, "{after:?}");
        assert!(after.iter().any(|e| e[1] == 13 && e[3] == 13), "{after:?}");
    }

    #[test]
    fn a_gable_made_a_slope_lets_its_walls_go() {
        let (mut project, level, roof) = attic_closed();
        let mut hip = roof.clone();
        hip.sides[1].kind = RoofSideKind::Slope {
            pitch: Angle::degrees(PITCH),
        };
        put_roof(&mut project, level, hip).expect("a hip at the east");
        let after = closing(&project);
        assert_eq!(after.len(), 1, "the west's alone: {after:?}");
        assert!(after[0][0] == 13 && after[0][2] == 13, "{after:?}");
        assert_eq!(
            project.storeys[2].level.walls.len(),
            1,
            "the east's wall, put, gone"
        );
    }

    #[test]
    fn a_gable_s_corner_moved_takes_the_closing_again() {
        // The reserve of 11d's review: the east gable's south corner moved a metre east, its wall goes along the edge
        // slanted now, its outer face on it.
        let (mut project, level, roof) = attic_closed();
        let moved = crate::roofing::corner_moved(&roof, 1, DVec2::new(9.0, 0.0)).expect("a corner");
        put_roof(&mut project, level, moved).expect("built");
        let after = closing(&project);
        assert_eq!(after.len(), 2, "{after:?}");
        assert!(
            after.iter().any(|e| e[0] == 880 && e[2] == 795),
            "{after:?}"
        );
        assert!(after.iter().all(|e| e[0] != 788), "{after:?}");
        // A corner removed joining the east gable into the south slope, which comes first: its wall goes.
        let (mut project, level, roof) = attic_closed();
        let joined = crate::roofing::corner_removed(&roof, 1).expect("four corners");
        put_roof(&mut project, level, joined).expect("built");
        let after = closing(&project);
        assert!(
            after.iter().all(|e| e[0] < 100 && e[2] < 100),
            "the west's alone: {after:?}"
        );
    }

    /// The sample's first floor (its floor slab on the walls' axes, 9 by 7 m) under a gable roof over the walls' outer
    /// faces, on their top, its gables east and west closed by the walls there raised.
    fn first_floor_closed(
        outline: Polygon,
    ) -> (
        crate::model::Project,
        crate::edit::LevelRef,
        crate::model::Roof,
        Result<String, EditError>,
    ) {
        let mut project = crate::sample::bundle().project;
        let roof = gable_roof(outline, 2.5);
        project.storeys[1].level.roofs.push(roof.clone());
        let level = crate::edit::LevelRef::Storey(project.storeys[1].id);
        let closed = crate::edit::apply(
            &mut project,
            &crate::edit::Edit::CloseGables {
                level,
                roof: roof.id,
                fresh: Id::from_u128(0x900),
            },
        );
        (project, level, roof, closed)
    }

    /// The outer faces of the sample's walls, 25 cm thick round 9 by 7 m on their axes.
    fn outer_faces() -> Polygon {
        Polygon::rectangle(DVec2::splat(-0.125), DVec2::new(9.25, 7.25))
    }

    #[test]
    fn a_gable_pulled_off_the_floor_keeps_the_wall_under_it_rising_to_the_roof() {
        // The user's check of 11e: the east gable's middle pulled out past the floor slab, both halves gables. The wall
        // the closing raised stays bound to the roof, rising to its underside; no wall is put off the floor.
        let (mut project, level, roof, closed) = first_floor_closed(outer_faces());
        closed.expect("the gables closed");
        let split = crate::roofing::split_side(&roof, 1, Length::metres(3.625)).expect("split");
        let pointed = crate::roofing::corner_moved(&split, 2, DVec2::new(9.7, 3.6)).expect("moved");
        put_roof(&mut project, level, pointed).expect("built");
        let walls = &project.storeys[1].level.walls;
        assert!(
            walls.iter().all(|w| w.start.x.max(w.end.x) <= 9.125),
            "{walls:#?}"
        );
        let east: Vec<&Wall> = walls
            .iter()
            .filter(|w| {
                (w.start.x - 9.0).abs() < super::SAME && (w.end.x - 9.0).abs() < super::SAME
            })
            .collect();
        assert_ne!(east.len(), 0, "{walls:#?}");
        assert!(
            east.iter().all(|w| w.roof == Some(roof.id)
                && w.closes
                    .is_some_and(|c| c.roof == roof.id && c.raised.is_some())),
            "{east:#?}"
        );
    }

    #[test]
    fn a_gable_pulled_out_then_in_past_the_wall_gives_it_back() {
        // 11e's fix's review: the wall kept under a gable pulled out, the gable then pushed in past it, the wall stands
        // outside the roof: given back, not left at its gable's top.
        let (mut project, level, roof, closed) = first_floor_closed(outer_faces());
        closed.expect("the gables closed");
        let split = crate::roofing::split_side(&roof, 1, Length::metres(3.625)).expect("split");
        let out = crate::roofing::corner_moved(&split, 2, DVec2::new(9.7, 3.6)).expect("out");
        put_roof(&mut project, level, out.clone()).expect("built");
        let notch = crate::roofing::corner_moved(&out, 2, DVec2::new(6.0, 3.6)).expect("in");
        put_roof(&mut project, level, notch).expect("built");
        let walls = &project.storeys[1].level.walls;
        let east = walls
            .iter()
            .find(|w| w.id == Id::from_u128(0xc))
            .expect("the east wall");
        assert_eq!((east.closes, east.roof), (None, None), "{east:#?}");
    }

    #[test]
    fn gables_made_slopes_give_back_the_walls_raised_under_them() {
        // 11e's fix's review: a hip made of the closed roof leaves it no longer closed; a gable made again waits for
        // Close the gables.
        let (mut project, level, roof, closed) = first_floor_closed(outer_faces());
        closed.expect("the gables closed");
        let mut hip = roof.clone();
        for k in [1, 3] {
            hip.sides[k].kind = RoofSideKind::Slope {
                pitch: Angle::degrees(PITCH),
            };
        }
        put_roof(&mut project, level, hip.clone()).expect("a hip");
        let bound = |project: &crate::model::Project| {
            project.storeys[1]
                .level
                .walls
                .iter()
                .filter(|w| w.closes.is_some() || w.roof.is_some())
                .count()
        };
        assert_eq!(bound(&project), 0);
        hip.sides[1].kind = RoofSideKind::Gable;
        put_roof(&mut project, level, hip).expect("a gable again");
        assert_eq!(bound(&project), 0, "not closed by itself");
    }

    #[test]
    fn no_wall_is_put_off_the_storey_s_floor() {
        // The east gable two metres past the floor slab: the west's wall raised, nothing put at the east, said.
        let outline = Polygon::rectangle(DVec2::splat(-0.125), DVec2::new(11.25, 7.25));
        let (project, _, _, closed) = first_floor_closed(outline);
        let name = closed.expect("the west gable closed");
        assert!(name.contains("off the floor"), "{name}");
        let walls = &project.storeys[1].level.walls;
        assert!(
            walls.iter().all(|w| w.start.x.max(w.end.x) <= 9.125),
            "{walls:#?}"
        );
        // Both gables past it: nothing to close, said so.
        let outline = Polygon::rectangle(DVec2::new(-2.125, -0.125), DVec2::new(13.25, 7.25));
        let (_, _, _, closed) = first_floor_closed(outline);
        assert_eq!(closed, Err(EditError::GablesOffFloor));
    }

    #[test]
    fn on_the_ground_storey_a_gable_off_the_floor_stands_on_the_ground() {
        // A shed beside the sample's ground floor, off its floor slab: its gables' walls stand on the ground, as in the
        // user's project (an entrance's lean-to).
        // A cellar under it: the ground floor stands on the ground still.
        let mut project = crate::sample::bundle().project;
        project.storeys.insert(
            0,
            crate::model::Storey {
                id: Id::from_u128(0xCE11A),
                name: "Cellar".to_owned(),
                elevation: Length::metres(-2.5),
                height: Length::metres(2.5),
                floor: None,
                level: Level::default(),
            },
        );
        project.storeys.swap(0, 1);
        let roof = gable_roof(
            Polygon::rectangle(DVec2::new(10.0, 0.0), DVec2::new(4.0, 3.0)),
            2.5,
        );
        project.storeys[0].level.roofs.push(roof.clone());
        let (walls, ground) = (project.storeys[0].level.walls.len(), project.storeys[0].id);
        crate::edit::apply(
            &mut project,
            &crate::edit::Edit::CloseGables {
                level: crate::edit::LevelRef::Storey(ground),
                roof: roof.id,
                fresh: Id::from_u128(0x900),
            },
        )
        .expect("closed on the ground");
        assert!(project.storeys[0].level.walls.len() > walls);
    }

    #[test]
    fn a_roof_s_pitch_changed_keeps_the_walls_closing_its_gables() {
        // The gables' edges unchanged: no closing again, the walls and a door in one kept, following the underside.
        let (mut project, level, roof) = attic_closed();
        let wall = project.storeys[2].level.walls[0].clone();
        let apex = wall.apex_within().expect("an apex").along;
        let mut door = Opening::new(Id::from_u128(0x990), &wall, FillingKind::Door, apex);
        door.position = apex - Length::metres(0.45);
        door.outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(0.9, 1.2));
        crate::edit::apply(
            &mut project,
            &crate::edit::Edit::Put {
                level,
                element: crate::edit::Element::Opening(door),
            },
        )
        .expect("a door");
        let walls = project.storeys[2].level.walls.clone();
        let mut steeper = roof.clone();
        for side in &mut steeper.sides {
            if matches!(side.kind, RoofSideKind::Slope { .. }) {
                side.kind = RoofSideKind::Slope {
                    pitch: Angle::degrees(45.0),
                };
            }
        }
        put_roof(&mut project, level, steeper).expect("steeper");
        assert_eq!(project.storeys[2].level.walls, walls);
        assert_eq!(project.storeys[2].level.openings.len(), 1);
    }

    /// `project`'s attic with a door 0.9 by 1.2 m under the apex of its west gable's wall; that wall.
    fn door_in_the_west_gable(
        project: &mut crate::model::Project,
        level: crate::edit::LevelRef,
    ) -> Wall {
        let wall = project.storeys[2]
            .level
            .walls
            .iter()
            .find(|w| w.start.x < 1.0)
            .expect("the west gable's wall")
            .clone();
        let apex = wall.apex_within().expect("an apex").along;
        let mut door = Opening::new(Id::from_u128(0x990), &wall, FillingKind::Door, apex);
        door.position = apex - Length::metres(0.45);
        door.outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(0.9, 1.2));
        crate::edit::apply(
            project,
            &crate::edit::Edit::Put {
                level,
                element: crate::edit::Element::Opening(door),
            },
        )
        .expect("a door");
        wall
    }

    #[test]
    fn a_gable_whose_edge_stays_keeps_its_walls_and_their_doors() {
        // 11e's review: the east gable changed, by a side switched or a corner moved, the west's wall and its door stay.
        for change in 0..3 {
            let (mut project, level, roof) = attic_closed();
            let west = door_in_the_west_gable(&mut project, level);
            let changed = match change {
                0 => {
                    let mut hip = roof.clone();
                    hip.sides[1].kind = RoofSideKind::Slope {
                        pitch: Angle::degrees(PITCH),
                    };
                    hip
                }
                1 => {
                    crate::roofing::corner_moved(&roof, 1, DVec2::new(9.0, 0.0)).expect("a corner")
                }
                _ => {
                    let mut shed = roof.clone();
                    shed.sides[0].kind = RoofSideKind::Gable;
                    shed
                }
            };
            put_roof(&mut project, level, changed).expect("built");
            let walls = &project.storeys[2].level.walls;
            // The same wall where it stood, still closing the roof; its stored top may follow the new underside.
            let now = walls.iter().find(|w| w.id == west.id).expect("kept");
            assert_eq!(
                (now.start, now.end, now.closes, now.roof),
                (west.start, west.end, west.closes, west.roof),
                "change {change}"
            );
            assert_eq!(
                project.storeys[2].level.openings.len(),
                1,
                "change {change}"
            );
        }
    }

    #[test]
    fn a_gable_left_to_another_roof_s_wall_lets_the_edit_through() {
        // 11e's review: roof A's east gable stands on the wall closing roof B's west gable; A's west gable made a slope,
        // what is left to close is B's: the edit goes through.
        let wall = wall_along(1, [8.0, 0.0], [8.0, 6.0], 2.5);
        let a = gable_roof(
            Polygon::rectangle(DVec2::new(0.0, 0.0), DVec2::new(8.0, 6.0)),
            2.5,
        );
        let mut b = gable_roof(
            Polygon::rectangle(DVec2::new(8.0, 0.0), DVec2::new(8.0, 6.0)),
            2.5,
        );
        b.id = Id::from_u128(0x501);
        let mut level = Level {
            walls: vec![wall],
            roofs: vec![a.clone(), b.clone()],
            ..Level::default()
        };
        close_gables(&mut level, None, b.id, Id::from_u128(0x900)).expect("B closed");
        close_gables(&mut level, None, a.id, Id::from_u128(0x910))
            .expect("A's west closed, its east B's");
        assert_eq!(
            level.walls[0].closes.map(|closing| closing.roof),
            Some(b.id),
            "the wall between them B's"
        );
        let mut hip = a.clone();
        hip.sides[3].kind = RoofSideKind::Slope {
            pitch: Angle::degrees(PITCH),
        };
        super::put_roof(&mut level, None, hip, Id::from_u128(0x920)).expect("A's west a slope");
        assert!(
            level
                .walls
                .iter()
                .all(|wall| wall.closes.is_none_or(|closing| closing.roof == b.id)),
            "{:#?}",
            level.walls
        );
    }
}
