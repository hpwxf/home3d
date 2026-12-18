//! An invented house, small but complete: two storeys, a roof, openings, rooms, a stair void, a measurement, an
//! underlay and a reference car. Tests across the crates use it; it is never the user's house (`AGENTS.md`).

use glam::{DVec2, DVec3};

use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::{
    Binding, Colour, Filling, FillingKind, FloorSlab, Leaf, LeafKind, Level, Material, Measurement,
    Object, Opening, Project, Roof, RoofFace, RoofSide, RoofSideKind, RoofSideMaterials, Room,
    SlabOpening, Storey, Underlay, Wall, WallMaterials,
};
use crate::units::{Angle, Length};

/// Stand-in faces for `roof`, as if imported (journal/D-005), so that the sample has a roof in 3D: a gable roof over
/// the rectangle from `low` to `high` (the walls' outer faces), its ridge along `x`, at the roof's base on the
/// rectangle's edges, rising at the pitch of its first side and reaching that side's overhang past them. Thin: its
/// two slopes and its two gable ends, where LH3D hands over each roof's whole solid.
fn gable_roof(roof: &Roof, (low, high): (DVec2, DVec2)) -> Vec<Vec<DVec3>> {
    let Some(RoofSide {
        kind: RoofSideKind::Slope { pitch },
        overhang,
        ..
    }) = roof.sides.first()
    else {
        return Vec::new();
    };
    let (base, rise, overhang) = (
        roof.base.in_metres(),
        pitch.in_radians().tan(),
        overhang.in_metres(),
    );
    let middle = f64::midpoint(low.y, high.y);
    let ridge = base + (middle - low.y) * rise;
    let eave = base - overhang * rise;
    let (x0, x1, y0, y1) = (
        low.x - overhang,
        high.x + overhang,
        low.y - overhang,
        high.y + overhang,
    );
    vec![
        vec![
            DVec3::new(x0, y0, eave),
            DVec3::new(x1, y0, eave),
            DVec3::new(x1, middle, ridge),
            DVec3::new(x0, middle, ridge),
        ],
        vec![
            DVec3::new(x1, y1, eave),
            DVec3::new(x0, y1, eave),
            DVec3::new(x0, middle, ridge),
            DVec3::new(x1, middle, ridge),
        ],
        vec![
            DVec3::new(low.x, high.y, base),
            DVec3::new(low.x, low.y, base),
            DVec3::new(low.x, middle, ridge),
        ],
        vec![
            DVec3::new(high.x, low.y, base),
            DVec3::new(high.x, high.y, base),
            DVec3::new(high.x, middle, ridge),
        ],
    ]
}

/// Hands out identifiers in order, so the sample is the same on every call.
struct Ids(u128);

impl Ids {
    fn next(&mut self) -> Id {
        self.0 += 1;
        Id::from_u128(self.0)
    }
}

fn wall(ids: &mut Ids, start: [f64; 2], end: [f64; 2], thickness: f64, height: f64) -> Wall {
    Wall {
        id: ids.next(),
        start: start.into(),
        end: end.into(),
        thickness: Length::metres(thickness),
        height_start: Length::metres(height),
        height_end: Length::metres(height),
        materials: crate::model::WallMaterials::default(),
        apex: None,
        closes: None,
        roof: None,
    }
}

/// The four outer walls of a 9 m by 7 m box, counter-clockwise from the south-west corner.
fn outer_walls(ids: &mut Ids, height: f64) -> Vec<Wall> {
    let corners = [[0.0, 0.0], [9.0, 0.0], [9.0, 7.0], [0.0, 7.0]];
    (0..4)
        .map(|i| wall(ids, corners[i], corners[(i + 1) % 4], 0.25, height))
        .collect()
}

fn opening(
    ids: &mut Ids,
    wall: Id,
    position: f64,
    kind: FillingKind,
    size: [f64; 2],
    sill: f64,
) -> Opening {
    Opening {
        id: ids.next(),
        wall,
        position: Length::metres(position),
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
            leaves: 1,
            sliding: false,
            fitted: None,
            mesh_hanging: None,
            leaf_kind: LeafKind::Rigid,
        },
    }
}

