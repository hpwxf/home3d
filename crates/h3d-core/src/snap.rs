//! Snapping (journal/D-009): a point drawn or dragged put on a nearby target of the model, within a reach the
//! front end gives in metres. Points first (walls' ends and footprint corners, polygons' corners), the nearest within
//! reach; else lines (walls' axes and faces), the nearest, or where the direction stepped from the point dragged from
//! crosses one; else steps from that point: a direction by [`ANGLE_STEP`] from the plan's `x` axis, a length by
//! [`LENGTH_STEP`]. Steps of length come last: always within half a centimetre, taken first they would beat every
//! end and face. What a point snapped to says which point or line it was: a wall's end or a corner, an axis or a face.
//! A direction forced by the front end ([`Constraint`], [`Targets::snap_forced`]) comes before every target: the point
//! is put on its line first, then snapped along it. An opening is fitted to a stretch of its wall free of walls and of
//! the other openings, shrunk to it where it is narrower ([`fitted_to_free_span`]).

use glam::DVec2;

use crate::id::Id;
use crate::model::Level;
use crate::plan::joins::footprints;
use crate::units::{Angle, Length};

/// The step of a direction from the point dragged from, counter-clockwise from the plan's `x` axis.
pub const ANGLE_STEP: Angle = Angle::radians(std::f64::consts::PI / 12.0);

/// The step of a length from the point dragged from.
pub const LENGTH_STEP: Length = Length::metres(0.01);

/// Which point of an element a point snapped to, for the front end to say (journal/D-009, R16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointKind {
    /// A wall's end, on its axis.
    End,
    /// A corner of a wall's footprint (where its faces meet, or meet its neighbours'), or of a polygon: a room's, a
    /// slab opening's, a floor slab's.
    Corner,
    /// Where an opening's side goes along its wall: another opening's side, or the end of a free stretch.
    Side,
}

/// Which line of a wall a point snapped to, for the front end to say (journal/D-009, R16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Its axis, the line from its start to its end.
    Axis,
    /// One of its faces, as its joins cut them.
    Face,
}

/// What a point snapped to, for the front end to draw as a guide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// A point of the element: a wall's end, a footprint's or a polygon's corner, an opening's side.
    Point {
        /// The element.
        element: Id,
        /// Which point.
        kind: PointKind,
        /// Where that point is, in plan: under a forced direction ([`Targets::snap_forced`]) the point snapped is its
        /// foot on the line forced, not the point itself.
        at: DVec2,
    },
    /// A line of the element, from `start` to `end`: a wall's axis or one of its faces.
    Line {
        /// The element.
        element: Id,
        /// Which line.
        kind: LineKind,
        /// The line's start.
        start: DVec2,
        /// The line's end.
        end: DVec2,
    },
    /// A step of direction or length from `from`, the point dragged from.
    Step {
        /// The point dragged from.
        from: DVec2,
    },
    /// Nothing within reach: the point as it was.
    Free,
}

/// A point snapped: where it lands, and what it snapped to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapped {
    /// Where the point lands, in plan.
    pub point: DVec2,
    /// What it snapped to.
    pub target: Target,
}

/// The points and lines of a level a point may snap to.
#[derive(Debug, Clone, Default)]
pub struct Targets {
    points: Vec<PointTarget>,
    lines: Vec<LineTarget>,
    /// The storey below's (journal/D-009, R13): ranked after the level's own of their kind, so that a wall
    /// drawn upstairs joins its own storey's walls before it lines up on those below.
    under_points: Vec<PointTarget>,
    /// The storey below's lines, ranked after the level's own.
    under_lines: Vec<LineTarget>,
}

/// A point to snap to.
#[derive(Debug, Clone, Copy)]
struct PointTarget {
    /// Its element.
    element: Id,
    /// Which point of it.
    kind: PointKind,
    /// Where it is, in plan.
    at: DVec2,
}

impl PointTarget {
    /// It, as what a point snapped to.
    fn target(self) -> Target {
        Target::Point {
            element: self.element,
            kind: self.kind,
            at: self.at,
        }
    }
}

/// A line to snap to, a segment.
#[derive(Debug, Clone, Copy)]
struct LineTarget {
    /// Its element.
    element: Id,
    /// Which line of it.
    kind: LineKind,
    /// Its start, in plan.
    start: DVec2,
    /// Its end, in plan.
    end: DVec2,
}

impl LineTarget {
    /// It, as what a point snapped to.
    fn target(self) -> Target {
        Target::Line {
            element: self.element,
            kind: self.kind,
            start: self.start,
            end: self.end,
        }
    }
}

/// Of `targets`, the one `measure` puts nearest, with where the point lands on it; `measure` gives the distance and
/// that place, or `None` for a target out of reach.
fn nearest<T: Copy>(
    targets: &[T],
    measure: impl Fn(T) -> Option<(f64, DVec2)>,
) -> Option<(T, DVec2)> {
    targets
        .iter()
        .filter_map(|&target| measure(target).map(|(distance, at)| (distance, target, at)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, target, at)| (target, at))
}

/// A direction forced on a point drawn from another (journal/D-009, R16), whatever target lies nearer:
/// the point goes on a line through the point drawn from, either way along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Constraint {
    /// Along `to` or square to it, whichever of the two lines lies nearer the point: a right angle with the wall
    /// drawn before (`to` its direction), or with the plan's axes (`to` zero).
    Square {
        /// The direction squared to, counter-clockwise from the plan's `x` axis.
        to: Angle,
    },
    /// Along `angle` (an angle typed, say).
    Along {
        /// The direction, counter-clockwise from the plan's `x` axis.
        angle: Angle,
    },
}

impl Constraint {
    /// The direction, as a unit vector, of the line it allows through a point drawn from that lies nearer `offset`
    /// from it.
    fn direction(self, offset: DVec2) -> DVec2 {
        match self {
            Self::Square { to } => {
                let along = DVec2::from_angle(to.in_radians());
                let across = along.perp();
                if along.perp_dot(offset).abs() <= across.perp_dot(offset).abs() {
                    along
                } else {
                    across
                }
            }
            Self::Along { angle } => DVec2::from_angle(angle.in_radians()),
        }
    }
}

