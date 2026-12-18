//! The roof demo: an invented house on a cross plan, its ground floor's arms longer than the first floor's, roofed
//! to show what a roof of home3d does (journal/D-005, D-008): segments stacked from the eaves up, a gable closed by
//! walls, a jerkinhead, a Dutch gable, a bellcast eaves, open sides against a wall, a lean-to, windows on a slope.
//! It is never the user's house (`AGENTS.md`).

use glam::DVec2;

use crate::edit::{Edit, LevelRef};
use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{
    Colour, Filling, FillingKind, FloorSlab, Leaf, LeafKind, Level, Material, Opening, Project,
    Roof, RoofSegment, RoofSide, RoofSideKind, RoofSideMaterials, Room, SlabMaterials, SlopeWindow,
    Storey, Wall, WallMaterials,
};
use crate::units::{Angle, Length};

/// A storey's height, floor to floor, metres.
const STOREY: f64 = 2.7;
/// The walls' height over their floor, metres: the slab over them takes the rest of the storey.
const WALL: f64 = 2.5;
/// The outer walls' thickness, metres.
const OUTER: f64 = 0.3;
/// The partitions' thickness, metres.
const PARTITION: f64 = 0.15;
/// The roofs' thickness, metres.
const ROOF: f64 = 0.25;
/// Half an arm's width, metres: every arm is 7 m wide.
const HALF: f64 = 3.5;
/// How far a roof's outline lies past the walls' axes: on their outer faces, so that no wall's top pokes through it.
const FACE: f64 = OUTER / 2.0;

/// Hands out identifiers in order, so the demo is the same on every call.
struct Ids(u128);

impl Ids {
    fn next(&mut self) -> Id {
        self.0 += 1;
        Id::from_u128(self.0)
    }
}

/// A cross centred on the origin, its east–west arm reaching `x` either side, its north–south arm `y`, both
/// [`HALF`] wide either side of their axis, all pushed out by `out` (a roof on the walls' outer faces):
/// counter-clockwise from the south-west arm's south corner.
fn cross(x: f64, y: f64, out: f64) -> Vec<DVec2> {
    let (x, y, half) = (x + out, y + out, HALF + out);
    [
        [-x, -half],
        [-half, -half],
        [-half, -y],
        [half, -y],
        [half, -half],
        [x, -half],
        [x, half],
        [half, half],
        [half, y],
        [-half, y],
        [-half, half],
        [-x, half],
    ]
    .map(DVec2::from)
    .to_vec()
}

fn wall(ids: &mut Ids, start: DVec2, end: DVec2, thickness: f64) -> Wall {
    Wall {
        id: ids.next(),
        start,
        end,
        thickness: Length::metres(thickness),
        height_start: Length::metres(WALL),
        height_end: Length::metres(WALL),
        materials: WallMaterials::default(),
        apex: None,
        closes: None,
        roof: None,
    }
}

/// The walls round `points`, in their order.
fn walls_round(ids: &mut Ids, points: &[DVec2]) -> Vec<Wall> {
    (0..points.len())
        .map(|k| wall(ids, points[k], points[(k + 1) % points.len()], OUTER))
        .collect()
}

/// An opening of `kind` in `wall`, `size` wide and high, its sill `sill` up, its middle `along` metres from the wall's
/// start.
fn opening(
    ids: &mut Ids,
    wall: &Wall,
    along: f64,
    kind: FillingKind,
    (size, sill): ([f64; 2], f64),
) -> Opening {
    Opening {
        id: ids.next(),
        wall: wall.id,
        position: Length::metres(along - size[0] / 2.0),
        outline: Polygon::rectangle(DVec2::new(0.0, sill), size.into()),
        filling: Filling {
            kind,
            name: match kind {
                FillingKind::Door => "Door".to_owned(),
                FillingKind::Window => "Window".to_owned(),
                FillingKind::None => String::new(),
            },
            asset: None,
            leaf: Leaf::default(),
            leaves: if kind == FillingKind::Window { 2 } else { 1 },
            sliding: false,
            fitted: None,
            mesh_hanging: None,
            leaf_kind: LeafKind::Rigid,
        },
    }
}

