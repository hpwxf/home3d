//! A roof's gables closed by walls (lot 10b): walls rising to the roof's underside along each gable, so that a door
//! or a window goes in a gable as in any wall (the user's choice, rather than LH3D's gable of the roof's own,
//! `docs/research/lh3d-roofs.md`).

use glam::DVec2;

use crate::edit::EditError;
use crate::id::Id;
use crate::model::{Apex, Level, RoofSideKind, Wall, WallMaterials};
use crate::units::Length;

/// Under this height, metres, a gable's wall stops: near the eaves the underside comes down to the roof's base.
const LOWEST: f64 = 0.01;

/// How far, metres, a wall's outer face may lie off a gable's edge and still stand under it.
const ON_EDGE: f64 = 0.01;

/// Within this, metres, two heights or two places along an edge are one.
const SAME: f64 = 1e-6;

/// Closes the gables of the roof `roof` of `level` with walls (lot 10b, journal/D-009): along each gable side's edge,
/// the walls standing there (their outer face on the edge) rise to the roof's underside, never lowered; where none
/// stands, walls are put, their outer face on the edge, the side's thickness, from the level's floor up to the
/// underside, stopping where it comes within a centimetre of the floor. A wall's top turns once at most, at an apex
/// (journal/D-005, R-new-apex), under the ridge: where the underside turns more, the wall is cut there. New walls
/// take their identifiers from `fresh` on. Refused for a roof keeping LH3D's faces or not generated, one without a
/// gable, one whose gables are closed already, and where a wall to cut has an opening there.
pub(super) fn close_gables(level: &mut Level, roof: Id, fresh: Id) -> Result<String, EditError> {
    let roof = level
        .roofs
        .iter()
        .find(|r| r.id == roof)
        .ok_or(EditError::NoElement(roof))?
        .clone();
    if !roof.imported_faces.is_empty() || crate::solid::generates(&roof).is_err() {
        return Err(EditError::RoofNotGenerated);
    }
    let points = roof.outline.points().to_vec();
    let n = points.len();
    let counter_clockwise = roof.outline.signed_area() > 0.0;
    let gables: Vec<usize> = (0..n)
        .filter(|&k| roof.sides[k].kind == RoofSideKind::Gable)
        .collect();
    if gables.is_empty() {
        return Err(EditError::NoGable);
    }
    let mut next = fresh.as_u128();
    let (mut raised, mut put, mut reached) = (0, 0, false);
    for k in gables {
        let (from, to) = (points[k], points[(k + 1) % n]);
        let length = from.distance(to);
        let direction = (to - from) / length;
        let inward = if counter_clockwise {
            direction.perp()
        } else {
            -direction.perp()
        };
        let under: Vec<DVec2> = crate::solid::underside_along(&roof, from, to)
            .ok_or(EditError::RoofNotGenerated)?
            .into_iter()
            .map(|point| DVec2::new(point.x * length, point.y))
            .collect();
        let edge = Edge {
            from,
            direction,
            inward,
        };
        let standing: Vec<Id> = level
            .walls
            .iter()
            .filter(|wall| edge.holds(wall, length))
            .map(|wall| wall.id)
            .collect();
        reached |= under.iter().any(|point| point.y > LOWEST) || !standing.is_empty();
        let mut covered = Vec::new();
        for id in standing {
            let wall = level.wall(id).expect("a wall of the level").clone();
            let (s0, s1) = edge.span(&wall);
            covered.push((s0.max(0.0), s1.min(length)));
            if raise(level, &wall, &edge, &under, &mut next)? {
                raised += 1;
            }
        }
        put += put_walls(
            level,
            (&edge, length),
            &under,
            (&covered, roof.sides[k].thickness),
            &mut next,
        );
    }
    if raised + put == 0 {
        return Err(if reached {
            EditError::GablesClosed
        } else {
            EditError::GablesUnderFloor
        });
    }
    let walls = |count: usize| if count == 1 { "wall" } else { "walls" };
    Ok(match (put, raised) {
        (put, 0) => format!("close the gables with {put} {}", walls(put)),
        (0, raised) => format!("close the gables, {raised} {} raised", walls(raised)),
        (put, raised) => format!(
            "close the gables with {put} {}, {raised} raised",
            walls(put)
        ),
    })
}

/// Puts walls along `edge`, `length` long, up to the underside `under`, where the spans `covered` (the walls standing
/// there) leave it free and no wall's footprint covers it, `thickness` thick; identifiers from `next` on. How many.
fn put_walls(
    level: &mut Level,
    (edge, length): (&Edge, f64),
    under: &[DVec2],
    (covered, thickness): (&[(f64, f64)], Length),
    next: &mut u128,
) -> usize {
    // What the level's walls cover of the new walls' axis already, joined: a wall square to the gable, the corners
    // of the walls under the eaves. A new wall stops at their faces.
    let axis = edge.from + edge.inward * (thickness.in_metres() / 2.0);
    let mut taken = covered.to_vec();
    for footprint in crate::plan::footprints(&level.walls) {
        taken.extend(inside_spans(
            &footprint.outline(),
            axis,
            edge.direction,
            length,
        ));
    }
    let gaps = uncovered((0.0, length), &taken);
    let mut put = 0;
    for gap in gaps {
        for stretch in above(under, gap) {
            for (start, apex, end) in pieces(&within(under, stretch)) {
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
                });
                *next += 1;
                put += 1;
            }
        }
    }
    put
}

