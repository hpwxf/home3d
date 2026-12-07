//! A level's drawing (journal/D-007): underlays, rooms, slab openings, walls joined and cut by their openings,
//! objects, roofs and dimension lines.

use glam::DVec2;

use crate::geometry::Polygon;
use crate::model::{Level, Measurement, Opening, Wall};
use crate::units::Angle;

use super::drawing::{Anchor, Drawing, Layer, Primitive, Size};
use super::joins::footprints;
use super::label::pole;
use super::shapes::{Shape, difference};

/// Thin lines: outlines and hairlines.
const HAIRLINE: Size = Size::Points(1.0);
/// A room's name and area.
const ROOM_TEXT: Size = Size::Points(12.0);
/// An object's name.
const OBJECT_TEXT: Size = Size::Points(9.0);
/// A dimension's value.
const DIMENSION_TEXT: Size = Size::Points(10.0);
/// How far a cut reaches beyond a wall's faces, metres, so that it cuts through.
const CUT_MARGIN: f64 = 0.01;
/// How far a dimension's extension lines run past its line, metres.
const EXTENSION_OVERSHOOT: f64 = 0.1;
/// Half the length of a dimension's tick, metres.
const TICK: f64 = 0.07;
/// How precisely a room's label is placed, metres.
const LABEL_PRECISION: f64 = 0.01;

/// The drawing of `level`.
#[must_use]
pub fn drawing(level: &Level) -> Drawing {
    let mut drawing = Drawing::default();
    underlays(&mut drawing, level);
    rooms(&mut drawing, level);
    for hole in &level.slab_openings {
        drawing.push(
            Layer::SlabOpenings,
            Some(hole.id),
            dashed(hole.outline.points().to_vec()),
        );
    }
    walls(&mut drawing, level);
    objects(&mut drawing, level);
    for roof in &level.roofs {
        drawing.push(
            Layer::Roofs,
            Some(roof.id),
            dashed(roof.outline.points().to_vec()),
        );
    }
    for measurement in &level.measurements {
        dimension(&mut drawing, measurement);
    }
    drawing
}

fn underlays(drawing: &mut Drawing, level: &Level) {
    for underlay in &level.underlays {
        drawing.push(
            Layer::Underlays,
            Some(underlay.id),
            Primitive::Image {
                file: underlay.image.clone(),
                centre: underlay.centre,
                size: underlay.size,
                rotation: underlay.rotation,
                opacity: underlay.opacity.clamp(0.0, 1.0),
            },
        );
    }
}

/// Each room's floor, then its name and area at its pole of inaccessibility.
fn rooms(drawing: &mut Drawing, level: &Level) {
    for room in &level.rooms {
        let outline = room.outline.points().to_vec();
        for shape in difference(std::slice::from_ref(&outline), &[]) {
            drawing.push(Layer::Rooms, Some(room.id), Primitive::fill(shape));
        }
        drawing.push(
            Layer::Rooms,
            Some(room.id),
            Primitive::line(outline.clone(), true, HAIRLINE),
        );
        let Some(at) = pole(&[&outline], LABEL_PRECISION) else {
            continue;
        };
        let area = format!("{:.1} m²", room.area());
        let text = if room.name.is_empty() {
            area
        } else {
            format!("{}\n{area}", room.name)
        };
        drawing.push(
            Layer::Rooms,
            Some(room.id),
            Primitive::Text {
                at,
                text,
                height: ROOM_TEXT,
                rotation: Angle::radians(0.0),
                anchor: Anchor::Centre,
            },
        );
    }
}

