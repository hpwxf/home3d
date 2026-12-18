//! A level's drawing (journal/D-007): underlays, rooms, slab openings, stairs, walls joined and cut by their openings,
//! objects, roofs, dimension lines and free texts.

use glam::DVec2;

use crate::Id;
use crate::geometry::Polygon;
use crate::library::{Library, PlanSymbol};
use crate::model::{AssetRef, Level, Measurement, Opening, Wall};
use crate::units::Angle;

use super::drawing::{Anchor, Drawing, Family, Primitive, Size};
use super::joins::footprints;
use super::label::pole;
use super::shapes::{Shape, difference};
use super::symbols::Symbols;

/// Thin lines: outlines and hairlines.
const HAIRLINE: Size = Size::Points(1.0);
/// A riser between two floors of a split level: heavier than a room's outline, which it runs along.
const RISER: Size = Size::Points(2.0);
/// A room's name and area.
const ROOM_TEXT: Size = Size::Points(12.0);
/// An object's name.
const OBJECT_TEXT: Size = Size::Points(9.0);
/// A dimension's value.
const DIMENSION_TEXT: Size = Size::Points(10.0);
/// Identifiers: small, they sit on the elements.
const IDENTIFIER_TEXT: Size = Size::Points(8.0);
/// Below a room's label (two lines of `ROOM_TEXT` centred on its point) with a margin, output points.
const ROOM_LABEL_BELOW: u16 = 14;
/// Below an object's name (a line of `OBJECT_TEXT` centred on its point) with a margin, output points.
const OBJECT_LABEL_BELOW: u16 = 6;
/// How far a cut reaches beyond a wall's faces, metres, so that it cuts through.
const CUT_MARGIN: f64 = 0.01;
/// How far a dimension's extension lines run past its line, metres.
const EXTENSION_OVERSHOOT: f64 = 0.1;
/// Half the length of a dimension's tick, metres.
const TICK: f64 = 0.07;
/// How precisely a room's label is placed, metres.
const LABEL_PRECISION: f64 = 0.01;

/// The voids the stairs of `below`, the level under the one drawn, open in that level's floor (journal/D-003, R3),
/// dashed with its slab openings: derived from the stairs, never stored, so of no element of the level drawn, which
/// a tap does not select. The 3D view cuts the same voids (`solid::slab`).
pub fn stair_voids(drawing: &mut Drawing, below: &Level) {
    for stair in &below.stairs {
        for shape in super::stair_footprint(stair) {
            drawing.push(Family::SlabOpenings, None, dashed(shape.outline));
        }
    }
}

/// The drawing of `level`, its doors and windows in the convention `symbols`, its objects as their boxes, as
/// [`drawing_in`] says.
#[must_use]
pub fn drawing(level: &Level, symbols: Symbols) -> Drawing {
    drawing_in(level, symbols, &Library::default())
}

