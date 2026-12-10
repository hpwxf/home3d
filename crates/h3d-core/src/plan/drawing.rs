//! A level's plan as a drawing (journal/D-007): primitives in plan coordinates (metres, `y` up), each of a family and
//! tied to its element. Front ends choose colours and widths from the family; they draw items in order.

use glam::DVec2;

use crate::id::Id;
use crate::units::Angle;

use super::shapes::{Shape, Triangles};

/// A plan: what to draw, in order, bottom first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    /// The items.
    pub items: Vec<Item>,
}

/// One primitive of a drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The family it is shown or hidden with.
    pub family: Family,
    /// The element it draws, for selection; `None` for what belongs to no single element (the walls' merged outline).
    pub element: Option<Id>,
    /// What to draw.
    pub primitive: Primitive,
    /// Whether a tap or a rectangle finds its element by it ([`Drawing::hit`], [`Drawing::held`]): not for what
    /// the element reaches beyond itself, as where a sectional door lies open, metres into the room.
    pub selects: bool,
}

/// A family of items, shown or hidden together, styled alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Family {
    /// Scanned plans under everything.
    Underlays,
    /// Rooms: their floors, names and areas.
    Rooms,
    /// Holes in the floor.
    SlabOpenings,
    /// Stairs: what they cover, their flights' and landings' outlines, their risers, their way up (lots 9h, 9m).
    Stairs,
    /// Walls, cut by their openings.
    Walls,
    /// Doors and windows.
    Openings,
    /// Furniture and reference objects.
    Objects,
    /// Roof outlines, and the outlines of the roofs' windows and of panels (journal/D-007, R8, R9).
    Roofs,
    /// Dimension lines.
    Dimensions,
    /// Free texts (lot 9h; drawn from lot 9q).
    Texts,
    /// Each element's short identifier, for pointing at it (`Id::short`).
    Identifiers,
    /// In a section, what lies beyond the plane: faces filled white, outlined (journal/D-new-drawings).
    Beyond,
    /// In a section, the walls the plane cuts: filled black.
    Cut,
    /// In a section, the slabs, floors, roofs and stairs the plane cuts: filled grey.
    CutSlab,
}

impl Family {
    /// Every family a plan draws, bottom first; a section's are [`Family::SECTION`].
    pub const ALL: [Family; 11] = [
        Family::Underlays,
        Family::Rooms,
        Family::SlabOpenings,
        Family::Stairs,
        Family::Walls,
        Family::Openings,
        Family::Objects,
        Family::Roofs,
        Family::Dimensions,
        Family::Texts,
        Family::Identifiers,
    ];

    /// The families a section draws, bottom first (journal/D-new-drawings).
    pub const SECTION: [Family; 3] = [Family::Beyond, Family::Cut, Family::CutSlab];

    /// The family's name, as the View menu's Plan content shows it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Family::Underlays => "Underlays",
            Family::Rooms => "Rooms",
            Family::SlabOpenings => "Slab openings",
            Family::Stairs => "Stairs",
            Family::Walls => "Walls",
            Family::Openings => "Doors and windows",
            Family::Objects => "Objects",
            Family::Roofs => "Roofs",
            Family::Dimensions => "Dimensions",
            Family::Texts => "Texts",
            Family::Identifiers => "Identifiers",
            Family::Beyond => "Beyond the cut",
            Family::Cut => "Walls cut",
            Family::CutSlab => "Slabs cut",
        }
    }
}

/// A length on the drawing: in the plan's metres, scaled with it, or in output points, constant while zooming and
/// at any print scale (hairlines, labels).
///
/// An output point is 1/72 inch on the medium that shows the drawing: on paper at print, the UI's point on screen.
/// The core knows no pixel (journal/D-002, D-007).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// Metres of the plan.
    Metres(f64),
    /// Output points.
    Points(f64),
}

/// How a text sits on its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The text's centre is on the anchor (room labels).
    Centre,
    /// The middle of the text's bottom edge is on the anchor (a dimension's value above its line).
    Bottom,
    /// The middle of the text's top edge this many output points below the anchor (an identifier under a label
    /// centred on the same point).
    Under(u16),
}

