//! Roofs made in home3d (journal/D-009, R29): a roof over a storey's walls or one of its rooms, or drawn over an
//! outline, its sides set from a shape (gable, hip, shed, flat), a pitch, an overhang and a thickness, standing on the
//! storey's top, or on its floor where none of its walls stands under it (journal/D-005, R23); the
//! slope's frame of each sloped side, in which the windows placed on it are measured (journal/D-005, R15);
//! a side's edge split in two, saying which half keeps the side's windows and panels.
//!
//! The roof's faces are the generator's (journal/D-008, R12), which may refuse what is made here: the edit that puts
//! such a roof is refused, its reason named ([`crate::solid::Refused`]).

use glam::{DVec2, DVec3};

use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{
    Level, Roof, RoofSegment, RoofSide, RoofSideKind, RoofSideMaterials, SlopeWindow,
};
use crate::units::{Angle, Length};

/// How a roof made over an outline rises, a template (lot 11h): which of its sides slope, the others being gables, and
/// the segments each side stacks from its edge up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoofShape {
    /// Over a convex outline, the sides along its longest edge slope (square to it, the ridge turned), the others are
    /// gables: two slopes meeting at a ridge over a rectangle. Over another outline (an L, a T), the wings' ends are
    /// gables, the other sides slope: the ridges cross.
    Gable,
    /// Every side slopes: hips over a rectangle, a pyramid over a square.
    Hip,
    /// The longest edge's side alone slopes, the others are gables: one slope rising from it.
    Shed,
    /// Every side slopes at a pitch of 0 (journal/D-005, R14).
    Flat,
    /// A gable roof whose slopes each rise first in a steep band ([`steeper`], [`SEGMENT_HEIGHT`] high), then at the
    /// pitch.
    Gambrel,
    /// A hip roof whose sides each rise as a gambrel's slopes do.
    Mansard,
    /// A gable roof whose gables stop [`JERKINHEAD`] of the way up to the ridge over a rectangle, a small hip at the
    /// pitch over each.
    Jerkinhead,
    /// A hip roof whose ends (a gable roof's gables) slope at the pitch [`DUTCH_GABLE`] of the way up to the ridge over a
    /// rectangle, then stand upright, a gable of the roof's own ([`RoofSideKind::UPRIGHT`]).
    DutchGable,
    /// A gable roof whose slopes facing away from the first (the longest edge's, else the first sloped) are
    /// [`steeper`]: its ridge off centre.
    Saltbox,
}

impl RoofShape {
    /// Every template, in the order the Roof tool lists them: the plainest first.
    pub const ALL: [Self; 9] = [
        Self::Gable,
        Self::Hip,
        Self::Shed,
        Self::Flat,
        Self::Gambrel,
        Self::Mansard,
        Self::Jerkinhead,
        Self::DutchGable,
        Self::Saltbox,
    ];
}

/// How far up to the ridge over a rectangle a jerkinhead's gables rise, a share of the ridge's height over the gable's
/// edge.
pub const JERKINHEAD: f64 = 2.0 / 3.0;

/// How far up to the ridge over a rectangle a Dutch gable's ends slope before they stand upright, a share.
pub const DUTCH_GABLE: f64 = 0.5;

/// The steeper pitch a gambrel's lower band and a saltbox's back slope take: halfway from `pitch` to vertical, but
/// never past the generator's steepest ([`crate::solid::STEEPEST`]), which a pitch over 60° would pass.
#[must_use]
pub fn steeper(pitch: Angle) -> Angle {
    let halfway = f64::midpoint(pitch.in_radians(), std::f64::consts::FRAC_PI_2);
    Angle::radians(halfway.min(crate::solid::STEEPEST.in_radians()))
}

/// What a roof made over an outline takes for each of its sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoofSettings {
    /// Which sides slope.
    pub shape: RoofShape,
    /// The sloped sides' angle with the horizontal; a flat roof's is 0 whatever this says.
    pub pitch: Angle,
    /// How far the roof reaches past each edge.
    pub overhang: Length,
    /// The roof's thickness, square to its slope.
    pub thickness: Length,
    /// Whether a gable roof over a convex outline (a rectangle, a square) has its ridge turned: the sides square to
    /// its longest edge slope, rather than those along it. The app makes a roof along its longest edge and turns it
    /// afterwards ([`quarter_turned`], lot 10d).
    pub turned: bool,
    /// Whether the ridges of an outline's wings of different widths stand at one height (the user's check of 11h):
    /// each wing's slopes steepened until its ridge reaches the highest at `pitch` (the widest wing's, or a saltbox's
    /// with its steeper back), never past the generator's steepest, a bay shorter than it is wide no wing; else, or
    /// where the generator does not build it so ([`levelling_refused`]), every wing at `pitch`, a narrower wing's
    /// ridge lower, running into a wider one's slope.
    pub level_ridges: bool,
}

/// How far from the longest edge's direction, as the sine of the angle, an edge still runs along it (a gable roof's
/// sloped sides).
const ALONG: f64 = 0.02;

/// Within this, metres, two edges are as long (a wing's end against its neighbours).
const SAME_LENGTH: f64 = 1e-6;

/// A roof `id` over `outline` (taken counter-clockwise), its base `base` above its level's floor (a storey's height:
/// the roof stands on the storey's top, journal/D-005), each side as `settings` say, with no window and no material.
/// Its faces are generated (it keeps no imported shape). Its wings' ridges at one height if `settings` ask it and the
/// generator builds the roof so, else at the pitch ([`levelling_refused`]).
#[must_use]
pub fn over(id: Id, outline: Polygon, base: Length, settings: &RoofSettings) -> Roof {
    let roof = made(id, outline.clone(), base, settings, settings.level_ridges);
    if settings.level_ridges && crate::solid::generates(&roof).is_err() {
        let plain = made(id, outline, base, settings, false);
        if crate::solid::generates(&plain).is_ok() {
            return plain;
        }
    }
    roof
}

/// Whether [`over`] left the wings' ridges of a roof over `outline` at two heights although `settings` asked for one:
/// the generator builds it at the pitch, not with its ridges levelled (a cross of four arms of different widths, whose
/// ridges would all meet at one point).
#[must_use]
pub fn levelling_refused(outline: &Polygon, base: Length, settings: &RoofSettings) -> bool {
    let id = Id::from_u128(0);
    settings.level_ridges && {
        let levelled = made(id, outline.clone(), base, settings, true);
        let plain = made(id, outline.clone(), base, settings, false);
        levelled != plain
            && crate::solid::generates(&levelled).is_err()
            && crate::solid::generates(&plain).is_ok()
    }
}

/// [`over`]'s roof, its wings' ridges levelled if `level`.
fn made(id: Id, outline: Polygon, base: Length, settings: &RoofSettings, level: bool) -> Roof {
    let outline = outline.counter_clockwise();
    let points = outline.points();
    let n = points.len();
    let edge = |k: usize| points[(k + 1) % n] - points[k];
    // The first of the longest, where several are as long (within `SAME_LENGTH`: a turned outline's float noise
    // never picks another).
    let longest = (0..n).fold(0, |longest, k| {
        if edge(k).length() > edge(longest).length() + SAME_LENGTH {
            k
        } else {
            longest
        }
    });
    let direction = edge(longest).normalize_or_zero();
    // Whether the corner at point `k` turns left (or runs straight): the outline is counter-clockwise.
    let convex_at = |k: usize| edge((k + n - 1) % n).perp_dot(edge(k)) >= 0.0;
    let convex = (0..n).all(convex_at);
    // An edge between two convex corners: a wing's end, or a side of the outline's bounding run.
    let between_convex = |k: usize| convex_at(k) && convex_at((k + 1) % n);
    // A wing's end: between convex corners, and no longer than such a neighbour (an L's, a T's short ends).
    let wing_end = |k: usize| {
        between_convex(k)
            && [(k + n - 1) % n, (k + 1) % n]
                .into_iter()
                .filter(|&j| between_convex(j))
                .all(|j| edge(k).length() <= edge(j).length() + SAME_LENGTH)
    };
    // A gable roof's sloped sides: the others are its gables, a jerkinhead's and a Dutch gable's ends.
    let gable_sloped = |k: usize| {
        if convex {
            let along = edge(k).normalize_or_zero();
            if settings.turned {
                along.dot(direction).abs() < ALONG
            } else {
                along.perp_dot(direction).abs() < ALONG
            }
        } else {
            !wing_end(k)
        }
    };
    // A template at a pitch of 0 is the flat roof: its gables and segments would stand on nothing.
    let shape = settings.shape;
    let flat = shape == RoofShape::Flat || settings.pitch.in_radians() == 0.0;
    let shape = if flat { RoofShape::Flat } else { shape };
    let sloped = |k: usize| match shape {
        RoofShape::Hip | RoofShape::Flat | RoofShape::Mansard | RoofShape::DutchGable => true,
        RoofShape::Gable | RoofShape::Gambrel | RoofShape::Jerkinhead | RoofShape::Saltbox => {
            gable_sloped(k)
        }
        RoofShape::Shed => k == longest,
    };
    let pitch = if flat {
        Angle::radians(0.0)
    } else {
        settings.pitch
    };
    // A saltbox's front: the longest edge's side, else the first sloped.
    let front = if sloped(longest) {
        Some(longest)
    } else {
        (0..n).find(|&k| sloped(k))
    };
    // Facing away from the front: its edge running back along the front's, beyond `ALONG` of square to it.
    let back = |k: usize| {
        front.is_some_and(|front| {
            k != front
                && edge(k)
                    .normalize_or_zero()
                    .dot(edge(front).normalize_or_zero())
                    < -ALONG
        })
    };
    let wings: Vec<bool> = (0..n).map(gable_sloped).collect();
    let backs: Vec<bool> = (0..n).map(|k| sloped(k) && back(k)).collect();
    let pitches = if level && !matches!(shape, RoofShape::Flat | RoofShape::Shed) {
        levelled(points, &wings, &backs, shape, pitch)
    } else {
        vec![pitch; n]
    };
    let sides = (0..n)
        .map(|k| {
            let place = Place {
                sloped: sloped(k),
                gable_sloped: wings[k],
                back: backs[k],
                // The ridge's height over a gable on edge `k` of a rectangle: half its width up at its wing's pitch.
                ridge: Length::metres(edge(k).length() / 2.0 * pitches[k].in_radians().tan()),
            };
            let (kind, above) = place.side(shape, pitches[k], settings.thickness);
            RoofSide {
                kind,
                overhang: settings.overhang,
                thickness: settings.thickness,
                materials: RoofSideMaterials::default(),
                panels: None,
                windows: Vec::new(),
                above,
            }
        })
        .collect();
    Roof {
        id,
        name: String::new(),
        outline,
        base,
        sides,
        imported_faces: Vec::new(),
        windows: Vec::new(),
    }
}

/// How many halvings find a wing's pitch ([`levelled`]): a right angle halved 64 times is far below a float's step.
const HALVINGS: usize = 64;

/// How much two sides must share, metres, along each other to face across a wing, and how far apart they must be: a
/// side shorter than this, or nearer, is a jog in the outline, no wing's.
const WING_SLACK: f64 = SAME_LENGTH;

