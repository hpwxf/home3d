//! An underlay placed (lot 9j, journal/D-009, R-new-placing): a point of its picture found from a point of the plan
//! and back; the underlay scaled by two of its points and the distance between them, or set by two of its points
//! matched to two points of the plan, which gives its scale, its turn and its place at once.

use glam::DVec2;

use crate::model::Underlay;
use crate::units::{Angle, Length};

/// A point of an underlay's picture, wherever the underlay lies: from the picture's lower left corner as the plan
/// shows it unturned, as fractions of its width (`x`, to the right) and its height (`y`, up); `(0.5, 0.5)` its middle.
/// It stays the same point of the picture when the underlay is moved, turned or scaled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PicturePoint(pub DVec2);

/// Two points nearer than this are one (metres): far below what a tap can tell apart, far above the float noise.
pub const SAME_POINT: f64 = 1e-3;

/// Why an underlay could not be placed; it is left as it was.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum PlacingError {
    /// The two points of the picture are one: no distance between them to scale by, no direction to turn by.
    #[error("the two points of the picture are one: take two points apart")]
    SamePicturePoints,
    /// The two points of the plan the picture's are matched to are one.
    #[error("the two points of the plan are one: take two points apart")]
    SamePlanPoints,
    /// The distance between the picture's two points is not a length above zero.
    #[error("the distance between the two points must be more than zero")]
    NoDistance,
}

/// Whether two points `distance` apart are two: [`SAME_POINT`] apart at least, not apart by a number that is none.
fn apart(distance: f64) -> bool {
    distance >= SAME_POINT
}