const WINDOW: ([f64; 2], f64) = ([1.2, 1.25], 0.9);
const DOOR: ([f64; 2], f64) = ([1.0, 2.15], 0.0);
/// A gable's window, over the wall's top before the gable is closed: within the wall once raised.
const GABLE_WINDOW: ([f64; 2], f64) = ([0.8, 0.8], 3.0);

fn room(ids: &mut Ids, name: &str, min: [f64; 2], max: [f64; 2]) -> Room {
    let inset = OUTER / 2.0;
    let (min, max) = (
        DVec2::from(min) + DVec2::splat(inset),
        DVec2::from(max) - DVec2::splat(inset),
    );
    Room {
        id: ids.next(),
        name: name.to_owned(),
        outline: Polygon::rectangle(min, max - min),
        floor: None,
        floor_offset: Length::ZERO,
    }
}

/// A sloped side at `degrees`, its overhang `overhang`.
fn slope(degrees: f64, overhang: f64) -> RoofSide {
    RoofSide {
        kind: pitch(degrees),
        overhang: Length::metres(overhang),
        thickness: Length::metres(ROOF),
        materials: RoofSideMaterials::default(),
        panels: None,
        windows: Vec::new(),
        above: Vec::new(),
    }
}

fn pitch(degrees: f64) -> RoofSideKind {
    RoofSideKind::Slope {
        pitch: Angle::degrees(degrees),
    }
}

/// A vertical side of the roof's own (lot 11g).
const UPRIGHT: RoofSideKind = RoofSideKind::Slope {
    pitch: RoofSideKind::UPRIGHT,
};

/// `side` of the kind `kind`.
fn of(kind: RoofSideKind, side: RoofSide) -> RoofSide {
    RoofSide { kind, ..side }
}

/// `side` with the segments `above` stacked over its first, each the height of the one under it and its kind.
fn stacked(side: RoofSide, above: &[(f64, RoofSideKind)]) -> RoofSide {
    RoofSide {
        above: above
            .iter()
            .map(|&(under, kind)| RoofSegment {
                under: Length::metres(under),
                kind,
                thickness: Length::metres(ROOF),
            })
            .collect(),
        ..side
    }
}

/// A gambrel's side: steep, then gentle from a metre up.
fn gambrel() -> RoofSide {
    stacked(slope(60.0, 0.2), &[(1.0, pitch(30.0))])
}

/// A side left open against the first floor's wall, its overhang none.
fn open() -> RoofSide {
    of(RoofSideKind::Hole, slope(0.0, 0.0))
}

/// A window on a slope, its lowest corner `offset` from the edge's first point in the slope's frame.
fn on_slope(ids: &mut Ids, offset: [f64; 2], size: [f64; 2]) -> SlopeWindow {
    SlopeWindow {
        id: ids.next(),
        name: "Roof window".to_owned(),
        offset: offset.into(),
        size: size.into(),
        asset: None,
    }
}

fn roof(ids: &mut Ids, name: &str, outline: Vec<DVec2>, sides: Vec<RoofSide>) -> Roof {
    Roof {
        id: ids.next(),
        name: name.to_owned(),
        outline: Polygon::new(outline),
        // On the storey's top, as the Roof tool puts a roof: a steep side's underside, lowered by its depth, stays
        // over the windows' heads.
        base: Length::metres(STOREY),
        sides,
        imported_faces: Vec::new(),
        windows: Vec::new(),
    }
}

