//! The domain model (journal/D-005): a project holds a site level and storeys; each level holds its parametric
//! elements. Plan coordinates are absolute metres; heights are relative to the level's elevation; `z` is up.
//!
//! Only parameters are stored. Joins, footprints, areas, meshes and drawings are derived; the one exception, a roof's
//! imported faces, is named as such ([`Roof::imported_faces`]).

use std::collections::HashSet;

use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::geometry::Polygon;
use crate::id::Id;
use crate::units::{Angle, Length};

/// A house: its site and its storeys.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Project {
    /// The project's name, as the user gave it.
    pub name: String,
    /// The direction of north, counter-clockwise from the plan's `+y` (from the compass).
    pub north: Angle,
    /// What lies outside the building: fences, low walls, the site underlay, outdoor objects. Elevation 0.
    pub site: Level,
    /// The building's storeys, ordered upwards.
    pub storeys: Vec<Storey>,
    /// The materials the elements name (journal/D-005, R4).
    #[serde(default)]
    pub materials: Vec<Material>,
    /// The layers the user names and puts elements on (journal/D-013), in their order: the first holds every
    /// element its level puts on none. At least one, Main, once made or read ([`Project::with_layers`]); absent from
    /// bundles before schema 9.
    #[serde(default)]
    pub layers: Vec<Layer>,
}

/// A layer of the project's own (journal/D-013): what the user names and puts elements on (an existing
/// state, the electricity…), shared by every level, shown or hidden at once by the views' eyes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    /// Its identifier, unique among the project's elements, storeys, materials and layers.
    pub id: Id,
    /// Its name, as the user gave it; never empty.
    pub name: String,
}

impl Layer {
    /// The name of the layer a project is given when it has none.
    pub const MAIN: &'static str = "Main";
}

/// A material: what a surface is made of, as the 3D view colours it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// Its identifier: LH3D's datablock GUID for an imported one, so that a re-import finds the same.
    pub id: Id,
    /// Its name, as LH3D's library gives it ("Matte paint/9001 cream").
    pub name: String,
    /// Its colour, its alpha the opacity: below 1, the surface is seen through (glass). With a texture, its overall
    /// colour, the texture's tint times its picture's mean, for what draws it untextured.
    pub colour: Colour,
    /// Its texture, if any (journal/D-005, R6); absent from bundles written before textures.
    #[serde(default)]
    pub texture: Option<MaterialTexture>,
}

/// A material's texture: a picture repeated over a surface (journal/D-005, R6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialTexture {
    /// The picture, a path in the bundle (`textures/…`).
    pub image: String,
    /// What the picture is multiplied by, linear, its alpha the opacity.
    pub tint: Colour,
    /// The size one copy of the picture covers on a surface the core derives (a wall, a slab, a roof), before
    /// [`MaterialTexture::transform`], metres: `x` across the picture, `y` down it. A mesh's own texture
    /// coordinates ignore it.
    pub size: DVec2,
    /// What turns a surface's coordinates (a derived face's divided by `size`, a mesh's own) into the picture's: two
    /// rows, `u' = a·u + b·v + c` (LH3D's `user_values`, its texture scale about the picture's middle). The identity
    /// in bundles written before it.
    #[serde(default = "MaterialTexture::identity")]
    pub transform: [[f64; 3]; 2],
    /// Whether the picture's clear pixels (alpha below one half) are cut out of the surface rather than blended:
    /// leaves, a car's outline (LH3D's `alpha_test`).
    #[serde(default)]
    pub cut_out: bool,
}

impl MaterialTexture {
    /// The transform that leaves coordinates as they are.
    pub const IDENTITY: [[f64; 3]; 2] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

    fn identity() -> [[f64; 3]; 2] {
        Self::IDENTITY
    }
}

/// A colour in linear RGB, as light adds up, with its opacity; each channel from 0 to 1. A front end encodes it for
/// its screen (sRGB) once, at the border.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Colour {
    /// Red, linear.
    pub r: f32,
    /// Green, linear.
    pub g: f32,
    /// Blue, linear.
    pub b: f32,
    /// Opacity: 1 opaque, 0 invisible.
    pub a: f32,
}

impl Colour {
    /// The colour of linear channels `[r, g, b, a]`.
    #[must_use]
    pub const fn linear([r, g, b, a]: [f32; 4]) -> Self {
        Self { r, g, b, a }
    }

    /// Its channels, `[r, g, b, a]`, linear.
    #[must_use]
    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// Whether it is seen through.
    #[must_use]
    pub fn is_see_through(self) -> bool {
        self.a < 1.0
    }
}

impl Project {
    /// The material with this identifier, if the project holds it.
    #[must_use]
    pub fn material(&self, id: Id) -> Option<&Material> {
        self.materials.iter().find(|material| material.id == id)
    }
}

/// One surface of an element of a level that names its material: what the materials' picker sets (lot 9k,
/// journal/D-009, R25). Not stored: an edit and a solid's part name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialSlot {
    /// A wall's face on one side of its axis; the left face's material also dresses its openings' reveals.
    WallFace {
        /// The wall.
        wall: Id,
        /// Which side, looking from its start to its end.
        face: WallFace,
    },
    /// A wall's top.
    WallTop {
        /// The wall.
        wall: Id,
    },
    /// A room's floor.
    Floor {
        /// The room.
        room: Id,
    },
    /// A surface of the level's storey's floor slab.
    Slab(SheetFace),
    /// A surface of a generated roof over one of its sides.
    RoofSide {
        /// The roof.
        roof: Id,
        /// The side, its index among the roof's sides (the outline's edges).
        side: usize,
        /// Which of its surfaces.
        face: SheetFace,
    },
    /// A surface of a stair (lot 9m): its treads and landings, its risers, or the rest.
    Stair {
        /// The stair.
        stair: Id,
        /// Which of its surfaces.
        face: StairFace,
    },
}

/// A stair's surface, as [`StairMaterials`] names its materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StairFace {
    /// Its treads and landings, walked on.
    Treads,
    /// Its risers.
    Risers,
    /// The rest: its sides and its underside.
    Sides,
}

impl StairFace {
    /// Every surface, the treads first.
    pub const ALL: [Self; 3] = [Self::Treads, Self::Risers, Self::Sides];
}

/// A surface of a solid that is a sheet: a floor slab, or a roof over one of its sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetFace {
    /// Its upper face: a slab's top, under the rooms' floors; a roof's covering.
    Top,
    /// Its lower face: a slab's underside, the ceiling of the storey below; a roof's soffit and ceiling.
    Under,
    /// Its edge across its thickness: round a slab's outline and its voids, along a roof's eaves and gables.
    Edge,
}

impl SheetFace {
    /// Every face, top first.
    pub const ALL: [Self; 3] = [Self::Top, Self::Under, Self::Edge];
}

/// A storey of the building.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Storey {
    /// The storey's identifier.
    pub id: Id,
    /// Its name ("Ground floor"), possibly empty.
    pub name: String,
    /// The height of its floor's top above the site, absolute.
    pub elevation: Length,
    /// From its floor to the next storey's floor slab.
    pub height: Length,
    /// The structural slab under the storey, if any (LH3D's `BuildingSlab`).
    pub floor: Option<FloorSlab>,
    /// What the storey holds.
    pub level: Level,
}

impl Storey {
    /// The height a storey made by the user takes until set (lot 9i), as the Wall tool's walls.
    pub const DEFAULT_HEIGHT: Length = Length::metres(2.5);

    /// How high a room's floor may be raised within the storey, never reached (journal/D-005, R18): its
    /// height, where the next storey begins. Not less a headroom: an imported storey may be shorter than any (LH3D
    /// models a split level as storeys a few risers apart).
    #[must_use]
    pub fn highest_floor(&self) -> Length {
        self.height
    }
}

/// A floor slab: an outline and a thickness below the storey's elevation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FloorSlab {
    /// The slab's outline in plan.
    pub outline: Polygon,
    /// Its thickness, downwards from the storey's elevation.
    pub thickness: Length,
    /// The materials of its surfaces.
    #[serde(default)]
    pub materials: SlabMaterials,
}

/// The materials of a floor slab's surfaces, each a [`Material`]'s identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SlabMaterials {
    /// Its top, under the rooms' floors.
    pub top: Option<Id>,
    /// Its edge, round its outline and its voids.
    pub edge: Option<Id>,
    /// Its underside: the ceiling of the storey below.
    pub under: Option<Id>,
}

/// The elements of one level (the site or a storey).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Level {
    /// The walls.
    pub walls: Vec<Wall>,
    /// The openings, each in one of this level's walls.
    pub openings: Vec<Opening>,
    /// The rooms, as floor polygons.
    pub rooms: Vec<Room>,
    /// The holes in the floor drawn by hand or imported (LH3D's stair voids); a stair's own is derived from it.
    pub slab_openings: Vec<SlabOpening>,
    /// The roofs.
    pub roofs: Vec<Roof>,
    /// The dimension lines.
    pub measurements: Vec<Measurement>,
    /// The images under the plan.
    pub underlays: Vec<Underlay>,
    /// The placed objects (furniture, the reference car…).
    pub objects: Vec<Object>,
    /// The flat panels (solar panels on a roof), as LH3D placed them (journal/D-005, R7); absent from bundles
    /// written before them.
    #[serde(default)]
    pub panels: Vec<Panel>,
    /// The stairs standing on this level (journal/D-005, R15); absent from bundles before schema 7.
    #[serde(default)]
    pub stairs: Vec<Stair>,
    /// The free texts written on its plan (journal/D-005, R15); absent from bundles before schema 7.
    #[serde(default)]
    pub texts: Vec<Text>,
    /// The elements the user marked hidden (journal/D-005, R11): drawn in no 3D view, and in the plan as
    /// a setting says. Absent from bundles written before the mark.
    #[serde(default)]
    pub hidden: std::collections::BTreeSet<Id>,
    /// The layer each element is on, by its identifier (journal/D-013): an element absent from it is on the
    /// project's first layer ([`Project::layer_of`]). Absent from bundles before schema 9.
    #[serde(default)]
    pub layer_of: std::collections::BTreeMap<Id, Id>,
}

/// A flat panel, as LH3D placed it (a `WallPanel`: a solar panel on a roof's slope), journal/D-005, R7.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    /// Its identifier.
    pub id: Id,
    /// Its name, possibly empty.
    pub name: String,
    /// Its outer face, a planar polygon counter-clockwise seen from outside: plan `x`, `y`, and height above the
    /// level's floor.
    pub face: Vec<DVec3>,
    /// How far its back lies behind its face.
    pub thickness: Length,
    /// The material of its face, and of the rest (its back and its edges).
    #[serde(default)]
    pub materials: PanelMaterials,
}

/// The materials of a panel's surfaces; `None` where the front end's palette colours it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PanelMaterials {
    /// Its outer face.
    pub face: Option<Id>,
    /// Its back and its edges.
    pub rest: Option<Id>,
}

/// A straight wall: an axis on the floor, a thickness centred on it, a top that may slope, and turn once at an apex
/// (a gable's wall, journal/D-005, R24).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wall {
    /// The wall's identifier.
    pub id: Id,
    /// The axis's start, in plan.
    pub start: DVec2,
    /// The axis's end, in plan.
    pub end: DVec2,
    /// The thickness, half on each side of the axis.
    pub thickness: Length,
    /// The top's height above the level's floor at the start.
    pub height_start: Length,
    /// The top's height above the level's floor at the end.
    pub height_end: Length,
    /// The materials of its surfaces.
    #[serde(default)]
    pub materials: WallMaterials,
    /// Where its top turns, if it does: straight from `height_start` up or down to the apex, then to `height_end`
    /// (journal/D-005, R24). None in bundles before schema 10.
    #[serde(default)]
    pub apex: Option<Apex>,
    /// The roof whose gable it closes, when Close the gables put or raised it, with what to give back when the
    /// gables open again (journal/D-005, R25). None in bundles before schema 10.
    #[serde(default)]
    pub closes: Option<Closing>,
    /// The roof it rises to, of its level or of the level above: where that roof's underside lies over it, its top
    /// is the underside, its stored top holding elsewhere (journal/D-005, R-new-bound). None in bundles before
    /// schema 12.
    #[serde(default)]
    pub roof: Option<Id>,
}

/// What a wall closing a roof's gable remembers (lot 10d): the roof, and, for a wall the closing raised rather than
/// put, its top as it was and the wall it was cut from, so that turning the roof's ridge gives the walls back as they
/// were.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Closing {
    /// The roof whose gable it closes.
    pub roof: Id,
    /// Its top before it was raised; `None` for a wall the closing put, which goes when the gables open.
    pub raised: Option<Raised>,
}

/// A wall's top before Close the gables raised it, and the wall it was cut from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Raised {
    /// The wall it was a part of before the closing cut it (its own identifier when not cut): parts of one wall are
    /// merged again when the gables open.
    pub from: Id,
    /// Its top's height at its start, before.
    pub height_start: Length,
    /// Its top's height at its end, before.
    pub height_end: Length,
    /// Its apex, before.
    pub apex: Option<Apex>,
    /// The roof it rose to, before (journal/D-005, R-new-bound). None in bundles before schema 12.
    #[serde(default)]
    pub roof: Option<Id>,
}

