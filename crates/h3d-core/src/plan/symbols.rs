//! Door and window symbols (journal/D-007, R5), on the openings' family, tied to their opening, in the convention the
//! front end chooses: French architectural drawing by default, or LH3D's look to compare with it. Doors and windows
//! have one, two or three leaves, swinging or sliding, a fixed window none, its glazing alone; LH3D's look draws no
//! window's swing, as LH3D does not. A sectional door draws its leaf and where it lies open.

use glam::DVec2;

use crate::model::{FillingKind, HingeEnd, LeafKind, Opening, Wall, WallFace};
use crate::units::Angle;

use super::drawing::{Drawing, Family, Primitive, Size};

/// How doors and windows are drawn.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Symbols {
    /// French architectural drawing: a door's leaf open at right angles and the arc it sweeps, a window's glazing as
    /// a double line in the wall.
    #[default]
    French,
    /// LH3D's plan: every opening framed across its wall, a door's leaf as a thin panel, a window's glazing as one
    /// line.
    Lh3d,
}

impl Symbols {
    /// Both conventions, the default first.
    pub const ALL: [Symbols; 2] = [Symbols::French, Symbols::Lh3d];
}

/// A hairline: frames, arcs, glazing.
const HAIRLINE: Size = Size::Points(1.0);

/// A door's leaf, drawn bolder than its arc.
const LEAF: Size = Size::Points(2.0);

/// Between the two lines of a French window's glazing, metres.
const GLAZING: f64 = 0.03;

/// The thickness of a door's leaf in LH3D's look, metres.
const PANEL: f64 = 0.04;

/// Draws the symbol of `opening`, in `wall`, in the convention `symbols`. An opening of no width draws nothing.
pub(super) fn opening(drawing: &mut Drawing, wall: &Wall, opening: &Opening, symbols: Symbols) {
    let Some(extent) = opening.extent() else {
        return;
    };
    let width = extent.width.in_metres();
    if width <= 0.0 || wall.length().in_metres() <= 0.0 {
        return;
    }
    let along = wall.direction();
    let normal = along.perp();
    let half = wall.thickness.in_metres() / 2.0;
    let start = wall.start + along * extent.start.in_metres();
    let end = start + along * width;
    let filling = &opening.filling;
    let id = Some(opening.id);
    let mut push = |primitive| drawing.push(Family::Openings, id, primitive);
    if symbols == Symbols::Lh3d
        && let Some(frame) = super::level::cut(wall, opening)
    {
        push(Primitive::line(frame, true, HAIRLINE));
    }
    let side = match filling.leaf.opens {
        WallFace::Left => normal,
        WallFace::Right => -normal,
    };
    // A window's none is fixed glazing: no leaf drawn, nothing sliding.
    let leaves = usize::from(filling.leaves.max(filling.least_leaves()));
    match filling.kind {
        // A bare opening, in French drawing: its jambs, across the wall.
        FillingKind::None if symbols == Symbols::French => {
            for jamb in [start, end] {
                push(Primitive::line(
                    vec![jamb - normal * half, jamb + normal * half],
                    false,
                    HAIRLINE,
                ));
            }
        }
        FillingKind::None => {}
        // A sectional door, in both conventions: its leaf closed on the face it runs up to, and, dashed, where it lies
        // open under the ceiling, as deep into the room as it is high (journal/D-007, R10).
        FillingKind::Door if filling.leaf_kind == LeafKind::Sectional => {
            let tall = (extent.head - extent.sill).in_metres().max(0.0);
            sectional(
                drawing,
                id,
                (start + side * half, end + side * half),
                side * tall,
            );
        }
        FillingKind::Door | FillingKind::Window if filling.sliding && !filling.fixed() => {
            for panel in sliding(start, end, half, leaves) {
                push(panel);
            }
        }
        FillingKind::Door => {
            for (hinge, free) in hung(start, end, leaves, filling.leaf.hinges) {
                // On the face it opens towards: the hinge, the leaf's tip open at right angles, the jamb it closes
                // on.
                let (hinge, jamb) = (hinge + side * half, free + side * half);
                let tip = hinge + side * hinge.distance(jamb);
                match symbols {
                    Symbols::French => push(Primitive::line(vec![hinge, tip], false, LEAF)),
                    Symbols::Lh3d => {
                        let back = (jamb - hinge).normalize_or_zero() * PANEL;
                        push(Primitive::line(
                            vec![hinge, tip, tip + back, hinge + back],
                            true,
                            HAIRLINE,
                        ));
                    }
                }
                push(arc(hinge, tip, jamb));
            }
        }
        FillingKind::Window => match symbols {
            Symbols::French => {
                for offset in [-half, -GLAZING / 2.0, GLAZING / 2.0, half] {
                    push(Primitive::line(
                        vec![start + normal * offset, end + normal * offset],
                        false,
                        HAIRLINE,
                    ));
                }
                // Its leaves, open on the face they open towards, as thin as the rest.
                for (hinge, free) in hung(start, end, leaves, filling.leaf.hinges) {
                    let (hinge, jamb) = (hinge + side * half, free + side * half);
                    let tip = hinge + side * hinge.distance(jamb);
                    push(Primitive::line(vec![hinge, tip], false, HAIRLINE));
                    push(arc(hinge, tip, jamb));
                }
            }
            Symbols::Lh3d => {
                push(Primitive::line(vec![start, end], false, HAIRLINE));
                // A mullion between leaves.
                #[expect(clippy::cast_precision_loss, reason = "a few leaves")]
                for k in 1..leaves {
                    let at = start + (end - start) * (k as f64 / leaves as f64);
                    push(Primitive::line(
                        vec![at - normal * half, at + normal * half],
                        false,
                        HAIRLINE,
                    ));
                }
            }
        },
    }
}