/// The first floor's roof, over its cross: every arm's sides a gambrel's, and each arm's end its own: to the east a
/// gable, to the west a jerkinhead (a gable under a hip), both closed by walls; to the north a Dutch gable (a hip
/// under a vertical side), a window on its hip; to the south a bellcast eaves under a gambrel.
fn upper_roof(ids: &mut Ids) -> Roof {
    let south = stacked(slope(20.0, 0.5), &[(0.3, pitch(60.0)), (0.8, pitch(30.0))]);
    let east = of(RoofSideKind::Gable, slope(0.0, 0.3));
    let north = stacked(slope(45.0, 0.4), &[(1.2, UPRIGHT)]);
    let west = stacked(
        of(RoofSideKind::Gable, slope(0.0, 0.3)),
        &[(1.6, pitch(50.0))],
    );
    let mut sides = vec![
        gambrel(),
        gambrel(),
        south,
        gambrel(),
        gambrel(),
        east,
        gambrel(),
        gambrel(),
        north,
        gambrel(),
        gambrel(),
        west,
    ];
    // A window lies on its side's first segment (lot 11g): the Dutch gable's hip, 1.7 m up its slope.
    sides[8].windows = vec![on_slope(ids, [3.1, 0.3], [0.78, 0.98])];
    roof(ids, "First floor's roof", cross(6.5, 6.0, FACE), sides)
}

/// The ground floor's four arms past the first floor, each roofed against its wall, that side left open: to the east a
/// gambrel ending in a gable, to the west a lean-to (one slope, its sides gables), to the north a mansard's three
/// sides, to the south, over the entrance, a hip whose sides have a bellcast eaves, a window on its front.
fn wing_roofs(ids: &mut Ids) -> Vec<Roof> {
    let rectangle = |min: [f64; 2], max: [f64; 2]| {
        let (min, max) = (DVec2::from(min), DVec2::from(max));
        Polygon::rectangle(min, max - min).points().to_vec()
    };
    let gable = of(RoofSideKind::Gable, slope(0.0, 0.3));
    let east = roof(
        ids,
        "East wing's roof",
        rectangle([6.5 + FACE, -HALF - FACE], [10.0 + FACE, HALF + FACE]),
        vec![
            stacked(slope(60.0, 0.2), &[(1.0, pitch(25.0))]),
            gable.clone(),
            stacked(slope(60.0, 0.2), &[(1.0, pitch(25.0))]),
            open(),
        ],
    );
    let west = roof(
        ids,
        "West wing's lean-to",
        rectangle([-10.0 - FACE, -HALF - FACE], [-6.5 - FACE, HALF + FACE]),
        vec![gable.clone(), open(), gable, slope(25.0, 0.5)],
    );
    // A steep side's overhang short: its eaves, carried down at its pitch, would hide the windows under it.
    let mansard = || stacked(slope(70.0, 0.1), &[(0.8, pitch(25.0))]);
    let north = roof(
        ids,
        "North wing's roof",
        rectangle([-HALF - FACE, 6.0 + FACE], [HALF + FACE, 9.0 + FACE]),
        vec![open(), mansard(), mansard(), mansard()],
    );
    let bellcast = || stacked(slope(15.0, 0.5), &[(0.2, pitch(40.0))]);
    // Its front one slope, to carry a window (a window lies on its side's first segment, lot 11g).
    let mut porch = slope(40.0, 0.5);
    porch.windows = vec![on_slope(ids, [3.1, 0.4], [0.78, 0.98])];
    let south = roof(
        ids,
        "South wing's roof",
        rectangle([-HALF - FACE, -9.0 - FACE], [HALF + FACE, -6.0 - FACE]),
        vec![porch, bellcast(), open(), bellcast()],
    );
    vec![east, west, north, south]
}

/// The wall of `walls` from `start`.
fn from(walls: &[Wall], start: [f64; 2]) -> &Wall {
    walls
        .iter()
        .find(|wall| wall.start == DVec2::from(start))
        .expect("the demo's walls start there")
}

