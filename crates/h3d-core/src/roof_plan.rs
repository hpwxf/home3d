//! A roof plan (journal/D-014, R-new-roofplan): the tops of a project's roofs seen from above, as a roofer's plan
//! draws them; their eaves and gables, ridges, hips and valleys in full lines, what lies under another roof's top
//! dashed.

use glam::DVec2;

use crate::model::Project;
use crate::plan::shapes::shapes_less;
use crate::plan::{Drawing, Family, Item, Primitive, Shape, Size};
use crate::solid::{HIDES, RoofTop, TopFace};

/// The lines' width: a hairline on screen, the roofs' pen on paper.
const HAIRLINE: Size = Size::Points(1.0);

/// Two points closer than this, metres, are one, and a line shorter is none: the overlay's grid is finer.
const ON: f64 = 1e-6;

/// Two lines of two roofs closer than this, metres, are one: a tenth of a millimetre, nothing on any paper; the joins
/// leave a valley's two edges, each roof's, micrometres apart.
const ONE_LINE: f64 = 1e-4;

/// A line of a roof's top, in the plane of a face it bounds.
#[derive(Debug, Clone, Copy)]
struct Line {
    from: DVec2,
    to: DVec2,
    /// Its height over the plan's origin and its rise per metre, as its face's ([`TopFace`]).
    origin: f64,
    slope: DVec2,
}

impl Line {
    fn at(&self, point: DVec2) -> f64 {
        self.origin + self.slope.dot(point)
    }
}

/// A stretch of a line as drawn: its ends, whether dashed, its roof.
#[derive(Debug, Clone, Copy)]
struct Drawn {
    from: DVec2,
    to: DVec2,
    dashed: bool,
    roof: crate::id::Id,
}

/// The roof plan of `project`: every roof of every level but those their level hides, its lines tied to it, on
/// [`Family::Roofs`]. A line of a roof's top is full where seen; dashed where another roof took that part of it, or
/// where another roof's top passes over it by more than [`HIDES`] (a roof under another's eaves, or under a roof
/// keeping LH3D's faces, which nothing joins).
#[must_use]
pub fn drawing(project: &Project) -> Drawing {
    let tops = crate::solid::roof_tops(project);
    let mut full = Vec::new();
    let mut dashed = Vec::new();
    for (k, top) in tops.iter().enumerate() {
        let others: Vec<&RoofTop> = tops
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != k)
            .map(|(_, other)| other)
            .collect();
        for line in lines_of(&top.kept) {
            for (from, to, hidden) in seen(&line, &others) {
                let drawn = Drawn {
                    from,
                    to,
                    dashed: hidden,
                    roof: top.roof,
                };
                if hidden {
                    dashed.push(drawn);
                } else {
                    full.push(drawn);
                }
            }
        }
        // What another roof took from it, dashed.
        if !top.dropped.is_empty() {
            for line in lines_of(&top.whole) {
                for (from, to) in within(line.from, line.to, &top.dropped) {
                    dashed.push(Drawn {
                        from,
                        to,
                        dashed: true,
                        roof: top.roof,
                    });
                }
            }
        }
    }
    // A line once: a full one over a dashed one, the first roof's over the next's.
    let mut kept: Vec<Drawn> = Vec::new();
    for drawn in full.into_iter().chain(dashed) {
        for (from, to) in uncovered(drawn.from, drawn.to, &kept, ONE_LINE) {
            kept.push(Drawn { from, to, ..drawn });
        }
    }
    let mut drawing = Drawing::default();
    // What the joins leave between a valley's two edges is no line.
    for drawn in in_one(kept)
        .into_iter()
        .filter(|drawn| drawn.from.distance(drawn.to) > ONE_LINE)
    {
        drawing.items.push(Item {
            family: Family::Roofs,
            element: Some(drawn.roof),
            primitive: Primitive::Line {
                points: vec![drawn.from, drawn.to],
                closed: false,
                width: HAIRLINE,
                dashed: drawn.dashed,
            },
            // Nothing in it is tapped (the app shows it for reading).
            selects: false,
        });
    }
    drawing
}

