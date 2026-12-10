//! The floor an element stands on, in a split level (journal/D-005, R15, R18; lot 9x): a room's
//! floor lies its offset above or below its storey's, out to the walls that enclose it; a doorway lies at the higher
//! of the floors on its two sides; what stands on a floor is measured from it, and a riser lies where floors of two
//! heights meet off the walls. All of it derived from the rooms' offsets, never stored (journal/D-003).

use std::borrow::Cow;

use glam::DVec2;

use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{FloorSlab, Level, MeshFit, Object, Opening, Stair};
use crate::plan::footprints;
use crate::plan::label::pole;
use crate::plan::regions::{enclosed_among, walls as joined};
use crate::plan::shapes::{intersection, union};
use crate::units::{Angle, Length};

/// How far past a face or an edge a floor is read where the nearest one lies short of it, metres: the strip an
/// imported room leaves short of the walls' faces (the sample's 7.5 cm); also how far from a wall's face a room's
/// edge still lies along the wall.
const BESIDE: f64 = 0.1;

/// How far past an edge or a face the floor beside it is read first, metres: less than any wall is thick.
const NEAR: f64 = 0.01;

/// Heights closer than this, metres, are one floor.
const SAME_HEIGHT: f64 = 1e-6;

/// A riser shorter than this, metres, is none: a sliver of the cuts.
const SHORTEST: f64 = 1e-3;

/// An opening whose sill lies under this, metres above the floor it is measured from, is walked through (a door, an
/// empty opening, a French window): its doorway is a floor of its own.
const DOORWAY_SILL: f64 = 0.05;

/// How finely a room's inside point is found, metres.
const POLE_PRECISION: f64 = 0.05;

/// The step between two floors of a split level, along the edge of a room's floor or of a doorway: plan
/// coordinates, the lower floor on its right seen from `from` towards `to`; heights above the storey's floor.
#[derive(Debug, Clone, PartialEq)]
pub struct Riser {
    /// The room it belongs to: the higher floor's (a doorway's, the room it is level with), else the lower's.
    pub room: Id,
    /// One end, in plan.
    pub from: DVec2,
    /// The other end, in plan; the lower floor lies on the right of the way from `from`.
    pub to: DVec2,
    /// The lower floor's height above the storey's floor; below it where negative.
    pub low: Length,
    /// The higher floor's height above the storey's floor.
    pub high: Length,
}

/// Whether some room of `level` lies above or below its storey's floor: without one, every element stands on the
/// storey's floor, and nothing here changes a derivation.
#[must_use]
pub fn is_split(level: &Level) -> bool {
    level
        .rooms
        .iter()
        .any(|room| room.floor_offset.in_metres().abs() > SAME_HEIGHT)
}

/// The floor at `point`, above the storey's floor, as [`Floors::at`] reads it.
#[must_use]
pub fn floor_at(level: &Level, point: DVec2) -> Option<Length> {
    Floors::of(level).at(point).map(|(floor, _)| floor)
}

/// How far inside a stair's start, along the way it climbs, metres, the floor its foot stands on is read: past its
/// first riser's line, which may lie on a room's edge.
const STAIR_FOOT: f64 = 0.05;

/// The floor `stair` stands on, above the storey's floor (journal/D-005, R18): the floor a few centimetres
/// inside its start, along the way it climbs; the storey's floor off every room or on a level not split. Its rise is
/// the rise to the floor it reaches less this.
#[must_use]
pub fn stair_foot(level: &Level, stair: &Stair) -> Length {
    foot_at(level, stair.start, stair.direction)
}

/// The floor a stair starting at `start` and climbing along `direction` stands on, as [`stair_foot`] reads it: for a
/// stair not yet made (the Stair tool's).
#[must_use]
pub fn foot_at(level: &Level, start: DVec2, direction: Angle) -> Length {
    if !is_split(level) {
        return Length::ZERO;
    }
    let inside = start + DVec2::from_angle(direction.in_radians()) * STAIR_FOOT;
    floor_at(level, inside).unwrap_or(Length::ZERO)
}