/// The ground floor: its cross's outer walls, a partition where each arm passes the first floor, a door between
/// each wing and the middle, the front door to the south, windows; the wings' roofs.
fn ground_floor(ids: &mut Ids) -> Level {
    let mut walls = walls_round(ids, &cross(10.0, 9.0, 0.0));
    for (start, end) in [
        ([6.5, -HALF], [6.5, HALF]),
        ([-6.5, HALF], [-6.5, -HALF]),
        ([HALF, 6.0], [-HALF, 6.0]),
        ([-HALF, -6.0], [HALF, -6.0]),
    ] {
        walls.push(wall(ids, start.into(), end.into(), PARTITION));
    }
    let mut openings = Vec::new();
    for wall in &walls[12..] {
        openings.push(opening(ids, wall, 3.5, FillingKind::Door, DOOR));
    }
    // The arms' ends, and their sides past the first floor: a window each, clear of where Close the gables cuts.
    for (start, along) in [
        ([10.0, -HALF], 3.5),
        ([HALF, 9.0], 3.5),
        ([-10.0, HALF], 3.5),
        ([-10.0, -HALF], 1.75),
        ([HALF, -HALF], 4.75),
        ([10.0, HALF], 1.75),
        ([-HALF, HALF], 4.75),
        ([HALF, -9.0], 1.5),
        ([HALF, HALF], 4.5),
        ([-HALF, -HALF], 4.5),
        ([-HALF, 9.0], 1.5),
    ] {
        openings.push(opening(
            ids,
            from(&walls, start),
            along,
            FillingKind::Window,
            WINDOW,
        ));
    }
    openings.push(opening(
        ids,
        from(&walls, [-HALF, -9.0]),
        3.5,
        FillingKind::Door,
        DOOR,
    ));
    let rooms = vec![
        room(ids, "Kitchen", [6.5, -HALF], [10.0, HALF]),
        room(ids, "Workshop", [-10.0, -HALF], [-6.5, HALF]),
        room(ids, "Study", [-HALF, 6.0], [HALF, 9.0]),
        room(ids, "Entrance", [-HALF, -9.0], [HALF, -6.0]),
    ];
    Level {
        walls,
        openings,
        rooms,
        roofs: wing_roofs(ids),
        ..Level::default()
    }
}

/// The first floor: its cross's walls, standing on the ground floor's outer walls and partitions; a window in each
/// arm's sides, its ends behind the wings' roofs; a small one high in the gables closed to the east and the west, over
/// the wings' roofs, which Close the gables carries up with the wall it raises.
fn first_floor(ids: &mut Ids) -> Level {
    let walls = walls_round(ids, &cross(6.5, 6.0, 0.0));
    let mut openings = Vec::new();
    for wall in &walls {
        let length = wall.start.distance(wall.end);
        if length < 2.0 * HALF {
            openings.push(opening(
                ids,
                wall,
                length / 2.0,
                FillingKind::Window,
                WINDOW,
            ));
        }
    }
    for end in [[6.5, -HALF], [-6.5, HALF]] {
        openings.push(opening(
            ids,
            from(&walls, end),
            HALF,
            FillingKind::Window,
            GABLE_WINDOW,
        ));
    }
    Level {
        walls,
        openings,
        roofs: vec![upper_roof(ids)],
        ..Level::default()
    }
}

fn storey(ids: &mut Ids, name: &str, rank: f64, outline: Vec<DVec2>, level: Level) -> Storey {
    Storey {
        id: ids.next(),
        name: name.to_owned(),
        elevation: Length::metres(STOREY * rank),
        height: Length::metres(STOREY),
        floor: Some(FloorSlab {
            outline: Polygon::new(outline),
            thickness: Length::metres(STOREY - WALL),
            materials: SlabMaterials::default(),
        }),
        level,
    }
}