/// The drawing of `level`, its doors and windows in the convention `symbols`, its objects of our assets as `library`
/// says they are drawn (a circle for a crown or a light, journal/D-011), the others as their boxes. Its words and numbers (a room's area, a dimension) are in the thread's language (`h3d_l10n::install`), English
/// where none is installed: a caller keeping the drawing draws it again when the language changes.
#[must_use]
pub fn drawing_in(level: &Level, symbols: Symbols, library: &Library) -> Drawing {
    let mut drawing = Drawing::default();
    underlays(&mut drawing, level);
    rooms(&mut drawing, level);
    for hole in &level.slab_openings {
        drawing.push(
            Family::SlabOpenings,
            Some(hole.id),
            dashed(hole.outline.points().to_vec()),
        );
    }
    for stair in &level.stairs {
        super::stairs::symbol(&mut drawing, stair);
    }
    walls(&mut drawing, level);
    for opening in &level.openings {
        if let Some(wall) = level.wall(opening.wall) {
            super::symbols::opening(&mut drawing, wall, opening, symbols);
        }
    }
    objects(&mut drawing, level, library);
    for roof in &level.roofs {
        drawing.push(
            Family::Roofs,
            Some(roof.id),
            dashed(roof.outline.points().to_vec()),
        );
    }
    // Roof windows by their outline seen from above, solid, over their roof's dashed line, as panels are (journal/
    // D-007, R9).
    for window in level.roofs.iter().flat_map(|roof| &roof.windows) {
        drawing.push(
            Family::Roofs,
            Some(window.id),
            Primitive::Line {
                points: window.outline.iter().map(|p| p.truncate()).collect(),
                closed: true,
                width: HAIRLINE,
                dashed: false,
            },
        );
    }
    // Windows placed on a slope likewise, their outline from the slope's frame (lot 9l).
    for roof in &level.roofs {
        for (side, window) in roof
            .sides
            .iter()
            .enumerate()
            .flat_map(|(k, side)| side.windows.iter().map(move |window| (k, window)))
        {
            if let Some(corners) = crate::roofing::window_outline(roof, side, window) {
                drawing.push(
                    Family::Roofs,
                    Some(window.id),
                    Primitive::Line {
                        points: corners.iter().map(|p| p.truncate()).collect(),
                        closed: true,
                        width: HAIRLINE,
                        dashed: false,
                    },
                );
            }
        }
    }
    // Panels (solar panels) by their face's outline seen from above, solid, over the roofs' dashed lines (journal/
    // D-007, R8).
    for panel in &level.panels {
        drawing.push(
            Family::Roofs,
            Some(panel.id),
            Primitive::Line {
                points: panel.face.iter().map(|p| p.truncate()).collect(),
                closed: true,
                width: HAIRLINE,
                dashed: false,
            },
        );
    }
    for measurement in &level.measurements {
        dimension(&mut drawing, measurement);
    }
    texts(&mut drawing, level);
    identifiers(&mut drawing, level);
    drawing
}

/// Each wall's, opening's, room's and object's short identifier, on its axis, its middle, below its label or at its
/// centre.
fn identifiers(drawing: &mut Drawing, level: &Level) {
    let mut label = |id: Id, at: DVec2, anchor: Anchor| {
        drawing.push(
            Family::Identifiers,
            Some(id),
            Primitive::Text {
                at,
                text: id.short(),
                height: IDENTIFIER_TEXT,
                rotation: Angle::radians(0.0),
                anchor,
            },
        );
    };
    for wall in &level.walls {
        label(wall.id, (wall.start + wall.end) / 2.0, Anchor::Centre);
    }
    for opening in &level.openings {
        let (Some(wall), Some(extent)) = (level.wall(opening.wall), opening.extent()) else {
            continue;
        };
        let middle = extent.start.in_metres() + extent.width.in_metres() / 2.0;
        label(
            opening.id,
            wall.start + wall.direction() * middle,
            Anchor::Centre,
        );
    }
    for room in &level.rooms {
        if let Some(at) = pole(&[room.outline.points()], LABEL_PRECISION) {
            // Under the room's name and area, two lines centred on the same point.
            label(room.id, at, Anchor::Under(ROOM_LABEL_BELOW));
        }
    }
    for object in &level.objects {
        // Under the object's name, centred on its centre.
        label(
            object.id,
            object.position.truncate(),
            Anchor::Under(OBJECT_LABEL_BELOW),
        );
    }
}