/// The floor `object` stands on, as [`Floors::under`] reads it.
#[must_use]
pub fn object_floor(level: &Level, object: &Object) -> Length {
    if !is_split(level) {
        return Length::ZERO;
    }
    Floors::of(level).under(object)
}

/// The floor `opening` is measured from, as [`Floors::opening`] reads it with `slab`, its storey's floor slab.
#[must_use]
pub fn opening_floor(level: &Level, slab: Option<&FloorSlab>, opening: &Opening) -> Length {
    if !is_split(level) {
        return Length::ZERO;
    }
    Floors::of(level).opening(level, slab, opening)
}

/// The risers of `level`, as [`Floors::risers`] finds them; none while no room lies off the storey's floor.
#[must_use]
pub fn risers(level: &Level) -> Vec<Riser> {
    if !is_split(level) {
        return Vec::new();
    }
    Floors::of(level).risers()
}

/// A floor of a level: a room's zone or a doorway, its contours counter-clockwise (filled, without holes), its height
/// above the storey's floor, and the room it is (a doorway's, the room it is level with; none at the storey's floor).
#[derive(Debug, Clone)]
struct Piece {
    contours: Vec<Vec<DVec2>>,
    floor: Length,
    room: Option<Id>,
    /// The opening whose doorway it is.
    doorway: Option<Id>,
}

impl Piece {
    fn holds(&self, point: DVec2) -> bool {
        self.contours.iter().any(|contour| inside(contour, point))
    }
}

/// The floors of a level (journal/D-005, R18), derived once for what stands on them:
/// * a room's **zone**: its outline, with what of the region the walls enclose around it lies within [`BESIDE`] of
///   both the outline and a wall: the strips an imported room leaves short of the walls' faces, never the rest of a
///   larger enclosure nor of one it shares; its outline alone where no region encloses it;
/// * a **doorway**, the wall's thickness under an opening walked through: the higher of the floors on its two sides,
///   each the zone found past its face, else the storey's floor, so that the step lies at its face towards the
///   lower one, and its door's head stands as high over the floor stepped on as in any other door;
/// * elsewhere the storey's floor, bare;
/// * a wall's **foot**: the lowest of the floors on its two sides, where it lies under the storey's floor (a lowered
///   room's walls go down to its floor).
#[derive(Debug, Clone)]
pub struct Floors {
    /// The doorways first, then the rooms' zones.
    pieces: Vec<Piece>,
    /// Each wall whose foot lies under the storey's floor: the wall, its footprint, its foot.
    feet: Vec<(Id, Vec<DVec2>, Length)>,
    walls: Walls,
}

impl Floors {
    /// The floors of `level`.
    #[must_use]
    pub fn of(level: &Level) -> Self {
        let walls = Walls::of(level);
        let shapes = joined(&[level]);
        // Near a wall: each footprint grown, as contours the booleans join.
        let near_walls: Vec<Vec<DVec2>> = walls
            .footprints
            .iter()
            .flat_map(|footprint| grown(footprint.outline.points(), BESIDE))
            .collect();
        let zones: Vec<Piece> = level
            .rooms
            .iter()
            .map(|room| {
                let outline = room.outline.clone().counter_clockwise().points().to_vec();
                let enclosed =
                    pole(&[&outline], POLE_PRECISION).and_then(|at| enclosed_among(&shapes, at));
                let contours = match enclosed {
                    Some(region) => {
                        let near_room: Vec<Vec<DVec2>> = intersection(
                            &[region.points().to_vec()],
                            &towards_walls(&outline, &walls),
                        )
                        .into_iter()
                        .map(|shape| shape.outline)
                        .collect();
                        let strips = intersection(&near_room, &near_walls);
                        let mut all = vec![outline];
                        all.extend(strips.into_iter().map(|shape| shape.outline));
                        union(&all).into_iter().map(|shape| shape.outline).collect()
                    }
                    None => vec![outline],
                };
                Piece {
                    contours,
                    floor: room.floor_offset,
                    room: Some(room.id),
                    doorway: None,
                }
            })
            .collect();
        let doorways: Vec<Piece> = walls
            .doorways
            .iter()
            .map(|doorway| {
                let (floor, room) = doorway
                    .beyond
                    .iter()
                    .map(|&(face, out)| read(&zones, face, out).unwrap_or((Length::ZERO, None)))
                    .reduce(|a, b| {
                        if b.0 > a.0 || (b.0 == a.0 && a.1.is_none()) {
                            b
                        } else {
                            a
                        }
                    })
                    .unwrap_or((Length::ZERO, None));
                Piece {
                    contours: vec![doorway.outline.clone()],
                    floor,
                    room,
                    doorway: Some(doorway.opening),
                }
            })
            .collect();
        let feet = walls
            .footprints
            .iter()
            .filter_map(|footprint| {
                let foot = footprint
                    .beside()
                    .filter_map(|point| highest(zones.iter().filter(|zone| zone.holds(point))))
                    .map(|(floor, _)| floor)
                    .fold(Length::ZERO, |a, b| if b < a { b } else { a });
                (foot.in_metres() < -SAME_HEIGHT)
                    .then(|| (footprint.wall, footprint.outline.points().to_vec(), foot))
            })
            .collect();
        Self {
            pieces: doorways.into_iter().chain(zones).collect(),
            feet,
            walls,
        }
    }