impl Targets {
    /// The targets of `level`: its walls' ends, axes, faces and footprint corners, its rooms' and slab openings'
    /// corners, and `polygons` given beside (a storey's floor slab, by its storey's identifier); the elements `except`
    /// left out: the one dragged, whose own points would hold it where it is, and those that move with it
    /// ([`crate::edit::carried`]), whose old places are no longer theirs.
    #[must_use]
    pub fn of(level: &Level, polygons: &[(Id, &[DVec2])], except: &[Id]) -> Self {
        let mut targets = Self::default();
        walls(level, except, &mut targets.points, &mut targets.lines);
        let keep = |id: Id| !except.contains(&id);
        let outlines = level
            .rooms
            .iter()
            .map(|room| (room.id, room.outline.points()))
            .chain(
                level
                    .slab_openings
                    .iter()
                    .map(|hole| (hole.id, hole.outline.points())),
            )
            .chain(polygons.iter().copied());
        for (id, points) in outlines.filter(|(id, _)| keep(*id)) {
            targets.points.extend(points.iter().map(|&at| PointTarget {
                element: id,
                kind: PointKind::Corner,
                at,
            }));
        }
        targets
    }

    /// These targets and the walls of `level`, the storey below the one shown (journal/D-009, R13): their
    /// ends, footprint corners, axes and faces, those `except` left out. A point below ranks after the level's own
    /// points, a line below after its own lines: points first still.
    #[must_use]
    pub fn and_walls_of(mut self, level: &Level, except: &[Id]) -> Self {
        walls(level, except, &mut self.under_points, &mut self.under_lines);
        self
    }

    /// `point` snapped within `reach` metres (a target farther than that is not taken); `from`, the point it is
    /// dragged or drawn from, gives the steps.
    #[must_use]
    pub fn snap(&self, point: DVec2, reach: f64, from: Option<DVec2>) -> Snapped {
        let nearest_point = |points: &[PointTarget]| {
            nearest(points, |target| {
                let distance = target.at.distance(point);
                (distance <= reach).then_some((distance, target.at))
            })
        };
        if let Some((target, at)) =
            nearest_point(&self.points).or_else(|| nearest_point(&self.under_points))
        {
            return Snapped {
                point: at,
                target: target.target(),
            };
        }
        let stepped = from.map(|from| (from, step(from, point)));
        let nearest_line = |lines: &[LineTarget]| {
            nearest(lines, |line| {
                let on = closest_on_segment(point, line.start, line.end);
                let distance = on.distance(point);
                (distance <= reach).then_some((distance, on))
            })
        };
        if let Some((line, on)) =
            nearest_line(&self.lines).or_else(|| nearest_line(&self.under_lines))
        {
            // On the line, where the stepped direction crosses it if that is within reach too.
            let crossing = stepped.and_then(|(from, stepped)| {
                let crossing = crossing(from, stepped - from, line.start, line.end)?;
                (crossing.distance(point) <= reach).then_some(crossing)
            });
            return Snapped {
                point: crossing.unwrap_or(on),
                target: line.target(),
            };
        }
        match stepped {
            Some((from, stepped)) if stepped.distance(point) <= reach => Snapped {
                point: stepped,
                target: Target::Step { from },
            },
            _ => Snapped {
                point,
                target: Target::Free,
            },
        }
    }

    /// `point`, drawn from `from`, put on the line `constraint` allows through `from` that lies nearer it, whatever
    /// target lies nearer off that line (journal/D-009, R16); then snapped along that line within
    /// `reach` metres of where it lands: the level's own targets first, the foot of a point (a wall's end or a
    /// corner), else where it crosses a line (an axis or a face); then the storey below's, in the same order; else
    /// to the centimetre from `from`. The point returned always lies on that line.
    #[must_use]
    pub fn snap_forced(
        &self,
        point: DVec2,
        reach: f64,
        from: DVec2,
        constraint: Constraint,
    ) -> Snapped {
        let offset = point - from;
        let direction = constraint.direction(offset);
        let on = from + direction * offset.dot(direction);
        let foot = |at: DVec2| from + direction * (at - from).dot(direction);
        let nearest_point = |points: &[PointTarget]| {
            nearest(points, |target| {
                let distance = target.at.distance(on);
                (distance <= reach).then(|| (distance, foot(target.at)))
            })
        };
        let nearest_line = |lines: &[LineTarget]| {
            nearest(lines, |line| {
                let at = line_crossing(from, direction, line.start, line.end)?;
                let distance = at.distance(on);
                (distance <= reach).then_some((distance, at))
            })
        };
        // A point's foot and a line's crossing both give only the length: the level's own before the storey
        // below's, whatever their class, so that a wall drawn upstairs ends on its own storey's walls.
        let point_on = |points: &[PointTarget]| {
            nearest_point(points).map(|(target, at)| (target.target(), at))
        };
        let line_on =
            |lines: &[LineTarget]| nearest_line(lines).map(|(line, at)| (line.target(), at));
        let found = point_on(&self.points)
            .or_else(|| line_on(&self.lines))
            .or_else(|| point_on(&self.under_points))
            .or_else(|| line_on(&self.under_lines));
        if let Some((target, at)) = found {
            return Snapped { point: at, target };
        }
        let along = offset.dot(direction);
        let length = (along / LENGTH_STEP.in_metres()).round() * LENGTH_STEP.in_metres();
        Snapped {
            point: from + direction * length,
            target: Target::Step { from },
        }
    }
}

/// The walls of `level` as targets, into `points` and `lines`: their ends and footprint corners, their axes and
/// faces; those `except` left out.
fn walls(level: &Level, except: &[Id], points: &mut Vec<PointTarget>, lines: &mut Vec<LineTarget>) {
    let keep = |id: Id| !except.contains(&id);
    for wall in level.walls.iter().filter(|wall| keep(wall.id)) {
        points.extend([wall.start, wall.end].map(|at| PointTarget {
            element: wall.id,
            kind: PointKind::End,
            at,
        }));
        lines.push(LineTarget {
            element: wall.id,
            kind: LineKind::Axis,
            start: wall.start,
            end: wall.end,
        });
    }
    for footprint in footprints(&level.walls).iter().filter(|f| keep(f.wall)) {
        let (element, start, end) = (footprint.wall, footprint.start, footprint.end);
        points.extend(
            [start.left, start.right, end.left, end.right].map(|at| PointTarget {
                element,
                kind: PointKind::Corner,
                at,
            }),
        );
        lines.extend(
            [(start.left, end.left), (start.right, end.right)].map(|(start, end)| LineTarget {
                element,
                kind: LineKind::Face,
                start,
                end,
            }),
        );
    }
}

/// `point` put on the nearest direction by [`ANGLE_STEP`] from `from`, at the nearest length by [`LENGTH_STEP`].
fn step(from: DVec2, point: DVec2) -> DVec2 {
    let offset = point - from;
    let length = offset.length();
    if length == 0.0 {
        return from;
    }
    let angle =
        (offset.y.atan2(offset.x) / ANGLE_STEP.in_radians()).round() * ANGLE_STEP.in_radians();
    let length = (length / LENGTH_STEP.in_metres()).round() * LENGTH_STEP.in_metres();
    from + DVec2::from_angle(angle) * length
}