/// What an item draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    /// A filled region, and its triangles for front ends that only fill triangles.
    Fill {
        /// The region.
        shape: Shape,
        /// Its triangles.
        triangles: Triangles,
    },
    /// A polyline.
    Line {
        /// Its points.
        points: Vec<DVec2>,
        /// Whether the last point joins the first.
        closed: bool,
        /// Its width.
        width: Size,
        /// Whether it is dashed.
        dashed: bool,
    },
    /// An arc of a circle, counter-clockwise from `start` by `sweep`.
    Arc {
        /// Its centre.
        centre: DVec2,
        /// Its radius, metres.
        radius: f64,
        /// Where it starts.
        start: Angle,
        /// How far it turns, counter-clockwise when positive.
        sweep: Angle,
        /// Its width.
        width: Size,
    },
    /// Text, one or more lines.
    Text {
        /// Where it sits.
        at: DVec2,
        /// The text; lines are separated by `\n`.
        text: String,
        /// The height of a line.
        height: Size,
        /// Its rotation counter-clockwise; the text stays upright (within a quarter turn of horizontal).
        rotation: Angle,
        /// How it sits on `at`.
        anchor: Anchor,
    },
    /// A picture from the bundle, under its rectangle.
    Image {
        /// Its path in the bundle.
        file: String,
        /// The rectangle's centre.
        centre: DVec2,
        /// The rectangle's size, before rotation.
        size: DVec2,
        /// The rotation about the centre, counter-clockwise.
        rotation: Angle,
        /// Its opacity, from 0 to 1.
        opacity: f64,
    },
}

impl Drawing {
    /// The element drawn at `point`, for selection (journal/D-007): the topmost item tied to an element, on a
    /// family `shown` accepts, whose fill holds the point or whose fill, line or arc passes within `tolerance` metres
    /// of it, so that a wall thinner than a finger is found next to it; a text sized in metres (a free text) within
    /// the box its letters take, estimated. Labels in output points and pictures are not hit.
    #[must_use]
    pub fn hit(&self, point: DVec2, tolerance: f64, shown: impl Fn(Family) -> bool) -> Option<Id> {
        self.hit_at(point, tolerance, f64::INFINITY, shown)
    }

    /// As [`Drawing::hit`], the drawing shown at `scale` output points a metre: a text sized in metres smaller than
    /// [`LEAST_TEXT`] points there, which a front end does not draw, is not hit either (lot 9q).
    #[must_use]
    pub fn hit_at(
        &self,
        point: DVec2,
        tolerance: f64,
        scale: f64,
        shown: impl Fn(Family) -> bool,
    ) -> Option<Id> {
        self.hit_by(point, tolerance, scale, |family, _| shown(family))
    }

    /// As [`Drawing::hit_at`], each item tested by `accept` on its family and its element: what it refuses is passed
    /// by, what lies under it found, as Select narrowed to a kind wants (lot 9y).
    #[must_use]
    pub fn hit_by(
        &self,
        point: DVec2,
        tolerance: f64,
        scale: f64,
        accept: impl Fn(Family, Id) -> bool,
    ) -> Option<Id> {
        self.items
            .iter()
            .rev()
            // The walls' merged outline, tied to no element, lies over every wall: it must not hide them.
            .filter(|item| item.selects && item.element.is_some_and(|id| accept(item.family, id)))
            .find(|item| match &item.primitive {
                Primitive::Fill { shape, .. } => {
                    contains(shape, point)
                        || shape.contours().any(|contour| {
                            let n = contour.len();
                            (0..n).any(|i| {
                                segment_distance(point, contour[i], contour[(i + 1) % n])
                                    <= tolerance
                            })
                        })
                }
                Primitive::Line {
                    points,
                    closed,
                    width,
                    ..
                } => {
                    let reach = tolerance + metres(*width) / 2.0;
                    let n = points.len();
                    let segments = if *closed { n } else { n.saturating_sub(1) };
                    (0..segments)
                        .any(|i| segment_distance(point, points[i], points[(i + 1) % n]) <= reach)
                }
                Primitive::Arc {
                    centre,
                    radius,
                    start,
                    sweep,
                    width,
                } => {
                    let reach = tolerance + metres(*width) / 2.0;
                    let turn = (point - *centre).to_angle() - start.in_radians();
                    let sweep = sweep.in_radians();
                    let within = if sweep >= 0.0 {
                        turn.rem_euclid(std::f64::consts::TAU) <= sweep
                    } else {
                        (-turn).rem_euclid(std::f64::consts::TAU) <= -sweep
                    };
                    within && (point.distance(*centre) - radius).abs() <= reach
                }
                // A free text, sized in the plan's metres, by the box its letters take (lot 9q); a label in
                // output points stands over what it names, which a tap there selects.
                Primitive::Text {
                    at,
                    text,
                    height: Size::Metres(height),
                    rotation,
                    anchor,
                } if *height * scale >= LEAST_TEXT => {
                    text_box(*at, text, *height, rotation.in_radians(), *anchor).is_some_and(
                        |(centre, half, along)| {
                            let local = point - centre;
                            local.dot(along).abs() <= half.x + tolerance
                                && local.dot(along.perp()).abs() <= half.y + tolerance
                        },
                    )
                }
                Primitive::Text { .. } | Primitive::Image { .. } => false,
            })
            .and_then(|item| item.element)
    }