    /// Whether `opening` is walked through: its doorway is a floor of its own.
    pub(crate) fn is_doorway(&self, opening: Id) -> bool {
        self.pieces
            .iter()
            .any(|piece| piece.doorway == Some(opening))
    }

    /// How far under the storey's floor the wall `wall`'s foot lies, metres, negative: the lowest floor beside it;
    /// zero where none beside it lies under the storey's floor.
    pub(crate) fn foot(&self, wall: Id) -> f64 {
        self.feet
            .iter()
            .find(|(id, ..)| *id == wall)
            .map_or(0.0, |(_, _, foot)| foot.in_metres())
    }

    /// The floor at `point`, above the storey's floor, and its room: the highest of the doorways and zones holding
    /// it, since the higher floor covers the lower where they overlap; `None` on the bare floor. A point on an edge
    /// may count either way: a caller reads a point just inside what it asks about.
    #[must_use]
    pub fn at(&self, point: DVec2) -> Option<(Length, Option<Id>)> {
        highest(self.pieces.iter().filter(|piece| piece.holds(point)))
    }

    /// The floor `object` stands on (journal/D-005, R18): the floor at its position, else the highest its box
    /// reaches grown by [`BESIDE`] (a socket against a face or in its wall's thickness), else the storey's floor.
    #[must_use]
    pub fn under(&self, object: &Object) -> Length {
        // Its box seen from above, a tilted one's what its tilt leaves (lot 9t).
        let (at, half) = object.footprint();
        if let Some((floor, _)) = self.at(at) {
            return floor;
        }
        let turn = DVec2::from_angle(object.rotation.in_radians());
        let half = half + DVec2::splat(BESIDE);
        let reached: Vec<DVec2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .map(|(x, y)| at + turn.rotate(half * DVec2::new(x, y)))
            .collect();
        highest(self.pieces.iter().filter(|piece| {
            reached.iter().any(|&corner| piece.holds(corner))
                || piece
                    .contours
                    .iter()
                    .flatten()
                    .any(|&p| inside(&reached, p))
        }))
        .map_or(Length::ZERO, |(floor, _)| floor)
    }