fn room(ids: &mut Ids, name: &str, min: [f64; 2], size: [f64; 2]) -> Room {
    Room {
        id: ids.next(),
        name: name.to_owned(),
        outline: Polygon::rectangle(min.into(), size.into()),
        floor: None,
        floor_offset: Length::ZERO,
    }
}

/// The ground floor: a living room and a kitchen, a door, a window, a measurement along the south wall.
fn ground_floor(ids: &mut Ids) -> Level {
    let mut ground = Level {
        walls: outer_walls(ids, 2.5),
        ..Level::default()
    };
    ground
        .walls
        .push(wall(ids, [5.7, 0.0], [5.7, 7.0], 0.1, 2.5));
    let (south, east) = (ground.walls[0].id, ground.walls[1].id);
    ground.openings = vec![
        opening(ids, south, 1.0, FillingKind::Door, [0.93, 2.04], 0.0),
        opening(ids, east, 2.0, FillingKind::Window, [1.2, 1.25], 0.9),
    ];
    ground.rooms = vec![
        room(ids, "Living room", [0.125, 0.2], [5.5, 6.6]),
        room(ids, "Kitchen", [5.75, 0.2], [3.125, 6.6]),
    ];
    ground.measurements = vec![Measurement {
        id: ids.next(),
        start: DVec3::new(0.0, 0.0, 0.0),
        end: DVec3::new(9.0, 0.0, 0.0),
        offset: Length::metres(-0.8),
        bindings: [
            Some(Binding {
                element: south,
                point: 0,
            }),
            Some(Binding {
                element: south,
                point: 1,
            }),
        ],
    }];

    ground
}

/// The first floor: a bedroom, the stair void, the roof.
fn first_floor(ids: &mut Ids) -> Level {
    let mut upper = Level {
        walls: outer_walls(ids, 2.3),
        ..Level::default()
    };
    upper.slab_openings = vec![SlabOpening {
        id: ids.next(),
        outline: Polygon::rectangle(DVec2::new(4.6, 4.0), DVec2::new(1.0, 2.8)),
    }];
    upper.rooms = vec![room(ids, "Bedroom", [0.125, 0.125], [4.4, 6.75])];
    let slope = RoofSide {
        kind: RoofSideKind::Slope {
            pitch: Angle::degrees(35.0),
        },
        overhang: Length::metres(0.4),
        thickness: Length::metres(0.25),
        materials: RoofSideMaterials::default(),
        panels: None,
        windows: Vec::new(),
        above: Vec::new(),
    };
    let gable = RoofSide {
        kind: RoofSideKind::Gable,
        ..slope.clone()
    };
    let mut roof = Roof {
        id: ids.next(),
        name: "Main roof".to_owned(),
        outline: Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0)),
        base: Length::metres(2.3),
        sides: vec![slope.clone(), gable.clone(), slope, gable],
        imported_faces: Vec::new(),
        windows: Vec::new(),
    };
    // Seated on the outer walls' outer faces, a quarter of their thickness outside the outline on their axes.
    roof.imported_faces = gable_roof(&roof, (DVec2::splat(-0.125), DVec2::new(9.125, 7.125)))
        .into_iter()
        .map(|points| RoofFace {
            points,
            material: None,
        })
        .collect();
    upper.roofs = vec![roof];

    upper
}

/// The site: a fence, the site underlay, the reference car.
fn site(ids: &mut Ids) -> Level {
    let mut site = Level::default();
    site.walls
        .push(wall(ids, [-2.0, -3.0], [14.0, -3.0], 0.1, 1.2));
    site.underlays.push(Underlay {
        id: ids.next(),
        name: "Site plan".to_owned(),
        image: "images/site-plan.png".to_owned(),
        centre: DVec2::new(6.0, 3.5),
        size: DVec2::new(24.0, 16.0),
        rotation: Angle::ZERO,
        opacity: 0.4,
    });
    site.objects.push(Object {
        id: ids.next(),
        name: "Car".to_owned(),
        asset: None,
        position: DVec3::new(11.5, 2.0, 0.0),
        rotation: Angle::degrees(90.0),
        size: DVec3::new(4.7, 1.85, 1.45),
        tilt: crate::units::Angle::ZERO,
    });

    site
}