/// The point where a wall's top turns, in the wall's plane: a gable's wall rises to it under the ridge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Apex {
    /// Its distance along the axis from the wall's start, strictly between the two ends.
    pub along: Length,
    /// The top's height there, above the level's floor.
    pub height: Length,
}

/// The materials of a wall's surfaces, each a [`Material`]'s identifier; sides as [`WallFace`] names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WallMaterials {
    /// Its left face, and the reveals of its openings.
    pub left: Option<Id>,
    /// Its right face.
    pub right: Option<Id>,
    /// Its top.
    pub top: Option<Id>,
    /// Its ends, at the joins.
    pub ends: Option<Id>,
}

impl Wall {
    /// The axis's length.
    #[must_use]
    pub fn length(&self) -> Length {
        Length::metres(self.start.distance(self.end))
    }

    /// The unit vector from start to end; zero for a wall of no length.
    #[must_use]
    pub fn direction(&self) -> DVec2 {
        (self.end - self.start).normalize_or_zero()
    }

    /// The apex, when it lies strictly between the wall's ends: one past them is no apex, the top straight.
    #[must_use]
    pub fn apex_within(&self) -> Option<Apex> {
        let length = self.length();
        self.apex
            .filter(|apex| apex.along > Length::ZERO && apex.along < length)
    }

    /// The top's height above the level's floor `along` from the start, along the axis: straight between the ends and
    /// the apex, carried past the ends as the nearest stretch runs.
    #[must_use]
    pub fn top_at(&self, along: Length) -> Length {
        let length = self.length().in_metres();
        let (start, end) = (self.height_start.in_metres(), self.height_end.in_metres());
        let line = |(s0, h0): (f64, f64), (s1, h1): (f64, f64), s: f64| {
            if (s1 - s0).abs() < f64::EPSILON {
                h0
            } else {
                h0 + (h1 - h0) * (s - s0) / (s1 - s0)
            }
        };
        let s = along.in_metres();
        let height = match self.apex_within() {
            Some(apex) => {
                let peak = (apex.along.in_metres(), apex.height.in_metres());
                if s <= peak.0 {
                    line((0.0, start), peak, s)
                } else {
                    line(peak, (length, end), s)
                }
            }
            None => line((0.0, start), (length, end), s),
        };
        Length::metres(height)
    }

    /// The top's lowest and highest heights above the level's floor, over the wall.
    #[must_use]
    pub fn tops(&self) -> (Length, Length) {
        let mut heights = vec![self.height_start, self.height_end];
        heights.extend(self.apex_within().map(|apex| apex.height));
        let low = heights.iter().copied().fold(heights[0], Length::min);
        let high = heights.iter().copied().fold(heights[0], Length::max);
        (low, high)
    }
}

/// A hole in a wall, possibly filled by a door or a window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// The opening's identifier.
    pub id: Id,
    /// The wall that holds it, in the same level.
    pub wall: Id,
    /// The distance along the wall's axis, from its start, to the outline's origin.
    pub position: Length,
    /// The outline in the wall's plane: `x` along the wall from `position`, `y` up from the level's floor.
    pub outline: Polygon,
    /// What fills it.
    pub filling: Filling,
}

/// How far apart a duplicated door or window stands from the one it copies.
const BESIDE: Length = Length::metres(0.1);

impl Opening {
    /// A new opening of `kind` on `wall`, its middle `centre` from the wall's start, kept within the wall where it
    /// fits, at the size such an opening usually has: a door or an empty opening 0.9 m wide and 2.1 m high, a window
    /// 1.2 m wide from a sill at 0.9 m to a head at 2.15 m. It names no mesh: the 3D view builds a door or window
    /// from our kit of its kind (journal/D-011).
    #[must_use]
    pub fn new(id: Id, wall: &Wall, kind: FillingKind, centre: Length) -> Self {
        let (width, sill, head, name) = match kind {
            FillingKind::Window => (1.2, 0.9, 2.15, "Window"),
            FillingKind::Door => (0.9, 0.0, 2.1, "Door"),
            FillingKind::None => (0.9, 0.0, 2.1, "Opening"),
        };
        let (width, sill, head) = (
            Length::metres(width),
            Length::metres(sill),
            Length::metres(head),
        );
        let start = Length::metres(centre.in_metres() - width.in_metres() / 2.0)
            .min(wall.length() - width)
            .max(Length::ZERO);
        Self {
            id,
            wall: wall.id,
            position: start,
            outline: Polygon::rectangle(
                DVec2::new(0.0, sill.in_metres()),
                DVec2::new(width.in_metres(), (head - sill).in_metres()),
            ),
            filling: Filling {
                kind,
                name: name.to_owned(),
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

    /// Reshaped to `extent`: its outline stretched from its bounds onto the extent's, so that an arch stays an arch;
    /// its position kept, its mesh placed from it. A door's or window's mesh then follows: the outline it was made
    /// for is kept, to stretch it onto the new one. `None` without an outline, or for an extent of no width or no
    /// height.
    #[must_use]
    pub fn reshaped(&self, extent: OpeningExtent) -> Option<Self> {
        let (min, max) = self.outline.bounds()?;
        let size = max - min;
        let target = DVec2::new(
            extent.width.in_metres(),
            (extent.head - extent.sill).in_metres(),
        );
        let positive = |v: DVec2| v.x > 0.0 && v.y > 0.0 && v.is_finite();
        if !positive(size) || !positive(target) {
            return None;
        }
        // The extent's lower corner, in the opening's frame.
        let corner = DVec2::new(
            (extent.start - self.position).in_metres(),
            extent.sill.in_metres(),
        );
        let outline = self
            .outline
            .points()
            .iter()
            .map(|point| (*point - min) * target / size + corner)
            .collect();
        let mut reshaped = Self {
            outline: Polygon::new(outline),
            ..self.clone()
        };
        if self.filling.asset.is_some() && self.filling.fitted.is_none() {
            reshaped.filling.fitted = Some(MeshFit { min, max });
        }
        Some(reshaped)
    }

    /// A copy of it, under the identifier `id`, beside it along its wall, 10 cm apart: after it where it fits within
    /// one of `spans` (the wall's free stretches, [`crate::snap::free_spans`]) and overlaps none of `others` (the
    /// level's openings), else before. `None` where neither fits, or without an outline. The copy keeps its mesh and
    /// its leaves.
    #[must_use]
    pub fn beside(&self, id: Id, spans: &[(Length, Length)], others: &[Opening]) -> Option<Self> {
        let extent = self.extent()?;
        let step = extent.width + BESIDE;
        [extent.start + step, extent.start - step]
            .into_iter()
            .filter(|start| {
                spans
                    .iter()
                    .any(|(first, last)| *start >= *first && *start + extent.width <= *last)
            })
            .map(|start| Self {
                id,
                position: self.position + (start - extent.start),
                ..self.clone()
            })
            .find(|copy| others.iter().all(|other| !copy.overlaps(other)))
    }

    /// Whether it and `other` overlap in their wall's plane, by more than the slack; on different walls, never.
    #[must_use]
    pub fn overlaps(&self, other: &Opening) -> bool {
        let (Some(mine), Some(theirs)) = (self.extent(), other.extent()) else {
            return false;
        };
        let across = (mine.start + mine.width).min(theirs.start + theirs.width)
            - mine.start.max(theirs.start);
        let up = mine.head.min(theirs.head) - mine.sill.max(theirs.sill);
        self.wall == other.wall
            && across.in_metres() > OPENING_SLACK
            && up.in_metres() > OPENING_SLACK
    }

    /// Whether it lies along `wall`, its own, overlapping it or within the slack of its ends: only then does it cut
    /// walls, in plan and in 3D (journal/D-008, R11). One wholly past them is in no wall, as `validate` says.
    #[must_use]
    pub fn lies_along(&self, wall: &Wall) -> bool {
        self.extent().is_some_and(|extent| {
            let (first, last) = (
                extent.start.in_metres(),
                (extent.start + extent.width).in_metres(),
            );
            last > -OPENING_SLACK && first < wall.length().in_metres() + OPENING_SLACK
        })
    }

    /// The width along the wall, the height of the sill and of the head, from the outline's bounds.
    #[must_use]
    pub fn extent(&self) -> Option<OpeningExtent> {
        let (min, max) = self.outline.bounds()?;
        Some(OpeningExtent {
            start: self.position + Length::metres(min.x),
            width: Length::metres(max.x - min.x),
            sill: Length::metres(min.y),
            head: Length::metres(max.y),
        })
    }
}

/// An opening's extent, derived from its outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningExtent {
    /// Distance along the wall from its start to the opening's first side.
    pub start: Length,
    /// Width along the wall.
    pub width: Length,
    /// Height of the bottom above the level's floor.
    pub sill: Length,
    /// Height of the top above the level's floor.
    pub head: Length,
}

/// What fills an opening.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filling {
    /// A door, a window, or nothing.
    pub kind: FillingKind,
    /// Its name, as the user or the importer gave it.
    pub name: String,
    /// The mesh drawing it, if any.
    pub asset: Option<AssetRef>,
    /// How its leaf hangs, or the first of its leaves; absent from bundles written before it existed (journal/D-005,
    /// R2).
    #[serde(default)]
    pub leaf: Leaf,
    /// How many leaves side by side, from 1 to [`MAX_LEAVES`]; a window's from 0, fixed glazing, for which the
    /// sliding and the hanging are not read (journal/D-005, R26). Two leaves hang from both jambs.
    #[serde(default = "one")]
    pub leaves: u8,
    /// Whether its leaves slide along the wall rather than swing.
    #[serde(default)]
    pub sliding: bool,
    /// The outline its mesh was made for, once the opening was resized: the mesh is stretched from it onto the
    /// outline the opening has (the user's choice, journal/D-005, R10). `None`: made for the outline it has.
    #[serde(default)]
    pub fitted: Option<MeshFit>,
    /// The hanging its mesh shows, as the importer read it or the user said it; the mesh is mirrored in the
    /// opening's frame to show [`Filling::leaf`] instead (journal/D-005, R13). `None`: not known, the mesh
    /// drawn as it is; absent from bundles before schema 6.
    #[serde(default)]
    pub mesh_hanging: Option<Leaf>,
    /// What its leaves are made of (journal/D-005, R15): rigid leaves, which swing or slide, or one
    /// sectional leaf, for which `leaves`, `sliding` and the hinges are not read, and the face it opens to is the one
    /// it runs up to, the room's (journal/D-005, R16). Rigid in bundles before schema 7.
    #[serde(default)]
    pub leaf_kind: LeafKind,
}

/// What a door's leaves are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafKind {
    /// Rigid leaves, side by side, each one piece: they swing on their hinges or slide along the wall.
    #[default]
    Rigid,
    /// One leaf of horizontal sections hinged together, running up its side rails to lie under the ceiling on the
    /// face it opens to: a sectional garage door, built from its kit (journal/D-011, R2).
    Sectional,
}

impl Filling {
    /// The fewest leaves it may have: a window none, fixed glazing (journal/D-005, R26); a door one.
    #[must_use]
    pub fn least_leaves(&self) -> u8 {
        u8::from(self.kind != FillingKind::Window)
    }

    /// Whether it is fixed glazing: a window with no leaf, which opens neither way.
    #[must_use]
    pub fn fixed(&self) -> bool {
        self.kind == FillingKind::Window && self.leaves == 0
    }

    /// Made ours to build: its mesh dropped, with the outline and the hanging it was made for, so that the 3D view
    /// builds it from the kit of its kind, as its count of leaves and sliding say (journal/D-011). The
    /// mesh's file stays in the bundle while an undo may want it; a save drops it.
    pub fn make_ours(&mut self) {
        self.asset = None;
        self.fitted = None;
        self.mesh_hanging = None;
    }
}

/// An outline's bounds in its opening's frame: `x` along the wall from the opening's position, `y` up from the
/// level's floor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeshFit {
    /// The lower corner: the first side along the wall, and the sill.
    pub min: DVec2,
    /// The upper corner: the last side along the wall, and the head.
    pub max: DVec2,
}

/// How far an opening may reach past its wall's ends, metres: LH3D places some on the joined corner.
pub const OPENING_SLACK: f64 = 0.01;

/// The most leaves a door or window has, side by side.
pub const MAX_LEAVES: u8 = 3;

/// One leaf, for bundles written before the count of leaves existed.
fn one() -> u8 {
    1
}

/// How a door's or window's leaf hangs: the end of the opening its hinges are at, and the wall's face it opens
/// towards. LH3D's files do not show it in a way read so far: imported openings take the default, which the user
/// flips (journal/D-005, R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Leaf {
    /// The end of the opening its hinges are at.
    pub hinges: HingeEnd,
    /// The face of the wall it opens towards.
    pub opens: WallFace,
}