    /// The floor `opening`'s sill and head are measured from (journal/D-005, R18): a door's, walked through,
    /// its doorway's; another's (a window) the lower of the floors on its wall's two sides at its middle, each the
    /// floor past the face, else the storey's bare floor where `slab` lies, else none (outdoors); the storey's floor
    /// with none on either side, or when the opening's wall is not in `level`.
    #[must_use]
    pub fn opening(&self, level: &Level, slab: Option<&FloorSlab>, opening: &Opening) -> Length {
        if let Some(doorway) = self
            .pieces
            .iter()
            .find(|piece| piece.doorway == Some(opening.id))
        {
            return doorway.floor;
        }
        let (Some(wall), Some(extent)) = (level.wall(opening.wall), opening.extent()) else {
            return Length::ZERO;
        };
        let along = wall.direction();
        let middle = wall.start + along * (extent.start + extent.width / 2.0).in_metres();
        let half = wall.thickness.in_metres() / 2.0;
        [1.0, -1.0]
            .into_iter()
            .filter_map(|side| {
                let out = along.perp() * side;
                let face = middle + out * half;
                read(&self.pieces, face, out)
                    .map(|(floor, _)| floor)
                    .or_else(|| {
                        slab.filter(|slab| slab.outline.contains(face + out * NEAR))
                            .map(|_| Length::ZERO)
                    })
            })
            .reduce(|a, b| if b < a { b } else { a })
            .unwrap_or(Length::ZERO)
    }

    /// The risers (journal/D-005, R18): along every stretch of a zone's or a doorway's edge that does not lie
    /// along a wall (within [`BESIDE`] of a face, out of a doorway) where the floor just beside it, another zone's,
    /// a doorway's or the storey's bare floor, lies at another height. One per stretch: the higher floor's edge has
    /// it, or a lower floor's beside the bare one, which has no edge; none where a higher floor covers the edge. In
    /// the order of the doorways, then of the rooms, and of their edges.
    #[must_use]
    pub fn risers(&self) -> Vec<Riser> {
        let mut points = self.walls.points.clone();
        let mut segments = self.walls.segments.clone();
        for contour in self.pieces.iter().flat_map(|piece| &piece.contours) {
            points.extend_from_slice(contour);
            segments
                .extend((0..contour.len()).map(|i| (contour[i], contour[(i + 1) % contour.len()])));
        }
        let mut risers = Vec::new();
        for piece in &self.pieces {
            for contour in &piece.contours {
                for i in 0..contour.len() {
                    let edge = (contour[i], contour[(i + 1) % contour.len()]);
                    risers.extend(self.along_edge(piece, edge, (&points, &segments)));
                }
            }
        }
        risers
    }

    /// The pieces of the slab's top at other heights than the storey's floor, each as its contours and its height
    /// above the storey's floor: the doorways first, then the walls whose foot lies under the storey's floor (so
    /// that no edge of the slab shows at the foot of a lowered room's walls), then the zones from the highest down,
    /// so that a floor laid over another takes what they share.
    pub(crate) fn raised(&self) -> Vec<(Vec<Vec<DVec2>>, f64)> {
        let (doorways, mut zones): (Vec<&Piece>, Vec<&Piece>) = self
            .pieces
            .iter()
            .partition(|piece| piece.doorway.is_some());
        zones.sort_by(|a, b| b.floor.in_metres().total_cmp(&a.floor.in_metres()));
        let doorways = doorways
            .into_iter()
            .map(|piece| (piece.contours.clone(), piece.floor.in_metres()));
        let feet = self
            .feet
            .iter()
            .map(|(_, footprint, foot)| (vec![footprint.clone()], foot.in_metres()));
        let zones = zones
            .into_iter()
            .map(|piece| (piece.contours.clone(), piece.floor.in_metres()));
        doorways.chain(feet).chain(zones).collect()
    }