fn underlays(drawing: &mut Drawing, level: &Level) {
    for underlay in &level.underlays {
        drawing.push(
            Family::Underlays,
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

/// Each room's floor, then its name and area at its pole of inaccessibility, its floor offset beside the area; then
/// the risers of a split level, each with its room (journal/D-007, R12).
fn rooms(drawing: &mut Drawing, level: &Level) {
    for room in &level.rooms {
        let outline = room.outline.points().to_vec();
        for shape in difference(std::slice::from_ref(&outline), &[]) {
            drawing.push(Family::Rooms, Some(room.id), Primitive::fill(shape));
        }
        drawing.push(
            Family::Rooms,
            Some(room.id),
            Primitive::line(outline.clone(), true, HAIRLINE),
        );
        let Some(at) = pole(&[&outline], LABEL_PRECISION) else {
            continue;
        };
        // In the thread's language: its decimal separator (journal/D-017).
        let area = h3d_l10n::number(room.area(), 1);
        // A split level's floor, on the area's line so that the label keeps its two (lot 9x).
        let area = if room.floor_offset == crate::units::Length::ZERO {
            h3d_l10n::t!("drawing-area", area = area)
        } else {
            h3d_l10n::t!(
                "drawing-area-offset",
                area = area,
                offset = h3d_l10n::signed(room.floor_offset.in_metres(), 2)
            )
        };
        let text = if room.name.is_empty() {
            area
        } else {
            format!("{}\n{area}", room.name)
        };
        drawing.push(
            Family::Rooms,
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
    for riser in crate::floors::risers(level) {
        drawing.push(
            Family::Rooms,
            Some(riser.room),
            Primitive::line(vec![riser.from, riser.to], false, RISER),
        );
    }
}

/// Each wall's footprint less its openings and the neighbours' reaching into it, then the outline of all of them
/// merged, without seams between walls.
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
            .filter(|opening| opening.wall == wall.id && opening.lies_along(wall))
            .filter_map(|opening| cut(wall, opening))
            .collect();
        // A neighbour's opening cuts this wall too, between that neighbour's faces (a long mitre in front of it), as
        // the merged outline and the 3D view are cut (journal/D-008, R4).
        let theirs = level
            .openings
            .iter()
            .filter(|opening| opening.wall != wall.id)
            .filter_map(|opening| {
                let owner = level.wall(opening.wall)?;
                flush(owner, opening).filter(|_| opening.lies_along(owner))
            });
        let cuts_here: Vec<Vec<DVec2>> = own.iter().cloned().chain(theirs).collect();
        for shape in difference(std::slice::from_ref(&region), &cuts_here) {
            drawing.push(Family::Walls, Some(wall.id), Primitive::fill(shape));
        }
        regions.push(region);
        cuts.extend(own);
    }
    for shape in difference(&regions, &cuts) {
        for contour in shape.contours() {
            let contour = unrepeated(contour);
            if contour.len() >= 3 {
                drawing.push(
                    Family::Walls,
                    None,
                    Primitive::line(contour, true, HAIRLINE),
                );
            }
        }
    }
}

/// Closer than this, metres, two points of the walls' merged outline in a row are one: two walls' footprints work out
/// the corner they share each on its side, nanometres apart, and the booleans keep both, a stretch so short that a
/// front end's stroke has no direction for it (the user's check of 11b: a spike running off the plan).
const REPEATED: f64 = 1e-6;

/// The closed `contour` without points repeated in a row within [`REPEATED`], the first kept, nor tails of no width:
/// a point the outline turns back from along the line it came by (within [`REPEATED`]), where a wall's corner touches
/// another's face.
fn unrepeated(contour: &[DVec2]) -> Vec<DVec2> {
    let mut points: Vec<DVec2> = contour.to_vec();
    loop {
        let n = points.len();
        if n < 3 {
            return points;
        }
        let repeated = (0..n).find(|&k| points[k].distance(points[(k + 1) % n]) < REPEATED);
        let tail = || {
            (0..n).find(|&k| {
                let (before, at, after) = (points[(k + n - 1) % n], points[k], points[(k + 1) % n]);
                let (came, goes) = (at - before, after - at);
                came.dot(goes) < 0.0 && came.normalize().perp_dot(goes).abs() < REPEATED
            })
        };
        match repeated.or_else(tail) {
            Some(k) => {
                points.remove(k);
            }
            None => return points,
        }
    }
}

/// The rectangle an opening cuts between its wall's faces, in plan: what it takes of a neighbour reaching into it.
pub(crate) fn flush(wall: &Wall, opening: &Opening) -> Option<Vec<DVec2>> {
    let extent = opening.extent()?;
    let (along, across) = (wall.direction(), wall.direction().perp());
    let half = wall.thickness.in_metres() / 2.0;
    let start = wall.start + along * extent.start.in_metres();
    let end = start + along * extent.width.in_metres();
    Some(vec![
        start - across * half,
        end - across * half,
        end + across * half,
        start + across * half,
    ])
}

/// The rectangle an opening cuts through its wall, in plan, a little beyond both faces.
pub(crate) fn cut(wall: &Wall, opening: &Opening) -> Option<Vec<DVec2>> {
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

/// How many sides the circle a round object is drawn as has.
const ROUND_SIDES: u32 = 32;

/// Each object's box from above, or the ellipse it holds when `library` says the asset is round, and its name.
fn objects(drawing: &mut Drawing, level: &Level, library: &Library) {
    for object in &level.objects {
        // A tilted object's box seen from above (lot 9t): as wide, its depth what its tilt leaves of it.
        let (centre, half) = object.footprint();
        let turn = DVec2::from_angle(object.rotation.in_radians());
        let round = matches!(&object.asset, Some(AssetRef::Library(name))
            if library.get(name).is_some_and(|asset| asset.metadata.symbol == PlanSymbol::Round));
        let shape: Vec<DVec2> = if round {
            (0..ROUND_SIDES)
                .map(|i| {
                    DVec2::from_angle(f64::from(i) * std::f64::consts::TAU / f64::from(ROUND_SIDES))
                })
                .collect()
        } else {
            vec![
                DVec2::new(-1.0, -1.0),
                DVec2::new(1.0, -1.0),
                DVec2::new(1.0, 1.0),
                DVec2::new(-1.0, 1.0),
            ]
        };
        let corners: Vec<DVec2> = shape
            .into_iter()
            .map(|p| centre + turn.rotate(p * half))
            .collect();
        if Polygon::new(corners.clone()).area() > 0.0 {
            drawing.push(
                Family::Objects,
                Some(object.id),
                Primitive::fill(Shape {
                    outline: corners.clone(),
                    holes: Vec::new(),
                }),
            );
        }
        drawing.push(
            Family::Objects,
            Some(object.id),
            Primitive::line(corners, true, HAIRLINE),
        );
        if !object.name.is_empty() {
            drawing.push(
                Family::Objects,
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
    dimension_line(
        drawing,
        Some(measurement.id),
        measurement.start.truncate(),
        measurement.end.truncate(),
        measurement.offset.in_metres(),
    );
}

/// A dimension from `a` to `b` in plan, its line `offset` metres to the left of `a` → `b` (to the right when
/// negative), its extension lines, ticks and value in metres: a measurement's, or one generated (the façades'
/// chains), tied to `element` when it is one's.
pub(super) fn dimension_line(
    drawing: &mut Drawing,
    element: Option<Id>,
    a: DVec2,
    b: DVec2,
    offset: f64,
) {
    let along = (b - a).normalize_or_zero();
    if along == DVec2::ZERO {
        return;
    }
    let normal = along.perp();
    let (line_a, line_b) = (a + normal * offset, b + normal * offset);
    let id = element;
    if offset.abs() > 0.0 {
        let past = normal * EXTENSION_OVERSHOOT * offset.signum();
        for (from, to) in [(a, line_a), (b, line_b)] {
            drawing.push(
                Family::Dimensions,
                id,
                Primitive::line(vec![from, to + past], false, HAIRLINE),
            );
        }
    }
    drawing.push(
        Family::Dimensions,
        id,
        Primitive::line(vec![line_a, line_b], false, HAIRLINE),
    );
    let slash = (along + normal).normalize() * TICK;
    for end in [line_a, line_b] {
        drawing.push(
            Family::Dimensions,
            id,
            Primitive::line(vec![end - slash, end + slash], false, Size::Points(2.0)),
        );
    }
    drawing.push(
        Family::Dimensions,
        id,
        Primitive::Text {
            at: (line_a + line_b) / 2.0,
            text: h3d_l10n::number(a.distance(b), 2),
            height: DIMENSION_TEXT,
            rotation: upright(along.to_angle()),
            anchor: Anchor::Bottom,
        },
    );
}

/// Each free text (lot 9q), centred on its point, its capitals as high as it says in the plan's metres, so that it
/// keeps its size beside what it names at every zoom and print scale; turned as it says, kept upright.
fn texts(drawing: &mut Drawing, level: &Level) {
    for text in &level.texts {
        // Within a turn of zero first, as `upright` wants it.
        let turn = DVec2::from_angle(text.rotation.in_radians()).to_angle();
        drawing.push(
            Family::Texts,
            Some(text.id),
            Primitive::Text {
                at: text.position,
                text: text.content.clone(),
                // The model gives its letters' height, the drawing a line's: the font's em, a capital 0.7 of it.
                height: Size::Metres(text.size.in_metres() / super::drawing::CAP_HEIGHT),
                rotation: upright(turn),
                anchor: Anchor::Centre,
            },
        );
    }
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
    use glam::{DVec2, DVec3};

    use super::{drawing, upright};
    use crate::Id;
    use crate::geometry::Polygon;
    use crate::model::Level;
    use crate::plan::Symbols;
    use crate::plan::drawing::{Anchor, Family, Primitive};
    use crate::units::Length;

    fn texts(family: Family, level: &crate::model::Level) -> Vec<(DVec2, String)> {
        drawing(level, Symbols::French)
            .on(family)
            .filter_map(|item| match &item.primitive {
                Primitive::Text { at, text, .. } => Some((*at, text.clone())),
                _ => None,
            })
            .collect()
    }

    fn filled_area(family: Family, level: &crate::model::Level) -> f64 {
        drawing(level, Symbols::French)
            .on(family)
            .filter_map(|item| match &item.primitive {
                Primitive::Fill { shape, .. } => Some(shape.area()),
                _ => None,
            })
            .sum()
    }

    #[test]
    fn the_walls_merged_outline_repeats_no_point() {
        // The user's check of 11b (the sample's first floor, its east wall pushed into a bay, Close the gables then
        // putting a wall under the bay's ends): the booleans gave a point twice, 15 nm apart, which the front end's
        // stroke turned into a spike running off the plan.
        let wall = |id: u128, start: [f64; 2], end: [f64; 2]| crate::model::Wall {
            id: Id::from_u128(id),
            start: DVec2::from(start),
            end: DVec2::from(end),
            thickness: Length::metres(0.25),
            height_start: Length::metres(2.3),
            height_end: Length::metres(2.3),
            materials: crate::model::WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        };
        let level = Level {
            walls: vec![
                wall(1, [0.0, 0.0], [9.0, 0.0]),
                wall(
                    2,
                    [9.0, 0.0],
                    [10.694_152_832_031_25, 3.416_567_325_592_041],
                ),
                wall(
                    3,
                    [10.694_152_832_031_25, 3.416_567_325_592_041],
                    [9.0, 7.0],
                ),
                wall(4, [9.0, 7.0], [0.0, 7.0]),
                wall(5, [0.0, 7.0], [0.0, 0.0]),
                wall(
                    6,
                    [9.0, 0.281_375_133_897_723_73],
                    [9.0, 6.707_543_468_330_525],
                ),
            ],
            ..Level::default()
        };
        let drawing = drawing(&level, Symbols::French);
        let outlines: Vec<&Vec<DVec2>> = drawing
            .items
            .iter()
            .filter(|item| item.family == Family::Walls && item.element.is_none())
            .filter_map(|item| match &item.primitive {
                Primitive::Line { points, .. } => Some(points),
                _ => None,
            })
            .collect();
        assert_ne!(outlines.len(), 0, "the walls merged outline");
        for points in outlines {
            let n = points.len();
            for k in 0..n {
                let (a, b, c) = (points[(k + n - 1) % n], points[k], points[(k + 1) % n]);
                assert!(a.distance(b) > 1e-6, "a point repeated: {points:?}");
                // No corner turning back on itself: its sides apart.
                assert!(
                    (a - b).normalize().angle_to((c - b).normalize()).abs() > 1e-3,
                    "{points:?}"
                );
            }
        }
    }

    #[test]
    fn a_round_asset_is_drawn_as_a_circle() {
        // A tree 4 m across: a crown in plan, its box's inscribed circle (journal/D-011).
        let (library, _) = crate::library::Library::read([(
            "garden/tree.glb".to_owned(),
            crate::testing::described_glb(r#"{"home3d":{"kind":"tree","symbol":"round"}}"#),
        )]);
        let level = crate::model::Level {
            objects: vec![crate::model::Object {
                id: crate::id::Id::from_u128(5),
                name: String::new(),
                asset: Some(crate::model::AssetRef::Library("tree".to_owned())),
                position: glam::DVec3::new(10.0, 10.0, 0.0),
                rotation: crate::units::Angle::degrees(30.0),
                size: glam::DVec3::new(4.0, 4.0, 6.0),
                tilt: crate::units::Angle::ZERO,
            }],
            ..crate::model::Level::default()
        };
        let outline = |library: &crate::library::Library| {
            super::drawing_in(&level, Symbols::French, library)
                .on(Family::Objects)
                .find_map(|item| match &item.primitive {
                    Primitive::Line { points, .. } => Some(points.clone()),
                    _ => None,
                })
                .expect("an outline")
        };
        let circle = outline(&library);
        assert!(circle.len() >= 24, "{} points", circle.len());
        assert!(
            circle
                .iter()
                .all(|p| (p.distance(DVec2::new(10.0, 10.0)) - 2.0).abs() < 1e-9)
        );
        // Without the library's word, its box.
        assert_eq!(outline(&crate::library::Library::default()).len(), 4);
        // A box 4 m by 2 m, turned 30°: the ellipse it holds, turned with it.
        let mut level = level;
        level.objects[0].size = glam::DVec3::new(4.0, 2.0, 6.0);
        let ellipse = super::drawing_in(&level, Symbols::French, &library)
            .on(Family::Objects)
            .find_map(|item| match &item.primitive {
                Primitive::Line { points, .. } => Some(points.clone()),
                _ => None,
            })
            .expect("an outline");
        let back = DVec2::from_angle(-30_f64.to_radians());
        for p in ellipse {
            let q = back.rotate(p - DVec2::new(10.0, 10.0));
            assert!(
                ((q.x / 2.0).powi(2) + (q.y / 1.0).powi(2) - 1.0).abs() < 1e-9,
                "{q}"
            );
        }
    }

    #[test]
    fn the_ground_floor_draws_its_walls_cut_by_their_openings() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        // The outer walls are 9 × 7 m, 0.25 thick around the axis; the inner wall 0.1 thick; two openings cut.
        let walls = filled_area(Family::Walls, ground);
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
            drawing(level, Symbols::French)
                .on(Family::Walls)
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
    fn a_panel_is_drawn_by_its_outline_and_selected_by_it() {
        let mut level = Level::default();
        let id = Id::from_u128(77);
        level.panels.push(crate::model::Panel {
            id,
            name: String::new(),
            face: vec![
                DVec3::new(1.0, 1.0, 2.0),
                DVec3::new(2.5, 1.0, 2.0),
                DVec3::new(2.5, 1.7, 2.4),
                DVec3::new(1.0, 1.7, 2.4),
            ],
            thickness: crate::units::Length::metres(0.045),
            materials: crate::model::PanelMaterials::default(),
        });
        let drawing = drawing(&level, Symbols::French);
        let lines: Vec<_> = drawing
            .items
            .iter()
            .filter(|item| item.element == Some(id) && item.family == Family::Roofs)
            .collect();
        assert_eq!(lines.len(), 1);
        let Primitive::Line { points, closed, .. } = &lines[0].primitive else {
            panic!("a line");
        };
        assert!(*closed);
        assert_eq!(points[2], DVec2::new(2.5, 1.7));
        assert_eq!(drawing.hit(DVec2::new(1.0, 1.35), 0.05, |_| true), Some(id));
    }

    #[test]
    fn a_roof_window_is_drawn_in_the_plan_and_selected_by_it() {
        // The sample's roof, given a window on its slope: drawn by its outline seen from above, on the roofs' family.
        let mut project = crate::sample::house();
        let level = project
            .storeys
            .iter_mut()
            .map(|storey| &mut storey.level)
            .find(|level| !level.roofs.is_empty())
            .expect("the sample's roof");
        let id = Id::from_u128(0x5c1);
        level.roofs[0].windows.push(crate::model::RoofWindow {
            id,
            name: String::new(),
            outline: vec![
                DVec3::new(2.0, 2.0, 3.0),
                DVec3::new(3.0, 2.0, 3.0),
                DVec3::new(3.0, 3.2, 3.6),
                DVec3::new(2.0, 3.2, 3.6),
            ],
            asset: None,
        });
        let drawing = drawing(level, Symbols::French);
        let lines: Vec<_> = drawing
            .items
            .iter()
            .filter(|item| item.element == Some(id) && item.family == Family::Roofs)
            .collect();
        assert_eq!(lines.len(), 1);
        let Primitive::Line { points, closed, .. } = &lines[0].primitive else {
            panic!("a line");
        };
        assert!(*closed);
        assert_eq!(points[2], DVec2::new(3.0, 3.2));
        // Its edge is the roof window's, inside the roof's outline: a tap on it selects the window.
        assert_eq!(drawing.hit(DVec2::new(2.5, 2.0), 0.02, |_| true), Some(id));
    }

    #[test]
    fn a_window_on_a_slope_is_drawn_in_the_plan_and_selected_by_it() {
        // A roof over 8 by 6 m, its side along y = 0 sloped at 35°, a window 2 m along it and 1 m up the slope.
        let mut roof = crate::roofing::over(
            Id::from_u128(9),
            crate::Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)),
            crate::Length::metres(2.5),
            &crate::roofing::RoofSettings {
                shape: crate::roofing::RoofShape::Gable,
                pitch: crate::Angle::degrees(35.0),
                overhang: crate::Length::metres(0.4),
                thickness: crate::Length::metres(0.25),
                turned: false,
                level_ridges: true,
            },
        );
        let id = Id::from_u128(0x5c2);
        roof.sides[0].windows.push(crate::model::SlopeWindow {
            id,
            name: String::new(),
            offset: DVec2::new(2.0, 1.0),
            size: DVec2::new(1.0, 1.0),
            asset: None,
        });
        let level = Level {
            roofs: vec![roof],
            ..Level::default()
        };
        let drawing = drawing(&level, Symbols::French);
        let lines: Vec<_> = drawing
            .items
            .iter()
            .filter(|item| item.element == Some(id) && item.family == Family::Roofs)
            .collect();
        assert_eq!(lines.len(), 1);
        let Primitive::Line { points, closed, .. } = &lines[0].primitive else {
            panic!("a line");
        };
        assert!(*closed);
        // Seen from above, a metre up the slope covers its cosine of the plan.
        let cos = 35f64.to_radians().cos();
        assert!(
            points[2].abs_diff_eq(DVec2::new(3.0, 2.0 * cos), 1e-12),
            "{}",
            points[2]
        );
        assert_eq!(drawing.hit(DVec2::new(2.5, cos), 0.02, |_| true), Some(id));
    }

    #[test]
    fn rooms_are_labelled_inside_with_their_area() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let labels = texts(Family::Rooms, ground);
        assert_eq!(labels.len(), ground.rooms.len());
        for (room, (at, text)) in ground.rooms.iter().zip(&labels) {
            let (low, high) = room.outline.bounds().unwrap();
            assert!(at.cmpge(low).all() && at.cmple(high).all(), "{at}");
            assert!(text.starts_with(&room.name), "{text}");
            assert!(text.ends_with(&format!("{:.1} m²", room.area())), "{text}");
        }
    }

    #[test]
    fn a_length_reads_with_a_comma_in_french() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let catalogue = h3d_l10n::Catalogue::built_in();
        h3d_l10n::install(catalogue.localizer(&["fr".parse().unwrap()]));
        let labels = texts(Family::Rooms, ground);
        let dimensions = values(ground);
        h3d_l10n::install(catalogue.localizer(&[]));
        let room = &ground.rooms[0];
        let area = format!("{:.1} m²", room.area()).replace('.', ",");
        assert!(labels[0].1.ends_with(&area), "{:?}", labels[0]);
        assert!(
            dimensions
                .iter()
                .all(|(_, text, ..)| text.contains(',') && !text.contains('.')),
            "{dimensions:?}"
        );
    }

    /// The dimensions' values: where, the text, its rotation and anchor.
    fn values(level: &crate::model::Level) -> Vec<(DVec2, String, f64, Anchor)> {
        drawing(level, Symbols::French)
            .on(Family::Dimensions)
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
        let lines = drawing(&ground, Symbols::French)
            .on(Family::Dimensions)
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
        let drawing = drawing(&Level::default(), Symbols::French);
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
        let drawing = drawing(&ground, Symbols::French);
        let fills = |family| {
            drawing
                .on(family)
                .filter(|item| matches!(item.primitive, Primitive::Fill { .. }))
                .filter_map(|item| item.element)
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(
            fills(Family::Walls).len(),
            walls,
            "the stub has no footprint"
        );
        assert!(!fills(Family::Rooms).contains(&ground.rooms[0].id));
        assert_eq!(drawing.on(Family::Dimensions).count(), 0);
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
    fn a_free_text_is_drawn_at_its_size_and_selected_by_it() {
        // Lot 9q: on its family, centred on its point, its letters as high as it says in the plan's metres, turned as
        // it says but upright; a tap on its letters selects it, a tap beside them does not.
        use crate::plan::drawing::Size;
        let mut level = Level::default();
        let id = Id::from_u128(91);
        level.texts.push(crate::model::Text {
            id,
            content: "Boiler\nroom".to_owned(),
            position: DVec2::new(2.0, 1.0),
            size: Length::metres(0.3),
            rotation: crate::units::Angle::degrees(270.0),
        });
        let drawing = drawing(&level, Symbols::French);
        let items: Vec<_> = drawing.on(Family::Texts).collect();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].element, Some(id));
        let Primitive::Text {
            at,
            text,
            height,
            rotation,
            anchor,
        } = &items[0].primitive
        else {
            panic!("a text");
        };
        assert_eq!((*at, text.as_str()), (DVec2::new(2.0, 1.0), "Boiler\nroom"));
        // Its capitals 0.3 m high: a line (the font's em) a cap height's ratio taller.
        assert_eq!(
            (*height, *anchor),
            (Size::Metres(0.3 / crate::plan::CAP_HEIGHT), Anchor::Centre)
        );
        // 270°, a quarter turn clockwise, reads top to bottom: upright, a quarter turn counter-clockwise.
        assert!(
            (rotation.in_radians() - std::f64::consts::FRAC_PI_2).abs() < 1e-12,
            "{rotation:?}"
        );
        // Turned upright, its six letters run up the plan from its centre (about 0.6 of a line each, 0.77 m for
        // half of them), its two lines across it (0.43 m either side).
        assert_eq!(drawing.hit(DVec2::new(2.0, 1.7), 0.01, |_| true), Some(id));
        assert_eq!(drawing.hit(DVec2::new(2.4, 1.0), 0.01, |_| true), Some(id));
        assert_eq!(drawing.hit(DVec2::new(3.0, 1.0), 0.01, |_| true), None);
        assert_eq!(drawing.hit(DVec2::new(2.0, 1.85), 0.01, |_| true), None);
        assert_eq!(
            drawing.hit(DVec2::new(2.0, 1.7), 0.01, |family| family != Family::Texts),
            None
        );
    }

    #[test]
    fn every_element_shows_its_identifier() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let shown = texts(Family::Identifiers, ground);
        let expected =
            ground.walls.len() + ground.openings.len() + ground.rooms.len() + ground.objects.len();
        assert_eq!(shown.len(), expected);
        let door = &ground.openings[0];
        assert!(
            shown.iter().any(|(_, text)| text == &door.id.short()),
            "{shown:?}"
        );
        // A room's identifier under its label, not over it.
        let room = ground.rooms[0].id;
        let under = drawing(ground, Symbols::French).on(Family::Identifiers).any(|item| {
            item.element == Some(room)
                && matches!(item.primitive, Primitive::Text { anchor: Anchor::Under(points), .. } if points > 0)
        });
        assert!(under);
    }

    #[test]
    fn every_level_of_the_sample_draws() {
        let project = crate::sample::house();
        for level in project.levels() {
            let drawing = drawing(level, Symbols::French);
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
