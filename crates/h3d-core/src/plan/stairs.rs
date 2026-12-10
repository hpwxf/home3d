//! A stair in plan (journal/D-007, R11): its flights and its landing laid out from its parameters
//! (journal/D-005), the footprint they cover, which is also the void it opens in the slab above (journal/D-003,
//! R3), and its symbol: its outline, a line at each riser, and its way up from a dot at its foot to an arrow at
//! its top.

use glam::DVec2;

use crate::model::{Stair, StairShape, Turn};
use crate::units::Angle;

use super::drawing::{Drawing, Family, Primitive, Size};
use super::shapes::{Shape, union};

/// The stair's lines: its outline, its risers, its way up.
const HAIRLINE: Size = Size::Points(1.0);
/// The radius of the dot at the foot of the way up, metres.
const FOOT_DOT: f64 = 0.06;
/// The length of the arrow's barbs at the top of the way up, metres.
const BARB: f64 = 0.15;

/// One flight laid out in plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FlightPlan {
    /// The middle of its first riser's foot.
    pub(crate) foot: DVec2,
    /// The way it climbs, a unit vector.
    pub(crate) up: DVec2,
    /// Its left, looking up it, a unit vector.
    pub(crate) left: DVec2,
    /// How many risers it climbs.
    pub(crate) risers: u32,
    /// How many risers the flights before it climb: its first riser stands on their top.
    pub(crate) below: u32,
    /// How far it runs in plan, from its first riser to its last, metres: `(risers − 1) × going`.
    pub(crate) run: f64,
}

impl FlightPlan {
    /// The middle of its last riser, where it reaches the landing or the floor.
    pub(crate) fn top(&self) -> DVec2 {
        self.foot + self.up * self.run
    }

    /// The point `along` metres up it from its first riser and `across` metres to its left from its middle.
    pub(crate) fn at(&self, along: f64, across: f64) -> DVec2 {
        self.foot + self.up * along + self.left * across
    }
}

/// A stair laid out in plan: its flights from the foot up, and the landing between two, if any.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StairPlan {
    /// Its flights, from the foot up.
    pub(crate) flights: Vec<FlightPlan>,
    /// The landing's corners, counter-clockwise, if it has one: its top stands on the first flight's.
    pub(crate) landing: Option<[DVec2; 4]>,
    /// A U's well, between its flights where both run, counter-clockwise; none without a gap.
    pub(crate) well: Option<[DVec2; 4]>,
    /// The width of its flights, metres.
    pub(crate) width: f64,
    /// Its going, metres.
    pub(crate) going: f64,
}

/// The rectangle from `a` to `b` along `along`, `half` metres either side across, counter-clockwise.
fn band(a: DVec2, b: DVec2, left: DVec2, half: f64) -> [DVec2; 4] {
    counter_clockwise([
        a - left * half,
        b - left * half,
        b + left * half,
        a + left * half,
    ])
}

/// The four corners turned counter-clockwise.
fn counter_clockwise(mut corners: [DVec2; 4]) -> [DVec2; 4] {
    if super::shapes::signed_area(&corners) < 0.0 {
        corners.reverse();
    }
    corners
}

/// `stair` laid out in plan: its flights, its landing (an L's square, a U's across both flights, as deep as the stair
/// is wide) and a U's well. A flight of one riser runs nothing.
pub(crate) fn layout(stair: &Stair) -> StairPlan {
    let width = stair.width.in_metres();
    let going = stair.going.in_metres();
    let half = width / 2.0;
    let up = DVec2::from_angle(stair.direction.in_radians());
    let left = up.perp();
    let run = |risers: u32| f64::from(risers.saturating_sub(1)) * going;
    let risers = |index: usize| stair.flights.get(index).map_or(1, |flight| flight.risers);
    let first = FlightPlan {
        foot: stair.start,
        up,
        left,
        risers: risers(0),
        below: 0,
        run: run(risers(0)),
    };
    let mut plan = StairPlan {
        flights: vec![first],
        landing: None,
        well: None,
        width,
        going,
    };
    let side = |turn: Turn| match turn {
        Turn::Left => 1.0,
        Turn::Right => -1.0,
    };
    let landed = first.run;
    let second = |foot: DVec2, up: DVec2| FlightPlan {
        foot,
        up,
        left: up.perp(),
        risers: risers(1),
        below: first.risers,
        run: run(risers(1)),
    };
    match stair.shape {
        StairShape::Straight => {}
        StairShape::L { turn } => {
            let side = side(turn);
            plan.landing = Some(band(
                first.at(landed, 0.0),
                first.at(landed + width, 0.0),
                left,
                half,
            ));
            plan.flights
                .push(second(first.at(landed + half, side * half), left * side));
        }
        StairShape::U { turn, gap } => {
            let side = side(turn);
            let gap = gap.in_metres();
            let far = side * (width + gap);
            let near = first.at(landed, -side * half);
            let across = first.at(landed, side * (1.5 * width + gap)) - near;
            plan.landing = Some(counter_clockwise([
                near,
                near + up * width,
                near + up * width + across,
                near + across,
            ]));
            let flight = second(first.at(landed, far), -up);
            if gap > 0.0 {
                let along = landed.min(flight.run);
                let inner = side * half;
                plan.well = Some(counter_clockwise([
                    first.at(landed - along, inner),
                    first.at(landed, inner),
                    first.at(landed, inner + side * gap),
                    first.at(landed - along, inner + side * gap),
                ]));
            }
            plan.flights.push(flight);
        }
    }
    plan
}