/// A sectional door's leaf closed from `from` to `to` on the wall's face, and, dashed, where it lies open, `deep` into
/// the room: drawn with the door, but no way to tap it, metres into the garage ([`Drawing::push_beyond`]).
fn sectional(
    drawing: &mut Drawing,
    id: Option<crate::id::Id>,
    (from, to): (DVec2, DVec2),
    deep: DVec2,
) {
    drawing.push(
        Family::Openings,
        id,
        Primitive::line(vec![from, to], false, LEAF),
    );
    drawing.push_beyond(
        Family::Openings,
        id,
        Primitive::Line {
            points: vec![from, from + deep, to + deep, to],
            closed: false,
            width: HAIRLINE,
            dashed: true,
        },
    );
}

/// A panel per leaf in the wall, from `start` to `end` on its axis, each overlapping the next, one behind the other
/// in turn.
fn sliding(start: DVec2, end: DVec2, half: f64, leaves: usize) -> Vec<Primitive> {
    let (along, normal) = (
        (end - start).normalize_or_zero(),
        (end - start).normalize_or_zero().perp(),
    );
    let (panel, overlap) = (half / 3.0, start.distance(end) * 0.05);
    #[expect(clippy::cast_precision_loss, reason = "a few leaves")]
    let at = |k: usize| start + (end - start) * (k as f64 / leaves as f64);
    (0..leaves)
        .map(|k| {
            let from = if k == 0 {
                at(k)
            } else {
                at(k) - along * overlap
            };
            let to = if k + 1 == leaves {
                at(k + 1)
            } else {
                at(k + 1) + along * overlap
            };
            let offset = if k % 2 == 0 { panel } else { -panel };
            Primitive::line(
                vec![from + normal * offset, to + normal * offset],
                false,
                LEAF,
            )
        })
        .collect()
}