impl Leaf {
    /// The hinges moved to the opening's other end.
    pub fn flip_hinges(&mut self) {
        self.hinges = match self.hinges {
            HingeEnd::Start => HingeEnd::End,
            HingeEnd::End => HingeEnd::Start,
        };
    }

    /// The leaf opening towards the wall's other face.
    pub fn flip_side(&mut self) {
        self.opens = match self.opens {
            WallFace::Left => WallFace::Right,
            WallFace::Right => WallFace::Left,
        };
    }
}

/// An end of an opening along its wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HingeEnd {
    /// The end towards the wall's start.
    #[default]
    Start,
    /// The end towards the wall's end.
    End,
}

/// A face of a wall, looking from its start to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallFace {
    /// On the left.
    #[default]
    Left,
    /// On the right.
    Right,
}

/// The kinds of filling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillingKind {
    /// An empty opening.
    None,
    /// A door.
    Door,
    /// A window.
    Window,
}

/// Where a mesh comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "from", content = "path")]
pub enum AssetRef {
    /// A mesh inside the project's bundle (`meshes/…`), such as one converted from LH3D.
    Bundle(String),
    /// One of our own assets, by its name (its export's stem, `assets/<category>/…/<name>.glb` in the repository's
    /// library): drawn from the bundle's copy, `library/<name>.glb`, then from the app's library
    /// (journal/D-011).
    Library(String),
}

/// A room: a name and a floor polygon (journal/D-005: the polygon is the data).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Room {
    /// The room's identifier.
    pub id: Id,
    /// Its name, possibly empty.
    pub name: String,
    /// The floor's outline in plan.
    pub outline: Polygon,
    /// Its floor's material, a [`Material`]'s identifier.
    #[serde(default)]
    pub floor: Option<Id>,
    /// How far its floor lies above its storey's floor, below where negative, never through the storey's floor
    /// slab nor up to [`Storey::highest_floor`]: a split level (journal/D-005, R15, R18). Its floor
    /// reaches the faces of the walls enclosing it; the objects and the stairs standing on it are measured from it,
    /// a door from its doorway's floor, a window from the lower of its wall's two sides ([`crate::floors`]). Zero in
    /// bundles before schema 7.
    #[serde(default)]
    pub floor_offset: Length,
}

impl Room {
    /// The floor's area, square metres.
    #[must_use]
    pub fn area(&self) -> f64 {
        self.outline.area()
    }
}

/// A hole in a floor slab, drawn by hand or imported (LH3D's stair voids); a [`Stair`]'s void is derived, not one
/// of these (journal/D-003, R3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlabOpening {
    /// The opening's identifier.
    pub id: Id,
    /// Its outline in plan.
    pub outline: Polygon,
}

/// A roof: an outline and, per side, how the roof rises from it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Roof {
    /// The roof's identifier.
    pub id: Id,
    /// Its name, possibly empty.
    pub name: String,
    /// The outline of its base, in plan.
    pub outline: Polygon,
    /// The height of the base above the level's floor.
    pub base: Length,
    /// One per edge of the outline, in the same order.
    pub sides: Vec<RoofSide>,
    /// The faces LH3D computed (journal/D-005): an imported shape, read-only, drawn instead of the faces generated
    /// from the outline and sides while the roof keeps them, dropped the first time it is edited.
    pub imported_faces: Vec<RoofFace>,
    /// Its windows (journal/D-005, R5), part of the imported shape.
    #[serde(default)]
    pub windows: Vec<RoofWindow>,
}

impl Roof {
    /// The windows placed on its sides' slopes, side by side.
    pub fn slope_windows(&self) -> impl Iterator<Item = &SlopeWindow> {
        self.sides.iter().flat_map(|side| &side.windows)
    }
}

/// A window in a roof, as LH3D placed it: where it opens the roof, and its filling's mesh (journal/D-005, R5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoofWindow {
    /// Its identifier.
    pub id: Id,
    /// Its name, possibly empty.
    pub name: String,
    /// The polygon it opens, in the roof's plane: plan `x`, `y`, and height above the level's floor.
    pub outline: Vec<DVec3>,
    /// Its filling's mesh, in the level's frame (plan `x`, `y`, height above the level's floor).
    pub asset: Option<AssetRef>,
}

/// A face of a roof as LH3D computed it: a planar polygon and its material (journal/D-005, R4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoofFace {
    /// Its points: plan `x`, `y`, and height above the level's floor.
    pub points: Vec<DVec3>,
    /// Its material, a [`Material`]'s identifier.
    pub material: Option<Id>,
}

/// How a roof rises from one edge of its outline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoofSide {
    /// Sloped, gable or other.
    pub kind: RoofSideKind,
    /// How far the roof reaches beyond the edge.
    pub overhang: Length,
    /// The roof's thickness on this side.
    pub thickness: Length,
    /// The materials of the generated roof's faces on this side (journal/D-005, R15); an imported roof's
    /// faces keep their own while it keeps them. None in bundles before schema 7.
    #[serde(default)]
    pub materials: RoofSideMaterials,
    /// The solar panels laid out on this side's slope, if any (journal/D-005, R15); none in bundles
    /// before schema 7.
    #[serde(default)]
    pub panels: Option<PanelLayout>,
    /// The windows placed on this side's slope (journal/D-005, R15), apart from an imported roof's
    /// [`Roof::windows`]; none in bundles before schema 7.
    #[serde(default)]
    pub windows: Vec<SlopeWindow>,
    /// The segments stacked over the first, which `kind` and `thickness` describe, from the eaves up (journal/D-005,
    /// R-new-segments): a gambrel's, a mansard's steeper slope under a gentler one, a jerkinhead's gable under a
    /// slope. Its panels and windows lie on the first. None in bundles before schema 13.
    #[serde(default)]
    pub above: Vec<RoofSegment>,
}

/// A segment of a roof's side over its first, its band of the roof starting where the segment under it ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoofSegment {
    /// The height of the segment under it, vertically: this one starts that high above where that one starts (the
    /// first at the roof's base).
    pub under: Length,
    /// A slope (vertical at 90°: a side of the roof's own), or a hole; a gable, closed by walls, is only the first.
    pub kind: RoofSideKind,
    /// The roof's thickness over it, square to its slope.
    pub thickness: Length,
}

/// A window placed on a roof side's slope by its parameters, its outline in space derived from the slope
/// (journal/D-005, R15). Its frame is the slope's, as a [`PanelLayout`]'s.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlopeWindow {
    /// Its identifier.
    pub id: Id,
    /// Its name, possibly empty.
    pub name: String,
    /// Its lowest corner nearest the edge's first point, in the slope's frame.
    pub offset: DVec2,
    /// Its size on the slope, metres: `x` along the edge, `y` up the slope.
    pub size: DVec2,
    /// The mesh drawing it, if any; without one, the 3D view builds it from our kit of roof windows.
    pub asset: Option<AssetRef>,
}

/// The materials of a roof side's faces, each a [`Material`]'s identifier; `None` where the front end's palette
/// colours it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RoofSideMaterials {
    /// Its top, the covering: tiles, slates, zinc.
    pub top: Option<Id>,
    /// Its underside: the soffit under the overhang, the ceiling of a room in the roof.
    pub under: Option<Id>,
    /// Its edge across the roof's thickness, at the eaves or along a gable.
    pub edge: Option<Id>,
}

/// A grid of flat panels (solar panels) laid on a roof side's slope, from which the panels are derived (journal/D-005,
/// R15). Its frame is the slope's: its origin on the roof's top face over the edge's first point (at the
/// roof's base height, where the top face meets the outline), `x` along the side's edge of the roof's outline,
/// from the edge's first point towards its second, and `y` up the slope from that edge, both measured on the slope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelLayout {
    /// One panel's size on the slope, metres: `x` along the edge, `y` up the slope (a panel in portrait is the taller).
    pub size: DVec2,
    /// How many panels side by side along the edge.
    pub columns: u32,
    /// How many rows of them up the slope.
    pub rows: u32,
    /// The space left between two neighbouring panels, either way.
    pub gap: Length,
    /// Where the grid's first corner lies in the slope's frame: its lowest corner nearest the edge's first point.
    pub offset: DVec2,
    /// How far the panels' backs stand off the roof's top face, on their rails.
    pub standoff: Length,
    /// How far each panel is tilted up from the slope about its lower edge, on racks (a flat roof's panels facing
    /// the sun); zero, laid parallel to the slope; less than a right angle.
    pub tilt: Angle,
    /// Each panel's thickness, from its back to its face.
    pub thickness: Length,
    /// The materials of the panels' faces and of the rest.
    pub materials: PanelMaterials,
}

/// The kinds of roof side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum RoofSideKind {
    /// A sloped side, rising inwards at `pitch` above the horizontal.
    Slope {
        /// The angle with the horizontal.
        pitch: Angle,
    },
    /// A vertical side: a gable wall closes the roof.
    Gable,
    /// A side left open, under the planes of its neighbours, as a gable no wall closes (LH3D's hole).
    Hole,
    /// A kind the importer does not understand yet; LH3D's code is kept.
    Other {
        /// LH3D's code for the side.
        code: i32,
    },
}

impl RoofSideKind {
    /// LH3D's code for its hole (`docs/lh3d-format.md`), kept as [`RoofSideKind::Other`] by bundles before schema 13
    /// and read as [`RoofSideKind::Hole`] since.
    pub const LH3D_HOLE: i32 = 2;

    /// The pitch of a vertical slope: a side of the roof's own, as LH3D's gable segment over another (journal/D-005,
    /// R-new-segments); a gable closed by walls is [`RoofSideKind::Gable`].
    pub const UPRIGHT: Angle = Angle::radians(std::f64::consts::FRAC_PI_2);
}

impl PanelLayout {
    /// Whether it lays something: a size and a thickness, a row and a column or more, its numbers finite, no
    /// length negative, a tilt from none to less than a right angle.
    fn is_sound(&self) -> bool {
        let lengths = [self.gap, self.standoff, self.thickness].map(Length::in_metres);
        self.size.is_finite()
            && self.size.min_element() > 0.0
            && self.offset.is_finite()
            && lengths
                .iter()
                .all(|length| length.is_finite() && *length >= 0.0)
            && self.thickness > Length::ZERO
            && (0.0..std::f64::consts::FRAC_PI_2).contains(&self.tilt.in_radians())
            && self.columns > 0
            && self.rows > 0
    }
}

/// A stair: straight, L or U, standing on the level that holds it and reaching the floor of the next storey up
/// (journal/D-005, R15): from the site, the lowest storey's; from the top storey, which has none above,
/// its own height above its floor; from the site of a project with no storey, nothing (no rise). Its risers share
/// its rise, from the floor it stands on to the floor it reaches; its void in the slab above is derived from it,
/// never stored (journal/D-003, R3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stair {
    /// Its identifier.
    pub id: Id,
    /// Its name, possibly empty.
    pub name: String,
    /// Where one starts up it, in plan: the middle of its first riser's foot.
    pub start: DVec2,
    /// The way its first flight climbs, counter-clockwise from the plan's `+x`.
    pub direction: Angle,
    /// Straight, L or U, and which way it turns.
    pub shape: StairShape,
    /// Its flights from the foot up: one for a straight stair, two for an L or a U, a landing between them.
    pub flights: Vec<Flight>,
    /// The width of its flights and landings, across the way they climb.
    pub width: Length,
    /// The going: how far each tread reaches in plan, from one riser to the next.
    pub going: Length,
    /// The materials of its surfaces.
    #[serde(default)]
    pub materials: StairMaterials,
}

impl Stair {
    /// How many risers it climbs, over all its flights: its rise is shared among them.
    #[must_use]
    pub fn risers(&self) -> u32 {
        self.flights.iter().map(|flight| flight.risers).sum()
    }
}

/// The lowest a stair's riser may be: lower, a step is a stumble rather than a step (journal/D-005, R17).
pub const LOWEST_RISER: Length = Length::metres(0.13);

/// The highest a stair's riser may be: higher, it is a ladder's rung rather than a step (journal/D-005, R17).
pub const HIGHEST_RISER: Length = Length::metres(0.22);

/// The shapes of a stair, by how its flights follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "shape")]
pub enum StairShape {
    /// One flight.
    Straight,
    /// Two flights at a right angle, a square landing between them, as wide as the stair.
    L {
        /// The way the second flight leaves the landing, looking up the first.
        turn: Turn,
    },
    /// Two flights side by side climbing opposite ways, a landing across both at the first one's top.
    U {
        /// The side the second flight lies on, looking up the first.
        turn: Turn,
        /// The space between the two flights, the stair's well; zero when they share their inner side.
        gap: Length,
    },
}

impl StairShape {
    /// How many flights a stair of this shape has.
    #[must_use]
    pub fn flights(self) -> usize {
        match self {
            Self::Straight => 1,
            Self::L { .. } | Self::U { .. } => 2,
        }
    }
}