/// Each wall's footprint less its openings, then the outline of all of them merged, without seams between walls.
/// Openings are drawn as their cut's outline until their symbols exist.
fn walls(drawing: &mut Drawing, level: &Level) {
    let footprints = footprints(&level.walls);
    let mut regions = Vec::with_capacity(footprints.len());
    let mut cuts = Vec::new();
    for footprint in &footprints {
        let Some(wall) = level.wall(footprint.wall) else {
            continue;
        };
        let region = footprint.outline().points().to_vec();
        let own: Vec<Vec<DVec2>> = level
            .openings
            .iter()
            .filter(|opening| opening.wall == wall.id)
            .filter_map(|opening| cut(wall, opening))
            .collect();
        for shape in difference(std::slice::from_ref(&region), &own) {
            drawing.push(Layer::Walls, Some(wall.id), Primitive::fill(shape));
        }
        regions.push(region);
        cuts.extend(own);
    }
    for shape in difference(&regions, &cuts) {
        for contour in shape.contours() {
            drawing.push(
                Layer::Walls,
                None,
                Primitive::line(contour.to_vec(), true, HAIRLINE),
            );
        }
    }
    for opening in &level.openings {
        let Some(outline) = level.wall(opening.wall).and_then(|wall| cut(wall, opening)) else {
            continue;
        };
        drawing.push(
            Layer::Openings,
            Some(opening.id),
            Primitive::line(outline, true, HAIRLINE),
        );
    }
}

/// The rectangle an opening cuts through its wall, in plan, a little beyond both faces.
fn cut(wall: &Wall, opening: &Opening) -> Option<Vec<DVec2>> {
    let extent = opening.extent()?;
    let (along, across) = (wall.direction(), wall.direction().perp());
    let half = wall.thickness.in_metres() / 2.0 + CUT_MARGIN;
    let start = wall.start + along * extent.start.in_metres();
    let end = start + along * extent.width.in_metres();
    Some(vec![
        start - across * half,
        end - across * half,
        end + across * half,
        start + across * half,
    ])
}

/// Each object's box from above, and its name.
fn objects(drawing: &mut Drawing, level: &Level) {
    for object in &level.objects {
        let centre = object.position.truncate();
        let half = object.size.truncate() / 2.0;
        let turn = DVec2::from_angle(object.rotation.in_radians());
        let corners: Vec<DVec2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .map(|(x, y)| centre + turn.rotate(DVec2::new(x, y) * half))
            .collect();
        if Polygon::new(corners.clone()).area() > 0.0 {
            drawing.push(
                Layer::Objects,
                Some(object.id),
                Primitive::fill(Shape {
                    outline: corners.clone(),
                    holes: Vec::new(),
                }),
            );
        }
        drawing.push(
            Layer::Objects,
            Some(object.id),
            Primitive::line(corners, true, HAIRLINE),
        );
        if !object.name.is_empty() {
            drawing.push(
                Layer::Objects,
                Some(object.id),
                Primitive::Text {
                    at: centre,
                    text: object.name.clone(),
                    height: OBJECT_TEXT,
                    rotation: Angle::radians(0.0),
                    anchor: Anchor::Centre,
                },
            );
        }
    }
}

/// A dimension: extension lines from the measured points past the dimension line, the line at its offset, a tick at
/// each end, and the value above the line's middle, upright.
fn dimension(drawing: &mut Drawing, measurement: &Measurement) {
    let (a, b) = (measurement.start.truncate(), measurement.end.truncate());
    let along = (b - a).normalize_or_zero();
    if along == DVec2::ZERO {
        return;
    }
    let normal = along.perp();
    let offset = measurement.offset.in_metres();
    let (line_a, line_b) = (a + normal * offset, b + normal * offset);
    let id = Some(measurement.id);
    if offset.abs() > 0.0 {
        let past = normal * EXTENSION_OVERSHOOT * offset.signum();
        for (from, to) in [(a, line_a), (b, line_b)] {
            drawing.push(
                Layer::Dimensions,
                id,
                Primitive::line(vec![from, to + past], false, HAIRLINE),
            );
        }
    }
    drawing.push(
        Layer::Dimensions,
        id,
        Primitive::line(vec![line_a, line_b], false, HAIRLINE),
    );
    let slash = (along + normal).normalize() * TICK;
    for end in [line_a, line_b] {
        drawing.push(
            Layer::Dimensions,
            id,
            Primitive::line(vec![end - slash, end + slash], false, Size::Points(2.0)),
        );
    }
    drawing.push(
        Layer::Dimensions,
        id,
        Primitive::Text {
            at: (line_a + line_b) / 2.0,
            text: format!("{:.2}", measurement.length().in_metres()),
            height: DIMENSION_TEXT,
            rotation: upright(along.to_angle()),
            anchor: Anchor::Bottom,
        },
    );
}