/// The lines of a top made of `faces`: the edges of its faces, those of one plane merged first so that only a crease
/// (a ridge, a hip, a valley), an end (the eaves, a gable, a cut) or a hole's edge is a line; each once.
fn lines_of(faces: &[TopFace]) -> Vec<Line> {
    let mut planes: Vec<Vec<&TopFace>> = Vec::new();
    for face in faces {
        match planes.iter_mut().find(|plane| plane[0].shares_plane(face)) {
            Some(plane) => plane.push(face),
            None => planes.push(vec![face]),
        }
    }
    let mut lines: Vec<Line> = Vec::new();
    for plane in planes {
        let shapes: Vec<Shape> = plane.iter().map(|face| face.shape.clone()).collect();
        for shape in shapes_less(&shapes, &[]) {
            for contour in shape.contours() {
                for (k, &from) in contour.iter().enumerate() {
                    let to = contour[(k + 1) % contour.len()];
                    let drawn: Vec<Drawn> = lines
                        .iter()
                        .map(|line| Drawn {
                            from: line.from,
                            to: line.to,
                            dashed: false,
                            roof: crate::id::Id::from_u128(0),
                        })
                        .collect();
                    for (from, to) in uncovered(from, to, &drawn, ON) {
                        lines.push(Line {
                            from,
                            to,
                            origin: plane[0].origin,
                            slope: plane[0].slope,
                        });
                    }
                }
            }
        }
    }
    lines
}

/// The stretches of `line` and whether each is hidden: under a face of `others`' tops passing over it by more than
/// [`HIDES`].
fn seen(line: &Line, others: &[&RoofTop]) -> Vec<(DVec2, DVec2, bool)> {
    let (p, q) = (line.from, line.to);
    let (low, high) = (p.min(q), p.max(q));
    let faces: Vec<&TopFace> = others
        .iter()
        .flat_map(|top| &top.kept)
        .filter(|face| {
            let (a, b) = bounds(&face.shape.outline);
            a.x <= high.x && a.y <= high.y && b.x >= low.x && b.y >= low.y
        })
        .collect();
    let mut cuts = vec![0.0, 1.0];
    for face in &faces {
        for contour in face.shape.contours() {
            cuts.extend(crossings(p, q, contour));
        }
        // Where it starts or stops passing over the line by HIDES.
        let (a, b) = (
            face.at(p) - line.at(p) - HIDES,
            face.at(q) - line.at(q) - HIDES,
        );
        if (a < 0.0) != (b < 0.0) {
            cuts.push(a / (a - b));
        }
    }
    stretches(p, q, cuts, |point| {
        faces
            .iter()
            .any(|face| face.holds(point) && face.at(point) > line.at(point) + HIDES)
    })
}

/// The stretches of the segment from `from` to `to` inside `region`.
fn within(from: DVec2, to: DVec2, region: &[Shape]) -> Vec<(DVec2, DVec2)> {
    let mut cuts = vec![0.0, 1.0];
    for shape in region {
        for contour in shape.contours() {
            cuts.extend(crossings(from, to, contour));
        }
    }
    stretches(from, to, cuts, |point| {
        region.iter().any(|shape| holds(shape, point))
    })
    .into_iter()
    .filter(|stretch| stretch.2)
    .map(|(a, b, _)| (a, b))
    .collect()
}

/// The segment from `p` to `q` cut at `cuts` (shares of it, 0 at `p`), each stretch longer than [`ON`] told by
/// `test` at its middle, stretches in a row told alike made one.
fn stretches(
    p: DVec2,
    q: DVec2,
    mut cuts: Vec<f64>,
    test: impl Fn(DVec2) -> bool,
) -> Vec<(DVec2, DVec2, bool)> {
    let length = p.distance(q);
    cuts.retain(|t| (0.0..=1.0).contains(t));
    cuts.sort_by(f64::total_cmp);
    let mut out: Vec<(DVec2, DVec2, bool)> = Vec::new();
    for pair in cuts.windows(2) {
        if (pair[1] - pair[0]) * length < ON {
            continue;
        }
        let (a, b) = (p.lerp(q, pair[0]), p.lerp(q, pair[1]));
        let told = test(a.midpoint(b));
        match out.last_mut() {
            Some(last) if last.2 == told && last.1.distance(a) < ON => last.1 = b,
            _ => out.push((a, b, told)),
        }
    }
    out
}