/// A side, looking the way one climbs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    /// To the left.
    Left,
    /// To the right.
    Right,
}

/// One flight of a stair: an unbroken run of steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight {
    /// How many risers it climbs, its last one onto the landing or the floor it reaches; at least one. It runs
    /// `(risers − 1) × going` in plan, from its first riser to its last, which stands at the landing's or the
    /// floor's edge.
    pub risers: u32,
}

/// The materials of a stair's surfaces, each a [`Material`]'s identifier; `None` where the front end's palette
/// colours it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StairMaterials {
    /// Its treads and landings, walked on.
    pub treads: Option<Id>,
    /// Its risers.
    pub risers: Option<Id>,
    /// The rest: its sides and its underside.
    pub sides: Option<Id>,
}

/// A free text written on a level's plan (journal/D-005, R15).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    /// Its identifier.
    pub id: Id,
    /// What it says: one line or more.
    pub content: String,
    /// Its centre, in plan.
    pub position: DVec2,
    /// The height of its letters on the plan, metres: it keeps its size beside what it labels at every zoom and
    /// print scale.
    pub size: Length,
    /// Its turn about its centre, counter-clockwise from reading along the plan's `+x`.
    pub rotation: Angle,
}

/// A dimension line between two points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    /// The measurement's identifier.
    pub id: Id,
    /// The first end, in plan and height above the level's floor.
    pub start: DVec3,
    /// The second end.
    pub end: DVec3,
    /// How far the drawn line sits from the measured points, to the left of start → end.
    pub offset: Length,
    /// For each end, the element it is bound to, if any: the positions above are its last known places.
    pub bindings: [Option<Binding>; 2],
}

impl Measurement {
    /// A free measurement (lot 9q): from `start` to `end` on the level's floor, its line `offset` to their left,
    /// bound to nothing, as the Measure tool makes it.
    #[must_use]
    pub fn free(id: Id, start: DVec2, end: DVec2, offset: Length) -> Self {
        Self {
            id,
            start: start.extend(0.0),
            end: end.extend(0.0),
            offset,
            bindings: [None, None],
        }
    }

    /// The offset that puts the line of a measurement from `start` to `end` through `point`: its distance from the
    /// line through the ends, positive to their left; zero when the ends coincide.
    #[must_use]
    pub fn offset_through(start: DVec2, end: DVec2, point: DVec2) -> Length {
        let along = (end - start).normalize_or_zero();
        Length::metres((point - start).dot(along.perp()))
    }

    /// The measured distance, in plan.
    #[must_use]
    pub fn length(&self) -> Length {
        Length::metres(self.start.truncate().distance(self.end.truncate()))
    }
}

/// A measurement's end bound to a point of an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    /// The element.
    pub element: Id,
    /// Which of its points (its meaning depends on the element's kind, as LH3D's index).
    pub point: u32,
}

/// An image under the plan: a scanned or drawn plan of the house or the site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Underlay {
    /// The underlay's identifier.
    pub id: Id,
    /// Its name, possibly empty.
    pub name: String,
    /// The image's path inside the bundle (`images/…`).
    pub image: String,
    /// The image's centre, in plan.
    pub centre: DVec2,
    /// Its width and height, metres.
    pub size: DVec2,
    /// Its rotation about its centre, counter-clockwise.
    pub rotation: Angle,
    /// From 0, invisible, to 1, opaque.
    pub opacity: f64,
}

/// A placed object: furniture, a fixture, the reference car.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    /// The object's identifier.
    pub id: Id,
    /// Its name.
    pub name: String,
    /// The mesh drawing it, if any; without one, its bounding box stands in.
    pub asset: Option<AssetRef>,
    /// Where its origin is: plan `x`, `y`, and height above the level's floor.
    pub position: DVec3,
    /// Its rotation about `z`, counter-clockwise.
    pub rotation: Angle,
    /// The size of its bounding box, metres, once placed and scaled.
    pub size: DVec3,
    /// Its tilt about its own `x` (lot 9t): turned about the middle of its box's bottom, its back (its own `+y`)
    /// rising for a positive angle, its front going down; zero, as every object before, standing upright. A solar
    /// panel laid on a roof's slope takes the slope's pitch.
    #[serde(default, skip_serializing_if = "Angle::is_zero")]
    pub tilt: Angle,
}

impl Object {
    /// A point of the object's own frame (its box's bottom centred on the origin, before it is turned or moved)
    /// tilted as the object is ([`Object::tilt`]); a direction, a normal, alike.
    #[must_use]
    pub fn tilted(&self, p: DVec3) -> DVec3 {
        let (sin, cos) = self.tilt.in_radians().sin_cos();
        DVec3::new(p.x, p.y * cos - p.z * sin, p.y * sin + p.z * cos)
    }

    /// The extent of its tilted box along its own `y`, from its back's or its front's lowest point to the other: what
    /// the plan draws across it, `(least, most)`, metres from its origin. `(-size.y / 2, size.y / 2)` upright.
    #[must_use]
    pub fn across(&self) -> (f64, f64) {
        let half = self.size.y / 2.0;
        [
            (-half, 0.0),
            (half, 0.0),
            (-half, self.size.z),
            (half, self.size.z),
        ]
        .into_iter()
        .map(|(y, z)| self.tilted(DVec3::new(0.0, y, z)).y)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), y| {
            (low.min(y), high.max(y))
        })
    }

    /// Its box seen from above, tilted ([`Object::across`]): the middle in plan, and the half sizes along its own `x`
    /// and `y`. What the plan draws, what stands against a wall's face, what a tap holds, where its handle and the
    /// floor under it are read: its position and half its size upright.
    #[must_use]
    pub fn footprint(&self) -> (DVec2, DVec2) {
        let (least, most) = self.across();
        let turn = DVec2::from_angle(self.rotation.in_radians());
        let centre =
            self.position.truncate() + turn.rotate(DVec2::new(0.0, f64::midpoint(least, most)));
        (centre, DVec2::new(self.size.x, most - least) / 2.0)
    }
}

/// What [`Project::validate`] finds wrong with an element: data, so that a front end says it in its own words
/// (journal/D-017); `Display` gives it in English, for logs and the command line.
/// No variant holds a value: an edit is refused only for problems it adds, issues counted before and after it by
/// element and problem (journal/D-009), so a stair left as it was is not refused for its risers whatever their height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Problem {
    /// Its identifier is used twice.
    IdTwice,
    /// A layer needs a name.
    LayerUnnamed,
    /// It is on a layer the project does not have.
    NoSuchLayer,
    /// A material's colour and opacity must lie within [0, 1].
    MaterialOutOfRange,
    /// A texture must cover a size.
    TextureSize,
    /// A storey must have a positive height.
    StoreyHeight,
    /// It holds a value that is not a number.
    NotANumber,
    /// Its floor slab's outline is not a simple polygon.
    SlabOutline,
    /// A floor slab must have a thickness.
    SlabThickness,
    /// A room's floor cannot be lowered through its storey's floor slab.
    RoomThroughSlab,
    /// A room's floor must stay under its storey's height.
    RoomOverHeight,
    /// Its risers are too high or too low to climb: give it as many as keep each between 13 and 22 cm, or change the storey's height.
    Unclimbable,
    /// It is marked hidden, and is no element of its level.
    HiddenNotHere,
    /// It is put on a layer, and is no element of its level.
    LayeredNotHere,
    /// Its outline is not a simple polygon.
    OutlineNotSimple,
    /// A panel needs a face of three points or more and a thickness.
    PanelFace,
    /// An object's tilt must stay short of 90°.
    ObjectTilt,
    /// An object's size cannot be negative.
    ObjectSize,
    /// A measurement's ends must lie apart.
    MeasurementEnds,
    /// An opacity lies between 0 and 1.
    Opacity,
    /// An underlay must have a size.
    UnderlaySize,
    /// Panels laid on a roof need a size, a thickness, a tilt under a right angle, and one row and one column or more.
    PanelLayout,
    /// A roof needs one side per edge of its outline.
    RoofSides,
    /// A roof window needs a size.
    RoofWindowSize,
    /// A roof window needs an outline of three points or more.
    RoofWindowOutline,
    /// A stair needs a width and a going.
    StairSize,
    /// A stair's well is a length, none or more.
    StairWell,
    /// A straight stair has one flight, an L or a U two, each of one riser or more.
    StairFlights,
    /// A text needs a size.
    TextSize,
    /// A text needs something to say.
    TextEmpty,
    /// A wall must be long enough to join.
    WallTooShort,
    /// A wall must have a thickness.
    WallThickness,
    /// Its wall is not in this level.
    WallElsewhere,
    /// An opening needs an outline.
    OpeningOutline,
    /// It does not fit along its wall.
    OpeningTooLong,
    /// It reaches below its level's floor.
    OpeningBelowFloor,
    /// Only a door has a sectional leaf.
    SectionalNotDoor,
    /// A door or window has one to three leaves.
    Leaves,
    /// It overlaps another opening of its wall.
    OpeningsOverlap,
}

impl Problem {
    /// Every problem; for a front end's words, checked whole.
    pub const ALL: [Problem; 39] = [
        Problem::IdTwice,
        Problem::LayerUnnamed,
        Problem::NoSuchLayer,
        Problem::MaterialOutOfRange,
        Problem::TextureSize,
        Problem::StoreyHeight,
        Problem::NotANumber,
        Problem::SlabOutline,
        Problem::SlabThickness,
        Problem::RoomThroughSlab,
        Problem::RoomOverHeight,
        Problem::Unclimbable,
        Problem::HiddenNotHere,
        Problem::LayeredNotHere,
        Problem::OutlineNotSimple,
        Problem::PanelFace,
        Problem::ObjectTilt,
        Problem::ObjectSize,
        Problem::MeasurementEnds,
        Problem::Opacity,
        Problem::UnderlaySize,
        Problem::PanelLayout,
        Problem::RoofSides,
        Problem::RoofWindowSize,
        Problem::RoofWindowOutline,
        Problem::StairSize,
        Problem::StairWell,
        Problem::StairFlights,
        Problem::TextSize,
        Problem::TextEmpty,
        Problem::WallTooShort,
        Problem::WallThickness,
        Problem::WallElsewhere,
        Problem::OpeningOutline,
        Problem::OpeningTooLong,
        Problem::OpeningBelowFloor,
        Problem::SectionalNotDoor,
        Problem::Leaves,
        Problem::OpeningsOverlap,
    ];

    /// The problem in English, as a sentence's end.
    #[must_use]
    pub fn english(self) -> &'static str {
        match self {
            Problem::IdTwice => "its identifier is used twice",
            Problem::LayerUnnamed => "a layer needs a name",
            Problem::NoSuchLayer => "it is on a layer the project does not have",
            Problem::MaterialOutOfRange => "a material's colour and opacity must lie within [0, 1]",
            Problem::TextureSize => "a texture must cover a size",
            Problem::StoreyHeight => "a storey must have a positive height",
            Problem::NotANumber => "it holds a value that is not a number",
            Problem::SlabOutline => "its floor slab's outline is not a simple polygon",
            Problem::SlabThickness => "a floor slab must have a thickness",
            Problem::RoomThroughSlab => {
                "a room's floor cannot be lowered through its storey's floor slab"
            }
            Problem::RoomOverHeight => "a room's floor must stay under its storey's height",
            Problem::Unclimbable => {
                "its risers are too high or too low to climb: give it as many as keep each between 13 and 22 cm, or change the storey's height"
            }
            Problem::HiddenNotHere => "it is marked hidden, and is no element of its level",
            Problem::LayeredNotHere => "it is put on a layer, and is no element of its level",
            Problem::OutlineNotSimple => "its outline is not a simple polygon",
            Problem::PanelFace => "a panel needs a face of three points or more and a thickness",
            Problem::ObjectTilt => "an object's tilt must stay short of 90°",
            Problem::ObjectSize => "an object's size cannot be negative",
            Problem::MeasurementEnds => "a measurement's ends must lie apart",
            Problem::Opacity => "an opacity lies between 0 and 1",
            Problem::UnderlaySize => "an underlay must have a size",
            Problem::PanelLayout => {
                "panels laid on a roof need a size, a thickness, a tilt under a right angle, and one row and one column or more"
            }
            Problem::RoofSides => "a roof needs one side per edge of its outline",
            Problem::RoofWindowSize => "a roof window needs a size",
            Problem::RoofWindowOutline => "a roof window needs an outline of three points or more",
            Problem::StairSize => "a stair needs a width and a going",
            Problem::StairWell => "a stair's well is a length, none or more",
            Problem::StairFlights => {
                "a straight stair has one flight, an L or a U two, each of one riser or more"
            }
            Problem::TextSize => "a text needs a size",
            Problem::TextEmpty => "a text needs something to say",
            Problem::WallTooShort => "a wall must be long enough to join",
            Problem::WallThickness => "a wall must have a thickness",
            Problem::WallElsewhere => "its wall is not in this level",
            Problem::OpeningOutline => "an opening needs an outline",
            Problem::OpeningTooLong => "it does not fit along its wall",
            Problem::OpeningBelowFloor => "it reaches below its level's floor",
            Problem::SectionalNotDoor => "only a door has a sectional leaf",
            Problem::Leaves => "a door has one to three leaves, a window none to three",
            Problem::OpeningsOverlap => "it overlaps another opening of its wall",
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.english())
    }
}