/// The angle turned by half a turn when needed so that text along it reads left to right; `angle` within a turn
/// of zero, as `DVec2::to_angle` gives it.
fn upright(angle: f64) -> Angle {
    use std::f64::consts::{FRAC_PI_2, PI};
    Angle::radians(if angle > FRAC_PI_2 + 1e-9 {
        angle - PI
    } else if angle <= -FRAC_PI_2 + 1e-9 {
        angle + PI
    } else {
        angle
    })
}

fn dashed(points: Vec<DVec2>) -> Primitive {
    Primitive::Line {
        points,
        closed: true,
        width: HAIRLINE,
        dashed: true,
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{drawing, upright};
    use crate::Id;
    use crate::geometry::Polygon;
    use crate::model::Level;
    use crate::plan::drawing::{Anchor, Layer, Primitive};
    use crate::units::Length;

    fn texts(layer: Layer, level: &crate::model::Level) -> Vec<(DVec2, String)> {
        drawing(level)
            .on(layer)
            .filter_map(|item| match &item.primitive {
                Primitive::Text { at, text, .. } => Some((*at, text.clone())),
                _ => None,
            })
            .collect()
    }

    fn filled_area(layer: Layer, level: &crate::model::Level) -> f64 {
        drawing(level)
            .on(layer)
            .filter_map(|item| match &item.primitive {
                Primitive::Fill { shape, .. } => Some(shape.area()),
                _ => None,
            })
            .sum()
    }

    #[test]
    fn the_ground_floor_draws_its_walls_cut_by_their_openings() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        // The outer walls are 9 × 7 m, 0.25 thick around the axis; the inner wall 0.1 thick; two openings cut.
        let walls = filled_area(Layer::Walls, ground);
        let solid: f64 = crate::plan::footprints(&ground.walls)
            .iter()
            .map(|f| f.outline().area())
            .sum();
        let openings: f64 = ground
            .openings
            .iter()
            .map(|o| {
                let wall = ground.wall(o.wall).unwrap();
                o.extent().unwrap().width.in_metres() * wall.thickness.in_metres()
            })
            .sum();
        assert!(
            (walls - (solid - openings)).abs() < 1e-4,
            "{walls} {solid} {openings}"
        );
        // The merged outline, without seams: the door and the window open both rooms to the outside, so one
        // contour runs around everything; closed, the walls show the outside and each room.
        let outlines = |level: &crate::model::Level| {
            drawing(level)
                .on(Layer::Walls)
                .filter(|item| item.element.is_none())
                .count()
        };
        assert_eq!(outlines(ground), 1);
        let closed = crate::model::Level {
            openings: Vec::new(),
            ..ground.clone()
        };
        assert_eq!(outlines(&closed), 3);
    }

    #[test]
    fn rooms_are_labelled_inside_with_their_area() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let labels = texts(Layer::Rooms, ground);
        assert_eq!(labels.len(), ground.rooms.len());
        for (room, (at, text)) in ground.rooms.iter().zip(&labels) {
            let (low, high) = room.outline.bounds().unwrap();
            assert!(at.cmpge(low).all() && at.cmple(high).all(), "{at}");
            assert!(text.starts_with(&room.name), "{text}");
            assert!(text.ends_with(&format!("{:.1} m²", room.area())), "{text}");
        }
    }

    /// The dimensions' values: where, the text, its rotation and anchor.
    fn values(level: &crate::model::Level) -> Vec<(DVec2, String, f64, Anchor)> {
        drawing(level)
            .on(Layer::Dimensions)
            .filter_map(|item| match &item.primitive {
                Primitive::Text {
                    at,
                    text,
                    rotation,
                    anchor,
                    ..
                } => Some((*at, text.clone(), rotation.in_radians(), *anchor)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_dimension_has_its_value_above_its_line() {
        let project = crate::sample::house();
        let mut ground = project.storeys[0].level.clone();
        let [(at, value, rotation, anchor)] = &values(&ground)[..] else {
            panic!()
        };
        assert_eq!(value, "9.00");
        // 9 m along the south wall, 0.8 m below it; the text's bottom on the line, read left to right.
        assert!(at.distance(DVec2::new(4.5, -0.8)) < 1e-9, "{at}");
        assert_eq!((*anchor, *rotation), (Anchor::Bottom, 0.0));
        let lines = drawing(&ground)
            .on(Layer::Dimensions)
            .filter(|item| matches!(item.primitive, Primitive::Line { .. }))
            .count();
        assert_eq!(lines, 5, "two extension lines, the line, two ticks");
        // Measured from east to west, its offset to the left of that, south: the same line, the text still upright.
        let measurement = &mut ground.measurements[0];
        std::mem::swap(&mut measurement.start, &mut measurement.end);
        measurement.offset = Length::metres(0.8);
        let [(at, _, rotation, anchor)] = &values(&ground)[..] else {
            panic!()
        };
        assert!(at.distance(DVec2::new(4.5, -0.8)) < 1e-9, "{at}");
        assert_eq!(*anchor, Anchor::Bottom);
        assert!(rotation.abs() < 1e-12, "{rotation}");
    }

    #[test]
    fn an_empty_level_draws_nothing() {
        let drawing = drawing(&Level::default());
        assert_eq!(drawing.items, []);
        assert_eq!(drawing.bounds(), None);
    }

    #[test]
    fn degenerate_elements_are_left_out() {
        let project = crate::sample::house();
        let mut ground = project.storeys[0].level.clone();
        let walls = ground.walls.len();
        // A wall of no length, a room of two points, an opening of no width, a dimension of no length.
        let mut stub = ground.walls[0].clone();
        stub.id = Id::from_u128(1);
        stub.end = stub.start;
        ground.walls.push(stub);
        ground.rooms[0].outline = Polygon::new(vec![DVec2::ZERO, DVec2::X]);
        ground.openings[0].outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(0.0, 2.0));
        ground.measurements[0].end = ground.measurements[0].start;
        let drawing = drawing(&ground);
        let fills = |layer| {
            drawing
                .on(layer)
                .filter(|item| matches!(item.primitive, Primitive::Fill { .. }))
                .filter_map(|item| item.element)
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(
            fills(Layer::Walls).len(),
            walls,
            "the stub has no footprint"
        );
        assert!(!fills(Layer::Rooms).contains(&ground.rooms[0].id));
        assert_eq!(drawing.on(Layer::Dimensions).count(), 0);
    }

    #[test]
    fn text_stays_upright() {
        use std::f64::consts::{FRAC_PI_2, PI};
        assert!((upright(PI).in_radians()).abs() < 1e-12);
        assert!((upright(-FRAC_PI_2).in_radians() - FRAC_PI_2).abs() < 1e-12);
        assert!((upright(FRAC_PI_2).in_radians() - FRAC_PI_2).abs() < 1e-12);
        assert!((upright(0.3).in_radians() - 0.3).abs() < 1e-12);
    }

    #[test]
    fn every_level_of_the_sample_draws() {
        let project = crate::sample::house();
        for level in project.levels() {
            let drawing = drawing(level);
            assert!(drawing.bounds().is_some());
            for item in &drawing.items {
                if let Primitive::Fill { triangles, .. } = &item.primitive {
                    assert_ne!(triangles.indices.len(), 0);
                    assert_eq!(triangles.indices.len() % 3, 0);
                }
            }
        }
    }

    proptest::proptest! {
        #[test]
        fn upright_text_reads_left_to_right(angle in -std::f64::consts::PI..=std::f64::consts::PI) {
            use std::f64::consts::{FRAC_PI_2, PI};
            let turned = upright(angle).in_radians();
            proptest::prop_assert!(turned > -FRAC_PI_2 - 1e-9 && turned <= FRAC_PI_2 + 1e-9, "{turned}");
            // The same line: a whole number of half turns away.
            let halves = (angle - turned) / PI;
            proptest::prop_assert!((halves - halves.round()).abs() < 1e-9, "{halves}");
        }
    }
}