impl StairPlan {
    /// The rectangle each flight covers in plan, counter-clockwise; none for a flight that runs nothing.
    pub(crate) fn flight_outlines(&self) -> impl Iterator<Item = [DVec2; 4]> + '_ {
        self.flights
            .iter()
            .filter(|flight| flight.run > 0.0)
            .map(|flight| band(flight.foot, flight.top(), flight.left, self.width / 2.0))
    }
}

/// What `stair` covers in plan: its flights, its landing and a U's well, as one region or more. It is also the void it
/// opens in the slab of the floor it reaches (journal/D-003, R3): the whole of it, the headroom over its lower
/// steps not reckoned.
#[must_use]
pub fn footprint(stair: &Stair) -> Vec<Shape> {
    let plan = layout(stair);
    let regions: Vec<Vec<DVec2>> = plan
        .flight_outlines()
        .chain(plan.landing)
        .chain(plan.well)
        .map(|corners| corners.to_vec())
        .collect();
    union(&regions)
}

/// Draws `stair`: what it covers, filled; each flight's outline and a line at each riser; the landing's outline; and
/// its way up, through the middle of its flights and its landing, from a dot at its foot to an arrow at its top.
pub(super) fn symbol(drawing: &mut Drawing, stair: &Stair) {
    let id = Some(stair.id);
    for shape in footprint(stair) {
        let triangles = shape.triangles();
        drawing.push(Family::Stairs, id, Primitive::Fill { shape, triangles });
    }
    let plan = layout(stair);
    let line = |points: Vec<DVec2>, closed: bool| Primitive::Line {
        points,
        closed,
        width: HAIRLINE,
        dashed: false,
    };
    let half = plan.width / 2.0;
    for outline in plan.flight_outlines().chain(plan.landing) {
        drawing.push(Family::Stairs, id, line(outline.to_vec(), true));
    }
    for flight in plan.flights.iter().filter(|flight| flight.run > 0.0) {
        for riser in 1..flight.risers.saturating_sub(1) {
            let along = f64::from(riser) * plan.going;
            drawing.push(
                Family::Stairs,
                id,
                line(vec![flight.at(along, -half), flight.at(along, half)], false),
            );
        }
    }
    // The way up: along the first flight, across the landing at the flights' middle, along the second.
    let first = plan.flights[0];
    let mut way = vec![first.foot, first.top()];
    if let Some(second) = plan.flights.get(1) {
        way.extend([
            first.top() + first.up * half,
            second.foot - second.up * half,
            second.foot,
            second.top(),
        ]);
    }
    way.dedup_by(|a, b| a.distance(*b) < 1e-9);
    let (Some(&end), Some(&before)) = (way.last(), way.iter().rev().nth(1)) else {
        return;
    };
    drawing.push(
        Family::Stairs,
        id,
        Primitive::Arc {
            centre: way[0],
            radius: FOOT_DOT,
            start: Angle::ZERO,
            sweep: Angle::radians(std::f64::consts::TAU),
            width: HAIRLINE,
        },
    );
    drawing.push(Family::Stairs, id, line(way, false));
    let back = (before - end).normalize_or_zero() * BARB;
    let barb = |turn: f64| end + DVec2::from_angle(turn).rotate(back);
    drawing.push(
        Family::Stairs,
        id,
        line(vec![barb(0.5), end, barb(-0.5)], false),
    );
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{footprint, layout};
    use crate::id::Id;
    use crate::model::{Flight, Stair, StairMaterials, StairShape, Turn};
    use crate::units::{Angle, Length};

    /// A stair of `shape` and `risers` per flight, 1 m wide, a going of 0.25 m, from the origin up `+x`.
    pub(crate) fn stair(shape: StairShape, risers: &[u32]) -> Stair {
        Stair {
            id: Id::from_u128(0x5_7a1),
            name: String::new(),
            start: DVec2::ZERO,
            direction: Angle::ZERO,
            shape,
            flights: risers.iter().map(|&risers| Flight { risers }).collect(),
            width: Length::metres(1.0),
            going: Length::metres(0.25),
            materials: StairMaterials::default(),
        }
    }

    fn area(stair: &Stair) -> f64 {
        footprint(stair).iter().map(crate::plan::Shape::area).sum()
    }

    #[test]
    fn a_stair_covers_its_flights_its_landing_and_its_well() {
        // Straight: 15 risers run 14 goings.
        assert!((area(&stair(StairShape::Straight, &[15])) - 3.5).abs() < 1e-6);
        // L: 5 risers run 1 m, a landing of 1 m², 9 risers run 2 m, to the left.
        let l = stair(StairShape::L { turn: Turn::Left }, &[5, 9]);
        assert!((area(&l) - 4.0).abs() < 1e-6);
        let plan = layout(&l);
        assert!(plan.flights[1].foot.distance(DVec2::new(1.5, 0.5)) < 1e-9);
        assert!(plan.flights[1].top().distance(DVec2::new(1.5, 2.5)) < 1e-9);
        assert_eq!(plan.flights[1].below, 5);
        // U, to the right, a well of 0.2 m: two flights of 1 m beside a landing 2.2 m across, the well between them.
        let u = stair(
            StairShape::U {
                turn: Turn::Right,
                gap: Length::metres(0.2),
            },
            &[5, 5],
        );
        assert!((area(&u) - (1.0 + 1.0 + 2.2 + 0.2)).abs() < 1e-6);
        let plan = layout(&u);
        assert!(plan.flights[1].foot.distance(DVec2::new(1.0, -1.2)) < 1e-9);
        assert!(plan.flights[1].top().distance(DVec2::new(0.0, -1.2)) < 1e-9);
        assert_eq!(footprint(&u).len(), 1, "one region");
    }

    #[test]
    fn a_stair_is_drawn_on_its_family_and_picked_there() {
        let mut level = crate::model::Level::default();
        level
            .stairs
            .push(stair(StairShape::L { turn: Turn::Right }, &[6, 6]));
        let drawing = crate::plan::drawing(&level, crate::plan::Symbols::default());
        let id = level.stairs[0].id;
        assert!(
            drawing
                .items
                .iter()
                .all(|item| item.family == crate::plan::Family::Stairs || item.element != Some(id))
        );
        // A tap within a flight, between its risers, picks it.
        assert_eq!(drawing.hit(DVec2::new(0.6, 0.1), 0.01, |_| true), Some(id));
        assert_eq!(drawing.hit(DVec2::new(0.6, 2.0), 0.01, |_| true), None);
    }

    #[test]
    fn the_void_a_stair_opens_is_dashed_in_the_plan_of_the_level_above() {
        // The user's check of 2b: the slab above opened in 3D, its plan showed nothing of it.
        let mut below = crate::model::Level::default();
        below.stairs.push(stair(StairShape::Straight, &[15]));
        let mut drawing = crate::plan::drawing(
            &crate::model::Level::default(),
            crate::plan::Symbols::default(),
        );
        assert_eq!(drawing.items.len(), 0);
        crate::plan::stair_voids(&mut drawing, &below);
        assert_eq!(drawing.items.len(), 1);
        let item = &drawing.items[0];
        assert_eq!(item.family, crate::plan::Family::SlabOpenings);
        assert_eq!(
            item.element, None,
            "derived: no element of the level above to select"
        );
        assert!(matches!(
            item.primitive,
            crate::plan::Primitive::Line {
                dashed: true,
                closed: true,
                ..
            }
        ));
        assert_eq!(drawing.hit(DVec2::new(1.0, 0.5), 0.01, |_| true), None);
    }
}