/// Something wrong in a project, found by [`Project::validate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The element concerned.
    pub element: Id,
    /// What is wrong: a sentence in English by `Display`, a front end's own words by its variant.
    pub problem: Problem,
}

impl Project {
    /// A project begun from scratch (lot 9i): an empty site and one empty storey, its floor at the site's level,
    /// [`Storey::DEFAULT_HEIGHT`] high, with no floor slab until one is drawn.
    #[must_use]
    pub fn new(name: &str) -> Self {
        let mut project = Self {
            name: name.to_owned(),
            ..Self::default()
        }
        .with_layers();
        project.storeys.push(Storey {
            id: project.fresh_id(),
            name: "Ground floor".to_owned(),
            elevation: Length::ZERO,
            height: Storey::DEFAULT_HEIGHT,
            floor: None,
            level: Level::default(),
        });
        project
    }

    /// The project with a layer at least: Main given to one that has none (journal/D-013), a project made
    /// from scratch or by an import, or read from a bundle before schema 9.
    #[must_use]
    pub fn with_layers(mut self) -> Self {
        if self.layers.is_empty() {
            self.layers.push(Layer {
                id: self.fresh_id(),
                name: Layer::MAIN.to_owned(),
            });
        }
        self
    }

    /// The layer the element `id` of `level` is on: the one its level names, else the first; `None` for a project
    /// without layers (one built by hand, not yet [`Project::with_layers`]).
    #[must_use]
    pub fn layer_of(&self, level: &Level, id: Id) -> Option<Id> {
        level
            .layer_of
            .get(&id)
            .copied()
            .or_else(|| self.layers.first().map(|layer| layer.id))
    }

    /// An identifier no element, storey or material of the project has: one past the greatest it holds, or, should
    /// that be the last there is, the first free one. New elements drawn by the user take it (journal/D-005,
    /// R9); imported ones keep LH3D's.
    #[must_use]
    pub fn fresh_id(&self) -> Id {
        let taken: HashSet<u128> = self
            .levels()
            .flat_map(Level::ids)
            .chain(self.storeys.iter().map(|storey| storey.id))
            .chain(self.materials.iter().map(|material| material.id))
            .chain(self.layers.iter().map(|layer| layer.id))
            .map(Id::as_u128)
            .collect();
        let greatest = taken.iter().copied().max().unwrap_or(0);
        let fresh = greatest.checked_add(1).unwrap_or_else(|| {
            // Among as many numbers as identifiers taken, and one more, one is free.
            let candidates = u128::try_from(taken.len()).map_or(u128::MAX, |n| n.saturating_add(1));
            (1..=candidates)
                .find(|n| !taken.contains(n))
                .unwrap_or_default()
        });
        Id::from_u128(fresh)
    }

    /// The rank from the ground of a storey standing at `elevation`, as the technical name a storey without one is given
    /// says it (R+1, R-1): 0 for the ground storey, the one whose elevation is nearest 0 (the lowest of two as near),
    /// then counted up and down from it among the project's storeys. A storey at an elevation no storey has is counted
    /// as if it were added there, the ground chosen among it and the others; storeys moved by its addition (those above
    /// it, raised) keep their order, hence the rank. Storeys at one elevation share a rank, the next one up skipping as
    /// many. With no storey, the ground's.
    #[must_use]
    pub fn rank_at(&self, elevation: Length) -> i64 {
        // The storey at `elevation` among the candidates: a storey to be added may become the ground itself.
        let ground = self
            .storeys
            .iter()
            .map(|storey| storey.elevation)
            .chain(std::iter::once(elevation))
            .min_by(|a, b| {
                a.in_metres()
                    .abs()
                    .total_cmp(&b.in_metres().abs())
                    .then(a.in_metres().total_cmp(&b.in_metres()))
            });
        let Some(ground) = ground else {
            return 0;
        };
        if self.storeys.is_empty() {
            return 0;
        }
        let count = |keep: &dyn Fn(Length) -> bool| {
            i64::try_from(
                self.storeys
                    .iter()
                    .filter(|storey| keep(storey.elevation))
                    .count(),
            )
            .unwrap_or(i64::MAX)
        };
        if elevation >= ground {
            count(&|e| e >= ground && e < elevation)
        } else {
            -count(&|e| e > elevation && e < ground) - 1
        }
    }

    /// How high a stair standing on the level at `level` climbs (in [`Project::levels`]' order, 0 the site): to the
    /// next storey's floor; from the top storey, which has none above, its own height; from the site, whose ground
    /// lies at zero, to the lowest storey's floor (journal/D-005, R15). `None` where it climbs nothing: from
    /// the site of a project with no storey or whose lowest floor lies at the ground or under it (the sample, most
    /// imports), up to a floor no higher; and past the last level. Measured from the storey's floor: a stair standing on
    /// a split level's raised or lowered floor climbs this less [`crate::floors::stair_foot`], which callers subtract.
    #[must_use]
    pub fn stair_rise(&self, level: usize) -> Option<Length> {
        let rise = match level.checked_sub(1) {
            None => self.storeys.first()?.elevation,
            Some(index) => {
                let storey = self.storeys.get(index)?;
                match self.storeys.get(index + 1) {
                    Some(next) => next.elevation - storey.elevation,
                    None => storey.height,
                }
            }
        };
        (rise > Length::ZERO).then_some(rise)
    }

    /// The levels, the site first, then the storeys upwards.
    pub fn levels(&self) -> impl Iterator<Item = &Level> {
        std::iter::once(&self.site).chain(self.storeys.iter().map(|storey| &storey.level))
    }

    /// What breaks the model's invariants: duplicate identifiers (materials' included), an opening without its wall
    /// or outside it, a wall too short to join ([`NODE_TOLERANCE`](crate::plan::joins::NODE_TOLERANCE)), a polygon
    /// that is not simple (a floor slab's included), a non-positive size or thickness (an object may be flat), an
    /// opacity or a material's colour outside `[0, 1]`, a stair's flights not those of its shape or its risers too
    /// high or too low for the floor it reaches, a room lowered through its storey's floor slab or raised to
    /// [`Storey::highest_floor`], a value that is not a number. An edit is refused when it adds one (journal/D-009).
    #[must_use]
    pub fn validate(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        let mut seen = HashSet::new();
        let mut once = |id: Id, issues: &mut Vec<Issue>| {
            if !seen.insert(id) {
                issues.push(Issue {
                    element: id,
                    problem: Problem::IdTwice,
                });
            }
        };
        for layer in &self.layers {
            once(layer.id, &mut issues);
            if layer.name.trim().is_empty() {
                issues.push(issue(layer.id, Problem::LayerUnnamed));
            }
        }
        let layers: HashSet<Id> = self.layers.iter().map(|layer| layer.id).collect();
        for level in self.levels() {
            for (&element, layer) in &level.layer_of {
                if !layers.contains(layer) {
                    issues.push(issue(element, Problem::NoSuchLayer));
                }
            }
        }
        for material in &self.materials {
            once(material.id, &mut issues);
            if !material
                .colour
                .to_array()
                .iter()
                .all(|c| (0.0..=1.0).contains(c))
            {
                issues.push(issue(material.id, Problem::MaterialOutOfRange));
            }
            if let Some(texture) = &material.texture
                && !(texture.size.is_finite() && texture.size.min_element() > 0.0)
            {
                issues.push(issue(material.id, Problem::TextureSize));
            }
        }
        for storey in &self.storeys {
            once(storey.id, &mut issues);
            if !positive(storey.height) {
                issues.push(issue(storey.id, Problem::StoreyHeight));
            }
            if !storey.elevation.in_metres().is_finite() {
                issues.push(issue(storey.id, Problem::NotANumber));
            }
            if let Some(floor) = &storey.floor {
                if !floor.outline.is_simple() || !finite(floor.outline.points()) {
                    issues.push(issue(storey.id, Problem::SlabOutline));
                }
                if !positive(floor.thickness) {
                    issues.push(issue(storey.id, Problem::SlabThickness));
                }
                // A room lowered as deep as its slab would leave no slab under it (lot 9x).
                for room in &storey.level.rooms {
                    if room.floor_offset < Length::ZERO && -room.floor_offset >= floor.thickness {
                        issues.push(issue(room.id, Problem::RoomThroughSlab));
                    }
                }
            }
            for room in &storey.level.rooms {
                if room.floor_offset > Length::ZERO && room.floor_offset >= storey.highest_floor() {
                    issues.push(issue(room.id, Problem::RoomOverHeight));
                }
            }
        }
        for level in self.levels() {
            for id in level.ids() {
                once(id, &mut issues);
            }
            level.validate(&mut issues);
        }
        self.validate_rises(&mut issues);
        issues
    }

    /// The stairs whose risers, sharing the rise to the floor they reach, are too high or too low to climb
    /// (journal/D-005, R17): a storey removed or raised under a stair says so, rather than steepening it.
    fn validate_rises(&self, issues: &mut Vec<Issue>) {
        let climbable = LOWEST_RISER.in_metres()..=HIGHEST_RISER.in_metres();
        for (index, level) in self.levels().enumerate() {
            let Some(rise) = self.stair_rise(index) else {
                continue;
            };
            for stair in level.stairs.iter().filter(|stair| stair.risers() > 0) {
                // From the floor it stands on, a split level's (lot 9x).
                let rise = rise - crate::floors::stair_foot(level, stair);
                let each = rise.in_metres() / f64::from(stair.risers());
                if each.is_finite() && !climbable.contains(&each) {
                    issues.push(issue(stair.id, Problem::Unclimbable));
                }
            }
        }
    }
}

/// Whether every coordinate of `points` is a number, and finite.
fn finite(points: &[DVec2]) -> bool {
    points.iter().all(|point| point.is_finite())
}

/// Whether `length` is more than nothing; a length that is not a number is not.
fn positive(length: Length) -> bool {
    length.in_metres() > 0.0
}

fn issue(element: Id, problem: Problem) -> Issue {
    Issue { element, problem }
}