/// The point of the segment `start`–`end` nearest `point`.
fn closest_on_segment(point: DVec2, start: DVec2, end: DVec2) -> DVec2 {
    let along = end - start;
    let length = along.length_squared();
    if length == 0.0 {
        return start;
    }
    start + along * ((point - start).dot(along) / length).clamp(0.0, 1.0)
}

/// Where the ray from `origin` along `direction` crosses the segment `start`–`end`, if it does.
fn crossing(origin: DVec2, direction: DVec2, start: DVec2, end: DVec2) -> Option<DVec2> {
    let along = end - start;
    let cross = direction.perp_dot(along);
    if cross.abs() < 1e-12 {
        return None;
    }
    let t = (start - origin).perp_dot(along) / cross;
    let u = (start - origin).perp_dot(direction) / cross;
    (t >= 0.0 && (0.0..=1.0).contains(&u)).then(|| origin + direction * t)
}

/// Where the line through `origin` along `direction`, either way, crosses the segment `start`–`end`, if it does; a
/// segment along that line crosses it nowhere.
fn line_crossing(origin: DVec2, direction: DVec2, start: DVec2, end: DVec2) -> Option<DVec2> {
    let along = end - start;
    let cross = direction.perp_dot(along);
    if cross.abs() < 1e-12 {
        return None;
    }
    let t = (start - origin).perp_dot(along) / cross;
    let u = (start - origin).perp_dot(direction) / cross;
    (0.0..=1.0).contains(&u).then(|| origin + direction * t)
}

/// The stretches of the wall `wall` of `level` where an opening goes through its whole thickness without cutting
/// into another wall, in order: between the faces of the walls joined at its ends, and on either side of those
/// standing on it (a T). Lengths along its axis from its start; empty without such a wall.
#[must_use]
pub fn free_spans(level: &Level, wall: Id) -> Vec<(Length, Length)> {
    let Some(this) = level.wall(wall) else {
        return Vec::new();
    };
    let (direction, length) = (this.direction(), this.length().in_metres());
    let along = |point: DVec2| (point - this.start).dot(direction);
    let footprints = footprints(&level.walls);
    let (mut first, mut last) = (0.0_f64, length);
    if let Some(own) = footprints.iter().find(|footprint| footprint.wall == wall) {
        first = along(own.start.left).max(along(own.start.right)).max(0.0);
        last = along(own.end.left).min(along(own.end.right)).min(length);
    }
    // The other walls' footprints where they touch this one's body, as stretches along its axis.
    let band = this.thickness.in_metres() / 2.0 + crate::plan::joins::NODE_TOLERANCE;
    let mut taken: Vec<(f64, f64)> = footprints
        .iter()
        .filter(|footprint| footprint.wall != wall)
        .filter_map(|footprint| {
            let near: Vec<f64> = footprint
                .outline()
                .points()
                .iter()
                .filter(|point| (**point - this.start).perp_dot(direction).abs() <= band)
                .map(|point| along(*point))
                .collect();
            let low = near.iter().copied().fold(f64::INFINITY, f64::min);
            let high = near.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            (high > low && high > first && low < last).then_some((low, high))
        })
        .collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut spans = Vec::new();
    let mut from = first;
    for (low, high) in taken {
        if low > from {
            spans.push((from, low.min(last)));
        }
        from = from.max(high);
    }
    if last > from {
        spans.push((from, last));
    }
    spans
        .into_iter()
        .filter(|(low, high)| high > low)
        .map(|(low, high)| (Length::metres(low), Length::metres(high)))
        .collect()
}

/// Where an opening `width` wide starts on the wall `wall` of `level`, nearest to `wanted`, within one of its free
/// stretches ([`free_spans`]); `None` where none is wide enough.
#[must_use]
pub fn within_free_span(level: &Level, wall: Id, width: Length, wanted: Length) -> Option<Length> {
    fit(&free_spans(level, wall), width, wanted)
}

/// The start nearest `wanted` at which `width` lies within one of `spans`.
fn fit(spans: &[(Length, Length)], width: Length, wanted: Length) -> Option<Length> {
    spans
        .iter()
        .filter(|(first, last)| *last - *first >= width - Length::metres(1e-9))
        .map(|(first, last)| wanted.max(*first).min((*last - width).max(*first)))
        .min_by(|a, b| {
            (*a - wanted)
                .abs()
                .in_metres()
                .total_cmp(&(*b - wanted).abs().in_metres())
        })
}

/// The stretches of the wall `wall` of `level` free of other walls ([`free_spans`]) and of its openings, those
/// `except` left out (the one being moved, say), whatever their heights: where a new opening may go, none narrower
/// than a millimetre. In order, lengths along its axis from its start; empty without such a wall.
#[must_use]
pub fn spans_free_of_openings(level: &Level, wall: Id, except: &[Id]) -> Vec<(Length, Length)> {
    let mut taken: Vec<(Length, Length)> = level
        .openings
        .iter()
        .filter(|opening| opening.wall == wall && !except.contains(&opening.id))
        .filter_map(crate::model::Opening::extent)
        .map(|extent| (extent.start, extent.start + extent.width))
        .collect();
    taken.sort_by(|a, b| a.0.in_metres().total_cmp(&b.0.in_metres()));
    let mut spans = Vec::new();
    for (first, last) in free_spans(level, wall) {
        let mut from = first;
        for &(low, high) in &taken {
            if low > from {
                spans.push((from, low.min(last)));
            }
            from = from.max(high);
        }
        if last > from {
            spans.push((from, last));
        }
    }
    spans.retain(|(first, last)| *last - *first >= NARROWEST_STRETCH);
    spans
}

/// A stretch narrower than this between openings is none: what sums of lengths leave between an opening and a
/// stretch's end it was put against.
const NARROWEST_STRETCH: Length = Length::metres(0.001);

/// An opening's place along its wall, fitted to a free stretch ([`fitted_to_free_span`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fitted {
    /// Its first side, along the wall from the wall's start.
    pub start: Length,
    /// Its width, no wider than asked.
    pub width: Length,
}