/// The roof demo's house, its gables closed by walls as Close the gables does (journal/D-009).
///
/// # Panics
///
/// Never: closing the gables of the roofs built here is refused by nothing (the module's tests).
#[must_use]
pub fn house() -> Project {
    let mut ids = Ids(0);
    let ground = ground_floor(&mut ids);
    let upper = first_floor(&mut ids);
    let storeys = vec![
        // Their slabs out to the walls' outer faces, over the walls under them.
        storey(
            &mut ids,
            "Ground floor",
            0.0,
            cross(10.0, 9.0, FACE),
            ground,
        ),
        storey(&mut ids, "First floor", 1.0, cross(6.5, 6.0, FACE), upper),
    ];
    let material = |ids: &mut Ids, name: &str, colour: [f32; 4]| Material {
        id: ids.next(),
        name: name.to_owned(),
        colour: Colour::linear(colour),
        texture: None,
    };
    let render = material(&mut ids, "Demo/Lime render", [0.82, 0.78, 0.68, 1.0]);
    let paint = material(&mut ids, "Demo/White paint", [0.85, 0.85, 0.82, 1.0]);
    let slate = material(&mut ids, "Demo/Slate", [0.16, 0.18, 0.22, 1.0]);
    let tiles = material(&mut ids, "Demo/Clay tiles", [0.48, 0.12, 0.05, 1.0]);
    let timber = material(&mut ids, "Demo/Timber", [0.45, 0.30, 0.16, 1.0]);
    let mut storeys = storeys;
    for (rank, storey) in storeys.iter_mut().enumerate() {
        for wall in &mut storey.level.walls {
            wall.materials = WallMaterials {
                left: Some(paint.id),
                right: Some(render.id),
                top: Some(render.id),
                ends: Some(render.id),
            };
        }
        // The first floor's roof in slate, the wings' in clay tiles: the eye tells them apart.
        let top = if rank == 0 { tiles.id } else { slate.id };
        for roof in &mut storey.level.roofs {
            for side in &mut roof.sides {
                side.materials = RoofSideMaterials {
                    top: Some(top),
                    under: Some(timber.id),
                    edge: Some(timber.id),
                };
            }
        }
    }
    let mut project = Project {
        name: "Roof demo".to_owned(),
        north: Angle::ZERO,
        site: Level::default(),
        storeys,
        materials: vec![render, paint, slate, tiles, timber],
        layers: Vec::new(),
    }
    .with_layers();
    // The gables closed, as the Roof tool's button closes them.
    let closed: Vec<(LevelRef, Id)> = project
        .storeys
        .iter()
        .flat_map(|storey| {
            storey
                .level
                .roofs
                .iter()
                .filter(|roof| {
                    roof.sides
                        .iter()
                        .any(|side| side.kind == RoofSideKind::Gable)
                })
                .map(|roof| (LevelRef::Storey(storey.id), roof.id))
        })
        .collect();
    for (level, roof) in closed {
        let fresh = project.fresh_id();
        crate::edit::apply(&mut project, &Edit::CloseGables { level, roof, fresh })
            .expect("the demo's gables close");
    }
    project
}

/// The roof demo as a bundle, ready to write or to show.
#[must_use]
pub fn bundle() -> crate::Bundle {
    crate::Bundle {
        project: house(),
        files: std::collections::BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roof_demo_is_sound_and_every_roof_generated() {
        let project = house();
        assert_eq!(project.validate(), Vec::new());
        let roofs: Vec<&Roof> = project.levels().flat_map(|level| &level.roofs).collect();
        assert_eq!(roofs.len(), 5);
        for roof in roofs {
            assert_eq!(crate::solid::generates(roof), Ok(()), "{}", roof.name);
        }
        // Every roof with a gable has it closed: a wall bound to it.
        for storey in &project.storeys {
            for roof in &storey.level.roofs {
                if roof
                    .sides
                    .iter()
                    .any(|side| side.kind == RoofSideKind::Gable)
                {
                    assert!(
                        storey
                            .level
                            .walls
                            .iter()
                            .any(|wall| wall.roof == Some(roof.id)),
                        "{}",
                        roof.name
                    );
                }
            }
        }
        // No opening runs past its wall's ends.
        for level in project.levels() {
            for opening in &level.openings {
                let wall = level
                    .walls
                    .iter()
                    .find(|wall| wall.id == opening.wall)
                    .expect("its wall");
                let extent = opening.extent().expect("an opening of a width");
                assert!(extent.start.in_metres() > 0.0, "{}", opening.id);
                assert!(
                    (extent.start + extent.width) < wall.length(),
                    "{}",
                    opening.id
                );
            }
        }
    }

    #[test]
    fn the_roof_demo_is_the_same_on_every_call() {
        assert_eq!(house(), house());
    }
}