/// Each side's pitch over the outline `points` (counter-clockwise) when the ridges stand at one height: `wings` the
/// sides along a wing (a gable roof's slopes), `backs` a saltbox's steeper ones, `pitch` the template's.
///
/// Two sides face across a wing when each is the other's nearest side running back along it (within `ALONG`), their
/// stretches sharing more than [`WING_SLACK`]; their distance at the middle of what they share is the wing's width, and
/// the wing is as long as the longer of them: a stretch shorter than it is wide (a bay) is no wing, a jog facing a far
/// side is none either. The highest of the wings' ridges at `pitch`, as the template shapes them (a saltbox's with its
/// steeper back), gives the height; each other wing's pitch, one for its two sides, is raised until its ridge reaches it
/// (by halving, never past the generator's steepest). A side of no wing takes the pitch of the wing it faces (a jog's
/// stretch), else its neighbours' steepest (a hip's end), else `pitch`.
fn levelled(
    points: &[DVec2],
    wings: &[bool],
    backs: &[bool],
    shape: RoofShape,
    pitch: Angle,
) -> Vec<Angle> {
    let n = points.len();
    let start = |k: usize| points[k];
    let along = |k: usize| (points[(k + 1) % n] - points[k]).normalize_or_zero();
    let length = |k: usize| points[k].distance(points[(k + 1) % n]);
    // The width across from side `k` to side `j`, at the middle of what they share, if they face each other.
    let across = |k: usize, j: usize| -> Option<f64> {
        if along(k).perp_dot(along(j)).abs() >= ALONG || along(k).dot(along(j)) >= 0.0 {
            return None;
        }
        let ends = [start(j), points[(j + 1) % n]].map(|p| (p - start(k)).dot(along(k)));
        let (from, to) = (
            ends[0].min(ends[1]).max(0.0),
            length(k).min(ends[0].max(ends[1])),
        );
        let middle = start(k) + along(k) * f64::midpoint(from, to);
        let width = (start(j) - middle).dot(along(k).perp());
        (to - from > WING_SLACK && width > WING_SLACK).then_some(width)
    };
    let nearest = |k: usize| -> Option<(usize, f64)> {
        (0..n)
            .filter(|&j| j != k && wings[j])
            .filter_map(|j| across(k, j).map(|width| (j, width)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    };
    let nearest: Vec<Option<(usize, f64)>> = (0..n)
        .map(|k| wings[k].then(|| nearest(k)).flatten())
        .collect();
    // The wings: each pair once, from its first side, mutual and at least as long as wide.
    let pairs: Vec<(usize, usize, f64)> = (0..n)
        .filter_map(|k| {
            let (j, width) = nearest[k]?;
            let mutual = nearest[j].is_some_and(|(back, _)| back == k);
            (k < j && mutual && length(k).max(length(j)) >= width).then_some((k, j, width))
        })
        .collect();
    // A wing's ridge height, `width` wide, its sides at `pitch` (one of them a saltbox's back if `back`).
    let height = |width: f64, back: bool, pitch: Angle| -> f64 {
        let (tan, steep) = (pitch.in_radians().tan(), steeper(pitch));
        match shape {
            RoofShape::Gambrel | RoofShape::Mansard => {
                let run = SEGMENT_HEIGHT.in_metres() / steep.in_radians().tan();
                if width / 2.0 <= run {
                    width / 2.0 * steep.in_radians().tan()
                } else {
                    SEGMENT_HEIGHT.in_metres() + (width / 2.0 - run) * tan
                }
            }
            RoofShape::Saltbox if back => {
                let other = steep.in_radians().tan();
                width * tan * other / (tan + other)
            }
            _ => width / 2.0 * tan,
        }
    };
    let highest = pairs
        .iter()
        .map(|&(k, j, width)| height(width, backs[k] || backs[j], pitch))
        .fold(0.0, f64::max);
    let steepest = crate::solid::STEEPEST;
    let mut paired: Vec<Option<Angle>> = vec![None; n];
    for &(k, j, width) in &pairs {
        let reaches = |p: Angle| height(width, backs[k] || backs[j], p) >= highest;
        let found = if reaches(pitch) {
            pitch
        } else if !reaches(steepest) {
            steepest
        } else {
            let (mut low, mut high) = (pitch.in_radians(), steepest.in_radians());
            for _ in 0..HALVINGS {
                let middle = f64::midpoint(low, high);
                if reaches(Angle::radians(middle)) {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            Angle::radians(high)
        };
        paired[k] = Some(found);
        paired[j] = Some(found);
    }
    // The others from the wings' pitches alone, whatever side the outline starts on: the wing a side faces, else its
    // neighbours'.
    (0..n)
        .map(|k| {
            paired[k]
                .or_else(|| nearest[k].and_then(|(j, _)| paired[j]))
                .or_else(|| {
                    [paired[(k + n - 1) % n], paired[(k + 1) % n]]
                        .into_iter()
                        .flatten()
                        .max_by(|a, b| a.in_radians().total_cmp(&b.in_radians()))
                })
                .unwrap_or(pitch)
        })
        .collect()
}

/// Where a side stands in a template's rule ([`over`]).
#[derive(Debug, Clone, Copy)]
struct Place {
    /// Whether the template slopes it.
    sloped: bool,
    /// Whether a gable roof over the same outline slopes it: the others are its gables.
    gable_sloped: bool,
    /// Whether it faces away from a saltbox's front.
    back: bool,
    /// The ridge's height over it as a gable of a rectangle.
    ridge: Length,
}

impl Place {
    /// The side's kind and the segments over it, `pitch` the template's, each segment `thickness` thick.
    fn side(
        self,
        shape: RoofShape,
        pitch: Angle,
        thickness: Length,
    ) -> (RoofSideKind, Vec<RoofSegment>) {
        let slope = |pitch: Angle| RoofSideKind::Slope { pitch };
        let above = |under: f64, kind: RoofSideKind| {
            vec![RoofSegment {
                under: Length::metres(under),
                kind,
                thickness,
            }]
        };
        match shape {
            RoofShape::Gambrel | RoofShape::Mansard if self.sloped => (
                slope(steeper(pitch)),
                above(SEGMENT_HEIGHT.in_metres(), slope(pitch)),
            ),
            RoofShape::Jerkinhead if !self.sloped => (
                RoofSideKind::Gable,
                above(self.ridge.in_metres() * JERKINHEAD, slope(pitch)),
            ),
            RoofShape::DutchGable if !self.gable_sloped => (
                slope(pitch),
                above(
                    self.ridge.in_metres() * DUTCH_GABLE,
                    slope(RoofSideKind::UPRIGHT),
                ),
            ),
            RoofShape::Saltbox if self.sloped && self.back => (slope(steeper(pitch)), Vec::new()),
            _ if self.sloped => (slope(pitch), Vec::new()),
            _ => (RoofSideKind::Gable, Vec::new()),
        }
    }
}

/// The outline a roof over `level`'s walls takes, tapped at `point`, inside them or on one: the outer faces of the
/// walls around it, the largest such outline holding the point (as a storey's floor slab is filled,
/// [`crate::plan::regions::around`]), provided the walls close round something: a band of walls open somewhere is
/// no roof's outline.
///
/// # Errors
///
/// The walls do not close round the point: where they leak ([`NotRoofed`]).
pub fn over_walls(level: &Level, point: DVec2) -> Result<Polygon, NotRoofed> {
    let shapes = crate::plan::regions::walls(&[level]);
    let held = shapes
        .iter()
        .filter(|shape| Polygon::new(shape.outline.clone()).contains(point))
        .max_by(|a, b| a.area().total_cmp(&b.area()));
    match held {
        Some(shape) if !shape.holes.is_empty() => {
            Ok(Polygon::new(shape.outline.clone()).counter_clockwise())
        }
        Some(shape) => {
            // Tapped on walls that close round nothing: where the region they half hold leaks, asked from its middle.
            let middle = Polygon::new(shape.outline.clone())
                .bounds()
                .map_or(point, |(low, high)| (low + high) / 2.0);
            Err(NotRoofed::Leaks(crate::plan::regions::gaps(level, middle)))
        }
        None => Err(NotRoofed::Leaks(crate::plan::regions::gaps(level, point))),
    }
}

/// The outline a roof over the walls of `storey` takes, tapped at `point` ([`over_walls`]), and its base above the
/// storey's floor: on the storey's top (journal/D-005). A storey without walls of its own takes those of `below`, the
/// storey under it: its roof stands on its own floor, as a roof on a storey of its own does in LH3D (lot 10a). A
/// storey with walls never looks below, even where they do not close round the point.
///
/// # Errors
///
/// The walls taken do not close round the point, or there are none: where they leak ([`NotRoofed`]).
pub fn over_walls_of(
    storey: &crate::model::Storey,
    below: Option<&crate::model::Storey>,
    point: DVec2,
) -> Result<(Polygon, Length), NotRoofed> {
    match below {
        Some(below) if storey.level.walls.is_empty() => {
            Ok((over_walls(&below.level, point)?, Length::ZERO))
        }
        _ => Ok((over_walls(&storey.level, point)?, storey.height)),
    }
}

/// The base above `storey`'s floor of a roof made over `outline`: the storey's top when one of its walls stands under
/// the outline (its footprint within or across it, or along its edge: its axis no further from the outline than half
/// its thickness), else its floor, as on a storey of its own (journal/D-005, R23). An outline on the walls'
/// faces, inner or outer, stands on them.
#[must_use]
pub fn base_over(storey: &crate::model::Storey, outline: &Polygon) -> Length {
    /// Beyond half a wall's thickness, metres, a wall beside the outline is not under it.
    const TOUCHING: f64 = 1e-6;
    let under = storey.level.walls.iter().any(|wall| {
        let axis = (wall.start, wall.end);
        outline.contains(wall.start)
            || outline.edges().any(|edge| {
                segments_apart(axis, edge) <= wall.thickness.in_metres() / 2.0 + TOUCHING
            })
    });
    if under { storey.height } else { Length::ZERO }
}

/// How far apart two segments are, metres: zero where they cross or touch.
fn segments_apart((a, b): (DVec2, DVec2), (c, d): (DVec2, DVec2)) -> f64 {
    let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
        return 0.0;
    }
    let to_segment = |p: DVec2, (q, r): (DVec2, DVec2)| {
        let along = r - q;
        let share = if along.length_squared() > 0.0 {
            ((p - q).dot(along) / along.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.distance(q + along * share)
    };
    [
        to_segment(a, (c, d)),
        to_segment(b, (c, d)),
        to_segment(c, (a, b)),
        to_segment(d, (a, b)),
    ]
    .into_iter()
    .fold(f64::INFINITY, f64::min)
}

/// `roof` turned a quarter on its outline of four sides (lot 10d, any template's since 11h): each side taking all that
/// the side before it held (its kind and pitch, its segments, overhang, thickness, materials, panels and windows), a
/// gable roof's ridge turned; a window keeps its place on its slope as a share of the edge's length and of the
/// slope's reach up to the ridge there, where both its slope and the opposite one are simple slopes (no segments over
/// them), else its place, its size
/// kept, so that it may no longer fit, which the generator then says. `None` for an outline of other than four sides.
#[must_use]
pub fn quarter_turned(roof: &Roof) -> Option<Roof> {
    if roof.sides.len() != 4 || roof.outline.points().len() != 4 {
        return None;
    }
    let points = roof.outline.points();
    let counter_clockwise = roof.outline.signed_area() > 0.0;
    let along = |k: usize| (points[(k + 1) % 4] - points[k]).normalize_or_zero();
    let inward = |k: usize| {
        if counter_clockwise {
            along(k).perp()
        } else {
            -along(k).perp()
        }
    };
    // How far up a slope reaches, on it, from the point `at` of its edge `k`: where its plane meets the opposite
    // slope's, in plan, over the cosine of its pitch. Only where both are simple slopes: a side's first band of
    // several never reaches the ridge, and a window there keeps its place.
    let reach = |sides: &[RoofSide], k: usize, at: DVec2| -> Option<f64> {
        let (side, opposite) = (&sides[k], &sides[(k + 2) % 4]);
        let (RoofSideKind::Slope { pitch }, RoofSideKind::Slope { pitch: other }) =
            (side.kind, opposite.kind)
        else {
            return None;
        };
        if !side.above.is_empty() || !opposite.above.is_empty() {
            return None;
        }
        let (rise, opposite) = (pitch.in_radians().tan(), other.in_radians().tan());
        let (n, m) = (inward(k), inward((k + 2) % 4));
        let run = opposite * (at - points[(k + 2) % 4]).dot(m) / (rise - opposite * n.dot(m));
        Some(run / pitch.in_radians().cos())
    };
    let length = |k: usize| points[k].distance(points[(k + 1) % 4]);
    let mut turned = roof.clone();
    for (j, slot) in turned.sides.iter_mut().enumerate() {
        *slot = roof.sides[(j + 3) % 4].clone();
    }
    let new_sides = turned.sides.clone();
    for (j, side) in turned.sides.iter_mut().enumerate() {
        let k = (j + 3) % 4;
        // A point of the old slope, `x` along its edge and `y` up it, onto the new one at the same shares.
        let moved = |point: DVec2| -> Option<DVec2> {
            let share = point.x / length(k);
            let up = point.y / reach(&roof.sides, k, points[k] + along(k) * point.x)?;
            let x = share * length(j);
            Some(DVec2::new(
                x,
                up * reach(&new_sides, j, points[j] + along(j) * x)?,
            ))
        };
        for window in &mut side.windows {
            if let Some(centre) = moved(window.offset + window.size / 2.0) {
                window.offset = centre - window.size / 2.0;
            }
        }
        if let Some(panels) = &mut side.panels
            && let Some(offset) = moved(panels.offset)
        {
            panels.offset = offset;
        }
    }
    Some(turned)
}

/// A roof made again from a template ([`templated`]), and what of it could not be kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Templated {
    /// The roof.
    pub roof: Roof,
    /// How many windows on its slopes were removed: on a side no longer sloped, or where the generator no longer builds
    /// them (they no longer fit their slope's first segment).
    pub windows_removed: usize,
    /// How many sides' panels were removed, the side no longer sloped.
    pub panels_removed: usize,
}

/// `roof` made again from the template `settings` give (lot 11h, journal/D-009, R-new-templates): its outline, base,
/// name and windows in space kept, and each side's overhang, thickness and materials; its sides' kinds and segments the
/// template's at its pitch over the outline ([`over`]), its ridge kept as the roof had it (of a template's two ways
/// over a convex outline, the one sloping more of the sides the roof slopes, `settings.turned` on a tie); each side's
/// windows kept where it still slopes, a window only where the generator still builds the roof with it, the windows
/// tried in the sides' order; its panels kept where it still slopes. LH3D's faces dropped: the roof is generated.
#[must_use]
pub fn templated(roof: &Roof, settings: &RoofSettings) -> Templated {
    let n = roof.sides.len().min(roof.outline.points().len());
    // `over` takes the outline counter-clockwise: a clockwise one's edge `j` runs back along its edge `n - 2 - j`.
    let counter_clockwise = roof.outline.signed_area() >= 0.0;
    let of = |j: usize| {
        if counter_clockwise {
            j
        } else {
            (2 * n - 2 - j) % n
        }
    };
    let sloped = |kind: RoofSideKind| matches!(kind, RoofSideKind::Slope { .. });
    let way = |turned: bool| {
        over(
            roof.id,
            roof.outline.clone(),
            roof.base,
            &RoofSettings {
                turned,
                ..*settings
            },
        )
    };
    let kept = |made: &Roof| {
        (0..n)
            .filter(|&j| sloped(made.sides[of(j)].kind) == sloped(roof.sides[j].kind))
            .count()
    };
    // `settings.turned` on a tie.
    let (asked, other) = (way(settings.turned), way(!settings.turned));
    let made = if kept(&other) > kept(&asked) {
        other
    } else {
        asked
    };
    let mut result = roof.clone();
    result.imported_faces.clear();
    let mut panels_removed = 0;
    let mut windows = Vec::new();
    for (j, side) in result.sides.iter_mut().enumerate().take(n) {
        let template = &made.sides[of(j)];
        let sloped = matches!(template.kind, RoofSideKind::Slope { .. });
        if !sloped && side.panels.is_some() {
            panels_removed += 1;
        }
        let kept = std::mem::take(&mut side.windows);
        if sloped {
            windows.extend(kept.into_iter().map(|window| (j, window)));
        }
        *side = RoofSide {
            kind: template.kind,
            above: template
                .above
                .iter()
                .map(|segment| RoofSegment {
                    thickness: side.thickness,
                    ..*segment
                })
                .collect(),
            panels: side.panels.take().filter(|_| sloped),
            windows: Vec::new(),
            ..side.clone()
        };
    }
    let total = roof
        .sides
        .iter()
        .map(|side| side.windows.len())
        .sum::<usize>();
    let mut kept = 0;
    if crate::solid::generates(&result).is_ok() {
        for (j, window) in windows {
            result.sides[j].windows.push(window);
            if crate::solid::generates(&result).is_ok() {
                kept += 1;
            } else {
                result.sides[j].windows.pop();
            }
        }
    }
    Templated {
        roof: result,
        windows_removed: total - kept,
        panels_removed,
    }
}

/// Why a tap gives no outline over a storey's walls.
#[derive(Debug, Clone, PartialEq)]
pub enum NotRoofed {
    /// The walls around the tap do not close: where they leak, the narrowest crossings first (journal/D-009, R15),
    /// none where none is found (no wall near, or every crossing wider than a metre).
    Leaks(Vec<crate::plan::regions::Gap>),
}

/// The outline a roof over one of `level`'s rooms takes, tapped at `point`: the smallest room holding the point.
#[must_use]
pub fn over_room(level: &Level, point: DVec2) -> Option<Polygon> {
    level
        .rooms
        .iter()
        .filter(|room| room.outline.contains(point))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .map(|room| room.outline.clone().counter_clockwise())
}

/// A sloped side's frame on the roof's top face (journal/D-005, R15), in its level's frame (plan `x`, `y`,
/// height above the level's floor): its origin over the side's edge's first point as the roof stores it, at the
/// roof's base; `along` the edge from its first point to its second, whichever way the outline turns; `up` the
/// slope, square to the edge, rising inwards; `out` out of the roof, square to both. All three unit vectors: a
/// right-handed frame (`out` is `along × up`) when the outline turns counter-clockwise, a mirror of one when it turns
/// clockwise, its edges then running the other way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlopeFrame {
    /// Over the edge's first point, at the roof's base.
    pub origin: DVec3,
    /// Along the edge, level.
    pub along: DVec3,
    /// Up the slope, inwards.
    pub up: DVec3,
    /// Out of the roof's top face.
    pub out: DVec3,
}

impl SlopeFrame {
    /// Whether it is a mirror: `out` is `up × along`, the outline turning clockwise.
    #[must_use]
    pub fn mirrored(&self) -> bool {
        self.along.cross(self.up).dot(self.out) < 0.0
    }
}

impl SlopeFrame {
    /// The point `at` metres along the edge and up the slope, on the top face.
    #[must_use]
    pub fn at(&self, at: DVec2) -> DVec3 {
        self.origin + self.along * at.x + self.up * at.y
    }

    /// Where the point of the plan `point` lies on the slope, seen from above: along the edge and up the slope, metres
    /// on the slope.
    #[must_use]
    pub fn on_slope(&self, point: DVec2) -> DVec2 {
        let from = point - self.origin.truncate();
        let inwards = self.up.truncate();
        // `up`'s run in plan is the slope's cosine: a metre of it covers that much of the plan.
        DVec2::new(
            from.dot(self.along.truncate()),
            from.dot(inwards) / inwards.length_squared(),
        )
    }
}

/// The steepest a side may be for its slope's frame to hold: plumb, a metre on the slope covers nothing of the plan.
const PLUMB: f64 = 1e-6;

/// The slope's frame of `roof`'s side `side`; `None` for a gable or another kind, a side the roof lacks, an edge of
/// no length, or a slope plumb.
#[must_use]
pub fn frame(roof: &Roof, side: usize) -> Option<SlopeFrame> {
    let RoofSideKind::Slope { pitch } = roof.sides.get(side)?.kind else {
        return None;
    };
    let points = roof.outline.points();
    let n = points.len();
    if side >= n {
        return None;
    }
    let (first, second) = (points[side], points[(side + 1) % n]);
    let along = (second - first).try_normalize()?;
    let inwards = if roof.outline.signed_area() >= 0.0 {
        along.perp()
    } else {
        -along.perp()
    };
    let (sin, cos) = pitch.in_radians().sin_cos();
    if cos < PLUMB {
        return None;
    }
    let along = along.extend(0.0);
    let up = (inwards * cos).extend(sin);
    Some(SlopeFrame {
        origin: first.extend(roof.base.in_metres()),
        along,
        up,
        out: DVec3::new(-inwards.x * sin, -inwards.y * sin, cos),
    })
}

/// The corners of `window`, on `roof`'s side `side`, in space (its level's frame): from its offset corner along
/// the edge, then up the slope: counter-clockwise seen from outside when the outline turns counter-clockwise,
/// clockwise when it turns clockwise ([`SlopeFrame::mirrored`]). `None` where the side has no slope's frame.
#[must_use]
pub fn window_outline(roof: &Roof, side: usize, window: &SlopeWindow) -> Option<[DVec3; 4]> {
    let frame = frame(roof, side)?;
    let (corner, extent) = (window.offset, window.size);
    Some([
        frame.at(corner),
        frame.at(corner + DVec2::new(extent.x, 0.0)),
        frame.at(corner + extent),
        frame.at(corner + DVec2::new(0.0, extent.y)),
    ])
}

/// A window `id` of `extent` (along the edge, up the slope) centred, seen from above, on the point of the plan
/// `centre`, on `roof`'s side `side`; `None` where the side has no slope's frame.
#[must_use]
pub fn window_at(
    roof: &Roof,
    side: usize,
    centre: DVec2,
    extent: DVec2,
    id: Id,
) -> Option<SlopeWindow> {
    let frame = frame(roof, side)?;
    Some(SlopeWindow {
        id,
        name: String::new(),
        offset: frame.on_slope(centre) - extent / 2.0,
        size: extent,
        asset: None,
    })
}

/// A window `id` of `extent` (along the slope's level line, up the slope) centred, seen from above, on the point of
/// the plan `centre`, on the top of a roof keeping LH3D's faces (journal/D-005): in space, as LH3D's own roof windows
/// are, its outline in the plane of the face under `centre`, its corners counter-clockwise seen from above the
/// slope, the first at its lower left; dressed by the roof window kit, its asset, which marks it ours ([`is_ours`],
/// the user's check of 9t). `None` for a roof not keeping LH3D's faces, off them, or when a corner leaves the face's
/// plane (past a ridge, a hip, an eave, over a window): as on a generated roof, a window lies within its slope.
#[must_use]
pub fn imported_window_at(
    roof: &Roof,
    centre: DVec2,
    extent: DVec2,
    id: Id,
) -> Option<crate::model::RoofWindow> {
    if roof.imported_faces.is_empty() {
        return None;
    }
    let slope = crate::solid::slope_at(roof, centre)?;
    let (sin, cos) = slope.pitch.in_radians().sin_cos();
    let up_plan = -DVec2::from_angle(slope.down.in_radians());
    let up = (up_plan * cos).extend(sin);
    let along = DVec2::new(up_plan.y, -up_plan.x).extend(0.0);
    let middle = centre.extend(slope.height.in_metres());
    let first = middle - along * (extent.x / 2.0) - up * (extent.y / 2.0);
    let outline = vec![
        first,
        first + along * extent.x,
        first + along * extent.x + up * extent.y,
        first + up * extent.y,
    ];
    // Each corner on the same face: the roof's top there at its height, in the same plane.
    let within = outline.iter().all(|corner| {
        crate::solid::slope_at(roof, corner.truncate()).is_some_and(|there| {
            (there.height.in_metres() - corner.z).abs() < ON_ITS_FACE
                && (there.pitch.in_radians() - slope.pitch.in_radians()).abs() < 1e-6
        })
    });
    if !within {
        return None;
    }
    Some(crate::model::RoofWindow {
        id,
        name: String::new(),
        outline,
        asset: Some(crate::model::AssetRef::Library(
            crate::solid::ROOF_WINDOW_KIT.to_owned(),
        )),
    })
}

/// How far, metres, a window's corner may lie off the roof's top there and still be on its face: the rounding of
/// LH3D's faces.
const ON_ITS_FACE: f64 = 0.005;

/// Whether an imported roof's `window` is one of ours, placed by the Window tool (its asset the roof window kit, which
/// no import gives): not part of LH3D's imported shape, removed alone (journal/D-005). The asset's name is the mark:
/// an import, or an edit replacing a roof window's asset, that ever gave LH3D's the kit would make them ours.
#[must_use]
pub fn is_ours(window: &crate::model::RoofWindow) -> bool {
    matches!(&window.asset, Some(crate::model::AssetRef::Library(name)) if name == crate::solid::ROOF_WINDOW_KIT)
}

/// `roof` with its side `side`'s edge split at `at` metres from its first point (inside the edge): both halves
/// keep the side's kind, overhang, thickness and materials; each window goes to the half holding its middle, and the
/// panels' layout to the half holding its grid's first corner, measured again from that half's first point; the
/// second half is the new edge after the first. `None` when the side is missing or `at` is not inside its edge.
#[must_use]
pub fn split_side(roof: &Roof, side: usize, at: Length) -> Option<Roof> {
    let points = roof.outline.points();
    let n = points.len();
    if side >= n || side >= roof.sides.len() {
        return None;
    }
    let (first, second) = (points[side], points[(side + 1) % n]);
    let length = first.distance(second);
    let at = at.in_metres();
    if !(at > 0.0 && at < length) {
        return None;
    }
    let cut = first + (second - first) * (at / length);
    let mut outline = points.to_vec();
    outline.insert(side + 1, cut);
    let mut kept = roof.sides[side].clone();
    let mut moved = RoofSide {
        windows: Vec::new(),
        panels: None,
        ..kept.clone()
    };
    let (stay, go): (Vec<SlopeWindow>, Vec<SlopeWindow>) = std::mem::take(&mut kept.windows)
        .into_iter()
        .partition(|window| window.offset.x + window.size.x / 2.0 <= at);
    kept.windows = stay;
    moved.windows = go
        .into_iter()
        .map(|window| SlopeWindow {
            offset: window.offset - DVec2::new(at, 0.0),
            ..window
        })
        .collect();
    if let Some(layout) = kept.panels.take_if(|layout| layout.offset.x >= at) {
        moved.panels = Some(crate::model::PanelLayout {
            offset: layout.offset - DVec2::new(at, 0.0),
            ..layout
        });
    }
    let mut sides = roof.sides.clone();
    sides[side] = kept;
    sides.insert(side + 1, moved);
    Some(Roof {
        outline: Polygon::new(outline),
        sides,
        ..roof.clone()
    })
}

/// `roof` with its corner `index` put at `to`, in plan (lot 11d): its sides as they were; the windows on the two sides
/// meeting there each with its middle at the same share of its edge as before, and their panels' layout its corner,
/// so that they keep their place along a slope stretched or shrunk. `None` when the corner is missing or the roof has
/// not one side per edge. Whether the generator builds it is the edit's to say ([`crate::solid::generates`]).
#[must_use]
pub fn corner_moved(roof: &Roof, index: usize, to: DVec2) -> Option<Roof> {
    let points = roof.outline.points();
    let n = points.len();
    if index >= n || roof.sides.len() != n {
        return None;
    }
    let mut outline = points.to_vec();
    outline[index] = to;
    let length = |points: &[DVec2], k: usize| points[k].distance(points[(k + 1) % n]);
    let mut sides = roof.sides.clone();
    for k in [(index + n - 1) % n, index] {
        let before = length(points, k);
        if before <= 0.0 {
            continue;
        }
        let scale = length(&outline, k) / before;
        for window in &mut sides[k].windows {
            let middle = window.offset.x + window.size.x / 2.0;
            window.offset.x = middle * scale - window.size.x / 2.0;
        }
        if let Some(layout) = &mut sides[k].panels {
            layout.offset.x *= scale;
        }
    }
    Some(Roof {
        outline: Polygon::new(outline),
        sides,
        ..roof.clone()
    })
}

/// `roof` without its corner `index` (lot 11d): the two sides meeting there joined into one, the first's kind,
/// overhang, thickness and materials kept; the windows on either taken to the joined edge, each with its middle where
/// it lay along the edge, its place up the slope kept; the first side's panels' layout, else the second's, likewise.
/// `None` when the corner is missing, the roof has not one side per edge, or three corners would not be left.
#[must_use]
pub fn corner_removed(roof: &Roof, index: usize) -> Option<Roof> {
    let points = roof.outline.points();
    let n = points.len();
    if index >= n || roof.sides.len() != n || n < 4 {
        return None;
    }
    let before = (index + n - 1) % n;
    let (from, to) = (points[before], points[(index + 1) % n]);
    let along = (to - from).normalize_or_zero();
    // A point `x` metres along side `k`'s edge, as far along the joined edge.
    let onto = |k: usize, x: f64| {
        let (a, b) = (points[k], points[(k + 1) % n]);
        (a + (b - a).normalize_or_zero() * x - from).dot(along)
    };
    let mut joined = RoofSide {
        windows: Vec::new(),
        panels: None,
        ..roof.sides[before].clone()
    };
    for k in [before, index] {
        joined
            .windows
            .extend(roof.sides[k].windows.iter().map(|window| SlopeWindow {
                offset: DVec2::new(
                    onto(k, window.offset.x + window.size.x / 2.0) - window.size.x / 2.0,
                    window.offset.y,
                ),
                ..window.clone()
            }));
    }
    joined.panels = [before, index].into_iter().find_map(|k| {
        roof.sides[k]
            .panels
            .clone()
            .map(|layout| crate::model::PanelLayout {
                offset: DVec2::new(onto(k, layout.offset.x), layout.offset.y),
                ..layout
            })
    });
    let mut outline = points.to_vec();
    outline.remove(index);
    let mut sides = roof.sides.clone();
    sides[before] = joined;
    sides.remove(index);
    Some(Roof {
        outline: Polygon::new(outline),
        sides,
        ..roof.clone()
    })
}

/// The roofs a wall of a level may rise to (journal/D-005, R-new-bound): its own level's and the level above's, each
/// with how far that level's floor stands over this one's.
#[derive(Debug, Clone)]
pub struct RoofsOver<'a> {
    roofs: Vec<(&'a Roof, Length)>,
}

impl<'a> RoofsOver<'a> {
    /// Those over the level at `index` in [`crate::model::Project::levels`]' order (0 the site, then the storeys
    /// upwards).
    #[must_use]
    pub fn at(project: &'a crate::model::Project, index: usize) -> Self {
        let elevation = |index: usize| {
            index
                .checked_sub(1)
                .and_then(|storey| project.storeys.get(storey))
                .map_or(Length::ZERO, |storey| storey.elevation)
        };
        let roofs = project
            .levels()
            .enumerate()
            .skip(index)
            .take(2)
            .flat_map(|(at, level)| {
                let offset = elevation(at) - elevation(index);
                level.roofs.iter().map(move |roof| (roof, offset))
            })
            .collect();
        Self { roofs }
    }

    /// The top of `wall` along the plan segment from `from` to `to` (its axis, or a face's line), stretch by
    /// stretch: each stretch's ends, as distances along the wall from its start, and the top's heights there above
    /// its level's floor. Under the roof it rises to, the underside's where that lies over the stretch, the higher
    /// and the lower given each to its own stretch where it steps; its stored top
    /// ([`crate::model::Wall::top_at`]) elsewhere, as its solid is built (journal/D-008, R-new-walltop).
    fn stretches(
        &self,
        wall: &crate::model::Wall,
        (from, to): (DVec2, DVec2),
    ) -> Vec<(Length, Length, Length, Length)> {
        let length = wall.length();
        let stored = |s0: Length, s1: Length| {
            let mut ends = vec![s0];
            ends.extend(
                wall.apex_within()
                    .map(|apex| apex.along)
                    .filter(|&along| along > s0 && along < s1),
            );
            ends.push(s1);
            ends.windows(2)
                .map(|pair| (pair[0], pair[1], wall.top_at(pair[0]), wall.top_at(pair[1])))
                .collect::<Vec<_>>()
        };
        let under = wall.roof.and_then(|id| {
            let (roof, offset) = self.roofs.iter().find(|(roof, _)| roof.id == id)?;
            Some((crate::solid::underside_stretches(roof, from, to)?, *offset))
        });
        let Some((under, offset)) = under else {
            return stored(Length::ZERO, length);
        };
        under
            .into_iter()
            .flat_map(|stretch| {
                let (s0, s1) = (length * stretch.from, length * stretch.to);
                match stretch.heights {
                    Some((h0, h1)) => vec![(
                        s0,
                        s1,
                        Length::metres(h0) + offset,
                        Length::metres(h1) + offset,
                    )],
                    None => stored(s0, s1),
                }
            })
            .collect()
    }

    /// The top of `wall` along its axis, as points `(along, height)`: the distance from its start and the height above
    /// its level's floor, straight between them, two points at one place where it steps
    /// ([`RoofsOver::stretches`]).
    #[must_use]
    pub fn profile(&self, wall: &crate::model::Wall) -> Vec<(Length, Length)> {
        let mut points: Vec<(Length, Length)> = Vec::new();
        for (s0, s1, h0, h1) in self.stretches(wall, (wall.start, wall.end)) {
            if points.last() != Some(&(s0, h0)) {
                points.push((s0, h0));
            }
            points.push((s1, h1));
        }
        points
    }

    /// The lowest of `wall`'s top over the stretch from `from` to `to` along its axis, on either face (under a slope
    /// running across the wall, one face's top lies lower than the axis's), as an opening fitted under it is.
    #[must_use]
    pub fn lowest(&self, wall: &crate::model::Wall, from: Length, to: Length) -> Length {
        let across = wall.direction().perp() * (wall.thickness.in_metres() / 2.0);
        [across, -across]
            .into_iter()
            .flat_map(|offset| self.stretches(wall, (wall.start + offset, wall.end + offset)))
            .filter(|&(s0, s1, _, _)| s1 > from && s0 < to)
            .flat_map(|(s0, s1, h0, h1)| {
                let at = |s: Length| {
                    if (s1 - s0).in_metres() <= 0.0 {
                        h0
                    } else {
                        h0 + (h1 - h0) * ((s - s0).in_metres() / (s1 - s0).in_metres())
                    }
                };
                [at(s0.max(from)), at(s1.min(to))]
            })
            .fold(Length::metres(f64::INFINITY), Length::min)
    }

    /// The roof whose underside lies over `wall`'s whole axis, of those generated (not keeping LH3D's faces): what it
    /// may rise to, the first so found.
    #[must_use]
    pub fn over(&self, wall: &crate::model::Wall) -> Option<Id> {
        self.roofs
            .iter()
            .filter(|(roof, _)| roof.imported_faces.is_empty())
            .find(|(roof, _)| crate::solid::underside_along(roof, wall.start, wall.end).is_some())
            .map(|(roof, _)| roof.id)
    }
}

/// A segment of a roof's side as the side panel lists them, from the eaves up (journal/D-005, R-new-segments): its
/// kind and thickness, and its height, which the top one has not (it rises as far as the roof does).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// A slope (vertical at [`RoofSideKind::UPRIGHT`]), a gable (the first only) or a hole.
    pub kind: RoofSideKind,
    /// The roof's thickness over it, square to its slope.
    pub thickness: Length,
    /// How high it rises, vertically, before the next starts; `None` for the top one.
    pub height: Option<Length>,
}

/// The height a segment added is given, or the top one when one is added over it.
pub const SEGMENT_HEIGHT: Length = Length::metres(1.0);

/// `side`'s segments, from the eaves up: its first, then those over it.
#[must_use]
pub fn segments(side: &RoofSide) -> Vec<Segment> {
    let kinds = std::iter::once((side.kind, side.thickness)).chain(
        side.above
            .iter()
            .map(|segment| (segment.kind, segment.thickness)),
    );
    let heights = side
        .above
        .iter()
        .map(|segment| Some(segment.under))
        .chain([None]);
    kinds
        .zip(heights)
        .map(|((kind, thickness), height)| Segment {
            kind,
            thickness,
            height,
        })
        .collect()
}

/// `side` with `segments` for its own, from the eaves up: the first its kind and thickness, the others over it, each
/// starting at the height of the one under it ([`SEGMENT_HEIGHT`] where that one has none). `side` unchanged when
/// `segments` is empty.
#[must_use]
pub fn with_segments(side: &RoofSide, segments: &[Segment]) -> RoofSide {
    let Some((first, rest)) = segments.split_first() else {
        return side.clone();
    };
    let mut under = first.height;
    RoofSide {
        kind: first.kind,
        thickness: first.thickness,
        above: rest
            .iter()
            .map(|segment| {
                let made = crate::model::RoofSegment {
                    under: under.unwrap_or(SEGMENT_HEIGHT),
                    kind: segment.kind,
                    thickness: segment.thickness,
                };
                under = segment.height;
                made
            })
            .collect(),
        ..side.clone()
    }
}

/// `side` with a segment of `kind` added over its segment `at` (`over`) or under it, the side's thickness: [`SEGMENT_HEIGHT`]
/// high, but over the top one, which takes that height and leaves the new one the top. `None` past its segments.
#[must_use]
pub fn segment_added(
    side: &RoofSide,
    at: usize,
    over: bool,
    kind: RoofSideKind,
) -> Option<RoofSide> {
    let mut list = segments(side);
    let thickness = list.get(at)?.thickness;
    let added = Segment {
        kind,
        thickness,
        height: Some(SEGMENT_HEIGHT),
    };
    if over {
        if list[at].height.is_none() {
            list[at].height = Some(SEGMENT_HEIGHT);
            list.push(Segment {
                height: None,
                ..added
            });
        } else {
            list.insert(at + 1, added);
        }
    } else {
        list.insert(at, added);
    }
    Some(with_segments(side, &list))
}

/// `side` without its segment `at`, the one under it then the top if it was; `None` past its segments or for its only
/// one.
#[must_use]
pub fn segment_removed(side: &RoofSide, at: usize) -> Option<RoofSide> {
    let mut list = segments(side);
    if list.len() < 2 || at >= list.len() {
        return None;
    }
    list.remove(at);
    if let Some(top) = list.last_mut() {
        top.height = None;
    }
    Some(with_segments(side, &list))
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};

    use super::{
        RoofSettings, RoofShape, corner_moved, corner_removed, frame, over, split_side, window_at,
        window_outline,
    };
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{Level, RoofSideKind, Wall};
    use crate::units::{Angle, Length};

    /// Four walls 20 cm thick and 2.5 m high round a rectangle of 8 by 6 m on their axes.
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
                    materials: crate::model::WallMaterials::default(),
                    apex: None,
                    closes: None,
                    roof: None,
                })
                .collect(),
            ..Level::default()
        }
    }

    fn settings(shape: RoofShape) -> RoofSettings {
        RoofSettings {
            shape,
            pitch: Angle::degrees(35.0),
            overhang: Length::metres(0.4),
            thickness: Length::metres(0.25),
            turned: false,
            level_ridges: true,
        }
    }

    #[test]
    fn an_opening_fits_under_a_derived_top() {
        // A gable roof over 10 by 6 m standing on the floor of the storey above, its gables at x = 0 and 10; the
        // west wall of the storey under it rises to it: an opening over its middle fits under the ridge's underside,
        // the storey's height higher, not under the wall's stored top; let go, under its stored top again.
        let mut project = crate::sample::house();
        project.storeys.truncate(1);
        let height = project.storeys[0].height;
        let mut west = walls_along(&[[0.0, 0.0], [0.0, 6.0]], false).walls[0].clone();
        west.roof = Some(Id::from_u128(0x600));
        project.storeys[0].level = Level {
            walls: vec![west.clone()],
            ..Level::default()
        };
        let mut above = project.storeys[0].clone();
        above.id = Id::from_u128(0x601);
        above.elevation = project.storeys[0].elevation + height;
        let mut roof = over(
            Id::from_u128(0x600),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 6.0)),
            Length::ZERO,
            &settings(RoofShape::Gable),
        );
        for k in [1, 3] {
            roof.sides[k].kind = RoofSideKind::Gable;
        }
        for k in [0, 2] {
            roof.sides[k].kind = RoofSideKind::Slope {
                pitch: Angle::degrees(35.0),
            };
        }
        above.level = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        project.storeys.push(above);
        let over = super::RoofsOver::at(&project, 1);
        assert_eq!(over.over(&west), Some(roof.id));
        let under =
            crate::solid::underside_along(&roof, west.start, west.end).expect("under the roof");
        let ridge = under.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
        let (from, to) = (Length::metres(2.5), Length::metres(3.5));
        let lowest = over.lowest(&west, from, to);
        // At the stretch's ends, half a metre each side of the ridge.
        let fall = 0.5 * 35_f64.to_radians().tan();
        assert!(
            (lowest.in_metres() - (height.in_metres() + ridge - fall)).abs() < 1e-9,
            "{lowest:?}, the ridge's underside {ridge} m up the storey's height"
        );
        assert!(lowest > west.height_start);
        west.roof = None;
        assert_eq!(over.lowest(&west, from, to), west.height_start);
    }

    #[test]
    fn a_roof_from_four_walls_has_their_outline_and_overhang() {
        let level = four_walls();
        let height = Length::metres(2.5);
        let outline = super::over_walls(&level, DVec2::new(3.0, 2.0)).expect("walls round it");
        // The walls' outer faces, 10 cm out from their axes.
        let (low, high) = outline.bounds().expect("an outline");
        assert!(low.abs_diff_eq(DVec2::new(-0.1, -0.1), 1e-9), "{low}");
        assert!(high.abs_diff_eq(DVec2::new(8.1, 6.1), 1e-9), "{high}");
        assert_eq!(outline.points().len(), 4);
        let roof = over(
            Id::from_u128(9),
            outline.clone(),
            height,
            &settings(RoofShape::Gable),
        );
        assert_eq!(roof.outline, outline.clone().counter_clockwise());
        assert_eq!(roof.base, height, "on the storey's top");
        // A gable roof: the long sides slope, the short ones are gables.
        let points = roof.outline.points();
        for (k, side) in roof.sides.iter().enumerate() {
            let long = points[k].distance(points[(k + 1) % 4]) > 8.0;
            assert_eq!(
                matches!(side.kind, RoofSideKind::Slope { .. }),
                long,
                "side {k}"
            );
            assert_eq!(side.overhang, Length::metres(0.4));
        }
        // Its solid reaches out by the overhang all round, from the eaves up to the ridge.
        let mut level = level;
        level.roofs.push(roof.clone());
        let solids = crate::solid::level(
            &level,
            Length::metres(3.0),
            None,
            &std::collections::BTreeMap::new(),
            &[],
            &crate::library::Library::default(),
        );
        let (low, high) = solids
            .of(roof.id)
            .filter_map(|part| part.mesh.bounds())
            .reduce(|(low, high), (l, h)| (low.min(l), high.max(h)))
            .expect("the roof is generated");
        assert!(
            low.truncate().abs_diff_eq(DVec2::new(-0.5, -0.5), 1e-9),
            "{low}"
        );
        assert!(
            high.truncate().abs_diff_eq(DVec2::new(8.5, 6.5), 1e-9),
            "{high}"
        );
        // Its top face meets the walls' outer faces at the storey's top: 3 + 2.5 m up.
        let tan = 35f64.to_radians().tan();
        let ridge = 5.5 + 3.1 * tan;
        assert!((high.z - ridge).abs() < 1e-9, "{} against {ridge}", high.z);
        let eaves = 5.5 - 0.4 * tan - 0.25 / 35f64.to_radians().cos();
        assert!((low.z - eaves).abs() < 1e-9, "{} against {eaves}", low.z);
    }

    /// Walls 20 cm thick and 2.5 m high along `corners`, end to end, the last joined to the first if `closed`.
    fn walls_along(corners: &[[f64; 2]], closed: bool) -> Level {
        let n = corners.len();
        let count = if closed { n } else { n - 1 };
        Level {
            walls: (0..count)
                .map(|k| Wall {
                    id: Id::from_u128(u128::try_from(k).expect("a few walls") + 1),
                    start: DVec2::from(corners[k]),
                    end: DVec2::from(corners[(k + 1) % n]),
                    thickness: Length::metres(0.2),
                    height_start: Length::metres(2.5),
                    height_end: Length::metres(2.5),
                    materials: crate::model::WallMaterials::default(),
                    apex: None,
                    closes: None,
                    roof: None,
                })
                .collect(),
            ..Level::default()
        }
    }

    /// The middles of `roof`'s gable edges.
    fn gables(roof: &crate::model::Roof) -> Vec<DVec2> {
        let points = roof.outline.points();
        (0..points.len())
            .filter(|&k| roof.sides[k].kind == RoofSideKind::Gable)
            .map(|k| (points[k] + points[(k + 1) % points.len()]) / 2.0)
            .collect()
    }

    /// Whether `found` are `expected`, in any order, to a nanometre.
    fn same_points(found: &[DVec2], expected: &[[f64; 2]]) -> bool {
        found.len() == expected.len()
            && expected
                .iter()
                .all(|e| found.iter().any(|f| f.abs_diff_eq(DVec2::from(*e), 1e-9)))
    }

    #[test]
    fn a_gable_roof_over_an_l_or_a_t_has_gables_at_its_wing_ends() {
        // Gables at the ends of the wings only: their ridges cross, the generator builds it.
        let l = walls_along(
            &[
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 4.0],
                [4.0, 4.0],
                [4.0, 8.0],
                [0.0, 8.0],
            ],
            true,
        );
        let outline = super::over_walls(&l, DVec2::new(2.0, 2.0)).expect("closed walls");
        let roof = over(
            Id::from_u128(9),
            outline,
            Length::metres(2.5),
            &settings(RoofShape::Gable),
        );
        assert!(
            same_points(&gables(&roof), &[[10.1, 2.0], [2.0, 8.1]]),
            "{:?}",
            gables(&roof)
        );
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        let tee = walls_along(
            &[
                [0.0, 0.0],
                [12.0, 0.0],
                [12.0, 4.0],
                [8.0, 4.0],
                [8.0, 10.0],
                [4.0, 10.0],
                [4.0, 4.0],
                [0.0, 4.0],
            ],
            true,
        );
        let outline = super::over_walls(&tee, DVec2::new(6.0, 2.0)).expect("closed walls");
        let roof = over(
            Id::from_u128(9),
            outline,
            Length::metres(2.5),
            &settings(RoofShape::Gable),
        );
        assert!(
            same_points(&gables(&roof), &[[12.1, 2.0], [6.0, 10.1], [-0.1, 2.0]]),
            "{:?}",
            gables(&roof)
        );
        assert_eq!(crate::solid::generates(&roof), Ok(()));
    }

    #[test]
    fn the_ridge_over_a_rectangle_turns_at_will() {
        for (size, along, across) in [
            // A square: the ridge along x unless turned.
            (
                DVec2::new(6.0, 6.0),
                [[0.0, 3.0], [6.0, 3.0]],
                [[3.0, 0.0], [3.0, 6.0]],
            ),
            (
                DVec2::new(8.0, 6.0),
                [[0.0, 3.0], [8.0, 3.0]],
                [[4.0, 0.0], [4.0, 6.0]],
            ),
        ] {
            let outline = Polygon::rectangle(DVec2::ZERO, size);
            let mut settings = settings(RoofShape::Gable);
            let roof = over(
                Id::from_u128(9),
                outline.clone(),
                Length::metres(2.5),
                &settings,
            );
            assert!(same_points(&gables(&roof), &along), "{:?}", gables(&roof));
            settings.turned = true;
            let roof = over(Id::from_u128(9), outline, Length::metres(2.5), &settings);
            assert!(same_points(&gables(&roof), &across), "{:?}", gables(&roof));
            assert_eq!(crate::solid::generates(&roof), Ok(()));
        }
    }

    #[test]
    fn walls_with_a_gap_are_not_roofed_and_say_where_they_leak() {
        // The west wall stopping 0.8 m short of the corner: inside, or on a wall, nothing to roof, and the gap named.
        let open = walls_along(
            &[[0.0, 0.0], [8.0, 0.0], [8.0, 6.0], [0.0, 6.0], [0.0, 0.8]],
            false,
        );
        for tap in [DVec2::new(3.0, 2.0), DVec2::new(4.0, 0.0)] {
            let Err(super::NotRoofed::Leaks(gaps)) = super::over_walls(&open, tap) else {
                panic!("{tap}: roofed");
            };
            assert!(!gaps.is_empty(), "{tap}: its gap named");
            assert!(
                gaps.iter().all(|gap| gap.from.x < 0.2 && gap.to.x < 0.2),
                "{gaps:?}"
            );
        }
        assert!(
            super::over_walls(&open, DVec2::new(30.0, 2.0)).is_err(),
            "off the walls"
        );
    }

    #[test]
    fn a_roof_over_walls_drawn_askew_is_built_as_drawn() {
        // An L whose inner corner was drawn 10 cm off, its stem's inner wall 1.4° askew, and 35 cm off, 5°: roofed over
        // the walls as they stand, neither squared nor refused (lot 11a: the skeleton takes any outline).
        for off in [4.1, 4.35] {
            let l = walls_along(
                &[
                    [0.0, 0.0],
                    [10.0, 0.0],
                    [10.0, 4.0],
                    [4.0, 4.0],
                    [off, 8.0],
                    [0.0, 8.0],
                ],
                true,
            );
            let outline = super::over_walls(&l, DVec2::new(2.0, 2.0)).expect("closed walls");
            for shape in [RoofShape::Hip, RoofShape::Gable] {
                let roof = over(
                    Id::from_u128(9),
                    outline.clone(),
                    Length::metres(2.5),
                    &settings(shape),
                );
                assert_eq!(roof.outline, outline.clone().counter_clockwise());
                assert_eq!(crate::solid::generates(&roof), Ok(()), "{off} {shape:?}");
            }
        }
    }

    #[test]
    fn each_shape_slopes_its_sides() {
        let outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0));
        let sloped = |shape| {
            over(
                Id::from_u128(1),
                outline.clone(),
                Length::metres(2.5),
                &settings(shape),
            )
            .sides
            .iter()
            .map(|side| match side.kind {
                RoofSideKind::Slope { pitch } => Some(pitch.in_degrees().round()),
                _ => None,
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(sloped(RoofShape::Hip), vec![Some(35.0); 4]);
        assert_eq!(sloped(RoofShape::Flat), vec![Some(0.0); 4]);
        assert_eq!(
            sloped(RoofShape::Gable),
            vec![Some(35.0), None, Some(35.0), None]
        );
        assert_eq!(sloped(RoofShape::Shed), vec![Some(35.0), None, None, None]);
    }

    #[test]
    fn the_slope_s_frame_runs_along_the_stored_edge_either_way_round() {
        // The same rectangle stored either way round: side 0 runs along y = 0 from x = 0, its slope rising north.
        let counter = [[0.0, 0.0], [8.0, 0.0], [8.0, 6.0], [0.0, 6.0]]
            .map(DVec2::from)
            .to_vec();
        let clockwise = [[0.0, 0.0], [0.0, 6.0], [8.0, 6.0], [8.0, 0.0]]
            .map(DVec2::from)
            .to_vec();
        let tan = 35f64.to_radians().tan();
        for (points, side, along) in [(counter, 0, DVec2::X), (clockwise, 3, -DVec2::X)] {
            let mut roof = over(
                Id::from_u128(1),
                Polygon::new(points.clone()),
                Length::metres(2.5),
                &settings(RoofShape::Hip),
            );
            // `over` turns it counter-clockwise: put the stored order back.
            roof.outline = Polygon::new(points);
            let frame = frame(&roof, side).expect("a sloped side");
            assert!(frame.along.truncate().abs_diff_eq(along, 1e-12));
            assert!(
                frame.up.y > 0.0 && frame.up.z > 0.0,
                "up the slope, inwards: {}",
                frame.up
            );
            assert!(
                frame.out.z > 0.0 && frame.out.y < 0.0,
                "out of the roof: {}",
                frame.out
            );
            // A point a metre in from the edge lies `1 / cos` up the slope, `tan` higher.
            let at = frame.origin.truncate() + along * 2.0 + DVec2::new(0.0, 1.0);
            let on = frame.on_slope(at);
            assert!(
                on.abs_diff_eq(DVec2::new(2.0, 1.0 / 35f64.to_radians().cos()), 1e-12),
                "{on}"
            );
            assert!((frame.at(on).z - (2.5 + tan)).abs() < 1e-12);
            assert!(frame.at(on).truncate().abs_diff_eq(at, 1e-12));
            // A window centred there, its corners on the slope around it.
            let window = window_at(&roof, side, at, DVec2::new(0.78, 1.18), Id::from_u128(5))
                .expect("on a slope");
            let corners = window_outline(&roof, side, &window).expect("on a slope");
            let middle = corners.iter().sum::<DVec3>() / 4.0;
            assert!(middle.truncate().abs_diff_eq(at, 1e-12), "{middle}");
            assert!((corners[0].distance(corners[1]) - 0.78).abs() < 1e-12);
            assert!((corners[1].distance(corners[2]) - 1.18).abs() < 1e-12);
        }
    }

    /// A gable roof over a rectangle of 8 by 6 m, its ridge along `x`: its first side a slope.
    fn gable_roof() -> crate::model::Roof {
        over(
            Id::from_u128(1),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)),
            Length::metres(2.5),
            &settings(RoofShape::Gable),
        )
    }

    #[test]
    fn a_roof_s_corner_moved_keeps_its_sides() {
        let roof = gable_roof();
        let moved = corner_moved(&roof, 2, DVec2::new(9.0, 7.0)).expect("a corner");
        assert_eq!(moved.outline.points()[2], DVec2::new(9.0, 7.0));
        assert_eq!(moved.sides, roof.sides);
        assert_eq!(crate::solid::generates(&moved), Ok(()));
        assert!(corner_moved(&roof, 4, DVec2::ZERO).is_none());
    }

    #[test]
    fn a_corner_added_splits_a_side() {
        let roof = gable_roof();
        let split = split_side(&roof, 0, Length::metres(4.0)).expect("inside the edge");
        let moved = corner_moved(&split, 1, DVec2::new(4.0, -1.0)).expect("the corner added");
        assert_eq!(moved.outline.points().len(), 5);
        assert_eq!(moved.sides[0], roof.sides[0]);
        assert_eq!(moved.sides[1], roof.sides[0]);
        assert_eq!(crate::solid::generates(&moved), Ok(()));
    }

    #[test]
    fn a_corner_removed_joins_two_sides() {
        let roof = gable_roof();
        let mut split = split_side(&roof, 0, Length::metres(4.0)).expect("inside the edge");
        split.sides[1].overhang = Length::metres(0.2);
        let joined = corner_removed(&split, 1).expect("five corners");
        assert_eq!(joined.outline, roof.outline);
        assert_eq!(joined.sides, roof.sides, "the first side's settings kept");
        // The first corner too, its side the last's.
        let first = corner_removed(&split, 0).expect("five corners");
        assert_eq!(first.outline.points().len(), 4);
        assert_eq!(first.sides.len(), 4);
        assert_eq!(first.sides[3], split.sides[4]);
        let triangle = crate::model::Roof {
            outline: Polygon::new(vec![DVec2::ZERO, DVec2::X, DVec2::Y]),
            sides: roof.sides[..3].to_vec(),
            ..roof.clone()
        };
        assert!(corner_removed(&triangle, 0).is_none());
    }

    #[test]
    fn a_roof_s_outline_changed_keeps_its_windows_on_their_slopes() {
        let mut roof = gable_roof();
        let window = |id: u128, x: f64| crate::model::SlopeWindow {
            id: Id::from_u128(id),
            name: String::new(),
            offset: DVec2::new(x, 0.5),
            size: DVec2::new(0.8, 1.2),
            asset: None,
        };
        roof.sides[0].windows = vec![window(2, 1.0), window(3, 5.0)];
        // The edge from 8 to 10 m long: each window's middle at the same share of it.
        let moved = corner_moved(&roof, 1, DVec2::new(10.0, 0.0)).expect("a corner");
        for (was, now) in roof.sides[0].windows.iter().zip(&moved.sides[0].windows) {
            let share =
                |w: &crate::model::SlopeWindow, length: f64| (w.offset.x + w.size.x / 2.0) / length;
            assert!(
                (share(was, 8.0) - share(now, 10.0)).abs() < 1e-12,
                "{now:?}"
            );
            assert_eq!(now.offset.y, was.offset.y);
        }
        assert_eq!(crate::solid::generates(&moved), Ok(()));
        // Split between them, then joined again: each where it was.
        let split = split_side(&roof, 0, Length::metres(3.0)).expect("inside the edge");
        assert_eq!(split.sides[1].windows.len(), 1);
        let joined = corner_removed(&split, 1).expect("five corners");
        assert_eq!(joined.sides[0].windows.len(), 2);
        for (was, now) in roof.sides[0].windows.iter().zip(&joined.sides[0].windows) {
            assert_eq!(now.id, was.id);
            assert!(now.offset.abs_diff_eq(was.offset, 1e-12), "{now:?}");
        }
    }

    #[test]
    fn a_split_edge_gives_each_half_what_lies_on_it() {
        let mut roof = over(
            Id::from_u128(1),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)),
            Length::metres(2.5),
            &settings(RoofShape::Gable),
        );
        let window = |id: u128, x: f64| crate::model::SlopeWindow {
            id: Id::from_u128(id),
            name: String::new(),
            offset: DVec2::new(x, 0.5),
            size: DVec2::new(0.8, 1.2),
            asset: None,
        };
        roof.sides[0].windows = vec![window(2, 1.0), window(3, 2.7), window(4, 5.0)];
        let split = split_side(&roof, 0, Length::metres(3.0)).expect("inside the edge");
        assert_eq!(split.outline.points()[1], DVec2::new(3.0, 0.0));
        assert_eq!(split.sides.len(), 5);
        assert_eq!(split.sides[0].kind, roof.sides[0].kind);
        assert_eq!(split.sides[1].kind, roof.sides[0].kind);
        // The window across the cut goes with its middle, past it: 2.7 + 0.4 > 3.
        let ids = |side: usize| {
            split.sides[side]
                .windows
                .iter()
                .map(|w| (w.id.as_u128(), w.offset.x))
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(0), vec![(2, 1.0)]);
        let second = ids(1);
        assert_eq!(second.len(), 2);
        assert_eq!(second[0].0, 3);
        assert!((second[0].1 - -0.3).abs() < 1e-12);
        assert!((second[1].1 - 2.0).abs() < 1e-12);
        // Each window stays where it was in space.
        for (before, side) in [(1, 1), (2, 1)] {
            let was = window_outline(&roof, 0, &roof.sides[0].windows[before]).expect("sloped");
            let now = split.sides[side]
                .windows
                .iter()
                .find(|w| w.id == roof.sides[0].windows[before].id)
                .and_then(|w| window_outline(&split, side, w))
                .expect("kept");
            for (a, b) in was.iter().zip(now) {
                assert!(a.abs_diff_eq(b, 1e-12));
            }
        }
        assert!(split_side(&roof, 0, Length::metres(8.0)).is_none());
        assert!(split_side(&roof, 4, Length::metres(1.0)).is_none());
    }

    #[test]
    fn a_window_on_an_imported_roof_lies_in_its_face_within_it() {
        use super::{imported_window_at, is_ours};
        use crate::model::RoofFace;
        // An imported lean-to, 4 × 3 m, rising 0.5 m per metre towards `+y` from 2.5 m: one top face.
        let top: Vec<DVec3> = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
            .map(|[x, y]| DVec3::new(x, y, 2.5 + 0.5 * y))
            .to_vec();
        let mut roof = over(
            Id::from_u128(1),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 3.0)),
            Length::metres(2.5),
            &settings(RoofShape::Flat),
        );
        roof.imported_faces = vec![RoofFace {
            points: top,
            material: None,
        }];
        let extent = DVec2::new(0.8, 1.2);
        let window = imported_window_at(&roof, DVec2::new(2.0, 1.5), extent, Id::from_u128(2))
            .expect("in the face");
        assert!(is_ours(&window));
        let corners = &window.outline;
        assert_eq!(corners.len(), 4);
        // In the face's plane.
        for corner in corners {
            assert!((corner.z - (2.5 + 0.5 * corner.y)).abs() < 1e-9, "{corner}");
        }
        // Its edges the extent, along the level line then up the slope; counter-clockwise from above.
        assert!((corners[0].distance(corners[1]) - 0.8).abs() < 1e-9);
        assert!((corners[0].distance(corners[3]) - 1.2).abs() < 1e-9);
        assert!(
            (corners[1] - corners[0]).z.abs() < 1e-9,
            "along the level line"
        );
        assert!((corners[3] - corners[0]).z > 0.0, "up the slope");
        let plan: Vec<DVec2> = corners.iter().map(|c| c.truncate()).collect();
        assert!(Polygon::new(plan.clone()).area() > 0.0, "counter-clockwise");
        // Centred on the tap in plan.
        let middle = plan.iter().sum::<DVec2>() / 4.0;
        assert!(middle.distance(DVec2::new(2.0, 1.5)) < 1e-9, "{middle}");
        // Off the face, past its edge, or over one of its windows: none.
        assert_eq!(
            imported_window_at(&roof, DVec2::new(5.0, 1.5), extent, Id::from_u128(3)),
            None
        );
        assert_eq!(
            imported_window_at(&roof, DVec2::new(3.8, 1.5), extent, Id::from_u128(3)),
            None
        );
        roof.windows.push(window);
        assert_eq!(
            imported_window_at(&roof, DVec2::new(2.0, 1.5), extent, Id::from_u128(3)),
            None
        );
        // Across a ridge: a gable's two faces meeting at `y` = 1.5 m, a window reaching past it.
        let rising: Vec<DVec3> = [[0.0, 0.0], [4.0, 0.0], [4.0, 1.5], [0.0, 1.5]]
            .map(|[x, y]| DVec3::new(x, y, 2.5 + 0.5 * y))
            .to_vec();
        let falling: Vec<DVec3> = [[0.0, 1.5], [4.0, 1.5], [4.0, 3.0], [0.0, 3.0]]
            .map(|[x, y]| DVec3::new(x, y, 2.5 + 0.5 * (3.0 - y)))
            .to_vec();
        let mut gable = roof.clone();
        gable.windows.clear();
        gable.imported_faces = [rising, falling]
            .into_iter()
            .map(|points| RoofFace {
                points,
                material: None,
            })
            .collect();
        assert!(
            imported_window_at(&gable, DVec2::new(2.0, 0.7), extent, Id::from_u128(4)).is_some()
        );
        assert_eq!(
            imported_window_at(&gable, DVec2::new(2.0, 1.2), extent, Id::from_u128(4)),
            None
        );
        // A generated roof takes its windows by its sides.
        roof.imported_faces.clear();
        assert_eq!(
            imported_window_at(&roof, DVec2::new(1.0, 1.0), extent, Id::from_u128(3)),
            None
        );
    }

    /// A storey `elevation` above the site, `height` high, holding `level`.
    fn storey(id: u128, elevation: f64, height: f64, level: Level) -> crate::model::Storey {
        crate::model::Storey {
            id: Id::from_u128(id),
            name: String::new(),
            elevation: Length::metres(elevation),
            height: Length::metres(height),
            floor: None,
            level,
        }
    }

    #[test]
    fn a_roof_over_the_walls_below_stands_on_the_floor_of_a_level_without_walls() {
        let walled = storey(1, 0.0, 2.5, four_walls());
        let empty = storey(2, 2.5, 2.0, Level::default());
        let tap = DVec2::new(3.0, 2.0);
        // On the storey with the walls: their outer faces, on its top.
        let (outline, base) = super::over_walls_of(&walled, None, tap).expect("walls round it");
        assert_eq!(outline, super::over_walls(&walled.level, tap).unwrap());
        assert_eq!(base, Length::metres(2.5));
        // On the storey above, without walls: the same outline, from the walls below, on its own floor.
        let (above, base) =
            super::over_walls_of(&empty, Some(&walled), tap).expect("the walls below");
        assert_eq!(above, outline);
        assert_eq!(base, Length::ZERO);
        // Without walls and nothing below: why not, as on walls that leak.
        assert!(super::over_walls_of(&empty, None, tap).is_err());
        // A storey with walls of its own that do not close round the tap does not look below.
        let mut open = four_walls();
        open.walls.remove(0);
        let open = storey(3, 2.5, 2.0, open);
        assert!(super::over_walls_of(&open, Some(&walled), tap).is_err());
    }

    #[test]
    fn a_roof_drawn_over_walls_stands_on_their_top_and_elsewhere_on_the_floor() {
        let walled = storey(1, 0.0, 2.5, four_walls());
        let empty = storey(2, 2.5, 2.0, Level::default());
        let over_them = Polygon::rectangle(DVec2::new(-0.5, -0.5), DVec2::new(9.0, 7.0));
        let within = Polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(2.0, 2.0));
        let across = Polygon::rectangle(DVec2::new(7.0, 1.0), DVec2::new(3.0, 2.0));
        let beside = Polygon::rectangle(DVec2::new(10.0, 1.0), DVec2::new(2.0, 2.0));
        // Corner to corner on the walls' axes, on their inner faces, or a lean-to along one wall: on them, whichever
        // side of the outline the wall lies on.
        let on_axes = Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0));
        let inner_faces = Polygon::rectangle(DVec2::splat(0.1), DVec2::new(7.8, 5.8));
        let north = Polygon::rectangle(DVec2::new(1.0, 6.0), DVec2::new(3.0, 2.0));
        let east = Polygon::rectangle(DVec2::new(8.0, 1.0), DVec2::new(2.0, 3.0));
        for (name, outline) in [
            ("axes", &on_axes),
            ("inner faces", &inner_faces),
            ("north", &north),
            ("east", &east),
        ] {
            assert_eq!(
                super::base_over(&walled, outline),
                Length::metres(2.5),
                "{name}"
            );
        }
        // Clear of the east wall's outer face by a centimetre: beside it, on the floor.
        let clear = Polygon::rectangle(DVec2::new(8.11, 1.0), DVec2::new(2.0, 3.0));
        assert_eq!(super::base_over(&walled, &clear), Length::ZERO);
        assert_eq!(super::base_over(&walled, &over_them), Length::metres(2.5));
        assert_eq!(
            super::base_over(&walled, &across),
            Length::metres(2.5),
            "a wall crosses it"
        );
        assert_eq!(
            super::base_over(&walled, &within),
            Length::ZERO,
            "no wall under it"
        );
        assert_eq!(super::base_over(&walled, &beside), Length::ZERO);
        assert_eq!(super::base_over(&empty, &over_them), Length::ZERO);
    }

    #[test]
    fn turning_the_ridge_swaps_slopes_and_gables() {
        // A gable roof over 8 by 6 m: its long sides slope; turned, its short ones do, each side taking what the one
        // before it held.
        let mut roof = over(
            Id::from_u128(9),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)),
            Length::metres(2.5),
            &settings(RoofShape::Gable),
        );
        roof.sides[0].overhang = Length::metres(0.1);
        // A window on the slope along y = 0, its middle a quarter along it and halfway up to the ridge.
        let up = |depth: f64| depth / 2.0 / 35_f64.to_radians().cos();
        let size = DVec2::new(0.8, 1.0);
        roof.sides[0].windows.push(crate::model::SlopeWindow {
            id: Id::from_u128(10),
            name: String::new(),
            offset: DVec2::new(2.0, up(6.0) / 2.0) - size / 2.0,
            size,
            asset: None,
        });
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        let turned = super::quarter_turned(&roof).expect("two slopes and two gables");
        for (k, side) in turned.sides.iter().enumerate() {
            let before = &roof.sides[(k + 3) % 4];
            assert_eq!(side.kind, before.kind, "side {k}");
            assert_eq!(side.overhang, before.overhang);
        }
        // The window on the slope along x = 8, a quarter along it and halfway up.
        let window = &turned.sides[1].windows[0];
        let centre = window.offset + window.size / 2.0;
        assert!(
            (centre - DVec2::new(1.5, up(8.0) / 2.0)).length() < 1e-9,
            "{centre}"
        );
        assert_eq!(window.size, size);
        assert_eq!(crate::solid::generates(&turned), Ok(()));
        // Turned twice: its ridge back the way it was, the window on the opposite slope.
        let back = super::quarter_turned(&turned).unwrap();
        assert_eq!(back.sides[2].windows.len(), 1);
        assert_eq!(crate::solid::generates(&back), Ok(()));
        // Four turns: the roof as it was, its window where it was.
        let mut round = roof.clone();
        for _ in 0..4 {
            round = super::quarter_turned(&round).unwrap();
        }
        let (a, b) = (&round.sides[0].windows[0], &roof.sides[0].windows[0]);
        assert!((a.offset - b.offset).length() < 1e-9);
        round.sides[0].windows[0].offset = b.offset;
        assert_eq!(round, roof);
        // A materials' side moves with it; a clockwise outline turns alike.
        let mut tiled = roof.clone();
        tiled.sides[0].materials.top = Some(Id::from_u128(11));
        tiled.sides[0].thickness = Length::metres(0.3);
        let turned = super::quarter_turned(&tiled).unwrap();
        assert_eq!(turned.sides[1].materials.top, Some(Id::from_u128(11)));
        assert_eq!(turned.sides[1].thickness, Length::metres(0.3));
        let mut clockwise = roof.clone();
        clockwise.outline = Polygon::new(roof.outline.points().iter().rev().copied().collect());
        clockwise.sides = (0..4).map(|k| roof.sides[(6 - k) % 4].clone()).collect();
        clockwise
            .sides
            .iter_mut()
            .for_each(|side| side.windows.clear());
        assert_eq!(crate::solid::generates(&clockwise), Ok(()));
        let turned = super::quarter_turned(&clockwise).unwrap();
        assert_eq!(crate::solid::generates(&turned), Ok(()));
        // A window as long as the long slope's edge allows no longer fits the short one: the generator says so.
        let mut long = roof.clone();
        long.sides[0].windows[0].size = DVec2::new(7.0, 1.0);
        long.sides[0].windows[0].offset = DVec2::new(0.5, 1.0);
        assert_eq!(crate::solid::generates(&long), Ok(()));
        let turned = super::quarter_turned(&long).unwrap();
        assert!(crate::solid::generates(&turned).is_err());
        // Slopes not parallel (an outline narrowing to one end): a window near the narrow end, which fits there, still
        // fits once turned, its height up the slope taken from the reach at its place.
        let mut narrowing = roof.clone();
        narrowing.outline = Polygon::new(vec![
            DVec2::ZERO,
            DVec2::new(8.0, 0.0),
            DVec2::new(8.0, 6.0),
            DVec2::new(0.0, 5.0),
        ]);
        narrowing.sides[0].windows[0].size = DVec2::new(0.8, 0.6);
        narrowing.sides[0].windows[0].offset = DVec2::new(6.6, 2.0);
        assert_eq!(crate::solid::generates(&narrowing), Ok(()));
        let turned = super::quarter_turned(&narrowing).unwrap();
        assert_eq!(crate::solid::generates(&turned), Ok(()));
        // A hip roof turns too (lot 11h): its sides alike, it stays as it was.
        let hip = over(
            Id::from_u128(9),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)),
            Length::metres(2.5),
            &settings(RoofShape::Hip),
        );
        assert_eq!(super::quarter_turned(&hip), Some(hip));
    }

    #[test]
    fn a_side_s_segments_are_added_over_and_under_and_removed() {
        let slope = |degrees: f64| RoofSideKind::Slope {
            pitch: Angle::degrees(degrees),
        };
        let side = crate::model::RoofSide {
            kind: slope(60.0),
            overhang: Length::metres(0.3),
            thickness: Length::metres(0.2),
            materials: crate::model::RoofSideMaterials::default(),
            panels: None,
            windows: Vec::new(),
            above: Vec::new(),
        };
        // Over the only one: it takes the height, the new one the top (a gambrel).
        let gambrel = super::segment_added(&side, 0, true, slope(30.0)).expect("added over");
        assert_eq!(gambrel.kind, slope(60.0));
        assert_eq!(gambrel.above.len(), 1);
        assert_eq!(gambrel.above[0].under, super::SEGMENT_HEIGHT);
        assert_eq!(gambrel.above[0].kind, slope(30.0));
        // Under the first: the new one first, the old one over it.
        let under =
            super::segment_added(&gambrel, 0, false, RoofSideKind::Gable).expect("added under");
        let list = super::segments(&under);
        assert_eq!(
            list.iter().map(|segment| segment.kind).collect::<Vec<_>>(),
            [RoofSideKind::Gable, slope(60.0), slope(30.0)]
        );
        assert_eq!(
            list.iter()
                .map(|segment| segment.height)
                .collect::<Vec<_>>(),
            [
                Some(super::SEGMENT_HEIGHT),
                Some(super::SEGMENT_HEIGHT),
                None
            ]
        );
        // The top removed: the one under it the top, its height gone.
        let removed = super::segment_removed(&under, 2).expect("removed");
        assert_eq!(super::segments(&removed).last().unwrap().height, None);
        assert_eq!(removed.above.len(), 1);
        // Down to one, no more removed; past them, nothing.
        let one = super::segment_removed(&removed, 0).expect("removed");
        assert_eq!(one.above, Vec::new());
        assert_eq!(one.kind, slope(60.0));
        assert_eq!(super::segment_removed(&one, 0), None);
        assert_eq!(super::segment_added(&one, 3, true, slope(30.0)), None);
        // Read back, written again: the same side.
        assert_eq!(
            super::with_segments(&under, &super::segments(&under)),
            under
        );
    }

    /// The outlines every template is tried over: a rectangle, an L and a skewed quadrilateral, counter-clockwise.
    fn template_outlines() -> [Polygon; 3] {
        [
            Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 8.0)),
            Polygon::new(
                [
                    [0.0, 0.0],
                    [12.0, 0.0],
                    [12.0, 6.0],
                    [6.0, 6.0],
                    [6.0, 12.0],
                    [0.0, 12.0],
                ]
                .map(DVec2::from)
                .to_vec(),
            ),
            Polygon::new(
                [[0.0, 0.0], [11.0, 1.0], [10.0, 9.0], [1.0, 7.0]]
                    .map(DVec2::from)
                    .to_vec(),
            ),
        ]
    }

    #[test]
    fn each_template_is_generated_over_a_rectangle_an_l_and_a_skewed_outline() {
        for (o, outline) in template_outlines().into_iter().enumerate() {
            for shape in RoofShape::ALL {
                // Turned only over a rectangle: the Roof tool turns a roof made, never makes one turned.
                for turned in [false, o == 0] {
                    // From flat to the generator's steepest: a template at 0 is the flat roof, a steeper band never
                    // past 75°.
                    for degrees in [0.0, 0.5, 5.0, 20.0, 35.0, 60.0, 75.0] {
                        let mut chosen = settings(shape);
                        chosen.turned = turned;
                        chosen.pitch = Angle::degrees(degrees);
                        let roof = over(
                            Id::from_u128(9),
                            outline.clone(),
                            Length::metres(2.5),
                            &chosen,
                        );
                        // A saltbox over the L, its front nearly flat, does not close: the generator says so (under
                        // 8.5° when its wings' ridges are not levelled, 5° when they are).
                        let open =
                            (o, shape) == (1, RoofShape::Saltbox) && degrees > 0.0 && degrees < 5.0;
                        let expected = if open {
                            Err(crate::solid::Refused::Open)
                        } else {
                            Ok(())
                        };
                        assert_eq!(
                            crate::solid::generates(&roof),
                            expected,
                            "{shape:?} over outline {o} at {degrees}°, turned {turned}"
                        );
                    }
                }
            }
        }
        // Unlevelled, the saltbox over the L does not close under 8.5°.
        let mut unlevelled = settings(RoofShape::Saltbox);
        unlevelled.level_ridges = false;
        unlevelled.pitch = Angle::degrees(8.0);
        let roof = over(
            Id::from_u128(9),
            template_outlines()[1].clone(),
            Length::metres(2.5),
            &unlevelled,
        );
        assert_eq!(
            crate::solid::generates(&roof),
            Err(crate::solid::Refused::Open)
        );
        // Each template's rule over the rectangle, its long sides 0 and 2.
        let rectangle = || template_outlines()[0].clone();
        let made = |shape| {
            over(
                Id::from_u128(9),
                rectangle(),
                Length::metres(2.5),
                &settings(shape),
            )
        };
        let pitch = Angle::degrees(35.0);
        let slope = |pitch| RoofSideKind::Slope { pitch };
        let gambrel = made(RoofShape::Gambrel);
        for k in [0, 2] {
            assert_eq!(gambrel.sides[k].kind, slope(super::steeper(pitch)));
            assert_eq!(gambrel.sides[k].above[0].kind, slope(pitch));
            assert_eq!(gambrel.sides[k].above[0].under, super::SEGMENT_HEIGHT);
        }
        assert_eq!(gambrel.sides[1].kind, RoofSideKind::Gable);
        let mansard = made(RoofShape::Mansard);
        assert!(mansard.sides.iter().all(|side| side.above.len() == 1));
        let jerkinhead = made(RoofShape::Jerkinhead);
        assert_eq!(jerkinhead.sides[1].kind, RoofSideKind::Gable);
        let rise = 4.0 * 35_f64.to_radians().tan();
        assert!(
            (jerkinhead.sides[1].above[0].under.in_metres() - rise * super::JERKINHEAD).abs()
                < 1e-9
        );
        let dutch = made(RoofShape::DutchGable);
        assert_eq!(dutch.sides[1].kind, slope(pitch));
        assert_eq!(dutch.sides[1].above[0].kind, slope(RoofSideKind::UPRIGHT));
        assert_eq!(dutch.sides[0].above, []);
        // A saltbox over the L turned any way: one back slope steeper, whatever the float noise.
        for degrees in [0.0, 10.0, 37.0, 45.0, 73.0, 90.0, 200.0] {
            let (sin, cos) = f64::to_radians(degrees).sin_cos();
            let turned = Polygon::new(
                template_outlines()[1]
                    .points()
                    .iter()
                    .map(|p| DVec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos))
                    .collect(),
            );
            let roof = over(
                Id::from_u128(9),
                turned,
                Length::metres(2.5),
                &settings(RoofShape::Saltbox),
            );
            let steep = roof
                .sides
                .iter()
                .filter(|side| side.kind == slope(super::steeper(pitch)))
                .count();
            assert_eq!(steep, 1, "turned {degrees}°");
        }
        let saltbox = made(RoofShape::Saltbox);
        assert_eq!(saltbox.sides[0].kind, slope(pitch));
        assert_eq!(saltbox.sides[2].kind, slope(super::steeper(pitch)));
        assert!((super::steeper(pitch).in_degrees() - 62.5).abs() < 1e-9);
    }

    #[test]
    fn a_template_applied_keeps_the_materials_and_the_windows_that_fit() {
        // A gable roof over 8 by 6 m, its sides dressed, a window low on its first slope and one high on it, panels on
        // its far slope.
        let mut roof = gable_roof();
        for ((k, side), overhang) in roof.sides.iter_mut().enumerate().zip([0.1, 0.2, 0.3, 0.4]) {
            side.materials.top = Some(Id::from_u128(100 + k as u128));
            side.overhang = Length::metres(overhang);
        }
        let window = |id: u128, y: f64, height: f64| crate::model::SlopeWindow {
            id: Id::from_u128(id),
            name: String::new(),
            offset: DVec2::new(3.0, y),
            size: DVec2::new(0.6, height),
            asset: None,
        };
        // The low one's hole through the roof, its underside's too, within the steep band a gambrel's first.
        roof.sides[0].windows = vec![window(20, 0.05, 0.3), window(21, 2.5, 0.5)];
        roof.sides[2].panels = Some(crate::model::PanelLayout {
            size: DVec2::new(1.0, 1.7),
            columns: 2,
            rows: 1,
            gap: Length::metres(0.02),
            offset: DVec2::new(0.5, 0.5),
            standoff: Length::metres(0.1),
            tilt: Angle::radians(0.0),
            thickness: Length::metres(0.04),
            materials: crate::model::PanelMaterials::default(),
        });
        assert_eq!(crate::solid::generates(&roof), Ok(()));

        // A gambrel: the low window fits its steep band, the high one no longer does.
        let made = super::templated(&roof, &settings(RoofShape::Gambrel));
        assert_eq!(crate::solid::generates(&made.roof), Ok(()));
        assert_eq!((made.windows_removed, made.panels_removed), (1, 0));
        assert_eq!(made.roof.sides[0].windows, vec![window(20, 0.05, 0.3)]);
        assert!(made.roof.sides[2].panels.is_some());
        for (k, side) in made.roof.sides.iter().enumerate() {
            assert_eq!(side.materials, roof.sides[k].materials, "side {k}");
            assert_eq!(side.overhang, roof.sides[k].overhang);
            assert_eq!(side.thickness, roof.sides[k].thickness);
        }
        assert_eq!(made.roof.outline, roof.outline);
        assert_eq!(made.roof.base, roof.base);
        assert_eq!(made.roof.sides[0].above.len(), 1);

        // A shed: its far slope a gable now, its panels gone.
        let shed = super::templated(&roof, &settings(RoofShape::Shed));
        assert_eq!(shed.roof.sides[2].kind, RoofSideKind::Gable);
        assert_eq!((shed.windows_removed, shed.panels_removed), (0, 1));
        assert_eq!(shed.roof.sides[0].windows.len(), 2);

        // A gable roof turned keeps its ridge's way: its slopes, its windows on them, slopes still.
        let turned = super::quarter_turned(&roof).expect("four sides");
        let made = super::templated(&turned, &settings(RoofShape::Gambrel));
        assert_eq!(made.windows_removed, 1, "the high window alone");
        for (k, side) in made.roof.sides.iter().enumerate() {
            assert_eq!(
                matches!(side.kind, RoofSideKind::Slope { .. }),
                matches!(turned.sides[k].kind, RoofSideKind::Slope { .. }),
                "side {k}"
            );
        }

        // A clockwise outline: each side's own kept on it, the template's over its edge.
        let mut clockwise = roof.clone();
        clockwise.outline = Polygon::new(roof.outline.points().iter().rev().copied().collect());
        clockwise.sides = (0..4).map(|k| roof.sides[(6 - k) % 4].clone()).collect();
        let made = super::templated(&clockwise, &settings(RoofShape::Gambrel));
        assert_eq!(crate::solid::generates(&made.roof), Ok(()));
        for (k, side) in made.roof.sides.iter().enumerate() {
            assert_eq!(side.materials, clockwise.sides[k].materials, "side {k}");
            let long = clockwise.outline.points()[k]
                .distance(clockwise.outline.points()[(k + 1) % 4])
                > 7.0;
            assert_eq!(side.above.len(), usize::from(long), "side {k}");
        }
    }

    #[test]
    fn a_quarter_turn_four_times_gives_the_roof_back() {
        // A jerkinhead over 10 by 8 m, a window on its first slope: turned, its gables on the long sides, built;
        // four times, the roof as it was.
        let mut roof = over(
            Id::from_u128(9),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 8.0)),
            Length::metres(2.5),
            &settings(RoofShape::Jerkinhead),
        );
        roof.sides[0].windows.push(crate::model::SlopeWindow {
            id: Id::from_u128(10),
            name: String::new(),
            offset: DVec2::new(3.0, 1.0),
            size: DVec2::new(0.8, 1.0),
            asset: None,
        });
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        let once = super::quarter_turned(&roof).expect("four sides");
        assert_eq!(once.sides[2].above, roof.sides[1].above);
        assert_eq!(crate::solid::generates(&once), Ok(()));
        let mut round = roof.clone();
        for _ in 0..4 {
            round = super::quarter_turned(&round).expect("four sides");
        }
        let (a, b) = (&round.sides[0].windows[0], &roof.sides[0].windows[0]);
        assert!((a.offset - b.offset).length() < 1e-9, "{a:?}");
        round.sides[0].windows[0].offset = b.offset;
        assert_eq!(round, roof);
        // A mansard's window in its steep band keeps its place when turned: that band never reaches the ridge.
        let mut mansard = over(
            Id::from_u128(9),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 8.0)),
            Length::metres(2.5),
            &settings(RoofShape::Mansard),
        );
        mansard.sides[0].windows.push(crate::model::SlopeWindow {
            id: Id::from_u128(11),
            name: String::new(),
            offset: DVec2::new(4.0, 0.2),
            size: DVec2::new(0.6, 0.4),
            asset: None,
        });
        assert_eq!(crate::solid::generates(&mansard), Ok(()));
        let turned = super::quarter_turned(&mansard).expect("four sides");
        assert_eq!(turned.sides[1].windows[0].offset.y, 0.2);
        assert_eq!(crate::solid::generates(&turned), Ok(()));
        // An outline of five sides does not turn.
        let five = over(
            Id::from_u128(9),
            Polygon::new(
                [[0.0, 0.0], [8.0, 0.0], [9.0, 3.0], [8.0, 6.0], [0.0, 6.0]]
                    .map(DVec2::from)
                    .to_vec(),
            ),
            Length::metres(2.5),
            &settings(RoofShape::Hip),
        );
        assert_eq!(super::quarter_turned(&five), None);
    }

    /// An L of the check of 11h, its wings 4.2 m (along `x`, sides 0 and 2) and 5.2 m wide (along `y`, sides 3 and 5).
    fn l_of_two_widths() -> Polygon {
        Polygon::new(
            [
                [-5.0, -5.0],
                [5.0, -5.0],
                [5.0, -0.8],
                [0.2, -0.8],
                [0.2, 4.0],
                [-5.0, 4.0],
            ]
            .map(DVec2::from)
            .to_vec(),
        )
    }

    #[test]
    fn the_ridges_of_an_l_s_wings_of_two_widths_stand_at_one_height() {
        // Each wing's ridge, from the top 0.3 m off it on the outer slope, away from the junction and the ends.
        let ridge = |roof: &crate::model::Roof, point: DVec2| {
            let slope = crate::solid::slope_at(roof, point).expect("on the roof");
            slope.height.in_metres() + 0.3 * slope.pitch.in_radians().tan()
        };
        let narrow = DVec2::new(2.0, f64::midpoint(-5.0, -0.8) - 0.3);
        let wide = DVec2::new(f64::midpoint(-5.0, 0.2) - 0.3, 0.3);
        let make = |shape, level| {
            let mut chosen = settings(shape);
            chosen.level_ridges = level;
            over(
                Id::from_u128(9),
                l_of_two_widths(),
                Length::metres(2.5),
                &chosen,
            )
        };
        for shape in [
            RoofShape::Gable,
            RoofShape::Hip,
            RoofShape::Gambrel,
            RoofShape::Mansard,
            RoofShape::Jerkinhead,
            RoofShape::DutchGable,
        ] {
            let roof = make(shape, true);
            assert_eq!(crate::solid::generates(&roof), Ok(()), "{shape:?}");
            let (low, high) = (ridge(&roof, narrow), ridge(&roof, wide));
            assert!((low - high).abs() < 1e-9, "{shape:?}: {low} against {high}");
            // The widest wing keeps the pitch typed.
            let kept = crate::solid::slope_at(&roof, wide + DVec2::new(-1.0, 0.0)).unwrap();
            assert_eq!(kept.pitch.in_degrees().round(), 35.0, "{shape:?}");
            // Unchecked: every wing at the pitch, the narrow one's ridge lower.
            let roof = make(shape, false);
            assert!(ridge(&roof, narrow) < ridge(&roof, wide) - 0.1, "{shape:?}");
        }
        // A saltbox's wings: the highest ridge, the narrow wing's with its steeper back, gives the height.
        let roof = make(RoofShape::Saltbox, true);
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        let tan = |k: usize| match roof.sides[k].kind {
            RoofSideKind::Slope { pitch } => pitch.in_radians().tan(),
            _ => unreachable!("a wing's side slopes"),
        };
        let wing = |width: f64, k: usize, j: usize| width * tan(k) * tan(j) / (tan(k) + tan(j));
        assert!((wing(4.2, 0, 2) - wing(5.2, 3, 5)).abs() < 1e-9);
        // Whatever corner the outline starts on, each side's pitch is the same.
        for first in 1..6 {
            let mut points = l_of_two_widths().points().to_vec();
            points.rotate_left(first);
            let turned = over(
                Id::from_u128(9),
                Polygon::new(points),
                Length::metres(2.5),
                &settings(RoofShape::Hip),
            );
            let mut sides = make(RoofShape::Hip, true).sides;
            sides.rotate_left(first);
            assert_eq!(turned.sides, sides, "from corner {first}");
        }
        // A rectangle and an L of equal wings are as they were, but a saltbox's.
        for outline in [
            template_outlines()[0].clone(),
            template_outlines()[1].clone(),
        ] {
            for shape in RoofShape::ALL
                .into_iter()
                .filter(|&shape| shape != RoofShape::Saltbox)
            {
                let mut unlevelled = settings(shape);
                unlevelled.level_ridges = false;
                assert_eq!(
                    over(
                        Id::from_u128(9),
                        outline.clone(),
                        Length::metres(2.5),
                        &settings(shape)
                    ),
                    over(
                        Id::from_u128(9),
                        outline.clone(),
                        Length::metres(2.5),
                        &unlevelled
                    ),
                    "{shape:?}"
                );
            }
        }
    }

    #[test]
    fn jogs_bays_and_crosses_level_only_their_wings() {
        let pitches = |roof: &crate::model::Roof| -> Vec<f64> {
            roof.sides
                .iter()
                .filter_map(|side| match side.kind {
                    RoofSideKind::Slope { pitch } => {
                        Some((pitch.in_degrees() * 100.0).round() / 100.0)
                    }
                    _ => None,
                })
                .collect()
        };
        let roof_over = |points: &[[f64; 2]], level: bool| {
            let mut chosen = settings(RoofShape::Gable);
            chosen.level_ridges = level;
            let outline = Polygon::new(points.iter().copied().map(DVec2::from).collect());
            (
                over(
                    Id::from_u128(9),
                    outline.clone(),
                    Length::metres(2.5),
                    &chosen,
                ),
                outline,
                chosen,
            )
        };
        // An L whose narrow wing has a 0.1 m jog: the widest wing (6 m) keeps 35°, the narrow one (5 and 5.1 m) at
        // atan(6 / 5 tan 35°), the jog facing the far side setting nothing.
        let jog = [
            [0.0, 0.0],
            [14.0, 0.0],
            [14.0, 5.0],
            [10.0, 5.0],
            [10.0, 5.1],
            [6.0, 5.1],
            [6.0, 12.0],
            [0.0, 12.0],
        ];
        let (roof, _, _) = roof_over(&jog, true);
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        let narrow = (6.0 / 5.0 * 35_f64.to_radians().tan()).atan().to_degrees();
        assert!(
            pitches(&roof)
                .iter()
                .all(|&p| (p - 35.0).abs() < 0.01 || (p - narrow).abs() < 0.01),
            "{:?}",
            pitches(&roof)
        );
        // A bay 2 m wide and 0.5 m deep is no wing: a gable roof as it was.
        let bay = [
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, -0.5],
            [6.0, -0.5],
            [6.0, 0.0],
            [10.0, 0.0],
            [10.0, 8.0],
            [0.0, 8.0],
        ];
        let (roof, outline, chosen) = roof_over(&bay, true);
        assert_eq!(roof, roof_over(&bay, false).0);
        assert!(!super::levelling_refused(
            &outline,
            Length::metres(2.5),
            &chosen
        ));
        // A cross whose arms are 4, 4, 4 and 6 m wide: its ridges would all meet at one point, which the generator does
        // not close; left at the pitch, said.
        let cross = [
            [-2.0, -10.0],
            [2.0, -10.0],
            [2.0, -2.0],
            [10.0, -2.0],
            [10.0, 2.0],
            [2.0, 2.0],
            [2.0, 10.0],
            [-2.0, 10.0],
            [-2.0, 3.0],
            [-10.0, 3.0],
            [-10.0, -3.0],
            [-2.0, -3.0],
        ];
        let (roof, outline, chosen) = roof_over(&cross, true);
        assert_eq!(crate::solid::generates(&roof), Ok(()));
        assert_eq!(roof, roof_over(&cross, false).0);
        assert!(super::levelling_refused(
            &outline,
            Length::metres(2.5),
            &chosen
        ));
        let (_, l, chosen) = roof_over(
            &l_of_two_widths()
                .points()
                .iter()
                .map(|p| [p.x, p.y])
                .collect::<Vec<_>>(),
            true,
        );
        assert!(!super::levelling_refused(&l, Length::metres(2.5), &chosen));
    }
}