/// Where an opening `width` wide, its middle wanted at `middle` along the wall `wall` of `level`, goes (journal/D-009,
/// R16): in the stretch free of walls and of the wall's other openings ([`spans_free_of_openings`],
/// those `except` left out) that holds `middle`, else the nearest one, of those at least `narrowest` wide; shrunk to
/// that stretch's width where it is narrower, and as near `middle` as it allows. `None` where no stretch is
/// `narrowest` wide.
#[must_use]
pub fn fitted_to_free_span(
    level: &Level,
    wall: Id,
    width: Length,
    middle: Length,
    narrowest: Length,
    except: &[Id],
) -> Option<Fitted> {
    let away = |(first, last): (Length, Length)| {
        (first - middle)
            .max(middle - last)
            .max(Length::ZERO)
            .in_metres()
    };
    let (first, last) = spans_free_of_openings(level, wall, except)
        .into_iter()
        .filter(|(first, last)| *last - *first >= narrowest - Length::metres(1e-9))
        .min_by(|a, b| away(*a).total_cmp(&away(*b)))?;
    let width = width.min(last - first);
    let start = (middle - width / 2.0).max(first).min(last - width);
    Some(Fitted { start, width })
}

/// An opening slid along its wall: where its first side goes, and what it snapped to, for the front end to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    /// Its first side, along the wall from the wall's start.
    pub start: Length,
    /// Its side that snapped, in plan, and to what: another opening, or the wall itself at the end of a free
    /// stretch; [`Target::Free`] at its first side when nothing was within reach.
    pub snapped: Snapped,
}

/// Where the opening `id` of `level` starts when dragged to start at `wanted`: a side brought onto a neighbour's
/// within `reach` (metres), the first side onto the end of a free stretch ([`free_spans`]) or another opening's
/// last side, the last side onto a free stretch's end or another opening's first side; then kept within the free
/// stretch nearest, else within the wall's ends. `None` if `level` has no such opening on a wall of its own.
#[must_use]
pub fn along_wall(level: &Level, id: Id, wanted: Length, reach: f64) -> Option<Slide> {
    let opening = level.openings.iter().find(|opening| opening.id == id)?;
    let wall = level.wall(opening.wall)?;
    let width = opening.extent()?.width;
    let spans = free_spans(level, wall.id);
    // Each target as where the opening would start, with the side that meets it and what it meets.
    let mut targets: Vec<(Length, Length, Id)> = Vec::new();
    for (first, last) in &spans {
        targets.extend([(*first, *first, wall.id), (*last - width, *last, wall.id)]);
    }
    for other in level
        .openings
        .iter()
        .filter(|other| other.wall == opening.wall && other.id != id)
    {
        if let Some(theirs) = other.extent() {
            let (first, last) = (theirs.start, theirs.start + theirs.width);
            targets.extend([(last, last, other.id), (first - width, first, other.id)]);
        }
    }
    let point = |along: Length| wall.start + wall.direction() * along.in_metres();
    let (start, snapped) = targets
        .into_iter()
        .filter(|(start, ..)| (*start - wanted).abs().in_metres() <= reach)
        .min_by(|a, b| {
            (a.0 - wanted)
                .abs()
                .in_metres()
                .total_cmp(&(b.0 - wanted).abs().in_metres())
        })
        .map_or(
            (
                wanted,
                Snapped {
                    point: point(wanted),
                    target: Target::Free,
                },
            ),
            |(start, side, element)| {
                (
                    start,
                    Snapped {
                        point: point(side),
                        target: Target::Point {
                            element,
                            kind: PointKind::Side,
                            at: point(side),
                        },
                    },
                )
            },
        );
    let start = fit(&spans, width, start)
        .unwrap_or_else(|| start.min(wall.length() - width).max(Length::ZERO));
    Some(Slide { start, snapped })
}