/// A gable's edge of a roof's outline, in plan: from its first point along `direction`, `inward` into the roof.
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

    /// Whether `wall` stands under the edge, `length` long: along it, a face on it (its outer face, the roof over the
    /// walls' outer faces; or its inner one, the roof over a room), over part of it.
    fn holds(&self, wall: &Wall, length: f64) -> bool {
        let half = wall.thickness.in_metres() / 2.0;
        let inside = |point: DVec2| (point - self.from).dot(self.inward);
        let on_face = |offset: f64| {
            (inside(wall.start) - offset).abs() <= ON_EDGE
                && (inside(wall.end) - offset).abs() <= ON_EDGE
        };
        let (s0, s1) = self.span(wall);
        self.direction.perp_dot(wall.direction()).abs() < 1e-3
            && (on_face(half) || on_face(-half))
            && s1.min(length) - s0.max(0.0) > ON_EDGE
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

/// The spans, metres along the line from `from` along `direction` up to `length`, that lie inside `polygon`.
fn inside_spans(
    polygon: &crate::geometry::Polygon,
    from: DVec2,
    direction: DVec2,
    length: f64,
) -> Vec<(f64, f64)> {
    let mut at = vec![0.0, length];
    for (a, b) in polygon.edges() {
        let (side_a, side_b) = (direction.perp_dot(a - from), direction.perp_dot(b - from));
        if side_a * side_b < 0.0 {
            let crossing = a + (b - a) * (side_a / (side_a - side_b));
            let along = (crossing - from).dot(direction);
            if (0.0..=length).contains(&along) {
                at.push(along);
            }
        }
    }
    at.sort_by(f64::total_cmp);
    at.windows(2)
        .map(|pair| (pair[0], pair[1]))
        .filter(|&(start, end)| {
            end - start > SAME && polygon.contains(from + direction * f64::midpoint(start, end))
        })
        .collect()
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

/// Raises `wall`, standing under `edge`, to the roof's underside `under` (along the edge) where it lies lower, never
/// lowering it: its top the higher of the two, cut where that turns past what one apex holds; new walls' identifiers
/// from `next` on. Whether it rose.
fn raise(
    level: &mut Level,
    wall: &Wall,
    edge: &Edge,
    under: &[DVec2],
    next: &mut u128,
) -> Result<bool, EditError> {
    let (s0, s1) = edge.span(wall);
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
        return Ok(false);
    }
    let walls = pieces(&higher);
    // Cut from the wall's end back, each cut measured from its start: the first part keeps the wall's identifier.
    let mut cuts: Vec<f64> = walls[1..].iter().map(|(start, _, _)| start.x).collect();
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
        // The piece it is: a cut a millimetre from an opening's side was taken onto it (`split_wall`).
        let gap = |(start, _, end): &(DVec2, Option<DVec2>, DVec2)| {
            (start.x - a.min(b)).abs() + (end.x - a.max(b)).abs()
        };
        let piece = walls
            .iter()
            .min_by(|x, y| gap(x).total_cmp(&gap(y)))
            .copied()
            .expect("one piece per part");
        let (start, apex, end) = piece;
        let (first, last) = if reversed { (end, start) } else { (start, end) };
        part.height_start = Length::metres(first.y);
        part.height_end = Length::metres(last.y);
        part.apex = apex.map(|apex| Apex {
            along: Length::metres((apex.x - first.x).abs()),
            height: Length::metres(apex.y),
        });
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::close_gables;
    use crate::edit::EditError;
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{FillingKind, Level, Opening, Wall, WallMaterials};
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
        close_gables(&mut level, roof.id, Id::from_u128(0x900)).expect("two gables closed");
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
        // Closed already: nothing to do, said.
        assert_eq!(
            close_gables(&mut level, roof.id, Id::from_u128(0x910)),
            Err(EditError::GablesClosed)
        );
    }

    #[test]
    fn closing_a_gable_raises_the_walls_under_it_to_the_underside() {
        // The roof over the walls' outer faces, on their top: the west wall's outer face lies on its gable.
        let mut level = four_walls();
        let outline = Polygon::rectangle(DVec2::splat(-0.1), DVec2::new(8.2, 6.2));
        let roof = gable_roof(outline, 2.5);
        level.roofs.push(roof.clone());
        close_gables(&mut level, roof.id, Id::from_u128(0x900)).expect("two gables closed");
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
        close_gables(&mut level, roof.id, Id::from_u128(0x900)).expect("two gables closed");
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
        close_gables(&mut level, roof.id, Id::from_u128(0x900)).expect("two gables closed");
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
}