/// The shares of the segment from `from` to `to` (0 at `from`) where it crosses an edge of the closed `contour`.
fn crossings(from: DVec2, to: DVec2, contour: &[DVec2]) -> Vec<f64> {
    let along = to - from;
    (0..contour.len())
        .filter_map(|k| {
            let (start, end) = (contour[k], contour[(k + 1) % contour.len()]);
            let edge = end - start;
            let denominator = along.perp_dot(edge);
            if denominator.abs() < f64::EPSILON * along.length() * edge.length() {
                return None;
            }
            let share = (start - from).perp_dot(edge) / denominator;
            let on_edge = (start - from).perp_dot(along) / denominator;
            ((0.0..=1.0).contains(&on_edge) && share > 0.0 && share < 1.0).then_some(share)
        })
        .collect()
}

/// The stretches of the segment from `from` to `to` that no line of `drawn` along it, within `near`, already draws;
/// none shorter than [`ON`].
fn uncovered(from: DVec2, to: DVec2, drawn: &[Drawn], near: f64) -> Vec<(DVec2, DVec2)> {
    let length = from.distance(to);
    if length < ON {
        return Vec::new();
    }
    let along = (to - from) / length;
    let off = |point: DVec2| (point - from).perp_dot(along).abs();
    let mut covered: Vec<(f64, f64)> = drawn
        .iter()
        .filter(|line| off(line.from) < near && off(line.to) < near)
        .map(|line| {
            let (a, b) = ((line.from - from).dot(along), (line.to - from).dot(along));
            (a.min(b), a.max(b))
        })
        .collect();
    covered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut free = Vec::new();
    let mut at = 0.0;
    for (a, b) in covered {
        if a > at + ON {
            free.push((at, a.min(length)));
        }
        at = at.max(b);
    }
    if at < length - ON {
        free.push((at, length));
    }
    free.into_iter()
        .filter(|(a, b)| b - a > ON)
        .map(|(a, b)| (from + along * a, from + along * b))
        .collect()
}

/// `drawn` with the stretches of one roof along one line, dashed alike and meeting or overlapping, made one.
fn in_one(mut drawn: Vec<Drawn>) -> Vec<Drawn> {
    let mut merged = true;
    while merged {
        merged = false;
        'pairs: for i in 0..drawn.len() {
            for j in i + 1..drawn.len() {
                let (a, b) = (drawn[i], drawn[j]);
                if a.roof != b.roof || a.dashed != b.dashed {
                    continue;
                }
                let length = a.from.distance(a.to);
                let along = (a.to - a.from) / length;
                let off = |point: DVec2| (point - a.from).perp_dot(along).abs();
                if off(b.from) > ON || off(b.to) > ON {
                    continue;
                }
                let (s, t) = ((b.from - a.from).dot(along), (b.to - a.from).dot(along));
                let (s, t) = (s.min(t), s.max(t));
                if s > length + ON || t < -ON {
                    continue;
                }
                let (low, high) = (s.min(0.0), t.max(length));
                drawn[i] = Drawn {
                    from: a.from + along * low,
                    to: a.from + along * high,
                    ..a
                };
                drawn.remove(j);
                merged = true;
                break 'pairs;
            }
        }
    }
    drawn
}

/// Whether `point` lies inside `shape`, out of its holes.
fn holds(shape: &Shape, point: DVec2) -> bool {
    crate::geometry::Polygon::new(shape.outline.clone()).contains(point)
        && !shape
            .holes
            .iter()
            .any(|hole| crate::geometry::Polygon::new(hole.clone()).contains(point))
}