    /// The risers along the edge `start` to `end` of `piece`, which lies on its left: the edge cut wherever what lies
    /// beside it may change (`points` projected on it, `segments` crossing it), each stretch read at its middle,
    /// stretches alike joined.
    fn along_edge(
        &self,
        piece: &Piece,
        (start, end): (DVec2, DVec2),
        (points, segments): (&[DVec2], &[(DVec2, DVec2)]),
    ) -> Vec<Riser> {
        let length = start.distance(end);
        if length < SHORTEST {
            return Vec::new();
        }
        let along = (end - start) / length;
        let out = DVec2::new(along.y, -along.x);
        let mut cuts = vec![0.0, length];
        cuts.extend(
            points
                .iter()
                .map(|&point| (point - start).dot(along))
                .filter(|&at| at > 0.0 && at < length),
        );
        cuts.extend(
            segments
                .iter()
                .filter_map(|&segment| crossing((start, end), segment))
                .map(|fraction| fraction * length),
        );
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|later, kept| *later - *kept < SHORTEST);
        // Each stretch: where it runs along the edge, its low and high floors, its room, whether the low one is the
        // piece's.
        let mut stretches: Vec<(f64, f64, Length, Length, Id, bool)> = Vec::new();
        for pair in cuts.windows(2) {
            let (t0, t1) = (pair[0], pair[1]);
            let middle = start + along * f64::midpoint(t0, t1);
            let covered = self
                .at(middle - out * NEAR)
                .is_some_and(|(floor, _)| (floor - piece.floor).in_metres() > SAME_HEIGHT);
            if covered
                || [NEAR, BESIDE / 2.0, BESIDE]
                    .iter()
                    .any(|&reach| self.walls.hold(middle + out * reach))
            {
                continue;
            }
            let held = self.at(middle + out * NEAR);
            let (beside, other) = held.unwrap_or((Length::ZERO, None));
            if (beside - piece.floor).in_metres().abs() <= SAME_HEIGHT
                // Between two floors, the higher one's edge has it; the bare floor has no edge to have one.
                || (piece.floor < beside && held.is_some())
            {
                continue;
            }
            let inside = piece.floor < beside;
            let (low, high) = if inside {
                (piece.floor, beside)
            } else {
                (beside, piece.floor)
            };
            let Some(room) = piece.room.or(other) else {
                continue;
            };
            match stretches.last_mut() {
                Some((_, last, was_low, was_high, was_room, was_inside))
                    if (*last - t0).abs() < SHORTEST
                        && *was_low == low
                        && *was_high == high
                        && *was_room == room
                        && *was_inside == inside =>
                {
                    *last = t1;
                }
                _ => stretches.push((t0, t1, low, high, room, inside)),
            }
        }
        stretches
            .into_iter()
            .filter(|(t0, t1, ..)| t1 - t0 >= SHORTEST)
            .map(|(t0, t1, low, high, room, inside)| {
                let (first, last) = (start + along * t0, start + along * t1);
                // The piece on the left: a lower floor outside it lies on the right as the edge runs.
                let (from, to) = if inside { (last, first) } else { (first, last) };
                Riser {
                    room,
                    from,
                    to,
                    low,
                    high,
                }
            })
            .collect()
    }
}

/// The highest floor among `pieces`, and its room; `None` without one.
fn highest<'a>(pieces: impl Iterator<Item = &'a Piece>) -> Option<(Length, Option<Id>)> {
    pieces
        .map(|piece| (piece.floor, piece.room))
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
}

/// The floor past a face at `face`, outwards along `out`: among `pieces`, the highest just past it, else the highest
/// within [`BESIDE`] (a room short of the face).
fn read(pieces: &[Piece], face: DVec2, out: DVec2) -> Option<(Length, Option<Id>)> {
    [NEAR, BESIDE].into_iter().find_map(|reach| {
        highest(
            pieces
                .iter()
                .filter(|piece| piece.holds(face + out * reach)),
        )
    })
}

/// `level` with every height measured from its storey's floor, for the derivations that know one floor only: each
/// opening's outline and each object's position raised by the floor it stands on ([`Floors::opening`] with `slab`,
/// [`Floors::under`]), an opening's mesh made for its outline as it was, so that it moves with it. `level` itself
/// without `floors`, as when no room lies off the storey's floor.
pub(crate) fn from_the_storey_floor<'a>(
    level: &'a Level,
    slab: Option<&FloorSlab>,
    floors: Option<&Floors>,
) -> Cow<'a, Level> {
    let Some(floors) = floors else {
        return Cow::Borrowed(level);
    };
    let openings: Vec<Length> = level
        .openings
        .iter()
        .map(|opening| floors.opening(level, slab, opening))
        .collect();
    let objects: Vec<Length> = level
        .objects
        .iter()
        .map(|object| floors.under(object))
        .collect();
    let mut lifted = level.clone();
    for (opening, lift) in lifted.openings.iter_mut().zip(openings) {
        if lift.in_metres().abs() <= SAME_HEIGHT {
            continue;
        }
        if let (None, Some((min, max))) = (opening.filling.fitted, opening.outline.bounds()) {
            opening.filling.fitted = Some(MeshFit { min, max });
        }
        opening.outline = opening
            .outline
            .translated(DVec2::new(0.0, lift.in_metres()));
    }
    for (object, lift) in lifted.objects.iter_mut().zip(objects) {
        object.position.z += lift.in_metres();
    }
    Cow::Owned(lifted)
}