/// The leaves across an opening from `start` to `end` on the wall's axis, each as its hinge and the jamb it closes
/// on: one leaf hangs at the end `hinges` says; two hang from both jambs, whatever `hinges`; of three, two hang on
/// the side `hinges` says and the last on the other end.
fn hung(start: DVec2, end: DVec2, leaves: usize, hinges: HingeEnd) -> Vec<(DVec2, DVec2)> {
    #[expect(clippy::cast_precision_loss, reason = "a few leaves")]
    let at = |k: usize| start + (end - start) * (k as f64 / leaves as f64);
    (0..leaves)
        .map(|k| {
            let (a, b) = (at(k), at(k + 1));
            let at_start = match (leaves, hinges) {
                (1, hinges) => hinges == HingeEnd::Start,
                (_, HingeEnd::Start) if leaves > 2 => k + 1 < leaves,
                _ => k == 0,
            };
            if at_start { (a, b) } else { (b, a) }
        })
        .collect()
}

/// The quarter circle about `centre` from `from` to `to`, the shorter way.
fn arc(centre: DVec2, from: DVec2, to: DVec2) -> Primitive {
    let (a, b) = (from - centre, to - centre);
    Primitive::Arc {
        centre,
        radius: a.length(),
        start: Angle::radians(a.to_angle()),
        sweep: Angle::radians(a.angle_to(b)),
        width: HAIRLINE,
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::Symbols;
    use crate::Id;
    use crate::geometry::Polygon;
    use crate::model::{Filling, FillingKind, HingeEnd, Leaf, Level, Opening, Wall, WallFace};
    use crate::plan::drawing::{Family, Item, Primitive};
    use crate::units::Length;

    /// The sample's ground floor, its first door, and the items drawn for it.
    fn door_items(symbols: Symbols, edit: impl Fn(&mut Level)) -> (Level, Vec<Item>) {
        let project = crate::sample::house();
        let mut ground = project.storeys[0].level.clone();
        edit(&mut ground);
        let door = ground
            .openings
            .iter()
            .find(|o| o.filling.kind == FillingKind::Door)
            .unwrap()
            .id;
        let items = crate::plan::drawing(&ground, symbols)
            .on(Family::Openings)
            .filter(|item| item.element == Some(door))
            .cloned()
            .collect();
        (ground, items)
    }

    /// The arc's centre and radius, from a door's symbol, after checking that it turns a quarter from the leaf's
    /// tip, at right angles to its wall, to the wall's face.
    fn swing(items: &[Item]) -> (DVec2, f64) {
        let (centre, radius, start, sweep) = items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Arc {
                    centre,
                    radius,
                    start,
                    sweep,
                    ..
                } => Some((*centre, *radius, start.in_radians(), sweep.in_radians())),
                _ => None,
            })
            .expect("a door has its arc");
        assert!(
            (sweep.abs() - std::f64::consts::FRAC_PI_2).abs() < 1e-9,
            "{sweep}"
        );
        let tip = centre + DVec2::from_angle(start) * radius;
        let leaf = items.iter().any(|item| match &item.primitive {
            Primitive::Line { points, .. } => points.iter().any(|p| p.distance(tip) < 1e-9),
            _ => false,
        });
        assert!(leaf, "the arc starts at the leaf's tip");
        (centre, radius)
    }

    /// Where a door's arc ends: on the jamb it closes on.
    fn arc_end(items: &[Item]) -> DVec2 {
        items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Arc {
                    centre,
                    radius,
                    start,
                    sweep,
                    ..
                } => Some(
                    *centre + DVec2::from_angle(start.in_radians() + sweep.in_radians()) * *radius,
                ),
                _ => None,
            })
            .unwrap()
    }

    /// Where the sample's first door is: its wall's start, direction and half thickness, and its ends along it.
    fn frame(level: &Level) -> (DVec2, DVec2, f64, f64, f64) {
        let door = level
            .openings
            .iter()
            .find(|o| o.filling.kind == FillingKind::Door)
            .unwrap();
        let wall = level.wall(door.wall).unwrap();
        let extent = door.extent().unwrap();
        (
            wall.start,
            wall.direction(),
            wall.thickness.in_metres() / 2.0,
            extent.start.in_metres(),
            extent.start.in_metres() + extent.width.in_metres(),
        )
    }

    #[test]
    fn a_door_swings_from_its_hinge_to_its_side() {
        let (level, items) = door_items(Symbols::French, |_| ());
        let (origin, along, half, start, end) = frame(&level);
        let (centre, radius) = swing(&items);
        // By default: hinges at the start's end, opening to the wall's left.
        let hinge = origin + along * start + along.perp() * half;
        assert!(centre.distance(hinge) < 1e-9, "{centre} {hinge}");
        assert!((radius - (end - start)).abs() < 1e-9);
        // The leaf: from the hinge, at right angles to the wall, as long as the opening is wide.
        let tip = hinge + along.perp() * (end - start);
        let leaf = items.iter().any(|item| match &item.primitive {
            Primitive::Line { points, .. } => {
                points.len() == 2
                    && points[0].distance(hinge) < 1e-9
                    && points[1].distance(tip) < 1e-9
            }
            _ => false,
        });
        assert!(leaf, "{items:?}");
    }

    #[test]
    fn flipping_a_door_mirrors_its_symbol() {
        let flip = |hinges: bool, side: bool| {
            move |level: &mut Level| {
                let door = level
                    .openings
                    .iter_mut()
                    .find(|o| o.filling.kind == FillingKind::Door)
                    .unwrap();
                if hinges {
                    door.filling.leaf.flip_hinges();
                }
                if side {
                    door.filling.leaf.flip_side();
                }
            }
        };
        let (level, items) = door_items(Symbols::French, flip(true, false));
        let (origin, along, half, _, end) = frame(&level);
        assert!(
            swing(&items)
                .0
                .distance(origin + along * end + along.perp() * half)
                < 1e-9
        );
        let (level, items) = door_items(Symbols::French, flip(true, true));
        let (origin, along, half, _, end) = frame(&level);
        assert!(
            swing(&items)
                .0
                .distance(origin + along * end - along.perp() * half)
                < 1e-9
        );
        assert_eq!(
            level
                .openings
                .iter()
                .find(|o| o.filling.kind == FillingKind::Door)
                .unwrap()
                .filling
                .leaf
                .hinges,
            HingeEnd::End
        );
        assert_eq!(
            level
                .openings
                .iter()
                .find(|o| o.filling.kind == FillingKind::Door)
                .unwrap()
                .filling
                .leaf
                .opens,
            WallFace::Right
        );
    }

    #[test]
    fn every_way_a_door_hangs_closes_on_its_jamb() {
        for (hinges, side) in [(false, false), (true, false), (false, true), (true, true)] {
            let (level, items) = door_items(Symbols::French, move |level: &mut Level| {
                let door = level
                    .openings
                    .iter_mut()
                    .find(|o| o.filling.kind == FillingKind::Door)
                    .unwrap();
                if hinges {
                    door.filling.leaf.flip_hinges();
                }
                if side {
                    door.filling.leaf.flip_side();
                }
            });
            let (origin, along, half, start, end) = frame(&level);
            let face = if side { -along.perp() } else { along.perp() } * half;
            let (hinge, jamb) = if hinges { (end, start) } else { (start, end) };
            let (centre, _) = swing(&items);
            assert!(centre.distance(origin + along * hinge + face) < 1e-9);
            assert!(arc_end(&items).distance(origin + along * jamb + face) < 1e-9);
        }
    }

    #[test]
    fn openings_of_no_width_or_on_no_wall_draw_nothing() {
        let project = crate::sample::house();
        let mut ground = project.storeys[0].level.clone();
        ground.openings[0].outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(0.0, 2.0));
        let stub = ground.walls[1].id;
        let wall = ground.walls.iter_mut().find(|w| w.id == stub).unwrap();
        wall.end = wall.start;
        ground.openings[1].wall = stub;
        for symbols in Symbols::ALL {
            let drawing = crate::plan::drawing(&ground, symbols);
            for opening in &ground.openings[..2] {
                assert_eq!(
                    drawing
                        .on(Family::Openings)
                        .filter(|i| i.element == Some(opening.id))
                        .count(),
                    0
                );
            }
        }
    }

    #[test]
    fn a_bare_opening_shows_its_jambs() {
        let project = crate::sample::house();
        let mut ground = project.storeys[0].level.clone();
        ground.openings[0].filling.kind = FillingKind::None;
        let id = ground.openings[0].id;
        let lines = crate::plan::drawing(&ground, Symbols::French)
            .on(Family::Openings)
            .filter(|item| item.element == Some(id))
            .count();
        assert_eq!(lines, 2);
    }

    proptest::proptest! {
        #[test]
        fn a_door_is_the_same_on_its_wall_drawn_the_other_way(
            length in 2.0..10.0_f64, angle in -3.2..3.2_f64, thickness in 0.05..0.4_f64,
            at in 0.0..1.0_f64, width in 0.6..1.2_f64, hinges in proptest::bool::ANY, side in proptest::bool::ANY,
        ) {
            let start = DVec2::new(1.0, 2.0);
            let end = start + DVec2::from_angle(angle) * length;
            let position = (length - width) * at;
            let level = |from: DVec2, to: DVec2, position: f64, flipped: bool| {
                let wall = Wall {
                    id: Id::from_u128(1),
                    start: from,
                    end: to,
                    thickness: Length::metres(thickness),
                    height_start: Length::metres(2.5),
                    height_end: Length::metres(2.5),
                    materials: crate::model::WallMaterials::default(),
                    apex: None,
                    closes: None,
                    roof: None,
                };
                let mut leaf = Leaf::default();
                if hinges != flipped {
                    leaf.flip_hinges();
                }
                if side != flipped {
                    leaf.flip_side();
                }
                let opening = Opening {
                    id: Id::from_u128(2),
                    wall: wall.id,
                    position: Length::metres(position),
                    outline: Polygon::rectangle(DVec2::ZERO, DVec2::new(width, 2.0)),
                    filling: Filling { kind: FillingKind::Door, name: String::new(), asset: None, leaf, leaves: 1, sliding: false, fitted: None, mesh_hanging: None, leaf_kind: crate::model::LeafKind::Rigid },
                };
                Level { walls: vec![wall], openings: vec![opening], ..Level::default() }
            };
            let symbol = |level: &Level| {
                let items: Vec<Item> = crate::plan::drawing(level, Symbols::French).on(Family::Openings).cloned().collect();
                (swing(&items), arc_end(&items))
            };
            let ((a, ra), ea) = symbol(&level(start, end, position, false));
            let ((b, rb), eb) = symbol(&level(end, start, length - position - width, true));
            proptest::prop_assert!(a.distance(b) < 1e-9 && (ra - rb).abs() < 1e-9 && ea.distance(eb) < 1e-9);
        }
    }

    /// The items drawn for the sample's ground-floor opening of `kind`, after `edit` on its filling.
    fn items_of(
        kind: FillingKind,
        symbols: Symbols,
        edit: impl Fn(&mut Filling),
    ) -> (Level, Vec<Item>) {
        let project = crate::sample::house();
        let mut ground = project.storeys[0].level.clone();
        let opening = ground
            .openings
            .iter_mut()
            .find(|o| o.filling.kind == kind)
            .unwrap();
        edit(&mut opening.filling);
        let id = opening.id;
        let items = crate::plan::drawing(&ground, symbols)
            .on(Family::Openings)
            .filter(|item| item.element == Some(id))
            .cloned()
            .collect();
        (ground, items)
    }

    fn arcs(items: &[Item]) -> Vec<(DVec2, f64)> {
        items
            .iter()
            .filter_map(|item| match &item.primitive {
                Primitive::Arc { centre, radius, .. } => Some((*centre, *radius)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_window_has_its_glazing_in_the_wall_and_its_leaf_open() {
        let (ground, items) = items_of(FillingKind::Window, Symbols::French, |_| ());
        let window = ground
            .openings
            .iter()
            .find(|o| o.filling.kind == FillingKind::Window)
            .unwrap();
        let wall = ground.wall(window.wall).unwrap();
        let across = |p: DVec2| (p - wall.start).dot(wall.direction().perp());
        let half = wall.thickness.in_metres() / 2.0;
        // Along the wall: its faces closed and the glazing, two lines inside the wall.
        let inside = items
            .iter()
            .filter(|item| match &item.primitive {
                Primitive::Line { points, .. } => {
                    (across(points[0]) - across(points[1])).abs() < 1e-9
                        && across(points[0]).abs() < half - 1e-9
                }
                _ => false,
            })
            .count();
        assert_eq!(inside, 2, "the glazing's double line");
        // One leaf, open on the wall's left face; flipped, on its right.
        let [(centre, _)] = arcs(&items)[..] else {
            panic!("{items:?}")
        };
        assert!((across(centre) - half).abs() < 1e-9);
        let (_, items) = items_of(FillingKind::Window, Symbols::French, |f| f.leaf.flip_side());
        let [(centre, _)] = arcs(&items)[..] else {
            panic!()
        };
        assert!((across(centre) + half).abs() < 1e-9);
    }

    #[test]
    fn a_double_door_hangs_from_both_jambs() {
        let (ground, items) = items_of(FillingKind::Door, Symbols::French, |f| f.leaves = 2);
        let (origin, along, half, start, end) = frame(&ground);
        let face = along.perp() * half;
        let arcs = arcs(&items);
        assert_eq!(arcs.len(), 2);
        for jamb in [start, end] {
            let hinge = origin + along * jamb + face;
            assert!(
                arcs.iter().any(
                    |(c, r)| c.distance(hinge) < 1e-9 && (r - (end - start) / 2.0).abs() < 1e-9
                )
            );
        }
    }

    #[test]
    fn a_sliding_door_draws_its_panels_in_the_wall() {
        let (ground, items) = items_of(FillingKind::Door, Symbols::French, |f| {
            f.sliding = true;
            f.leaves = 2;
        });
        let (origin, along, half, _, _) = frame(&ground);
        assert_eq!(arcs(&items), []);
        // Two panels along the wall, inside it, one on each side of its axis.
        let across: Vec<f64> = items
            .iter()
            .map(|item| {
                let Primitive::Line { points, .. } = &item.primitive else {
                    panic!()
                };
                assert!(
                    (points[1] - points[0]).normalize().dot(along).abs() > 1.0 - 1e-9,
                    "along the wall"
                );
                let (a, b) = (
                    (points[0] - origin).dot(along.perp()),
                    (points[1] - origin).dot(along.perp()),
                );
                assert!((a - b).abs() < 1e-9 && a.abs() < half, "inside the wall");
                a
            })
            .collect();
        assert_eq!(across.len(), 2);
        assert!(across[0] * across[1] < 0.0, "{across:?}");
    }

    #[test]
    fn a_sectional_door_draws_its_leaf_and_where_it_lies_open() {
        for symbols in Symbols::ALL {
            for opens in [WallFace::Left, WallFace::Right] {
                let (ground, items) = items_of(FillingKind::Door, symbols, |f| {
                    f.leaf_kind = crate::model::LeafKind::Sectional;
                    f.leaves = 2;
                    f.leaf.opens = opens;
                });
                let (origin, along, half, start, end) = frame(&ground);
                let door = ground
                    .openings
                    .iter()
                    .find(|o| o.filling.kind == FillingKind::Door)
                    .unwrap();
                let extent = door.extent().unwrap();
                let tall = (extent.head - extent.sill).in_metres();
                let sign = if opens == WallFace::Left { 1.0 } else { -1.0 };
                assert_eq!(arcs(&items), [], "{symbols:?}: no swing");
                let lines: Vec<(&Vec<DVec2>, bool)> = items
                    .iter()
                    .filter_map(|item| match &item.primitive {
                        Primitive::Line { points, dashed, .. } => Some((points, *dashed)),
                        _ => None,
                    })
                    .collect();
                let at = |p: DVec2| {
                    (
                        (p - origin).dot(along),
                        (p - origin).dot(along.perp()) * sign,
                    )
                };
                // Its leaf across the opening on the face it runs up to, solid.
                assert!(
                    lines.iter().any(|(points, dashed)| {
                        let (a, b) = (at(points[0]), at(points[points.len() - 1]));
                        !dashed
                            && points.len() == 2
                            && (a.0 - start).abs() < 1e-9
                            && (b.0 - end).abs() < 1e-9
                            && (a.1 - half).abs() < 1e-9
                            && (b.1 - half).abs() < 1e-9
                    }),
                    "{symbols:?} {opens:?}: {lines:?}"
                );
                // Where it lies open under the ceiling, dashed: as deep into the room as the door is high.
                let [(open, _)] = lines
                    .iter()
                    .filter(|(_, dashed)| *dashed)
                    .copied()
                    .collect::<Vec<_>>()[..]
                else {
                    panic!("{symbols:?} {opens:?}: one dashed outline: {lines:?}");
                };
                let deepest = open.iter().map(|p| at(*p).1).fold(f64::MIN, f64::max);
                assert!((deepest - (half + tall)).abs() < 1e-9, "{deepest}");
                assert!(open.iter().all(|p| at(*p).1 >= half - 1e-9), "on its side");
            }
        }
    }

    #[test]
    fn where_a_sectional_door_lies_open_does_not_select_it() {
        let (ground, _) = items_of(FillingKind::Door, Symbols::French, |f| {
            f.leaf_kind = crate::model::LeafKind::Sectional;
        });
        let door = ground
            .openings
            .iter()
            .find(|o| o.filling.kind == FillingKind::Door)
            .unwrap();
        let drawing = crate::plan::drawing(&ground, Symbols::French);
        let (origin, along, half, start, end) = frame(&ground);
        let tall = door
            .extent()
            .map(|e| (e.head - e.sill).in_metres())
            .unwrap();
        let normal = along.perp();
        // A tap on the dashed line's far side, deep in the room, finds no door.
        let far = origin + along * f64::midpoint(start, end) + normal * (half + tall);
        assert_ne!(drawing.hit(far, 0.05, |_| true), Some(door.id));
        // On its leaf, it does.
        let leaf = origin + along * f64::midpoint(start, end) + normal * half;
        assert_eq!(drawing.hit(leaf, 0.05, |_| true), Some(door.id));
        // A rectangle round the door in its wall holds it, the outline open past it.
        let corners = [
            origin + along * start - normal * (half + 0.05),
            origin + along * end + normal * (half + 0.05),
        ];
        let (low, high) = (corners[0].min(corners[1]), corners[0].max(corners[1]));
        assert!(
            drawing
                .held(low, high, |family| family == Family::Openings)
                .contains(&door.id)
        );
    }

    #[test]
    fn a_fixed_window_draws_its_glazing_and_no_leaf() {
        // French drawing: the wall's faces and the double line of glazing, nothing swept; sliding not read.
        let (_, items) = items_of(FillingKind::Window, Symbols::French, |f| {
            f.leaves = 0;
            f.sliding = true;
        });
        assert_eq!(arcs(&items), []);
        assert_eq!(items.len(), 4, "{items:?}");
        // LH3D's look: the frame and the glazing, no mullion.
        let (_, items) = items_of(FillingKind::Window, Symbols::Lh3d, |f| f.leaves = 0);
        assert_eq!(items.len(), 2, "{items:?}");
    }

    #[test]
    fn lh3d_windows_show_a_mullion_between_leaves() {
        let (ground, items) = items_of(FillingKind::Window, Symbols::Lh3d, |f| f.leaves = 3);
        let window = ground
            .openings
            .iter()
            .find(|o| o.filling.kind == FillingKind::Window)
            .unwrap();
        let wall = ground.wall(window.wall).unwrap();
        let extent = window.extent().unwrap();
        // The frame, the glazing, two mullions across the wall at a third and two thirds of the width; no swing.
        assert_eq!(items.len(), 4);
        assert_eq!(arcs(&items), []);
        let along = |p: DVec2| (p - wall.start).dot(wall.direction()) - extent.start.in_metres();
        let mut mullions: Vec<f64> = items
            .iter()
            .filter_map(|item| match &item.primitive {
                Primitive::Line {
                    points,
                    closed: false,
                    ..
                } if (along(points[0]) - along(points[1])).abs() < 1e-9 => {
                    Some(along(points[0]) / extent.width.in_metres())
                }
                _ => None,
            })
            .collect();
        mullions.sort_by(f64::total_cmp);
        assert!(
            mullions.len() == 2
                && (mullions[0] - 1.0 / 3.0).abs() < 1e-9
                && (mullions[1] - 2.0 / 3.0).abs() < 1e-9
        );
    }

    #[test]
    fn three_leaves_mirror_with_their_hinges() {
        let centres = |hinges| {
            let (ground, items) = items_of(FillingKind::Window, Symbols::French, move |f| {
                f.leaves = 3;
                if hinges {
                    f.leaf.flip_hinges();
                }
            });
            let window = ground
                .openings
                .iter()
                .find(|o| o.filling.kind == FillingKind::Window)
                .unwrap();
            let wall = ground.wall(window.wall).unwrap();
            let extent = window.extent().unwrap();
            let mut along: Vec<f64> = arcs(&items)
                .iter()
                .map(|(c, _)| {
                    ((c - wall.start).dot(wall.direction()) - extent.start.in_metres())
                        / extent.width.in_metres()
                })
                .collect();
            along.sort_by(f64::total_cmp);
            along
        };
        let (start, end) = (centres(false), centres(true));
        for (a, b) in start.iter().zip(end.iter().rev()) {
            assert!((a - (1.0 - b)).abs() < 1e-9, "{start:?} {end:?}");
        }
    }

    #[test]
    fn lh3d_symbols_frame_their_openings() {
        let project = crate::sample::house();
        let ground = &project.storeys[0].level;
        let drawing = crate::plan::drawing(ground, Symbols::Lh3d);
        for opening in &ground.openings {
            let items: Vec<&Item> = drawing
                .on(Family::Openings)
                .filter(|item| item.element == Some(opening.id))
                .collect();
            let closed = items
                .iter()
                .filter(|item| matches!(item.primitive, Primitive::Line { closed: true, .. }))
                .count();
            let arcs = items
                .iter()
                .filter(|item| matches!(item.primitive, Primitive::Arc { .. }))
                .count();
            match opening.filling.kind {
                // The frame and the leaf's panel, and its arc.
                FillingKind::Door => assert_eq!((closed, arcs), (2, 1)),
                // The frame, and the glazing's line.
                FillingKind::Window => assert_eq!((closed, arcs, items.len()), (1, 0, 2)),
                FillingKind::None => assert_eq!((closed, arcs), (1, 0)),
            }
        }
        // The French convention frames none of them.
        let french = crate::plan::drawing(ground, Symbols::French);
        assert!(
            !french
                .on(Family::Openings)
                .any(|item| matches!(item.primitive, Primitive::Line { closed: true, .. }))
        );
    }
}