/// `angle` brought within a half turn either way, as the side panel shows it.
fn within_a_half_turn(angle: f64) -> f64 {
    let turned =
        (angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    // −180° and 180° are one turn: shown as 180°.
    if turned <= -std::f64::consts::PI + 1e-12 {
        std::f64::consts::PI
    } else {
        turned
    }
}

impl Underlay {
    /// The point of the picture lying at `at` in the plan, as the underlay lies now; outside the picture when its
    /// fractions are outside 0 to 1. A picture of no size has no point: its middle stands in.
    #[must_use]
    pub fn picture_point(&self, at: DVec2) -> PicturePoint {
        if !(self.size.x > 0.0 && self.size.y > 0.0) {
            return PicturePoint(DVec2::splat(0.5));
        }
        let unturned = DVec2::from_angle(-self.rotation.in_radians()).rotate(at - self.centre);
        PicturePoint(unturned / self.size + 0.5)
    }

    /// Where the point `point` of the picture lies in the plan, as the underlay lies now.
    #[must_use]
    pub fn plan_point(&self, point: PicturePoint) -> DVec2 {
        self.centre
            + DVec2::from_angle(self.rotation.in_radians()).rotate((point.0 - 0.5) * self.size)
    }

    /// Whether `at`, in the plan, lies on the picture: a tap on it.
    #[must_use]
    pub fn holds(&self, at: DVec2) -> bool {
        let PicturePoint(point) = self.picture_point(at);
        (0.0..=1.0).contains(&point.x) && (0.0..=1.0).contains(&point.y)
    }

    /// The underlay scaled so that its picture's points `points` lie `distance` apart in the plan, its proportions and
    /// its turn kept, its first point staying where it lies.
    ///
    /// # Errors
    ///
    /// The two points one ([`PlacingError::SamePicturePoints`]: under [`SAME_POINT`] apart as the underlay lies
    /// now), or a distance that is not above zero ([`PlacingError::NoDistance`]).
    pub fn scaled(
        &self,
        points: [PicturePoint; 2],
        distance: Length,
    ) -> Result<Self, PlacingError> {
        let metres = distance.in_metres();
        if !(metres.is_finite() && metres > 0.0) {
            return Err(PlacingError::NoDistance);
        }
        let [first, second] = points.map(|point| self.plan_point(point));
        let now = first.distance(second);
        if !apart(now) {
            return Err(PlacingError::SamePicturePoints);
        }
        let factor = metres / now;
        Ok(Self {
            centre: first + (self.centre - first) * factor,
            size: self.size * factor,
            ..self.clone()
        })
    }

    /// The underlay moved, turned and scaled at once so that each of its picture's points in `pairs` lies on the
    /// point of the plan it is matched to: a wall's corner, a point of the storey below's underlay. Its proportions
    /// are kept; only its centre, its size and its turn change.
    ///
    /// # Errors
    ///
    /// The two points of the picture one ([`PlacingError::SamePicturePoints`]), or the two of the plan
    /// ([`PlacingError::SamePlanPoints`]): under [`SAME_POINT`] apart, the picture's as the underlay lies now.
    pub fn matched(&self, pairs: [(PicturePoint, DVec2); 2]) -> Result<Self, PlacingError> {
        let [(first, to_first), (second, to_second)] = pairs;
        let (from_first, from_second) = (self.plan_point(first), self.plan_point(second));
        let (from, to) = (from_second - from_first, to_second - to_first);
        if !apart(from.length()) {
            return Err(PlacingError::SamePicturePoints);
        }
        if !apart(to.length()) {
            return Err(PlacingError::SamePlanPoints);
        }
        let factor = to.length() / from.length();
        let turn = from.angle_to(to);
        let centre = to_first + DVec2::from_angle(turn).rotate(self.centre - from_first) * factor;
        Ok(Self {
            centre,
            size: self.size * factor,
            rotation: Angle::radians(within_a_half_turn(self.rotation.in_radians() + turn)),
            ..self.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{PicturePoint, PlacingError};
    use crate::id::Id;
    use crate::model::Underlay;
    use crate::units::{Angle, Length};

    /// A picture 8 by 4 m, its middle at (10, 5), turned by 30°.
    fn underlay() -> Underlay {
        Underlay {
            id: Id::from_u128(1),
            name: "Plan".to_owned(),
            image: "images/plan.png".to_owned(),
            centre: DVec2::new(10.0, 5.0),
            size: DVec2::new(8.0, 4.0),
            rotation: Angle::degrees(30.0),
            opacity: 0.5,
        }
    }

    fn close(a: DVec2, b: DVec2) -> bool {
        a.distance(b) < 1e-9
    }

    #[test]
    fn a_point_of_the_picture_reads_back_from_the_plan() {
        let underlay = underlay();
        // The picture's lower left corner, turned 30° about its middle.
        let corner = underlay.plan_point(PicturePoint(DVec2::ZERO));
        let expected = DVec2::new(10.0, 5.0)
            + DVec2::from_angle(30f64.to_radians()).rotate(DVec2::new(-4.0, -2.0));
        assert!(close(corner, expected), "{corner}");
        for at in [DVec2::new(3.0, -1.0), DVec2::new(11.5, 6.25), corner] {
            assert!(close(underlay.plan_point(underlay.picture_point(at)), at));
        }
        assert!(underlay.holds(DVec2::new(10.0, 5.0)));
        assert!(underlay.holds(corner + DVec2::new(1e-3, 0.0).rotate(DVec2::from_angle(0.6))));
        assert!(!underlay.holds(DVec2::new(10.0, 9.0)));
    }

    #[test]
    fn two_points_and_a_distance_scale_an_underlay() {
        let underlay = underlay();
        // Two points of the picture along its width, 4 m apart as it lies: 6 m once scaled.
        let points = [
            PicturePoint(DVec2::new(0.25, 0.5)),
            PicturePoint(DVec2::new(0.75, 0.5)),
        ];
        let first = underlay.plan_point(points[0]);
        let scaled = underlay.scaled(points, Length::metres(6.0)).unwrap();
        let [a, b] = points.map(|point| scaled.plan_point(point));
        assert!((a.distance(b) - 6.0).abs() < 1e-9, "{}", a.distance(b));
        // Its first point where it was, its proportions and its turn kept.
        assert!(close(a, first), "{a} for {first}");
        assert!(close(scaled.size, DVec2::new(12.0, 6.0)), "{}", scaled.size);
        assert_eq!(scaled.rotation, underlay.rotation);
        assert_eq!(
            (scaled.id, &scaled.image, scaled.opacity),
            (underlay.id, &underlay.image, underlay.opacity)
        );
        // Two points that are one, or no distance: refused.
        assert_eq!(
            underlay.scaled([points[0], points[0]], Length::metres(6.0)),
            Err(PlacingError::SamePicturePoints)
        );
        for distance in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                underlay.scaled(points, Length::metres(distance)),
                Err(PlacingError::NoDistance)
            );
        }
    }

    #[test]
    fn two_matched_points_place_an_underlay() {
        // Where the picture belongs: 12 by 6 m, its middle at (-3, 7), turned by 100°. Imported, it lies elsewhere,
        // at another scale and turn.
        let placed = Underlay {
            centre: DVec2::new(-3.0, 7.0),
            size: DVec2::new(12.0, 6.0),
            rotation: Angle::degrees(100.0),
            ..underlay()
        };
        let imported = underlay();
        // Two points of the picture (a corner of a room drawn on it, say), and where they belong in the plan.
        let points = [
            PicturePoint(DVec2::new(0.1, 0.8)),
            PicturePoint(DVec2::new(0.9, 0.3)),
        ];
        let pairs = points.map(|point| (point, placed.plan_point(point)));
        let matched = imported.matched(pairs).unwrap();
        for (point, at) in pairs {
            assert!(
                close(matched.plan_point(point), at),
                "{} for {at}",
                matched.plan_point(point)
            );
        }
        // Scale, turn and place at once: the underlay where it belongs, every point of its picture with it.
        assert!(close(matched.centre, placed.centre), "{}", matched.centre);
        assert!(close(matched.size, placed.size), "{}", matched.size);
        assert!(
            (matched.rotation.in_degrees() - 100.0).abs() < 1e-9,
            "{}",
            matched.rotation.in_degrees()
        );
        let corner = PicturePoint(DVec2::ONE);
        assert!(close(matched.plan_point(corner), placed.plan_point(corner)));
        // Turned past a half turn, the angle comes back within one either way.
        let back = Underlay {
            rotation: Angle::degrees(-170.0),
            ..placed.clone()
        };
        let turned = imported
            .matched(points.map(|point| (point, back.plan_point(point))))
            .unwrap();
        assert!(
            (turned.rotation.in_degrees() + 170.0).abs() < 1e-9,
            "{}",
            turned.rotation.in_degrees()
        );
        // Two points that are one, of the picture or of the plan: refused.
        assert_eq!(
            imported.matched([pairs[0], (points[0], pairs[1].1)]),
            Err(PlacingError::SamePicturePoints)
        );
        assert_eq!(
            imported.matched([pairs[0], (points[1], pairs[0].1)]),
            Err(PlacingError::SamePlanPoints)
        );
    }
}