impl Level {
    /// Every element's identifier, in no particular order.
    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.walls
            .iter()
            .map(|e| e.id)
            .chain(self.openings.iter().map(|e| e.id))
            .chain(self.rooms.iter().map(|e| e.id))
            .chain(self.slab_openings.iter().map(|e| e.id))
            .chain(self.roofs.iter().map(|e| e.id))
            .chain(self.roofs.iter().flat_map(|r| &r.windows).map(|w| w.id))
            .chain(
                self.roofs
                    .iter()
                    .flat_map(Roof::slope_windows)
                    .map(|w| w.id),
            )
            .chain(self.measurements.iter().map(|e| e.id))
            .chain(self.underlays.iter().map(|e| e.id))
            .chain(self.objects.iter().map(|e| e.id))
            .chain(self.panels.iter().map(|e| e.id))
            .chain(self.stairs.iter().map(|e| e.id))
            .chain(self.texts.iter().map(|e| e.id))
    }

    /// The elements hidden, with what goes with them: a hidden wall's openings, a hidden roof's windows.
    #[must_use]
    pub fn hidden_ids(&self) -> std::collections::BTreeSet<Id> {
        let mut ids = self.hidden.clone();
        ids.extend(
            self.openings
                .iter()
                .filter(|opening| self.hidden.contains(&opening.wall))
                .map(|opening| opening.id),
        );
        ids.extend(
            self.roofs
                .iter()
                .filter(|roof| self.hidden.contains(&roof.id))
                .flat_map(|roof| {
                    let imported = roof.windows.iter().map(|window| window.id);
                    imported.chain(roof.slope_windows().map(|window| window.id))
                }),
        );
        ids
    }

    /// The wall with this identifier, in this level.
    #[must_use]
    pub fn wall(&self, id: Id) -> Option<&Wall> {
        self.walls.iter().find(|wall| wall.id == id)
    }

    fn validate(&self, issues: &mut Vec<Issue>) {
        let held: HashSet<Id> = self.ids().collect();
        for id in &self.hidden {
            if !held.contains(id) {
                issues.push(issue(*id, Problem::HiddenNotHere));
            }
        }
        for id in self.layer_of.keys() {
            if !held.contains(id) {
                issues.push(issue(*id, Problem::LayeredNotHere));
            }
        }
        self.validate_walls(issues);
        let polygons = self
            .rooms
            .iter()
            .map(|room| (room.id, &room.outline))
            .chain(
                self.slab_openings
                    .iter()
                    .map(|hole| (hole.id, &hole.outline)),
            )
            .chain(self.roofs.iter().map(|roof| (roof.id, &roof.outline)));
        for (id, outline) in polygons {
            if !outline.is_simple() || !finite(outline.points()) {
                issues.push(issue(id, Problem::OutlineNotSimple));
            }
        }
        self.validate_roofs(issues);
        for panel in &self.panels {
            let finite = panel.face.iter().all(|p| p.is_finite());
            if panel.face.len() < 3 || !finite || panel.thickness <= Length::ZERO {
                issues.push(issue(panel.id, Problem::PanelFace));
            }
        }
        self.validate_stairs_and_texts(issues);
        for object in &self.objects {
            if !object.position.is_finite()
                || !object.rotation.in_radians().is_finite()
                || !object.tilt.in_radians().is_finite()
            {
                issues.push(issue(object.id, Problem::NotANumber));
            }
            // Lot 9t: tilted short of lying on its back or its front, where its box seen from above would vanish.
            if object.tilt.in_radians().abs() >= std::f64::consts::FRAC_PI_2 {
                issues.push(issue(object.id, Problem::ObjectTilt));
            }
            // Flat is allowed: a rug, a picture on a wall.
            if !(object.size.is_finite() && object.size.min_element() >= 0.0) {
                issues.push(issue(object.id, Problem::ObjectSize));
            }
        }
        for measurement in &self.measurements {
            if !(measurement.start.is_finite()
                && measurement.end.is_finite()
                && measurement.offset.in_metres().is_finite())
            {
                issues.push(issue(measurement.id, Problem::NotANumber));
            } else if measurement.length().in_metres() < 1e-9 {
                // Lot 9q: drawn as nothing, a tap could not take it.
                issues.push(issue(measurement.id, Problem::MeasurementEnds));
            }
        }
        for underlay in &self.underlays {
            if !(0.0..=1.0).contains(&underlay.opacity) {
                issues.push(issue(underlay.id, Problem::Opacity));
            }
            if !(underlay.size.is_finite() && underlay.size.min_element() > 0.0) {
                issues.push(issue(underlay.id, Problem::UnderlaySize));
            }
            if !underlay.centre.is_finite() || !underlay.rotation.in_radians().is_finite() {
                issues.push(issue(underlay.id, Problem::NotANumber));
            }
        }
    }

    /// The roofs' issues, their sides' layouts and windows included.
    fn validate_roofs(&self, issues: &mut Vec<Issue>) {
        for roof in &self.roofs {
            let sides = roof.sides.iter().all(|side| {
                let pitch = |kind: RoofSideKind| match kind {
                    RoofSideKind::Slope { pitch } => pitch.in_radians(),
                    RoofSideKind::Gable | RoofSideKind::Hole | RoofSideKind::Other { .. } => 0.0,
                };
                [
                    pitch(side.kind),
                    side.overhang.in_metres(),
                    side.thickness.in_metres(),
                ]
                .iter()
                .all(|value| value.is_finite())
                    && side.above.iter().all(|segment| {
                        [
                            pitch(segment.kind),
                            segment.under.in_metres(),
                            segment.thickness.in_metres(),
                        ]
                        .iter()
                        .all(|value| value.is_finite())
                    })
            });
            if !roof.base.in_metres().is_finite() || !sides {
                issues.push(issue(roof.id, Problem::NotANumber));
            }
            if !roof
                .sides
                .iter()
                .filter_map(|side| side.panels.as_ref())
                .all(PanelLayout::is_sound)
            {
                issues.push(issue(roof.id, Problem::PanelLayout));
            }
            if roof.sides.len() != roof.outline.points().len() {
                issues.push(issue(roof.id, Problem::RoofSides));
            }
            for window in roof.slope_windows() {
                if !(window.offset.is_finite()
                    && window.size.is_finite()
                    && window.size.min_element() > 0.0)
                {
                    issues.push(issue(window.id, Problem::RoofWindowSize));
                }
            }
            for window in &roof.windows {
                let finite = window.outline.iter().all(|p| p.is_finite());
                if window.outline.len() < 3 || !finite {
                    issues.push(issue(window.id, Problem::RoofWindowOutline));
                }
            }
        }
    }

    /// The rooms' floor offsets', the stairs' and the free texts' issues.
    fn validate_stairs_and_texts(&self, issues: &mut Vec<Issue>) {
        for room in &self.rooms {
            if !room.floor_offset.in_metres().is_finite() {
                issues.push(issue(room.id, Problem::NotANumber));
            }
        }
        for stair in &self.stairs {
            if !stair.start.is_finite() || !stair.direction.in_radians().is_finite() {
                issues.push(issue(stair.id, Problem::NotANumber));
            }
            if ![stair.width, stair.going]
                .iter()
                .all(|length| positive(*length) && length.in_metres().is_finite())
            {
                issues.push(issue(stair.id, Problem::StairSize));
            }
            if let StairShape::U { gap, .. } = stair.shape
                && !(gap.in_metres().is_finite() && gap >= Length::ZERO)
            {
                issues.push(issue(stair.id, Problem::StairWell));
            }
            if stair.flights.len() != stair.shape.flights()
                || stair.flights.iter().any(|flight| flight.risers == 0)
            {
                issues.push(issue(stair.id, Problem::StairFlights));
            }
        }
        for text in &self.texts {
            if !text.position.is_finite() || !text.rotation.in_radians().is_finite() {
                issues.push(issue(text.id, Problem::NotANumber));
            }
            if !positive(text.size) || !text.size.in_metres().is_finite() {
                issues.push(issue(text.id, Problem::TextSize));
            }
            if text.content.trim().is_empty() {
                issues.push(issue(text.id, Problem::TextEmpty));
            }
        }
    }

    /// The walls' and the openings' issues.
    fn validate_walls(&self, issues: &mut Vec<Issue>) {
        const SLACK: f64 = OPENING_SLACK;
        for wall in &self.walls {
            let mut numbers = vec![wall.thickness, wall.height_start, wall.height_end];
            numbers.extend(wall.apex.iter().flat_map(|apex| [apex.along, apex.height]));
            numbers.extend(
                wall.closes
                    .and_then(|closing| closing.raised)
                    .iter()
                    .flat_map(|raised| {
                        [raised.height_start, raised.height_end].into_iter().chain(
                            raised
                                .apex
                                .iter()
                                .flat_map(|apex| [apex.along, apex.height]),
                        )
                    }),
            );
            if !finite(&[wall.start, wall.end])
                || !numbers.iter().all(|length| length.in_metres().is_finite())
            {
                issues.push(issue(wall.id, Problem::NotANumber));
            } else if wall.length().in_metres() < crate::plan::joins::NODE_TOLERANCE {
                issues.push(issue(wall.id, Problem::WallTooShort));
            }
            if !positive(wall.thickness) {
                issues.push(issue(wall.id, Problem::WallThickness));
            }
        }
        for opening in &self.openings {
            let Some(wall) = self.wall(opening.wall) else {
                issues.push(issue(opening.id, Problem::WallElsewhere));
                continue;
            };
            if !opening.position.in_metres().is_finite() || !finite(opening.outline.points()) {
                issues.push(issue(opening.id, Problem::NotANumber));
                continue;
            }
            match opening.extent() {
                None => issues.push(issue(opening.id, Problem::OpeningOutline)),
                Some(extent) => {
                    let end = extent.start + extent.width;
                    if extent.start.in_metres() < -SLACK
                        || end.in_metres() > wall.length().in_metres() + SLACK
                    {
                        issues.push(issue(opening.id, Problem::OpeningTooLong));
                    }
                    // Its head may rise above the wall: LH3D allows it, and the import keeps it.
                    if extent.sill.in_metres() < -SLACK {
                        issues.push(issue(opening.id, Problem::OpeningBelowFloor));
                    }
                }
            }
            if opening.filling.leaf_kind == LeafKind::Sectional
                && opening.filling.kind != FillingKind::Door
            {
                issues.push(issue(opening.id, Problem::SectionalNotDoor));
            }
            if !(opening.filling.least_leaves()..=MAX_LEAVES).contains(&opening.filling.leaves) {
                issues.push(issue(opening.id, Problem::Leaves));
            }
        }
        // Two openings of a wall overlapping in its plane: the later one is said.
        for (index, opening) in self.openings.iter().enumerate() {
            if self.openings[..index]
                .iter()
                .any(|other| opening.overlaps(other))
            {
                issues.push(issue(opening.id, Problem::OpeningsOverlap));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Level;
    use crate::id::Id;
    use crate::sample;
    use crate::units::Length;

    /// A straight wall 4 m long, along `x`.
    fn four_metres() -> super::Wall {
        let mut wall = sample::house().storeys[0].level.walls[0].clone();
        (wall.start, wall.end) = (glam::DVec2::ZERO, glam::DVec2::new(4.0, 0.0));
        wall
    }

    #[test]
    fn a_hidden_roof_hides_its_windows_and_a_hidden_wall_its_openings() {
        let mut house = sample::house();
        let window = super::RoofWindow {
            id: Id::from_u128(77),
            name: String::new(),
            outline: vec![glam::DVec3::ZERO, glam::DVec3::X, glam::DVec3::Y],
            asset: None,
        };
        let level = &mut house.storeys[1].level;
        level.roofs[0].windows.push(window);
        let roof = level.roofs[0].id;
        level.hidden.insert(roof);
        assert!(level.hidden_ids().contains(&Id::from_u128(77)));
        let ground = &mut house.storeys[0].level;
        let (wall, door) = (ground.walls[0].id, ground.openings[0].id);
        assert!(!ground.hidden_ids().contains(&door));
        ground.hidden.insert(wall);
        assert!(ground.hidden_ids().contains(&door));
    }

    #[test]
    fn a_hidden_mark_names_an_element_of_its_level() {
        let mut house = sample::house();
        house.storeys[0].level.hidden.insert(Id::from_u128(999_999));
        let issues = house.validate();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].element, Id::from_u128(999_999));
    }

    #[test]
    fn a_stair_s_flights_are_those_of_its_shape_and_a_layout_lays_something() {
        use super::{Flight, PanelLayout, Stair, StairShape, Turn};
        let stair = Stair {
            id: Id::from_u128(901),
            name: String::new(),
            start: glam::DVec2::new(5.0, 4.0),
            direction: crate::units::Angle::ZERO,
            shape: StairShape::Straight,
            flights: vec![Flight { risers: 15 }],
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: super::StairMaterials::default(),
        };
        let issues = |stair: &Stair| {
            let mut house = sample::house();
            house.storeys[0].level.stairs.push(stair.clone());
            house.validate()
        };
        assert_eq!(issues(&stair), Vec::new());
        let l = |flights: &[u32]| Stair {
            shape: StairShape::L { turn: Turn::Left },
            flights: flights.iter().map(|&risers| Flight { risers }).collect(),
            ..stair.clone()
        };
        assert_eq!(issues(&l(&[4, 11])), Vec::new());
        // Each 15 risers in all, of 18 cm (lot 9m): their shape alone is wrong.
        for wrong in [l(&[15]), l(&[15, 0]), l(&[4, 5, 6])] {
            assert_eq!(issues(&wrong).len(), 1, "{wrong:?}");
        }
        let well = Stair {
            shape: StairShape::U {
                turn: Turn::Right,
                gap: Length::metres(-0.1),
            },
            flights: vec![Flight { risers: 8 }, Flight { risers: 7 }],
            ..stair.clone()
        };
        assert_eq!(issues(&well).len(), 1);

        let layout = PanelLayout {
            size: glam::DVec2::new(1.1, 1.7),
            columns: 3,
            rows: 0,
            gap: Length::metres(0.02),
            offset: glam::DVec2::new(0.5, 0.5),
            standoff: Length::metres(0.1),
            tilt: crate::units::Angle::ZERO,
            thickness: Length::metres(0.04),
            materials: super::PanelMaterials::default(),
        };
        let mut house = sample::house();
        house.storeys[1].level.roofs[0].sides[0].panels = Some(layout.clone());
        assert_eq!(house.validate().len(), 1, "no row");
        house.storeys[1].level.roofs[0].sides[0].panels = Some(PanelLayout { rows: 2, ..layout });
        assert_eq!(house.validate(), Vec::new());
    }

    #[test]
    fn a_new_opening_takes_its_kind_s_size_within_its_wall() {
        use super::{FillingKind, Opening};
        let wall = four_metres();
        let window = Opening::new(
            Id::from_u128(1),
            &wall,
            FillingKind::Window,
            Length::metres(1.0),
        );
        let extent = window.extent().unwrap();
        assert_eq!(
            (extent.start, extent.width, extent.sill, extent.head),
            (
                Length::metres(0.4),
                Length::metres(1.2),
                Length::metres(0.9),
                Length::metres(2.15)
            )
        );
        assert_eq!(
            (window.filling.asset.as_ref(), window.filling.leaves),
            (None, 1)
        );
        // Near an end, kept within the wall.
        let door = Opening::new(
            Id::from_u128(2),
            &wall,
            FillingKind::Door,
            Length::metres(3.9),
        );
        let extent = door.extent().unwrap();
        assert!(((extent.start + extent.width).in_metres() - 4.0).abs() < 1e-12);
        assert_eq!(extent.sill, Length::ZERO);
    }

    #[test]
    fn a_reshaped_opening_stretches_its_outline() {
        use super::{FillingKind, Opening, OpeningExtent};
        use crate::geometry::Polygon;
        let wall = four_metres();
        let mut arch = Opening::new(
            Id::from_u128(1),
            &wall,
            FillingKind::Window,
            Length::metres(2.0),
        );
        // A pointed top: five points.
        arch.outline = Polygon::new(vec![
            glam::DVec2::new(0.0, 1.0),
            glam::DVec2::new(1.0, 1.0),
            glam::DVec2::new(1.0, 2.0),
            glam::DVec2::new(0.5, 2.5),
            glam::DVec2::new(0.0, 2.0),
        ]);
        let target = OpeningExtent {
            start: Length::metres(1.0),
            width: Length::metres(2.0),
            sill: Length::metres(0.5),
            head: Length::metres(3.5),
        };
        let reshaped = arch.reshaped(target).unwrap();
        assert_eq!(reshaped.extent(), Some(target));
        assert_eq!(reshaped.outline.points().len(), 5);
        // Its position kept, 1.4 m: the top, in the middle of 1.0 to 3.0, is 0.6 m from it.
        assert_eq!(reshaped.position, arch.position);
        assert!(
            reshaped
                .outline
                .points()
                .iter()
                .any(|p| p.distance(glam::DVec2::new(0.6, 3.5)) < 1e-12),
            "the top, in the middle: {:?}",
            reshaped.outline
        );
        assert_eq!(reshaped.filling.fitted, None, "no mesh to fit");
        let empty = OpeningExtent {
            width: Length::ZERO,
            ..target
        };
        assert_eq!(arch.reshaped(empty), None);
    }

    #[test]
    fn a_door_running_back_from_its_origin_keeps_its_position_and_its_mesh_s_outline() {
        use super::{AssetRef, FillingKind, MeshFit, Opening, OpeningExtent};
        use crate::geometry::Polygon;
        // As LH3D writes some: the outline from -0.9 to 0, the position at its last side.
        let wall = four_metres();
        let mut door = Opening::new(
            Id::from_u128(1),
            &wall,
            FillingKind::Door,
            Length::metres(1.5),
        );
        door.position = Length::metres(2.0);
        door.outline = Polygon::rectangle(glam::DVec2::new(-0.9, 0.0), glam::DVec2::new(0.9, 2.1));
        door.filling.asset = Some(AssetRef::Bundle("meshes/door.glb".to_owned()));
        let extent = door.extent().unwrap();
        let raised = door
            .reshaped(OpeningExtent {
                sill: Length::metres(0.1),
                head: Length::metres(2.2),
                ..extent
            })
            .unwrap();
        assert_eq!(raised.position, door.position, "its mesh placed from it");
        assert_eq!(raised.extent().unwrap().start, extent.start);
        let made_for = MeshFit {
            min: glam::DVec2::new(-0.9, 0.0),
            max: glam::DVec2::new(0.0, 2.1),
        };
        assert_eq!(raised.filling.fitted, Some(made_for));
        // Resized again: still the outline its mesh was made for.
        let wider = raised
            .reshaped(OpeningExtent {
                width: Length::metres(1.0),
                ..raised.extent().unwrap()
            })
            .unwrap();
        assert_eq!(wider.filling.fitted, Some(made_for));
    }

    #[test]
    fn a_copy_stands_beside_where_it_fits() {
        use super::{FillingKind, Opening};
        let wall = four_metres();
        let door = |id, centre| {
            Opening::new(
                Id::from_u128(id),
                &wall,
                FillingKind::Door,
                Length::metres(centre),
            )
        };
        let first = door(1, 1.0);
        // After it: 0.55 + 0.9 + 0.1.
        let spans = [(Length::ZERO, wall.length())];
        let copy = first.beside(Id::from_u128(2), &spans, &[]).unwrap();
        assert_eq!(copy.extent().unwrap().start, Length::metres(1.55));
        assert_eq!((copy.id, &copy.filling), (Id::from_u128(2), &first.filling));
        // Near the end: before it; 3.05 - 0.9 - 0.1.
        let last = door(3, 3.5);
        let before = last.beside(Id::from_u128(4), &spans, &[]).unwrap();
        assert!((before.extent().unwrap().start.in_metres() - 2.05).abs() < 1e-12);
        // Another opening after it: before it; none before either: nowhere.
        let middle = door(5, 2.0);
        let after = middle.beside(Id::from_u128(6), &spans, &[]).unwrap();
        let other = middle
            .beside(Id::from_u128(7), &spans, std::slice::from_ref(&after))
            .unwrap();
        assert!(other.extent().unwrap().start < middle.extent().unwrap().start);
        assert_eq!(
            middle.beside(Id::from_u128(8), &spans, &[after, other]),
            None
        );
        // A wall too short for two.
        let mut short = wall.clone();
        short.end = glam::DVec2::new(1.5, 0.0);
        let only = Opening::new(
            Id::from_u128(9),
            &short,
            FillingKind::Door,
            Length::metres(0.75),
        );
        assert_eq!(
            only.beside(Id::from_u128(10), &[(Length::ZERO, short.length())], &[]),
            None
        );
    }

    #[test]
    fn openings_overlapping_on_their_wall_or_below_the_floor_are_issues() {
        let mut house = sample::house();
        let level = &mut house.storeys[0].level;
        let mut copy = level.openings[0].clone();
        copy.id = Id::from_u128(u128::MAX);
        copy.position = copy.position + Length::metres(0.1);
        level.openings.push(copy.clone());
        let issues = house.validate();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(
            (issues[0].element, issues[0].problem.english()),
            (copy.id, "it overlaps another opening of its wall")
        );
        // Lowered below the floor, apart from the other.
        let level = &mut house.storeys[0].level;
        let last = level.openings.last_mut().unwrap();
        last.position = last.position + Length::metres(5.0);
        last.outline = last.outline.translated(glam::DVec2::new(0.0, -0.5));
        let issues: Vec<_> = house
            .validate()
            .into_iter()
            .map(|issue| issue.problem)
            .collect();
        assert!(
            issues.contains(&super::Problem::OpeningBelowFloor),
            "{issues:?}"
        );
        assert!(
            !issues.contains(&super::Problem::OpeningsOverlap),
            "{issues:?}"
        );
    }

    #[test]
    fn a_floor_slab_must_be_simple_and_thick() {
        let mut house = sample::house();
        let storey = house.storeys[0].id;
        let floor = house.storeys[0]
            .floor
            .as_mut()
            .expect("the sample's ground slab");
        floor.thickness = Length::ZERO;
        let mut points = floor.outline.points().to_vec();
        points.swap(0, 1);
        floor.outline = crate::geometry::Polygon::new(points);
        let issues = house.validate();
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert!(issues.iter().all(|issue| issue.element == storey));
    }

    #[test]
    fn an_object_needs_a_size_none_of_it_negative() {
        let mut house = sample::house();
        let object = house.site.objects.first_mut().expect("the sample's car");
        let id = object.id;
        // Flat is fine: a rug, a picture.
        object.size.z = 0.0;
        assert_eq!(house.validate(), []);
        let object = house.site.objects.first_mut().expect("the sample's car");
        object.size.x = -0.1;
        let issues = house.validate();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].element, id);
        // Lot 9t: a tilt not a number, or of 90° and more, refused.
        for tilt in [f64::NAN, 90.0, -95.0] {
            let object = house.site.objects.first_mut().expect("the sample's car");
            object.size.x = 1.0;
            object.tilt = crate::units::Angle::degrees(tilt);
            let issues = house.validate();
            assert_eq!(issues.len(), 1, "{tilt}: {issues:?}");
            assert_eq!(issues[0].element, id);
        }
    }

    #[test]
    fn a_wall_too_short_to_join_is_an_issue() {
        let mut house = sample::house();
        let wall = &mut house.storeys[0].level.walls[4];
        wall.end = wall.start + glam::DVec2::new(0.0, crate::plan::joins::NODE_TOLERANCE / 2.0);
        let id = wall.id;
        assert!(house.validate().iter().any(|issue| issue.element == id));
    }

    #[test]
    fn a_value_that_is_not_a_number_is_an_issue() {
        let cases: [fn(&mut Level); 4] = [
            |level| level.walls[0].start.x = f64::NAN,
            |level| {
                level.rooms[0].outline = crate::geometry::Polygon::new(vec![glam::DVec2::NAN; 3]);
            },
            |level| level.measurements[0].end.z = f64::INFINITY,
            |level| level.openings[0].position = Length::metres(f64::NAN),
        ];
        for case in cases {
            let mut house = sample::house();
            case(&mut house.storeys[0].level);
            assert_ne!(house.validate(), Vec::new());
        }
        let projects: [fn(&mut super::Project); 5] = [
            |project| project.storeys[0].height = Length::metres(f64::NAN),
            |project| project.storeys[1].elevation = Length::metres(f64::INFINITY),
            |project| project.site.underlays[0].size.x = f64::NAN,
            |project| project.site.underlays[0].rotation = crate::units::Angle::radians(f64::NAN),
            |project| {
                let roof = project
                    .storeys
                    .iter_mut()
                    .find_map(|s| s.level.roofs.first_mut());
                roof.expect("the sample's roof").base = Length::metres(f64::NAN);
            },
        ];
        for case in projects {
            let mut house = sample::house();
            case(&mut house);
            assert_ne!(house.validate(), Vec::new());
        }
        // Schema 7's (lot 9h): infinite lengths too, which `positive` alone would take.
        let schema_7: [fn(&mut Level); 10] = [
            |level| level.stairs[0].width = Length::metres(f64::INFINITY),
            |level| level.stairs[0].going = Length::metres(f64::INFINITY),
            |level| {
                level.stairs[0].shape = super::StairShape::U {
                    turn: super::Turn::Left,
                    gap: Length::metres(f64::NAN),
                };
                level.stairs[0].flights.push(super::Flight { risers: 2 });
            },
            |level| level.texts[0].size = Length::metres(f64::INFINITY),
            |level| level.rooms[0].floor_offset = Length::metres(f64::INFINITY),
            |level| level.roofs[0].sides[0].panels.as_mut().unwrap().offset.x = f64::NAN,
            |level| {
                level.roofs[0].sides[0].panels.as_mut().unwrap().thickness =
                    Length::metres(f64::INFINITY);
            },
            |level| level.roofs[0].sides[0].windows[0].offset.y = f64::INFINITY,
            |level| {
                level.roofs[0].sides[0].panels.as_mut().unwrap().tilt =
                    crate::units::Angle::degrees(90.0);
            },
            |level| level.roofs[0].sides[0].windows[0].size.x = f64::INFINITY,
        ];
        let mut house = sample::house();
        with_schema_7(&mut house.storeys[1].level);
        assert_eq!(house.validate(), Vec::new());
        for (index, case) in schema_7.into_iter().enumerate() {
            let mut house = house.clone();
            case(&mut house.storeys[1].level);
            assert_ne!(house.validate(), Vec::new(), "case {index}");
        }
    }

    #[test]
    fn an_empty_text_and_a_sectional_window_are_issues() {
        let mut house = sample::house();
        with_schema_7(&mut house.storeys[1].level);
        let mut empty = house.clone();
        empty.storeys[1].level.texts[0].content = " \n".to_owned();
        assert_eq!(empty.validate().len(), 1);
        let window = &mut house.storeys[0].level.openings[1].filling;
        assert_eq!(window.kind, super::FillingKind::Window);
        window.leaf_kind = super::LeafKind::Sectional;
        assert_eq!(house.validate().len(), 1);
        house.storeys[0].level.openings[1].filling.kind = super::FillingKind::Door;
        assert_eq!(house.validate(), Vec::new());
    }

    #[test]
    fn a_stair_whose_risers_grow_too_high_is_an_issue() {
        use super::{Flight, Stair, StairShape};
        let stair = Stair {
            id: Id::from_u128(901),
            name: String::new(),
            start: glam::DVec2::new(1.0, 3.0),
            direction: crate::units::Angle::ZERO,
            shape: StairShape::Straight,
            flights: vec![Flight { risers: 15 }],
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: super::StairMaterials::default(),
        };
        let mut house = sample::house();
        // The ground floor rises 2.7 m to the first floor's, the first floor its own 2.5 m; the site climbs nothing to
        // the ground floor's, at zero: no rise.
        assert_eq!(house.stair_rise(0), None);
        assert_eq!(house.stair_rise(1), Some(Length::metres(2.7)));
        assert_eq!(house.stair_rise(2), Some(Length::metres(2.5)));
        assert_eq!(house.stair_rise(3), None);
        house.storeys[0].level.stairs.push(stair.clone());
        assert_eq!(house.validate(), Vec::new(), "15 risers of 18 cm");
        // The storey above a stair taken away, or raised: the same 15 risers would each climb 26.7 cm.
        house.storeys[1].elevation = Length::metres(4.0);
        let issues = house.validate();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].element, stair.id);
        assert!(
            issues[0].problem.english().contains("between 13 and 22 cm"),
            "{issues:?}"
        );
        // So low that a riser is a stumble: 30 risers of 9 cm.
        house.storeys[1].elevation = Length::metres(2.7);
        house.storeys[0].level.stairs[0].flights[0].risers = 30;
        assert_eq!(house.validate().len(), 1);
        // From the site, with no storey, a stair climbs nothing: no rise to share, no issue.
        let mut flat = super::Project::default();
        flat.site.stairs.push(stair);
        assert_eq!(flat.stair_rise(0), None);
        assert_eq!(flat.validate(), Vec::new());
    }

    #[test]
    fn a_measurement_of_no_length_is_an_issue() {
        // Lot 9q's review: its ends one point, it would draw nothing and take no tap.
        let mut house = sample::house();
        let measurement = &mut house.storeys[0].level.measurements[0];
        measurement.end = measurement.start + glam::DVec3::Z;
        assert_eq!(house.validate().len(), 1);
    }

    /// `level`, holding a roof, given a stair, a text, a panel layout and a window on its roof's first side.
    fn with_schema_7(level: &mut Level) {
        level.stairs.push(super::Stair {
            id: Id::from_u128(0x7001),
            name: String::new(),
            start: glam::DVec2::new(5.0, 4.0),
            direction: crate::units::Angle::ZERO,
            shape: super::StairShape::Straight,
            flights: vec![super::Flight { risers: 15 }],
            width: Length::metres(0.9),
            going: Length::metres(0.25),
            materials: super::StairMaterials::default(),
        });
        level.texts.push(super::Text {
            id: Id::from_u128(0x7002),
            content: "Attic".to_owned(),
            position: glam::DVec2::new(2.0, 2.0),
            size: Length::metres(0.3),
            rotation: crate::units::Angle::ZERO,
        });
        let side = &mut level.roofs[0].sides[0];
        side.panels = Some(super::PanelLayout {
            size: glam::DVec2::new(1.1, 1.7),
            columns: 3,
            rows: 2,
            gap: Length::metres(0.02),
            offset: glam::DVec2::new(0.5, 0.5),
            standoff: Length::metres(0.1),
            tilt: crate::units::Angle::ZERO,
            thickness: Length::metres(0.04),
            materials: super::PanelMaterials::default(),
        });
        side.windows.push(super::SlopeWindow {
            id: Id::from_u128(0x7003),
            name: String::new(),
            offset: glam::DVec2::new(2.0, 1.0),
            size: glam::DVec2::new(0.78, 1.18),
            asset: None,
        });
    }

    #[test]
    fn a_count_of_leaves_out_of_range_is_an_issue() {
        let mut project = crate::sample::house();
        let openings = &mut project.storeys[0].level.openings;
        assert_eq!(
            (openings[0].filling.kind, openings[1].filling.kind),
            (super::FillingKind::Door, super::FillingKind::Window)
        );
        openings[0].filling.leaves = 0;
        assert_eq!(project.validate().len(), 1, "a door opens");
        project.storeys[0].level.openings[0].filling.leaves = 4;
        assert_eq!(project.validate().len(), 1);
        // A window may have none: fixed glazing.
        project.storeys[0].level.openings[0].filling.leaves = 1;
        project.storeys[0].level.openings[1].filling.leaves = 0;
        assert_eq!(project.validate(), []);
        project.storeys[0].level.openings[1].filling.leaves = 4;
        assert_eq!(project.validate().len(), 1);
    }

    #[test]
    fn a_roof_window_needs_an_outline() {
        let mut project = crate::sample::house();
        let roof = project
            .storeys
            .iter_mut()
            .find_map(|storey| storey.level.roofs.first_mut())
            .expect("the sample's roof");
        let mut window = super::RoofWindow {
            id: Id::from_u128(0x5c1),
            name: String::new(),
            outline: vec![glam::DVec3::ZERO, glam::DVec3::X, glam::DVec3::Y],
            asset: None,
        };
        roof.windows.push(window.clone());
        assert_eq!(project.validate(), []);
        window.id = Id::from_u128(0x5c2);
        window.outline.truncate(2);
        project
            .storeys
            .iter_mut()
            .find_map(|storey| storey.level.roofs.first_mut())
            .expect("the sample's roof")
            .windows
            .push(window);
        let issues = project.validate();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].element, Id::from_u128(0x5c2));
    }

    #[test]
    fn a_panel_needs_a_face_and_a_thickness() {
        let mut project = crate::sample::house();
        let panel = super::Panel {
            id: Id::from_u128(0x9a1),
            name: String::new(),
            face: vec![
                glam::DVec3::ZERO,
                glam::DVec3::X,
                glam::DVec3::new(1.0, 1.0, 0.0),
            ],
            thickness: Length::metres(0.04),
            materials: super::PanelMaterials::default(),
        };
        project.storeys[0].level.panels.push(panel.clone());
        assert_eq!(project.validate(), []);
        // Thin, a face of two points, or an identifier taken: each an issue.
        let thin = super::Panel {
            id: Id::from_u128(0x9a2),
            thickness: Length::ZERO,
            ..panel.clone()
        };
        let flat = super::Panel {
            id: Id::from_u128(0x9a3),
            face: panel.face[..2].to_vec(),
            ..panel.clone()
        };
        project.storeys[0].level.panels.extend([thin, flat, panel]);
        assert_eq!(project.validate().len(), 3, "{:?}", project.validate());
    }

    #[test]
    fn a_filling_without_a_leaf_reads_with_the_default() {
        let filling: super::Filling =
            serde_json::from_str(r#"{"kind":"door","name":"Door","asset":null}"#).unwrap();
        let leaf = super::Leaf {
            hinges: super::HingeEnd::Start,
            opens: super::WallFace::Left,
        };
        assert_eq!(filling.leaf, leaf);
        assert_eq!((filling.leaves, filling.sliding), (1, false));
        let mut flipped = leaf;
        flipped.flip_hinges();
        flipped.flip_side();
        assert_eq!(
            (flipped.hinges, flipped.opens),
            (super::HingeEnd::End, super::WallFace::Right)
        );
    }

    #[test]
    fn a_material_twice_or_out_of_range_is_an_issue() {
        let mut house = sample::house();
        let mut twice = house.materials[0].clone();
        twice.colour.r = f32::NAN;
        house.materials.push(twice);
        let issues = house.validate();
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert!(issues.iter().all(|i| i.element == house.materials[0].id));
    }

    #[test]
    fn a_fresh_identifier_is_no_one_else_s() {
        let mut house = sample::house();
        let fresh = house.fresh_id();
        assert!(house.levels().flat_map(Level::ids).all(|id| id != fresh));
        assert!(house.materials.iter().all(|m| m.id != fresh));
        assert!(house.storeys.iter().all(|s| s.id != fresh));
        // Taken by a new wall, the next is another.
        let mut wall = house.storeys[0].level.walls[0].clone();
        wall.id = fresh;
        house.storeys[0].level.walls.push(wall);
        assert_ne!(house.fresh_id(), fresh);
        // The greatest identifier there is taken: the first free one.
        house.materials[0].id = Id::from_u128(u128::MAX);
        let fresh = house.fresh_id();
        assert!(
            house.levels().flat_map(Level::ids).all(|id| id != fresh)
                && fresh != Id::from_u128(u128::MAX)
        );
    }

    #[test]
    fn the_sample_house_is_valid() {
        let house = sample::house();
        assert_eq!(house.validate(), Vec::new());
    }

    #[test]
    fn derived_values() {
        let house = sample::house();
        let ground = &house.storeys[0].level;
        let living = ground
            .rooms
            .iter()
            .find(|room| room.name == "Living room")
            .unwrap();
        assert!((living.area() - 5.5 * 6.6).abs() < 1e-9);
        assert!((ground.walls[0].length().in_metres() - 9.0).abs() < 1e-12);
        let door = ground.openings[0].extent().unwrap();
        assert!((door.width.in_metres() - 0.93).abs() < 1e-12);
        assert!(door.sill.in_metres().abs() < 1e-12);
    }

    #[test]
    fn a_duplicate_id_is_found() {
        let mut house = sample::house();
        let first = house.storeys[0].level.walls[0].id;
        house.storeys[0].level.walls[1].id = first;
        assert!(house.validate().iter().any(|issue| issue.element == first));
    }

    #[test]
    fn an_opening_must_fit_its_wall() {
        let mut house = sample::house();
        let opening = &mut house.storeys[0].level.openings[0];
        opening.position = Length::metres(8.5);
        let id = opening.id;
        assert!(house.validate().iter().any(|issue| issue.element == id));
    }

    #[test]
    fn an_opening_needs_its_wall_in_the_same_level() {
        let mut house = sample::house();
        house.storeys[0].level.openings[0].wall = Id::from_u128(0xdead);
        let id = house.storeys[0].level.openings[0].id;
        assert!(house.validate().iter().any(|issue| issue.element == id));
    }

    #[test]
    fn storeys_rank_from_the_ground_up_and_down() {
        let mut project = super::Project::new("ranks");
        let storey = |elevation: f64| super::Storey {
            id: Id::from_u128(1),
            name: String::new(),
            elevation: Length::metres(elevation),
            height: Length::metres(2.5),
            floor: None,
            level: Level::default(),
        };
        project.storeys.clear();
        assert_eq!(
            project.rank_at(Length::metres(3.0)),
            0,
            "no storey: the ground's"
        );
        project.storeys = vec![storey(-2.5), storey(0.0), storey(2.5), storey(5.0)];
        let ranks: Vec<i64> = [-2.5, 0.0, 2.5, 5.0, 7.5, -5.0]
            .map(|e| project.rank_at(Length::metres(e)))
            .to_vec();
        assert_eq!(ranks, [-1, 0, 1, 2, 3, -2]);
        // No storey at 0: the nearest is the ground; the lower of two as near.
        project.storeys = vec![storey(-0.6), storey(0.6), storey(3.0)];
        assert_eq!(project.rank_at(Length::metres(0.6)), 1);
        assert_eq!(project.rank_at(Length::metres(-0.6)), 0);
        // A storey added between two takes its place's rank.
        project.storeys = vec![storey(0.0), storey(5.0)];
        assert_eq!(project.rank_at(Length::metres(2.5)), 1);
        // A storey added nearer 0 than any: the ground, the others counted from it.
        project.storeys = vec![storey(1.0)];
        assert_eq!(project.rank_at(Length::metres(-0.8)), 0);
        project.storeys = vec![storey(-2.0)];
        assert_eq!(project.rank_at(Length::metres(0.5)), 0);
        // One elevation, one rank: the next one up skips.
        project.storeys = vec![storey(0.0), storey(0.0), storey(2.5)];
        assert_eq!(project.rank_at(Length::metres(2.5)), 2);
    }

    #[test]
    fn every_problem_is_in_all() {
        // A variant added and forgotten in `ALL` fails to build here, or this test.
        let index = |problem: super::Problem| match problem {
            super::Problem::IdTwice => 0,
            super::Problem::LayerUnnamed => 1,
            super::Problem::NoSuchLayer => 2,
            super::Problem::MaterialOutOfRange => 3,
            super::Problem::TextureSize => 4,
            super::Problem::StoreyHeight => 5,
            super::Problem::NotANumber => 6,
            super::Problem::SlabOutline => 7,
            super::Problem::SlabThickness => 8,
            super::Problem::RoomThroughSlab => 9,
            super::Problem::RoomOverHeight => 10,
            super::Problem::Unclimbable => 11,
            super::Problem::HiddenNotHere => 12,
            super::Problem::LayeredNotHere => 13,
            super::Problem::OutlineNotSimple => 14,
            super::Problem::PanelFace => 15,
            super::Problem::ObjectTilt => 16,
            super::Problem::ObjectSize => 17,
            super::Problem::MeasurementEnds => 18,
            super::Problem::Opacity => 19,
            super::Problem::UnderlaySize => 20,
            super::Problem::PanelLayout => 21,
            super::Problem::RoofSides => 22,
            super::Problem::RoofWindowSize => 23,
            super::Problem::RoofWindowOutline => 24,
            super::Problem::StairSize => 25,
            super::Problem::StairWell => 26,
            super::Problem::StairFlights => 27,
            super::Problem::TextSize => 28,
            super::Problem::TextEmpty => 29,
            super::Problem::WallTooShort => 30,
            super::Problem::WallThickness => 31,
            super::Problem::WallElsewhere => 32,
            super::Problem::OpeningOutline => 33,
            super::Problem::OpeningTooLong => 34,
            super::Problem::OpeningBelowFloor => 35,
            super::Problem::SectionalNotDoor => 36,
            super::Problem::Leaves => 37,
            super::Problem::OpeningsOverlap => 38,
        };
        let indices: Vec<usize> = super::Problem::ALL.iter().map(|&p| index(p)).collect();
        assert_eq!(indices, (0..super::Problem::ALL.len()).collect::<Vec<_>>());
    }
}