    /// The elements a box from `low` to `high` holds whole, for a selection by a rectangle (journal/D-009): each with an
    /// item on a family `shown` accepts, and every such item of its own inside the box, a text by its anchor; in the
    /// order they are first drawn. Its short identifier, which stands where its label does, is no part of it, nor
    /// what selects nothing ([`Item::selects`]).
    #[must_use]
    pub fn held(&self, low: DVec2, high: DVec2, shown: impl Fn(Family) -> bool) -> Vec<Id> {
        let (mut held, mut out) = (Vec::new(), std::collections::HashSet::new());
        for item in &self.items {
            let Some(id) = item.element else { continue };
            if !shown(item.family) || item.family == Family::Identifiers || !item.selects {
                continue;
            }
            let inside = item
                .primitive
                .points()
                .iter()
                .all(|p| p.cmpge(low).all() && p.cmple(high).all());
            if !inside {
                out.insert(id);
            } else if !held.contains(&id) {
                held.push(id);
            }
        }
        held.retain(|id| !out.contains(id));
        held
    }

    /// The items on `family`.
    pub fn on(&self, family: Family) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(move |item| item.family == family)
    }

    /// The smallest box holding every item's geometry, text anchors included, but not the underlays, whose sheets
    /// reach far beyond the building; the underlays' when nothing else is drawn (a storey begun on its plan, lot 9i);
    /// `None` when nothing is drawn at all.
    #[must_use]
    pub fn bounds(&self) -> Option<(DVec2, DVec2)> {
        let bounds = |underlays: bool| {
            self.items
                .iter()
                .filter(|item| (item.family == Family::Underlays) == underlays)
                .flat_map(|item| item.primitive.points())
                .fold(None, |bounds, p| match bounds {
                    None => Some((p, p)),
                    Some((lo, hi)) => Some((lo.min(p), hi.max(p))),
                })
        };
        bounds(false).or_else(|| bounds(true))
    }

    pub(super) fn push(&mut self, family: Family, element: Option<Id>, primitive: Primitive) {
        self.items.push(Item {
            family,
            element,
            primitive,
            selects: true,
        });
    }

    /// Pushes what `element` reaches beyond itself: drawn, shown and hidden with it, but no way to select it
    /// ([`Item::selects`]).
    pub(super) fn push_beyond(
        &mut self,
        family: Family,
        element: Option<Id>,
        primitive: Primitive,
    ) {
        self.items.push(Item {
            family,
            element,
            primitive,
            selects: false,
        });
    }
}

impl Primitive {
    /// A filled shape with its triangles.
    #[must_use]
    pub fn fill(shape: Shape) -> Self {
        let triangles = shape.triangles();
        Primitive::Fill { shape, triangles }
    }

    /// A solid line, `width` wide.
    #[must_use]
    pub fn line(points: Vec<DVec2>, closed: bool, width: Size) -> Self {
        Primitive::Line {
            points,
            closed,
            width,
            dashed: false,
        }
    }