/// A doorway through a wall: the wall's thickness under an opening walked through.
#[derive(Debug, Clone)]
struct Doorway {
    /// The opening.
    opening: Id,
    /// Its wall's index among the footprints.
    wall: usize,
    /// Its stretch along the wall's axis from its start, metres.
    stretch: (f64, f64),
    /// Its outline in plan, between the wall's faces, counter-clockwise.
    outline: Vec<DVec2>,
    /// The middle of each of its faces, and the way out of the wall there.
    beyond: [(DVec2, DVec2); 2],
}

/// A wall's footprint, with its axis.
#[derive(Debug, Clone)]
struct Footprint {
    wall: Id,
    outline: Polygon,
    /// Its axis's start, direction, half its thickness and its length, metres.
    start: DVec2,
    along: DVec2,
    half: f64,
    length: f64,
}

impl Footprint {
    /// Points just past both its faces, every [`FOOT_STEP`] along it, where the floors beside it are read.
    fn beside(&self) -> impl Iterator<Item = DVec2> + '_ {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a wall's length over a step, a few hundred at most"
        )]
        let steps = (self.length / FOOT_STEP).ceil().max(1.0) as usize;
        let across = self.along.perp() * (self.half + NEAR);
        (0..steps).flat_map(move |i| {
            #[expect(clippy::cast_precision_loss, reason = "a few hundred steps")]
            let at = self.start + self.along * self.length * (i as f64 + 0.5) / steps as f64;
            [at + across, at - across]
        })
    }
}

/// How far apart, metres, the floors beside a wall are read for its foot.
const FOOT_STEP: f64 = 0.25;

/// The strips past `outline`'s edges that run along a wall (a footprint within [`BESIDE`] somewhere along them, a
/// doorway's included), [`BESIDE`] wide, outwards, and a square at each corner between two such edges: where an
/// imported room stops short of the walls' faces. An edge open to the rest of the floor grows nothing.
fn towards_walls(outline: &[DVec2], walls: &Walls) -> Vec<Vec<DVec2>> {
    let n = outline.len();
    let along_wall: Vec<bool> = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let out = (b - a).normalize_or_zero();
            let out = DVec2::new(out.y, -out.x);
            [0.1, 0.3, 0.5, 0.7, 0.9].iter().any(|&t| {
                let at = a.lerp(b, t);
                [NEAR, BESIDE / 2.0, BESIDE].iter().any(|&reach| {
                    walls
                        .footprints
                        .iter()
                        .any(|footprint| footprint.outline.contains(at + out * reach))
                })
            })
        })
        .collect();
    let mut strips = Vec::new();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if along_wall[i] {
            let out = (b - a).normalize_or_zero();
            let out = DVec2::new(out.y, -out.x) * BESIDE;
            strips.push(vec![a, a + out, b + out, b]);
        }
        if along_wall[i] && along_wall[(i + n - 1) % n] {
            let corner = DVec2::splat(BESIDE);
            strips.push(vec![
                a - corner,
                a + DVec2::new(BESIDE, -BESIDE),
                a + corner,
                a + DVec2::new(-BESIDE, BESIDE),
            ]);
        }
    }
    strips
}