/// How far to slide a box (an object's footprint: its middle `centre`, its half sizes `half` along its own axes, turned
/// by `rotation`) so that a side of it within `reach` of a wall's face, parallel within a degree and facing it, stands
/// on that face: along each of the box's axes, the nearest such face; nothing along an axis without one. The walls
/// `except` (hidden, say) have no faces.
#[must_use]
pub fn against_walls(
    level: &Level,
    centre: DVec2,
    half: DVec2,
    rotation: Angle,
    reach: f64,
    except: &[Id],
) -> DVec2 {
    let across = 1f64.to_radians().sin();
    let along = DVec2::from_angle(rotation.in_radians());
    let axes = [(along, half.x), (along.perp(), half.y)];
    let mut shift = DVec2::ZERO;
    for &(axis, extent) in &axes {
        // On each side of the box along `axis`, the face within reach it would meet first: of walls in line but of
        // two thicknesses, the one standing out, so that the box goes into neither.
        let mut tightest = [None::<f64>; 2];
        for wall in level.walls.iter().filter(|wall| !except.contains(&wall.id)) {
            let direction = wall.direction();
            // A face facing a side of the box along `axis` runs across it.
            if direction.dot(axis).abs() > across {
                continue;
            }
            let length = wall.length().in_metres();
            // The box's reach along the wall, from its middle: overlapping the wall, or no face of it is near.
            let middle = (centre - wall.start).dot(direction);
            let spread: f64 = axes
                .iter()
                .map(|&(other, half)| (other.dot(direction) * half).abs())
                .sum();
            if middle + spread <= 0.0 || middle - spread >= length {
                continue;
            }
            for (slot, side) in [(0, 1.0), (1, -1.0)] {
                let outward = axis * side;
                // The face looking back at the box's side.
                let normal = direction.perp();
                let face_normal = if normal.dot(outward) < 0.0 {
                    normal
                } else {
                    -normal
                };
                let face = wall.start + face_normal * (wall.thickness.in_metres() / 2.0);
                let gap = (face - centre).dot(outward) - extent;
                if gap.abs() <= reach {
                    tightest[slot] = Some(tightest[slot].map_or(gap, |other: f64| other.min(gap)));
                }
            }
        }
        // Of both sides, the nearer.
        let nearest = [(tightest[0], 1.0), (tightest[1], -1.0)]
            .into_iter()
            .filter_map(|(gap, side)| gap.map(|gap| (gap, side)))
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
            .map(|(gap, side)| gap * side);
        if let Some(by) = nearest {
            shift += axis * by;
        }
    }
    shift
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use proptest::prelude::*;

    use super::{Constraint, LineKind, PointKind, Target, Targets, against_walls};
    use crate::sample;

    /// The targets of the sample's ground floor: four outer walls from (0, 0) to (9, 7), 0.25 m thick, and a
    /// partition at x = 5.7, 0.1 m thick.
    fn ground() -> Targets {
        Targets::of(&sample::house().storeys[0].level, &[], &[])
    }

    #[test]
    fn a_wall_is_free_between_its_neighbours_faces_and_around_a_t() {
        use crate::units::Length;
        let house = sample::house();
        let level = &house.storeys[0].level;
        let spans = |index: usize| -> Vec<(f64, f64)> {
            super::free_spans(level, level.walls[index].id)
                .into_iter()
                .map(|(first, last)| (first.in_metres(), last.in_metres()))
                .collect()
        };
        let near = |a: &[(f64, f64)], b: &[(f64, f64)]| {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| (x.0 - y.0).abs() < 1e-9 && (x.1 - y.1).abs() < 1e-9)
        };
        // The south wall, 0.25 m thick, from its corners' inner faces, the partition (0.1 m) standing on it at 5.7.
        assert!(
            near(&spans(0), &[(0.125, 5.65), (5.75, 8.875)]),
            "{:?}",
            spans(0)
        );
        // The east wall: nothing stands on it.
        assert!(near(&spans(1), &[(0.125, 6.875)]), "{:?}", spans(1));
        let width = Length::metres(1.2);
        let at = |wanted| {
            super::within_free_span(level, level.walls[0].id, width, Length::metres(wanted))
                .map(Length::in_metres)
        };
        assert_eq!(at(5.0), Some(5.65 - 1.2), "off the partition");
        assert_eq!(at(5.4), Some(5.75), "nearer past it");
        assert_eq!(at(-1.0), Some(0.125));
        let too_wide =
            super::within_free_span(level, level.walls[1].id, Length::metres(7.0), Length::ZERO);
        assert_eq!(too_wide, None);
    }

    #[test]
    fn an_opening_dragged_snaps_to_its_neighbours_and_stays_within_its_wall() {
        use super::Target;
        use crate::model::{FillingKind, Opening};
        use crate::units::Length;
        let mut house = sample::house();
        let level = &mut house.storeys[0].level;
        let wall = level.walls[0].clone();
        let ids = [crate::id::Id::from_u128(1), crate::id::Id::from_u128(2)];
        level.openings.retain(|opening| opening.wall != wall.id);
        level.openings.push(Opening::new(
            ids[0],
            &wall,
            FillingKind::Window,
            Length::metres(2.0),
        ));
        level.openings.push(Opening::new(
            ids[1],
            &wall,
            FillingKind::Door,
            Length::metres(5.0),
        ));
        let slide = |wanted| super::along_wall(level, ids[1], Length::metres(wanted), 0.1).unwrap();
        let at = |wanted| slide(wanted).start.in_metres();
        // The window from 1.4 to 2.6: the door's first side onto its last; its last onto the window's first.
        assert!((at(2.65) - 2.6).abs() < 1e-12);
        assert_eq!(
            slide(2.65).snapped.target,
            Target::Point {
                element: ids[0],
                kind: super::PointKind::Side,
                at: slide(2.65).snapped.point
            }
        );
        assert!(slide(2.65).snapped.point.distance(DVec2::new(2.6, 0.0)) < 1e-12);
        assert!((at(0.55) - 0.5).abs() < 1e-12);
        // The corner's inner face, the partition's faces; past the wall's end, within its last free stretch.
        assert!((at(0.05) - 0.125).abs() < 1e-12);
        assert!((at(-3.0) - 0.125).abs() < 1e-12);
        assert!((at(4.8) - 4.75).abs() < 1e-12);
        assert!(matches!(
            slide(4.8).snapped.target,
            Target::Point {
                element,
                kind: super::PointKind::Side,
                at,
            } if element == wall.id && at.distance(DVec2::new(5.65, 0.0)) < 1e-12
        ));
        assert!((at(9.0) - (8.875 - 0.9)).abs() < 1e-12);
        // Out of reach: where it was dragged.
        assert!((at(4.0) - 4.0).abs() < 1e-12);
        assert_eq!(slide(4.0).snapped.target, Target::Free);
    }

    #[test]
    fn a_point_snaps_to_the_walls_of_the_storey_below_too() {
        // Below, a 40 cm wall along y = 3 from x = 1 to x = 8, a free end at (8, 3); the level shown has none there.
        let mut below = crate::model::Level::default();
        let mut wall = sample::house().storeys[0].level.walls[0].clone();
        (wall.id, wall.start, wall.end) = (
            crate::id::Id::from_u128(900),
            DVec2::new(1.0, 3.0),
            DVec2::new(8.0, 3.0),
        );
        wall.thickness = crate::units::Length::metres(0.4);
        below.walls.push(wall);
        let targets = ground().and_walls_of(&below, &[]);
        let end = targets.snap(DVec2::new(8.02, 3.01), 0.05, None);
        assert_eq!(end.point, DVec2::new(8.0, 3.0));
        assert_eq!(
            end.target,
            Target::Point {
                element: crate::id::Id::from_u128(900),
                kind: super::PointKind::End,
                at: DVec2::new(8.0, 3.0)
            }
        );
        // Its north face, y = 3.2.
        let face = targets.snap(DVec2::new(4.0, 3.23), 0.05, None);
        assert!(
            (face.point - DVec2::new(4.0, 3.2)).length() < 1e-12,
            "{face:?}"
        );
        // The level's own end wins over a nearer one below: upstairs, ends sit a centimetre or two off those below,
        // and a wall drawn there must join its own storey's.
        let mut own = sample::house().storeys[0].level.clone();
        own.walls.truncate(1);
        own.walls[0].end = DVec2::new(8.03, 3.0);
        own.walls[0].start = DVec2::new(8.03, 0.0);
        let ranked = Targets::of(&own, &[], &[]).and_walls_of(&below, &[]);
        let end = ranked.snap(DVec2::new(8.01, 3.0), 0.05, None);
        assert_eq!(end.point, DVec2::new(8.03, 3.0));
        // A point below wins over a line of the level's own.
        // (The south-east corner of the footprint below, at (8, 2.8); the level's own wall's west face, x = 7.905.)
        let corner = ranked.snap(DVec2::new(7.92, 2.82), 0.1, None);
        assert!(
            (corner.point - DVec2::new(8.0, 2.8)).length() < 1e-12,
            "{corner:?}"
        );
        // Left out, as a dragged element is.
        let none = ground().and_walls_of(&below, &[crate::id::Id::from_u128(900)]);
        assert_eq!(
            none.snap(DVec2::new(8.02, 3.01), 0.05, None).target,
            Target::Free
        );
    }

    #[test]
    fn an_end_snaps_to_a_nearby_end() {
        let snapped = ground().snap(DVec2::new(9.03, 0.02), 0.1, None);
        assert_eq!(snapped.point, DVec2::new(9.0, 0.0));
        assert!(matches!(snapped.target, Target::Point { .. }));
        // Beyond the reach, nothing.
        let free = ground().snap(DVec2::new(4.0, 3.0), 0.1, None);
        assert_eq!(
            (free.point, free.target),
            (DVec2::new(4.0, 3.0), Target::Free)
        );
    }

    #[test]
    fn a_point_snaps_onto_a_wall_s_axis_or_face() {
        // The south wall's axis is y = 0, its inner face y = 0.125.
        let axis = ground().snap(DVec2::new(3.0, 0.03), 0.06, None);
        assert_eq!(axis.point, DVec2::new(3.0, 0.0));
        let face = ground().snap(DVec2::new(3.0, 0.1), 0.06, None);
        assert!(
            (face.point - DVec2::new(3.0, 0.125)).length() < 1e-12,
            "{face:?}"
        );
        assert!(matches!(face.target, Target::Line { .. }));
    }

    #[test]
    fn a_direction_snaps_to_fifteen_degrees() {
        let from = DVec2::new(1.0, 1.0);
        let point = from + DVec2::from_angle(31f64.to_radians()) * 2.003;
        let snapped = Targets::default().snap(point, 0.1, Some(from));
        let expected = from + DVec2::from_angle(30f64.to_radians()) * 2.0;
        assert!((snapped.point - expected).length() < 1e-9, "{snapped:?}");
        assert_eq!(snapped.target, Target::Step { from });
        // A line found, the stepped direction's crossing with it: a wall drawn square to the south wall, ending on
        // its axis.
        let from = DVec2::new(3.0, 3.0);
        let snapped = ground().snap(DVec2::new(3.04, 0.02), 0.06, Some(from));
        assert!(
            (snapped.point - DVec2::new(3.0, 0.0)).length() < 1e-9,
            "{snapped:?}"
        );
    }

    #[test]
    fn the_nearest_candidate_wins() {
        // Two ends within reach: the nearer. The partition's start (5.7, 0) against the south wall's axis, nearer.
        let near_end = ground().snap(DVec2::new(5.74, 0.01), 0.1, None);
        assert_eq!(near_end.point, DVec2::new(5.7, 0.0));
        let corners = Targets::of(&sample::house().storeys[0].level, &[], &[]);
        let snapped = corners.snap(DVec2::new(0.05, 0.04), 0.2, None);
        assert_eq!(snapped.point, DVec2::new(0.0, 0.0), "{snapped:?}");
        // A point beats a line nearer than it.
        let snapped = ground().snap(DVec2::new(5.62, 0.005), 0.1, None);
        assert_eq!(snapped.point, DVec2::new(5.7, 0.0));
    }

    #[test]
    fn the_element_dragged_is_no_target() {
        let level = &sample::house().storeys[0].level;
        let partition = level.walls[4].id;
        let near = DVec2::new(5.71, 3.0);
        let snapped = Targets::of(level, &[], &[]).snap(near, 0.03, None);
        assert!(matches!(snapped.target, Target::Line { element, .. } if element == partition));
        let snapped = Targets::of(level, &[], &[partition]).snap(near, 0.03, None);
        assert_eq!(snapped.target, Target::Free);
    }

    #[test]
    fn the_walls_carried_are_no_targets() {
        // The south wall's end dragged: the east wall's start moves with it, so its old place holds nothing.
        let level = &sample::house().storeys[0].level;
        let (south, east) = (level.walls[0].id, level.walls[1].id);
        let carried = crate::edit::carried(level, south, Some(crate::edit::AxisEnd::End));
        assert!(
            carried.contains(&south) && carried.contains(&east),
            "{carried:?}"
        );
        assert!(
            !carried.contains(&level.walls[3].id),
            "the west wall is joined at the other end"
        );
        let snapped = Targets::of(level, &[], &carried).snap(DVec2::new(9.05, 0.0), 0.1, None);
        assert_ne!(snapped.point, DVec2::new(9.0, 0.0), "{snapped:?}");
        // Moved whole, both ends carry, and what stands on it: the partition.
        let whole = crate::edit::carried(level, south, None);
        assert!(
            whole.contains(&level.walls[3].id) && whole.contains(&level.walls[4].id),
            "{whole:?}"
        );
    }

    #[test]
    fn a_target_names_a_face_an_axis_or_a_corner() {
        let kind = |snapped: super::Snapped| match snapped.target {
            Target::Point { kind, .. } => format!("{kind:?}"),
            Target::Line { kind, .. } => format!("{kind:?}"),
            other => format!("{other:?}"),
        };
        // The south wall: its axis y = 0, its inner face y = 0.125; the south-west corner's inner corner (0.125,
        // 0.125); the south-east end (9, 0).
        assert_eq!(
            kind(ground().snap(DVec2::new(3.0, 0.03), 0.06, None)),
            "Axis"
        );
        assert_eq!(
            kind(ground().snap(DVec2::new(3.0, 0.1), 0.06, None)),
            "Face"
        );
        assert_eq!(
            kind(ground().snap(DVec2::new(3.0, -0.1), 0.06, None)),
            "Face"
        );
        let corner = ground().snap(DVec2::new(0.13, 0.12), 0.03, None);
        assert!(
            (corner.point - DVec2::splat(0.125)).length() < 1e-12,
            "{corner:?}"
        );
        assert_eq!(kind(corner), "Corner");
        assert_eq!(
            kind(ground().snap(DVec2::new(9.03, 0.02), 0.1, None)),
            "End"
        );
        // A polygon's corner: a floor slab's, given beside.
        let floor = [
            DVec2::new(20.0, 20.0),
            DVec2::new(21.0, 20.0),
            DVec2::new(21.0, 21.0),
        ];
        let polygons = [(crate::id::Id::from_u128(7), &floor[..])];
        let targets = Targets::of(&sample::house().storeys[0].level, &polygons, &[]);
        assert_eq!(
            kind(targets.snap(DVec2::new(20.02, 20.01), 0.05, None)),
            "Corner"
        );
        // The storey below's too: the outer face of its south wall, as the level's own.
        let below = sample::house().storeys[0].level.clone();
        let upstairs = Targets::default().and_walls_of(&below, &[]);
        let face = upstairs.snap(DVec2::new(3.0, -0.14), 0.03, None);
        assert_eq!(kind(face), "Face");
        assert!(matches!(
            face.target,
            Target::Line {
                kind: LineKind::Face,
                ..
            }
        ));
        let end = upstairs.snap(DVec2::new(0.01, 0.0), 0.03, None);
        assert!(
            matches!(
                end.target,
                Target::Point {
                    kind: PointKind::End,
                    ..
                }
            ),
            "{end:?}"
        );
    }

    #[test]
    fn a_forced_right_angle_beats_a_nearer_point() {
        use crate::units::Angle;
        // Below, a wall running north from (5.04, 3.03): its end 3 cm off the line y = 3, as an imported storey's
        // walls lie a few centimetres off those drawn above.
        let mut below = crate::model::Level::default();
        let mut wall = sample::house().storeys[0].level.walls[0].clone();
        (wall.id, wall.start, wall.end) = (
            crate::id::Id::from_u128(900),
            DVec2::new(5.04, 3.03),
            DVec2::new(5.04, 6.0),
        );
        wall.thickness = crate::units::Length::metres(0.2);
        below.walls.push(wall);
        let targets = Targets::default().and_walls_of(&below, &[]);
        let (from, point) = (DVec2::new(1.0, 3.0), DVec2::new(5.03, 3.05));
        // Unforced, the end below: the wall drawn from `from` askew.
        let loose = targets.snap(point, 0.1, Some(from));
        assert_eq!(loose.point, DVec2::new(5.04, 3.03));
        // Squared to the plan's axes: along y = 3, at the foot of that end.
        let square = targets.snap_forced(point, 0.1, from, Constraint::Square { to: Angle::ZERO });
        assert!(
            (square.point - DVec2::new(5.04, 3.0)).length() < 1e-12,
            "{square:?}"
        );
        // The target says where the end itself is, 3 cm off the wall drawn, for the front end to show it.
        assert_eq!(
            square.target,
            Target::Point {
                element: crate::id::Id::from_u128(900),
                kind: PointKind::End,
                at: DVec2::new(5.04, 3.03)
            }
        );
        // Upstairs, a wall of the level's own along x = 5 across that line: its axis beats a corner below nearer
        // than its face, both fixing only the length.
        let mut own = crate::model::Level::default();
        let mut across = below.walls[0].clone();
        (across.id, across.start, across.end) = (
            crate::id::Id::from_u128(901),
            DVec2::new(5.0, 1.0),
            DVec2::new(5.0, 6.0),
        );
        own.walls.push(across);
        let mut corner_below = crate::model::Level::default();
        let mut wall = below.walls[0].clone();
        (wall.id, wall.start, wall.end) = (
            crate::id::Id::from_u128(902),
            DVec2::new(5.16, 3.02),
            DVec2::new(5.16, 6.0),
        );
        corner_below.walls.push(wall);
        let upstairs = Targets::of(&own, &[], &[]).and_walls_of(&corner_below, &[]);
        let joined = upstairs.snap_forced(
            DVec2::new(5.0, 3.0),
            0.1,
            from,
            Constraint::Square { to: Angle::ZERO },
        );
        assert!(
            (joined.point - DVec2::new(5.0, 3.0)).length() < 1e-12,
            "{joined:?}"
        );
        assert!(
            matches!(joined.target, Target::Line { element, kind: LineKind::Axis, .. } if element == crate::id::Id::from_u128(901)),
            "{joined:?}"
        );
        // Square to a wall drawn before at 30°: across it, at 120°, whatever lies near.
        let to = Angle::degrees(30.0);
        let across = DVec2::from_angle(120f64.to_radians());
        let aimed = from + across * 2.004 + DVec2::from_angle(30f64.to_radians()) * 0.04;
        let squared = targets.snap_forced(aimed, 0.1, from, Constraint::Square { to });
        assert!(
            (squared.point - (from + across * 2.0)).length() < 1e-9,
            "{squared:?}"
        );
        assert_eq!(squared.target, Target::Step { from });
        // Along an angle typed, either way; the line's crossing with a face within reach, before the steps.
        let along = Constraint::Along {
            angle: Angle::degrees(180.0),
        };
        let crossed = targets.snap_forced(DVec2::new(5.2, 4.05), 0.1, DVec2::new(7.0, 4.0), along);
        assert!(
            (crossed.point - DVec2::new(5.14, 4.0)).length() < 1e-12,
            "{crossed:?}"
        );
        assert!(matches!(
            crossed.target,
            Target::Line {
                kind: LineKind::Face,
                ..
            }
        ));
        let back = targets.snap_forced(DVec2::new(8.0, 3.9), 0.1, DVec2::new(7.0, 4.0), along);
        assert!(
            (back.point - DVec2::new(8.0, 4.0)).length() < 1e-12,
            "{back:?}"
        );
    }

    #[test]
    fn an_opening_too_wide_for_its_stretch_is_shrunk_to_it() {
        use crate::id::Id;
        use crate::model::{FillingKind, Opening};
        use crate::units::Length;
        // The south wall's free stretches: 0.125 to 5.65, the partition, 5.75 to 8.875. A door 0.9 m wide from 4.05
        // to 4.95 leaves 0.7 m between it and the partition.
        let mut house = sample::house();
        let level = &mut house.storeys[0].level;
        let wall = level.walls[0].clone();
        level.openings.retain(|opening| opening.wall != wall.id);
        let door = Id::from_u128(1);
        level.openings.push(Opening::new(
            door,
            &wall,
            FillingKind::Door,
            Length::metres(4.5),
        ));
        let spans: Vec<(f64, f64)> = super::spans_free_of_openings(level, wall.id, &[])
            .into_iter()
            .map(|(first, last)| (first.in_metres(), last.in_metres()))
            .collect();
        let expected = [(0.125, 4.05), (4.95, 5.65), (5.75, 8.875)];
        assert_eq!(spans.len(), expected.len(), "{spans:?}");
        for (span, expected) in spans.iter().zip(expected) {
            assert!(
                (span.0 - expected.0).abs() < 1e-9 && (span.1 - expected.1).abs() < 1e-9,
                "{spans:?}"
            );
        }
        let (width, none) = (Length::metres(1.2), Length::ZERO);
        let fitted = |middle: f64, least: Length, except: &[Id]| {
            let fitted = super::fitted_to_free_span(
                level,
                wall.id,
                width,
                Length::metres(middle),
                least,
                except,
            )
            .expect("a stretch");
            (fitted.start.in_metres(), fitted.width.in_metres())
        };
        let near =
            |(a, b): (f64, f64), (c, d): (f64, f64)| (a - c).abs() < 1e-9 && (b - d).abs() < 1e-9;
        // A window 1.2 m wide tapped between the door and the partition: shrunk to the 0.7 m there.
        assert!(
            near(fitted(5.3, none, &[]), (4.95, 0.7)),
            "{:?}",
            fitted(5.3, none, &[])
        );
        // Asked 0.8 m at least: moved to the nearest stretch wide enough, past the partition, its width kept.
        let least = Length::metres(0.8);
        assert!(
            near(fitted(5.3, least, &[]), (5.75, 1.2)),
            "{:?}",
            fitted(5.3, least, &[])
        );
        // Tapped on the door: the nearest stretch, before it.
        assert!(
            near(fitted(4.3, none, &[]), (2.85, 1.2)),
            "{:?}",
            fitted(4.3, none, &[])
        );
        // The door itself left out, as when it is the opening moved: its stretch runs on to the partition.
        assert!(
            near(fitted(5.3, none, &[door]), (4.45, 1.2)),
            "{:?}",
            fitted(5.3, none, &[door])
        );
        // No such wall, or no stretch wide enough: nowhere.
        let nowhere =
            super::fitted_to_free_span(level, Id::from_u128(99), width, Length::ZERO, none, &[]);
        assert_eq!(nowhere, None);
        let too_wide = Length::metres(9.0);
        let nowhere =
            super::fitted_to_free_span(level, wall.id, width, Length::ZERO, too_wide, &[]);
        assert_eq!(nowhere, None);
        // A door flush against the corner's inner face (0.125) but for a nanometre, as sums of lengths leave it: no
        // sliver of a stretch before it, a tap there fitted past it.
        let mut flush = level.clone();
        flush.openings.push(Opening::new(
            Id::from_u128(2),
            &wall,
            FillingKind::Door,
            Length::metres(0.575 + 1e-9),
        ));
        let first = super::spans_free_of_openings(&flush, wall.id, &[])[0];
        assert!((first.0.in_metres() - 1.025).abs() < 1e-6, "{first:?}");
        let tapped =
            super::fitted_to_free_span(&flush, wall.id, width, Length::metres(0.1), none, &[])
                .expect("a stretch");
        assert!(
            (tapped.start.in_metres() - 1.025).abs() < 1e-6
                && (tapped.width.in_metres() - 1.2).abs() < 1e-12,
            "{tapped:?}"
        );
    }

    proptest! {
        #[test]
        fn a_forced_point_lies_on_its_line(
            x in -2.0..11.0f64, y in -2.0..9.0f64, reach in 0.0..0.5f64, from_x in -2.0..11.0f64,
            from_y in -2.0..9.0f64, degrees in -180.0..180.0f64, square: bool,
        ) {
            let (point, from) = (DVec2::new(x, y), DVec2::new(from_x, from_y));
            let angle = crate::units::Angle::degrees(degrees);
            let constraint = if square { Constraint::Square { to: angle } } else { Constraint::Along { angle } };
            let snapped = ground().snap_forced(point, reach, from, constraint);
            let direction = DVec2::from_angle(angle.in_radians());
            let offset = snapped.point - from;
            // Squared, the line nearer the point aimed: along `direction` unless the point lies nearer across it.
            let line = if square && (point - from).perp_dot(direction).abs() > (point - from).dot(direction).abs() {
                direction.perp()
            } else {
                direction
            };
            prop_assert!(offset.perp_dot(line).abs() < 1e-9, "{snapped:?}");
        }
    }

    proptest! {
        #[test]
        fn snapping_never_moves_a_point_beyond_its_reach(
            x in -2.0..11.0f64, y in -2.0..9.0f64, reach in 0.0..0.5f64, from in proptest::option::of((-2.0..11.0f64, -2.0..9.0f64)),
        ) {
            let point = DVec2::new(x, y);
            let snapped = ground().snap(point, reach, from.map(|(x, y)| DVec2::new(x, y)));
            prop_assert!(snapped.point.distance(point) <= reach + 1e-9, "{snapped:?}");
        }
    }

    #[test]
    fn a_box_near_a_wall_s_face_stands_on_it() {
        use crate::units::Angle;
        let house = sample::house();
        let level = &house.storeys[0].level;
        let half = DVec2::new(0.8, 0.45);
        // 5 cm from the west wall's inner face (x = 0.125): slid onto it.
        let shift = against_walls(level, DVec2::new(0.975, 3.0), half, Angle::ZERO, 0.1, &[]);
        assert!((shift - DVec2::new(-0.05, 0.0)).length() < 1e-12, "{shift}");
        // In the middle of the room: nowhere to go.
        let shift = against_walls(level, DVec2::new(3.0, 3.0), half, Angle::ZERO, 0.1, &[]);
        assert_eq!(shift, DVec2::ZERO);
        // Turned a quarter, its long side across the south wall's inner face (y = 0.125), 3 cm short of it.
        let shift = against_walls(
            level,
            DVec2::new(3.0, 0.955),
            half,
            Angle::degrees(90.0),
            0.1,
            &[],
        );
        assert!((shift - DVec2::new(0.0, -0.03)).length() < 1e-12, "{shift}");
        // In the south-west corner, near both faces: on both.
        let shift = against_walls(level, DVec2::new(0.95, 0.6), half, Angle::ZERO, 0.1, &[]);
        assert!(
            (shift - DVec2::new(-0.025, -0.025)).length() < 1e-12,
            "{shift}"
        );
        // Outside the house, 3 cm from the west wall's outer face (x = -0.125): slid onto it.
        let shift = against_walls(level, DVec2::new(-0.955, 3.0), half, Angle::ZERO, 0.1, &[]);
        assert!((shift - DVec2::new(0.03, 0.0)).length() < 1e-12, "{shift}");
        // 4 cm into the wall: pushed back out, onto its face.
        let shift = against_walls(level, DVec2::new(0.885, 3.0), half, Angle::ZERO, 0.1, &[]);
        assert!((shift - DVec2::new(0.04, 0.0)).length() < 1e-12, "{shift}");
        // The west wall left out (hidden): nowhere to go.
        let west = level.walls[3].id;
        let shift = against_walls(
            level,
            DVec2::new(0.975, 3.0),
            half,
            Angle::ZERO,
            0.1,
            &[west],
        );
        assert_eq!(shift, DVec2::ZERO);
        // Turned 10°: no face parallel to it.
        let shift = against_walls(
            level,
            DVec2::new(0.975, 3.0),
            half,
            Angle::degrees(10.0),
            0.1,
            &[],
        );
        assert_eq!(shift, DVec2::ZERO);
    }

    #[test]
    fn a_box_against_walls_in_line_of_two_thicknesses_goes_into_neither() {
        use crate::model::{Wall, WallMaterials};
        use crate::units::Angle;
        let wall = |n: u128, start: [f64; 2], end: [f64; 2], thickness: f64| Wall {
            id: crate::id::Id::from_u128(n),
            start: DVec2::from(start),
            end: DVec2::from(end),
            thickness: crate::units::Length::metres(thickness),
            height_start: crate::units::Length::metres(2.5),
            height_end: crate::units::Length::metres(2.5),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        };
        let mut level = sample::house().storeys[0].level.clone();
        level.walls = vec![
            wall(1, [0.0, 0.0], [2.0, 0.0], 0.2),
            wall(2, [2.0, 0.0], [5.0, 0.0], 0.3),
        ];
        // Straddling x = 2, its south side at y = 0.12: on the thicker wall's face (y = 0.15), not the thinner's.
        let half = DVec2::new(0.5, 0.3);
        let shift = against_walls(&level, DVec2::new(2.0, 0.42), half, Angle::ZERO, 0.1, &[]);
        assert!((shift - DVec2::new(0.0, 0.03)).length() < 1e-12, "{shift}");
    }
}