    /// The points that bound it, in plan (metres): a shape's contours, a line's points, an arc's box, a text's anchor.
    #[must_use]
    pub fn points(&self) -> Vec<DVec2> {
        match self {
            Primitive::Fill { shape, .. } => shape.outline.clone(),
            Primitive::Line { points, .. } => points.clone(),
            Primitive::Arc {
                centre,
                radius,
                start,
                sweep,
                ..
            } => {
                // Its ends, and the points due east, north, west and south of the centre that it passes.
                let (from, turn) = (start.in_radians(), sweep.in_radians());
                let mut points = vec![
                    *centre + DVec2::from_angle(from) * *radius,
                    *centre + DVec2::from_angle(from + turn) * *radius,
                ];
                for quarter in 0..4 {
                    let angle = f64::from(quarter) * std::f64::consts::FRAC_PI_2;
                    let past = if turn >= 0.0 {
                        (angle - from).rem_euclid(std::f64::consts::TAU)
                    } else {
                        (from - angle).rem_euclid(std::f64::consts::TAU)
                    };
                    if past <= turn.abs() {
                        points.push(*centre + DVec2::from_angle(angle) * *radius);
                    }
                }
                points
            }
            Primitive::Text { at, .. } => vec![*at],
            Primitive::Image {
                centre,
                size,
                rotation,
                ..
            } => {
                let turn = DVec2::from_angle(rotation.in_radians());
                [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                    .into_iter()
                    .map(|(x, y)| *centre + turn.rotate(DVec2::new(x, y) * *size))
                    .collect()
            }
        }
    }
}

/// How wide a letter is, for a line's height (the font's em): an estimate, the core knowing no font (journal/D-007),
/// about a proportional font's average.
pub(crate) const LETTER_WIDTH: f64 = 0.6;

/// How high a capital stands, for a line's height (the font's em): a text's letters `size` high are drawn on lines
/// `size / CAP_HEIGHT` high (journal/D-007).
pub const CAP_HEIGHT: f64 = 0.7;

/// The least height, output points, of a line of text a front end draws; smaller, it is neither drawn nor hit.
pub const LEAST_TEXT: f64 = 4.0;

/// How wide `line` runs, in ems (a line's height): [`LETTER_WIDTH`] a letter, a wide glyph (CJK, a full-width
/// form) an em, a combining mark written apart from its letter nothing. An estimate, by code point ranges.
pub(crate) fn ems(line: &str) -> f64 {
    line.chars()
        .map(|c| match u32::from(c) {
            0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0xFE20..=0xFE2F => 0.0,
            0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1_F300..=0x1_FAFF
            | 0x2_0000..=0x3_FFFD => 1.0,
            _ => LETTER_WIDTH,
        })
        .sum()
}

/// The box the letters of `text` take, `height` metres a line, turned by `rotation` about `at` and sitting on it as
/// `anchor` says: its centre, its half width along the text and half height across it, and the unit vector along
/// the text; estimated from its letters ([`ems`]). `None` for a text with no letter.
pub(crate) fn text_box(
    at: DVec2,
    text: &str,
    height: f64,
    rotation: f64,
    anchor: Anchor,
) -> Option<(DVec2, DVec2, DVec2)> {
    let longest = text.split('\n').map(ems).fold(0.0, f64::max);
    if longest <= 0.0 {
        return None;
    }
    let lines = text.split('\n').count();
    #[expect(clippy::cast_precision_loss, reason = "a text's lines, a handful")]
    let (width, tall) = (longest * height, lines as f64 * height);
    let along = DVec2::from_angle(rotation);
    // Down the text, from its first line to its last: the plan's `y` is up, the text's lines go down.
    let down = -along.perp();
    let below = match anchor {
        Anchor::Centre => 0.0,
        Anchor::Bottom => -tall / 2.0,
        // Output points below: nothing in metres, as a screen point counts here.
        Anchor::Under(_) => tall / 2.0,
    };
    Some((at + down * below, DVec2::new(width, tall) / 2.0, along))
}

/// A size in metres; screen points count as nothing, the tolerance standing in for them.
fn metres(size: Size) -> f64 {
    match size {
        Size::Metres(metres) => metres,
        Size::Points(_) => 0.0,
    }
}

/// Whether `point` is inside `shape`, holes excluded (even-odd over every contour).
fn contains(shape: &Shape, point: DVec2) -> bool {
    let mut inside = false;
    for contour in shape.contours() {
        let n = contour.len();
        for i in 0..n {
            let (a, b) = (contour[i], contour[(i + 1) % n]);
            if (a.y > point.y) != (b.y > point.y)
                && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
            {
                inside = !inside;
            }
        }
    }
    inside
}

fn segment_distance(point: DVec2, a: DVec2, b: DVec2) -> f64 {
    let along = b - a;
    let length = along.length_squared();
    let t = if length > 0.0 {
        ((point - a).dot(along) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(a + along * t)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{Family, Primitive};

    #[test]
    fn a_line_s_width_counts_its_letters_not_its_code_points() {
        // Lot 9q's review: an accent written apart takes no room; a wide glyph (CJK) an em.
        use super::{LETTER_WIDTH, ems};
        assert!((ems("ete") - 3.0 * LETTER_WIDTH).abs() < 1e-12);
        assert!((ems("e\u{301}te\u{301}") - ems("ete")).abs() < 1e-12);
        assert!((ems("漢字") - 2.0).abs() < 1e-12);
    }

    #[test]
    fn a_text_too_small_to_be_drawn_is_not_hit() {
        // Lot 9q's review: zoomed out, a free text under `LEAST_TEXT` points is neither painted nor tapped.
        let mut level = crate::model::Level::default();
        let id = crate::Id::from_u128(5);
        level.texts.push(crate::model::Text {
            id,
            content: "Cellar".to_owned(),
            position: DVec2::ZERO,
            size: crate::units::Length::metres(0.2),
            rotation: crate::units::Angle::ZERO,
        });
        let drawing = crate::plan::drawing(&level, crate::plan::Symbols::French);
        let all = |_| true;
        assert_eq!(drawing.hit_at(DVec2::ZERO, 0.01, 100.0, all), Some(id));
        assert_eq!(drawing.hit_at(DVec2::ZERO, 0.01, 10.0, all), None);
        assert_eq!(drawing.hit(DVec2::ZERO, 0.01, all), Some(id));
    }

    #[test]
    fn a_box_holds_the_elements_drawn_whole_within_it() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let drawing = crate::plan::drawing(ground, crate::plan::Symbols::French);
        // About the east wall and the window's leaf swung in: the wall and its window, not the rooms, the wall between
        // them or the measurement, which reach beyond.
        let (east, window) = (ground.walls[1].id, ground.openings[1].id);
        let held = drawing.held(DVec2::new(7.5, -0.5), DVec2::new(9.6, 7.5), |_| true);
        assert_eq!(held, [east, window]);
        // Its family hidden, an element is not held; the window's family hidden, the wall alone.
        let held = drawing.held(DVec2::new(7.5, -0.5), DVec2::new(9.6, 7.5), |family| {
            family != Family::Openings
        });
        assert_eq!(held, [east]);
        // A box short of the wall's ends holds the window alone.
        assert_eq!(
            drawing.held(DVec2::new(7.5, 1.0), DVec2::new(9.6, 6.0), |_| true),
            [window]
        );
    }

    #[test]
    fn an_identifier_sticking_out_of_a_box_is_no_part_of_its_element() {
        use super::{Anchor, Drawing, Size};
        use crate::id::Id;
        use crate::units::Angle;
        let id = Id::from_u128(7);
        let mut drawing = Drawing::default();
        drawing.push(
            Family::Objects,
            Some(id),
            Primitive::line(vec![DVec2::ZERO, DVec2::ONE], false, Size::Points(1.0)),
        );
        drawing.push(
            Family::Identifiers,
            Some(id),
            Primitive::Text {
                at: DVec2::new(5.0, 5.0),
                text: id.short(),
                height: Size::Points(8.0),
                rotation: Angle::ZERO,
                anchor: Anchor::Centre,
            },
        );
        assert_eq!(
            drawing.held(DVec2::splat(-0.5), DVec2::splat(1.5), |_| true),
            [id]
        );
    }

    #[test]
    fn a_tap_finds_the_topmost_element() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let drawing = crate::plan::drawing(ground, crate::plan::Symbols::French);
        let all = |_| true;
        // Inside the south wall, near its middle, away from the door.
        let wall = ground.walls[0].id;
        assert_eq!(drawing.hit(DVec2::new(3.0, 0.0), 0.05, all), Some(wall));
        // In the living room, away from its walls.
        let room = ground.rooms[0].id;
        assert_eq!(drawing.hit(DVec2::new(2.5, 3.5), 0.05, all), Some(room));
        // Rooms hidden: nothing there.
        assert_eq!(
            drawing.hit(DVec2::new(2.5, 3.5), 0.05, |family| family != Family::Rooms),
            None
        );
        // Near the dimension line below the house.
        let dimension = ground.measurements[0].id;
        assert_eq!(
            drawing.hit(DVec2::new(4.0, -0.82), 0.05, all),
            Some(dimension)
        );
        // The inner wall, 10 cm thick, tapped with a tolerance wider than it (zoomed out): the merged outline drawn
        // over it, tied to no wall, does not hide it.
        let inner = ground.walls[4].id;
        assert_eq!(drawing.hit(DVec2::new(5.7, 3.0), 0.2, all), Some(inner));
        // 5 cm off its face, in the kitchen, within the tolerance: the wall, drawn over the room.
        assert_eq!(drawing.hit(DVec2::new(5.8, 3.0), 0.2, all), Some(inner));
        // Just outside the south wall's outer face.
        let south = &ground.walls[0];
        let outside = DVec2::new(
            3.0,
            south.start.y - south.thickness.in_metres() / 2.0 - 0.03,
        );
        assert_eq!(drawing.hit(outside, 0.05, all), Some(south.id));
        // Far outside.
        assert_eq!(drawing.hit(DVec2::new(40.0, 40.0), 0.05, all), None);
    }

    #[test]
    fn a_line_drawn_over_a_fill_is_found_first() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let drawing = crate::plan::drawing(ground, crate::plan::Symbols::French);
        let in_a_room = |point: DVec2| {
            drawing.on(Family::Rooms).any(
                |item| matches!(&item.primitive, Primitive::Fill { shape, .. } if super::contains(shape, point)),
            )
        };
        // An opening's outline, drawn over the walls and the rooms: the middle of its edge inside a room.
        let (door, edge) = drawing
            .on(Family::Openings)
            .find_map(|item| match &item.primitive {
                Primitive::Line { points, .. } => (0..points.len())
                    .map(|i| (points[i] + points[(i + 1) % points.len()]) / 2.0)
                    .find(|&middle| in_a_room(middle))
                    .map(|middle| (item.element, middle)),
                _ => None,
            })
            .unwrap();
        assert_eq!(drawing.hit(edge, 0.01, |_| true), door);
    }