/// `contour` grown by `reach`, as contours whose union it is: itself, a band along each edge, a square at each
/// corner.
fn grown(contour: &[DVec2], reach: f64) -> Vec<Vec<DVec2>> {
    let mut grown = vec![contour.to_vec()];
    for i in 0..contour.len() {
        let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
        let length = a.distance(b);
        if length > 0.0 {
            let side = (b - a).perp() / length * reach;
            grown.push(vec![a - side, b - side, b + side, a + side]);
        }
        let corner = DVec2::splat(reach);
        grown.push(vec![
            a - corner,
            a + DVec2::new(reach, -reach),
            a + corner,
            a + DVec2::new(-reach, reach),
        ]);
    }
    grown
}

/// The walls as the floors see them: their footprints, the doorways through them, and the points and edges where an
/// edge may pass from lying along a wall to not.
#[derive(Debug, Clone)]
struct Walls {
    footprints: Vec<Footprint>,
    doorways: Vec<Doorway>,
    /// The footprints' corners and the doorways'.
    points: Vec<DVec2>,
    /// The footprints' edges.
    segments: Vec<(DVec2, DVec2)>,
}

impl Walls {
    fn of(level: &Level) -> Self {
        let mut walls = Self {
            footprints: Vec::new(),
            doorways: Vec::new(),
            points: Vec::new(),
            segments: Vec::new(),
        };
        for footprint in footprints(&level.walls) {
            let Some(wall) = level.wall(footprint.wall) else {
                continue;
            };
            let outline = footprint.outline();
            walls.points.extend_from_slice(outline.points());
            walls.segments.extend(outline.edges());
            let index = walls.footprints.len();
            let along = wall.direction();
            let across = along.perp();
            let half = wall.thickness.in_metres() / 2.0;
            walls.footprints.push(Footprint {
                wall: wall.id,
                outline,
                start: wall.start,
                along,
                half,
                length: wall.length().in_metres(),
            });
            for opening in level.openings.iter().filter(|o| o.wall == wall.id) {
                let Some(extent) = opening.extent() else {
                    continue;
                };
                if extent.sill.in_metres() >= DOORWAY_SILL {
                    continue;
                }
                let (from, to) = (
                    extent.start.in_metres(),
                    (extent.start + extent.width).in_metres(),
                );
                let at = |s: f64, side: f64| wall.start + along * s + across * half * side;
                let outline = vec![at(from, -1.0), at(to, -1.0), at(to, 1.0), at(from, 1.0)];
                walls.points.extend_from_slice(&outline);
                let middle = f64::midpoint(from, to);
                walls.doorways.push(Doorway {
                    opening: opening.id,
                    wall: index,
                    stretch: (from, to),
                    outline,
                    beyond: [(at(middle, 1.0), across), (at(middle, -1.0), -across)],
                });
            }
        }
        walls
    }

    /// Whether `point` lies in a wall's footprint, out of its doorways.
    fn hold(&self, point: DVec2) -> bool {
        self.footprints
            .iter()
            .enumerate()
            .any(|(index, footprint)| {
                if !footprint.outline.contains(point) {
                    return false;
                }
                let at = (point - footprint.start).dot(footprint.along);
                !self.doorways.iter().any(|doorway| {
                    doorway.wall == index && doorway.stretch.0 <= at && at <= doorway.stretch.1
                })
            })
    }
}

/// Whether `point` lies inside `contour`, by the even-odd rule.
fn inside(contour: &[DVec2], point: DVec2) -> bool {
    let mut inside = false;
    for i in 0..contour.len() {
        let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

/// Where the segment `from` to `to` crosses the segment `start` to `end`, as a fraction of the way from `start` to
/// `end`; `None` when they do not meet, or run parallel.
fn crossing((start, end): (DVec2, DVec2), (from, to): (DVec2, DVec2)) -> Option<f64> {
    let (run, other) = (end - start, to - from);
    let denominator = run.perp_dot(other);
    if denominator.abs() < 1e-12 {
        return None;
    }
    let along_run = (from - start).perp_dot(other) / denominator;
    let along_other = (from - start).perp_dot(run) / denominator;
    ((0.0..=1.0).contains(&along_run) && (0.0..=1.0).contains(&along_other)).then_some(along_run)
}