/// The lowest and the highest corner of the box round `points`.
fn bounds(points: &[DVec2]) -> (DVec2, DVec2) {
    points.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(low, high), &point| (low.min(point), high.max(point)),
    )
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::drawing;
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{Level, Project, Roof, Storey};
    use crate::plan::{Drawing, Family, Primitive};
    use crate::roofing::{RoofSettings, RoofShape};
    use crate::units::{Angle, Length};

    /// A roof over the rectangle from `low` to `high`, its sides at `degrees`, its base `base` up, named `id`.
    fn roof(
        id: u128,
        low: [f64; 2],
        high: [f64; 2],
        shape: RoofShape,
        degrees: f64,
        base: f64,
    ) -> Roof {
        crate::roofing::over(
            Id::from_u128(id),
            Polygon::rectangle(DVec2::from(low), DVec2::from(high) - DVec2::from(low)),
            Length::metres(base),
            &RoofSettings {
                shape,
                pitch: Angle::degrees(degrees),
                overhang: Length::metres(0.4),
                thickness: Length::metres(0.25),
                turned: false,
                level_ridges: false,
            },
        )
    }

    /// A project of one storey holding `roofs`.
    fn project(roofs: Vec<Roof>) -> Project {
        Project {
            name: String::new(),
            north: Angle::ZERO,
            site: Level::default(),
            storeys: vec![Storey {
                id: Id::from_u128(100),
                name: String::new(),
                elevation: Length::ZERO,
                height: Length::metres(2.7),
                floor: None,
                level: Level {
                    roofs,
                    ..Level::default()
                },
            }],
            materials: Vec::new(),
            layers: Vec::new(),
        }
    }

    /// Each line of `drawing`: its two ends, whether it is dashed, its roof.
    fn lines(drawing: &Drawing) -> Vec<(DVec2, DVec2, bool, Id)> {
        drawing
            .items
            .iter()
            .map(|item| {
                assert_eq!(item.family, Family::Roofs);
                let Primitive::Line {
                    points,
                    closed,
                    dashed,
                    ..
                } = &item.primitive
                else {
                    panic!("a roof plan draws lines: {:?}", item.primitive);
                };
                assert!(!closed);
                assert_eq!(points.len(), 2);
                (
                    points[0],
                    points[1],
                    *dashed,
                    item.element.expect("tied to its roof"),
                )
            })
            .collect()
    }

    /// The length of the lines of `drawing` lying on the segment from `a` to `b` (within a millimetre), dashed or not.
    fn along(drawing: &Drawing, a: DVec2, b: DVec2, dashed: bool) -> f64 {
        let direction = (b - a).normalize();
        lines(drawing)
            .into_iter()
            .filter(|line| line.2 == dashed)
            .filter(|(p, q, ..)| {
                [*p, *q].iter().all(|point| {
                    let t = (*point - a).dot(direction);
                    (a + direction * t).distance(*point) < 1e-3
                        && t > -1e-3
                        && t < a.distance(b) + 1e-3
                })
            })
            .map(|(p, q, ..)| p.distance(q))
            .sum()
    }

    #[test]
    fn a_gable_roof_is_its_eaves_its_gables_and_its_ridge() {
        // 10 by 8 m, ridge along `x` at y = 4; the overhang 0.4 m all round.
        let plan = drawing(&project(vec![roof(
            1,
            [0.0, 0.0],
            [10.0, 8.0],
            RoofShape::Gable,
            35.0,
            2.7,
        )]));
        let lines = lines(&plan);
        assert_eq!(lines.len(), 5, "{lines:?}");
        assert!(lines.iter().all(|line| !line.2));
        let ridge = along(&plan, DVec2::new(-0.4, 4.0), DVec2::new(10.4, 4.0), false);
        assert!((ridge - 10.8).abs() < 1e-6, "{ridge}");
        let eaves = along(&plan, DVec2::new(-0.4, -0.4), DVec2::new(10.4, -0.4), false);
        assert!((eaves - 10.8).abs() < 1e-6, "{eaves}");
    }

    #[test]
    fn a_hipped_roof_draws_its_hips() {
        let plan = drawing(&project(vec![roof(
            1,
            [0.0, 0.0],
            [10.0, 8.0],
            RoofShape::Hip,
            35.0,
            2.7,
        )]));
        // Four eaves, four hips, one ridge.
        assert_eq!(lines(&plan).len(), 9);
        let hip = along(&plan, DVec2::new(-0.4, -0.4), DVec2::new(4.0, 4.0), false);
        assert!((hip - DVec2::new(4.4, 4.4).length()).abs() < 1e-6, "{hip}");
    }

    #[test]
    fn a_wing_meeting_a_main_roof_is_drawn_to_their_valley_and_dashed_under_it() {
        // As `solid::roof`'s test: a main gable roof over 10 by 8 m, a wing 4 m wide running north from inside it, its
        // slopes meeting the main north slope along y = 11 - x and y = x + 1, its ridge reaching it at (5, 6).
        let plan = drawing(&project(vec![
            roof(1, [0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, 2.7),
            roof(2, [3.0, 4.0], [7.0, 14.0], RoofShape::Gable, 35.0, 2.7),
        ]));
        // The valleys, full.
        for (a, b) in [
            (DVec2::new(5.0, 6.0), DVec2::new(2.6, 8.4)),
            (DVec2::new(5.0, 6.0), DVec2::new(7.4, 8.4)),
        ] {
            let drawn = along(&plan, a, b, false);
            assert!((drawn - a.distance(b)).abs() < 1e-3, "{a} {b}: {drawn}");
        }
        // The wing's ridge full from the valley north, dashed under the main roof down to its own end.
        let ridge = DVec2::new(5.0, 14.4);
        assert!((along(&plan, DVec2::new(5.0, 6.0), ridge, false) - 8.4).abs() < 1e-3);
        assert!(
            (along(&plan, DVec2::new(5.0, 3.6), DVec2::new(5.0, 6.0), true) - 2.4).abs() < 1e-3
        );
        // The main north eaves full but where the wing covers them, between its valleys.
        let eaves = along(&plan, DVec2::new(-0.4, 8.4), DVec2::new(10.4, 8.4), false);
        assert!((eaves - (10.8 - 4.8)).abs() < 1e-3, "{eaves}");
        assert!(
            (along(&plan, DVec2::new(2.6, 8.4), DVec2::new(7.4, 8.4), true) - 4.8).abs() < 1e-3
        );
    }

    #[test]
    fn a_roof_under_another_s_eaves_is_dashed_there() {
        // A lean-to porch well under the main roof's south eaves, neither crossing the other: the part of the porch
        // the eaves overhang is hidden from above.
        let plan = drawing(&project(vec![
            roof(1, [0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, 5.0),
            roof(2, [3.0, -3.0], [7.0, 0.0], RoofShape::Shed, 10.0, 1.5),
        ]));
        // The porch's top edge, at y = 0.4 under the eaves (y from -0.4), all dashed; its low eaves full.
        assert!(
            (along(&plan, DVec2::new(2.6, 0.4), DVec2::new(7.4, 0.4), true) - 4.8).abs() < 1e-3
        );
        assert!(
            (along(&plan, DVec2::new(2.6, -3.4), DVec2::new(7.4, -3.4), false) - 4.8).abs() < 1e-3
        );
        // Its sides full up to the main eaves, dashed past them.
        assert!(
            (along(&plan, DVec2::new(2.6, -3.4), DVec2::new(2.6, -0.4), false) - 3.0).abs() < 1e-3
        );
        assert!(
            (along(&plan, DVec2::new(2.6, -0.4), DVec2::new(2.6, 0.4), true) - 0.8).abs() < 1e-3
        );
    }

    #[test]
    fn a_roof_its_level_hides_is_left_out() {
        let mut project = project(vec![
            roof(1, [0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, 2.7),
            roof(2, [20.0, 0.0], [24.0, 4.0], RoofShape::Hip, 35.0, 2.7),
        ]);
        project.storeys[0].level.hidden.insert(Id::from_u128(2));
        let plan = drawing(&project);
        assert!(lines(&plan).iter().all(|line| line.3 == Id::from_u128(1)));
        assert_eq!(lines(&plan).len(), 5);
    }

    #[test]
    fn a_roof_keeping_lh3d_s_faces_draws_its_top_alone() {
        // A gable roof's faces as LH3D gives them, its underside 0.2 m under its top, its ends plumb: the underside
        // and the ends draw nothing.
        let point = |x: f64, y: f64, z: f64| glam::DVec3::new(x, y, z);
        let quad = |points: [glam::DVec3; 4]| crate::model::RoofFace {
            points: points.to_vec(),
            material: None,
        };
        let mut imported = roof(1, [0.0, 0.0], [10.0, 8.0], RoofShape::Gable, 35.0, 2.7);
        imported.imported_faces = [0.0, 0.2]
            .into_iter()
            .flat_map(|under| {
                [
                    quad([
                        point(0.0, 0.0, 2.7 - under),
                        point(10.0, 0.0, 2.7 - under),
                        point(10.0, 4.0, 5.5 - under),
                        point(0.0, 4.0, 5.5 - under),
                    ]),
                    quad([
                        point(0.0, 4.0, 5.5 - under),
                        point(10.0, 4.0, 5.5 - under),
                        point(10.0, 8.0, 2.7 - under),
                        point(0.0, 8.0, 2.7 - under),
                    ]),
                ]
            })
            .chain([
                quad([
                    point(0.0, 0.0, 2.5),
                    point(0.0, 0.0, 2.7),
                    point(0.0, 4.0, 5.5),
                    point(0.0, 4.0, 5.3),
                ]),
                quad([
                    point(10.0, 0.0, 2.5),
                    point(10.0, 0.0, 2.7),
                    point(10.0, 4.0, 5.5),
                    point(10.0, 4.0, 5.3),
                ]),
            ])
            .collect();
        let project = project(vec![imported]);
        let tops = crate::solid::roof_tops(&project);
        assert_eq!(tops[0].whole.len(), 2, "its two slopes, on top");
        assert!(
            tops[0]
                .whole
                .iter()
                .all(|face| face.at(DVec2::new(5.0, 4.0)) > 5.4)
        );
        let plan = drawing(&project);
        assert_eq!(lines(&plan).len(), 5, "{:?}", lines(&plan));
        assert!(
            (along(&plan, DVec2::new(0.0, 4.0), DVec2::new(10.0, 4.0), false) - 10.0).abs() < 1e-6
        );
        assert!(lines(&plan).iter().all(|line| !line.2));
    }

    #[test]
    fn a_roof_under_the_eaves_of_the_storey_above_s_roof_is_dashed_there() {
        // Found at 11k's review: the porch of `a_roof_under_another_s_eaves_is_dashed_there` on the ground storey, the
        // main roof on the storey above, its base lowered by that storey's elevation: the same lines.
        let mut project = project(vec![roof(
            2,
            [3.0, -3.0],
            [7.0, 0.0],
            RoofShape::Shed,
            10.0,
            1.5,
        )]);
        let mut upper = project.storeys[0].clone();
        upper.id = Id::from_u128(101);
        upper.elevation = Length::metres(3.0);
        upper.level.roofs = vec![roof(
            1,
            [0.0, 0.0],
            [10.0, 8.0],
            RoofShape::Gable,
            35.0,
            2.0,
        )];
        project.storeys.push(upper);
        let plan = drawing(&project);
        assert_eq!(lines(&plan).len(), 11, "{:?}", lines(&plan));
        assert!(
            (along(&plan, DVec2::new(2.6, 0.4), DVec2::new(7.4, 0.4), true) - 4.8).abs() < 1e-3
        );
        assert!(
            (along(&plan, DVec2::new(2.6, -3.4), DVec2::new(2.6, -0.4), false) - 3.0).abs() < 1e-3
        );
        assert!(
            (along(&plan, DVec2::new(2.6, -0.4), DVec2::new(2.6, 0.4), true) - 0.8).abs() < 1e-3
        );
    }
}