    #[test]
    fn the_underlays_bound_a_level_that_draws_nothing_else() {
        let project = crate::sample::house();
        let site = &project.site;
        let drawing =
            |level: &crate::model::Level| crate::plan::drawing(level, crate::plan::Symbols::French);
        // The site draws its fences and objects: its underlay, larger, is left out.
        let (low, high) = drawing(site).bounds().unwrap();
        let underlay = &site.underlays[0];
        let sheet_low = underlay.centre - underlay.size / 2.0;
        assert!(
            low.x > sheet_low.x || low.y > sheet_low.y,
            "{low} {sheet_low}"
        );
        // The underlay alone: its sheet.
        let alone = crate::model::Level {
            underlays: site.underlays.clone(),
            ..crate::model::Level::default()
        };
        let (low, high_alone) = drawing(&alone).bounds().unwrap();
        assert!(low.distance(sheet_low) < 1e-9, "{low} {sheet_low}");
        assert!(high_alone.distance(underlay.centre + underlay.size / 2.0) < 1e-9);
        assert_ne!(high_alone, high);
        // Nothing at all.
        assert_eq!(drawing(&crate::model::Level::default()).bounds(), None);
    }

    #[test]
    fn an_arc_is_bounded_by_what_it_draws() {
        use crate::units::Angle;
        let quarter = super::Drawing {
            items: vec![super::Item {
                family: Family::Openings,
                element: None,
                primitive: Primitive::Arc {
                    centre: DVec2::ZERO,
                    radius: 1.0,
                    start: Angle::degrees(90.0),
                    sweep: Angle::degrees(-90.0),
                    width: super::Size::Points(1.0),
                },
                selects: true,
            }],
        };
        let (low, high) = quarter.bounds().unwrap();
        assert!(
            low.distance(DVec2::ZERO) < 1e-9 && high.distance(DVec2::ONE) < 1e-9,
            "{low} {high}"
        );
    }
}