/// The invented house.
#[must_use]
pub fn house() -> Project {
    let mut ids = Ids(0);
    let ground = ground_floor(&mut ids);
    let upper = first_floor(&mut ids);
    let site = site(&mut ids);
    let outline = Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0));
    let storeys = vec![
        Storey {
            id: ids.next(),
            name: "Ground floor".to_owned(),
            elevation: Length::ZERO,
            height: Length::metres(2.7),
            floor: Some(FloorSlab {
                outline: outline.clone(),
                thickness: Length::metres(0.2),
                materials: crate::model::SlabMaterials::default(),
            }),
            level: ground,
        },
        Storey {
            id: ids.next(),
            name: "First floor".to_owned(),
            elevation: Length::metres(2.7),
            height: Length::metres(2.5),
            floor: Some(FloorSlab {
                outline,
                thickness: Length::metres(0.2),
                materials: crate::model::SlabMaterials::default(),
            }),
            level: upper,
        },
    ];
    // Materials last, so that the elements keep the identifiers they had before them.
    let material = |ids: &mut Ids, name: &str, colour: [f32; 4]| Material {
        id: ids.next(),
        name: name.to_owned(),
        colour: Colour::linear(colour),
        texture: None,
    };
    let render = material(&mut ids, "Sample/Cream render", [0.80, 0.72, 0.55, 1.0]);
    let paint = material(&mut ids, "Sample/White paint", [0.85, 0.85, 0.82, 1.0]);
    let coping = material(&mut ids, "Sample/Brick coping", [0.45, 0.12, 0.07, 1.0]);
    let oak = material(&mut ids, "Sample/Oak floor", [0.55, 0.35, 0.18, 1.0]);
    let tiles = material(&mut ids, "Sample/Clay tiles", [0.48, 0.10, 0.05, 1.0]);
    let mut storeys = storeys;
    for storey in &mut storeys {
        for wall in &mut storey.level.walls {
            wall.materials = WallMaterials {
                // The outer walls run counter-clockwise: their right face looks out.
                left: Some(paint.id),
                right: Some(render.id),
                top: Some(coping.id),
                ends: Some(render.id),
            };
        }
        for room in &mut storey.level.rooms {
            room.floor = Some(oak.id);
        }
        for roof in &mut storey.level.roofs {
            for face in &mut roof.imported_faces {
                face.material = Some(tiles.id);
            }
        }
    }
    Project {
        name: "Sample house".to_owned(),
        north: Angle::ZERO,
        site,
        storeys,
        materials: vec![render, paint, coping, oak, tiles],
        layers: Vec::new(),
    }
    .with_layers()
}

/// The sample's site plan: a 16 × 16 grey grid, a valid PNG small enough to keep in the source.
pub const SITE_PLAN_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x10, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x98, 0xa0,
    0xbd, 0x00, 0x00, 0x00, 0x17, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xf8, 0x8f, 0x06, 0x18,
    0xfe, 0xbf, 0x86, 0x00, 0x18, 0x4d, 0x2f, 0x81, 0xc1, 0xe1, 0x0e, 0x00, 0xe7, 0xd1, 0xef, 0xb1,
    0x33, 0x43, 0x1d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The sample house as a bundle, its site plan included, ready to write or to show.
#[must_use]
pub fn bundle() -> crate::Bundle {
    let project = house();
    let mut files = std::collections::BTreeMap::new();
    for underlay in project.levels().flat_map(|level| &level.underlays) {
        files.insert(underlay.image.clone(), SITE_PLAN_PNG.to_vec());
    }
    crate::Bundle { project, files }
}
