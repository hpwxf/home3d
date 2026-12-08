//! Snapping (journal/D-new-editing): a point drawn or dragged put on a nearby target of the model, within a reach the
//! front end gives in metres. Points first (walls' ends and footprint corners, polygons' corners), the nearest within
//! reach; else lines (walls' axes and faces), the nearest, or where the direction stepped from the point dragged from
//! crosses one; else steps from that point: a direction by [`ANGLE_STEP`] from the plan's `x` axis, a length by
//! [`LENGTH_STEP`]. Steps of length come last: always within half a centimetre, taken first they would beat every
//! end and face.

use glam::DVec2;

use crate::id::Id;
use crate::model::Level;
use crate::plan::joins::footprints;
use crate::units::{Angle, Length};

/// The step of a direction from the point dragged from, counter-clockwise from the plan's `x` axis.
pub const ANGLE_STEP: Angle = Angle::radians(std::f64::consts::PI / 12.0);

/// The step of a length from the point dragged from.
pub const LENGTH_STEP: Length = Length::metres(0.01);

/// What a point snapped to, for the front end to draw as a guide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// A point of the element: a wall's end, a footprint's or a polygon's corner.
    Point {
        /// The element.
        element: Id,
    },
    /// A line of the element, from `start` to `end`: a wall's axis or one of its faces.
    Line {
        /// The element.
        element: Id,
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
    points: Vec<(Id, DVec2)>,
    lines: Vec<(Id, DVec2, DVec2)>,
}

impl Targets {
    /// The targets of `level`: its walls' ends, axes, faces and footprint corners, its rooms' and slab openings'
    /// corners, and `polygons` given beside (a storey's floor slab, by its storey's identifier); the elements `except`
    /// left out: the one dragged, whose own points would hold it where it is, and those that move with it
    /// ([`crate::edit::carried`]), whose old places are no longer theirs.
    #[must_use]
    pub fn of(level: &Level, polygons: &[(Id, &[DVec2])], except: &[Id]) -> Self {
        let mut targets = Self::default();
        let keep = |id: Id| !except.contains(&id);
        for wall in level.walls.iter().filter(|wall| keep(wall.id)) {
            targets
                .points
                .extend([(wall.id, wall.start), (wall.id, wall.end)]);
            targets.lines.push((wall.id, wall.start, wall.end));
        }
        for footprint in footprints(&level.walls).iter().filter(|f| keep(f.wall)) {
            let (id, start, end) = (footprint.wall, footprint.start, footprint.end);
            targets.points.extend(
                [start.left, start.right, end.left, end.right]
                    .into_iter()
                    .map(|corner| (id, corner)),
            );
            targets.lines.push((id, start.left, end.left));
            targets.lines.push((id, start.right, end.right));
        }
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
            targets
                .points
                .extend(points.iter().map(|&point| (id, point)));
        }
        targets
    }

    /// `point` snapped within `reach` metres (a target farther than that is not taken); `from`, the point it is
    /// dragged or drawn from, gives the steps.
    #[must_use]
    pub fn snap(&self, point: DVec2, reach: f64, from: Option<DVec2>) -> Snapped {
        let nearest_point = self
            .points
            .iter()
            .map(|&(element, at)| (at.distance(point), element, at))
            .filter(|(distance, ..)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, element, at)) = nearest_point {
            return Snapped {
                point: at,
                target: Target::Point { element },
            };
        }
        let stepped = from.map(|from| (from, step(from, point)));
        let nearest_line = self
            .lines
            .iter()
            .filter_map(|&(element, start, end)| {
                let on = closest_on_segment(point, start, end);
                (on.distance(point) <= reach).then_some((
                    on.distance(point),
                    element,
                    start,
                    end,
                    on,
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, element, start, end, on)) = nearest_line {
            // On the line, where the stepped direction crosses it if that is within reach too.
            let crossing = stepped.and_then(|(from, stepped)| {
                let crossing = crossing(from, stepped - from, start, end)?;
                (crossing.distance(point) <= reach).then_some(crossing)
            });
            return Snapped {
                point: crossing.unwrap_or(on),
                target: Target::Line {
                    element,
                    start,
                    end,
                },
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

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use proptest::prelude::*;

    use super::{Target, Targets};
    use crate::sample;

    /// The targets of the sample's ground floor: four outer walls from (0, 0) to (9, 7), 0.25 m thick, and a
    /// partition at x = 5.7, 0.1 m thick.
    fn ground() -> Targets {
        Targets::of(&sample::house().storeys[0].level, &[], &[])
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
}
