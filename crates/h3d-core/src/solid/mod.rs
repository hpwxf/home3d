//! A level in 3D (journal/D-008): each element's solid as meshes in the project's frame, derived from the model and
//! never stored (journal/D-003). Walls are their joined footprints (journal/D-007) extruded from the floor to their
//! top; a storey's floor slab is its outline less its slab openings, extruded down by its thickness.

pub(crate) mod glb;
mod kit;
mod mesh;
mod meshes;
mod panel;
mod riser;
mod roof;
mod skeleton;
mod slab;
mod stair;
mod wall;

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

pub use mesh::Mesh;
pub(crate) use meshes::ROOF_WINDOW_KIT;
pub use roof::{
    HIDES, Refused, RoofTop, STEEPEST, SideSurfaces, Slope, Stretch, TopFace, generates,
    roof_segment_at, roof_segment_met, roof_side_at, roof_sides, slope_at, underside_along,
    underside_stretches,
};

use crate::id::Id;
use crate::library::Library;
use crate::model::{Colour, FloorSlab, Level, Material, MaterialSlot, Project, Roof, WallFace};
use crate::units::Length;

/// What a part of a solid is: for the front end's palette, where the model gives the part no colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// A wall's face along its axis, on one side.
    WallFace(WallFace),
    /// A wall's ends at the joins, and its bottom.
    WallEdge,
    /// A wall's top.
    WallTop,
    /// The faces of a wall around its openings, across its thickness: jambs, sills and heads.
    Reveal,
    /// A floor slab: its top, its bottom and its edges.
    Slab,
    /// A room's floor, the surface walked on, over its storey's slab.
    Floor,
    /// A roof's faces: an imported roof's seen from both sides, a generated roof's closing its slab.
    Roof,
    /// A mesh's part: an object's, a door's or a window's, or the box standing in for an object's mesh.
    Mesh,
    /// A panel's face, back or edges (journal/D-008, R10).
    Panel,
    /// A stair's treads and landings, its sides and its underside (lot 9h; built from lot 9m).
    Stair,
    /// A riser: a stair's, or the step between two floors of a split level (lot 9h; built from lots 9m and 9x).
    Riser,
}

/// A picture an asset's export embeds (journal/D-011, R1): which asset, and which of its export's
/// images, in glTF's order. Its bytes are [`library_picture`]'s to find, in the export the mesh was read from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LibraryPicture {
    /// The asset's name, as an object's [`crate::model::AssetRef::Library`] gives it.
    pub asset: String,
    /// The image's index among its export's.
    pub image: usize,
}

/// The encoded bytes (PNG, JPEG) of `picture`, from the export its asset's mesh is drawn from: the detailed one, the
/// bundle's copy, then the library's (journal/D-011). `None` when that export holds no such image
/// embedded.
#[must_use]
pub fn library_picture<'a>(
    picture: &LibraryPicture,
    files: &'a BTreeMap<String, Vec<u8>>,
    library: &'a Library,
) -> Option<&'a [u8]> {
    glb::image(
        meshes::export(&picture.asset, files, library)?,
        picture.image,
    )
}

/// A piece of a level's solids: one surface of one element.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The element it belongs to, or for a storey's floor slab its storey's identifier, which selects the slab
    /// (journal/D-009, R27); `None` for a part of no element (a floor slab built without its storey).
    pub element: Option<Id>,
    /// What it is.
    pub surface: Surface,
    /// Its colour, when its source gives one (the model's material, a mesh's); the front end's palette by surface
    /// otherwise.
    pub colour: Option<Colour>,
    /// The model's material it is dressed in, if any: its texture's, where it has one (journal/D-008, R9).
    pub material: Option<Id>,
    /// The surface of its element of the level whose material dresses it, for the materials' picker to set from a
    /// tap in 3D (lot 9k): `None` for what the picker does not set (a mesh's parts, a panel's, a wall's ends, an
    /// imported roof's faces).
    pub slot: Option<MaterialSlot>,
    /// The picture its library export embeds and dresses it in, if any: a detailed asset's baked texture
    /// (journal/D-011, R1), read with its mesh's own coordinates, its colour the tint.
    pub picture: Option<LibraryPicture>,
    /// Its triangles.
    pub mesh: Mesh,
}

/// A level's solids, as the 3D view draws them and picking searches them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Solids {
    /// The parts: walls, the floor slab, rooms' floors, roofs.
    pub parts: Vec<Part>,
}

impl Solids {
    /// The number of triangles of every part.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|part| part.mesh.triangles()).sum()
    }

    /// The corners of the box around every part, or `None` when there is none.
    #[must_use]
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        self.parts
            .iter()
            .filter_map(|part| part.mesh.bounds())
            .reduce(|(low, high), (l, h)| (low.min(l), high.max(h)))
    }

    /// What a ray from `origin` along `direction` meets first, and how far, in units of `direction`: the element of
    /// the part it meets (a storey's identifier for its floor slab; `None` for a part of no element, which hides what is
    /// behind it), or `None`
    /// when it meets nothing. It meets what the view draws (journal/D-008): an opaque part's front faces, its back
    /// ones culled (from inside a wall, as a walk stands, the wall is not seen), a see-through part's both.
    #[must_use]
    pub fn hit(&self, origin: DVec3, direction: DVec3) -> Option<(Option<Id>, f64)> {
        self.hit_part(origin, direction)
            .map(|(part, distance)| (part.element, distance))
    }

    /// The part a ray from `origin` along `direction` meets first, as [`Solids::hit`] meets it, and how far: its
    /// element and the surface whose material dresses it, for a tap in 3D to name a face (lot 9k).
    #[must_use]
    pub fn hit_part(&self, origin: DVec3, direction: DVec3) -> Option<(&Part, f64)> {
        self.hit_part_by(origin, direction, |_| true)
    }

    /// As [`Solids::hit_part`], among the parts `accept` takes: the others passed by, as Select narrowed to a kind
    /// wants (lot 9y).
    #[must_use]
    pub fn hit_part_by(
        &self,
        origin: DVec3,
        direction: DVec3,
        accept: impl Fn(&Part) -> bool,
    ) -> Option<(&Part, f64)> {
        self.parts
            .iter()
            .filter(|part| accept(part))
            .filter_map(|part| {
                let both_faces = part.colour.is_some_and(Colour::is_see_through);
                Some((part, part.mesh.hit(origin, direction, both_faces)?))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The parts of one element.
    pub fn of(&self, element: Id) -> impl Iterator<Item = &Part> {
        self.parts
            .iter()
            .filter(move |part| part.element == Some(element))
    }
}

/// The solids of `level`, whose floor stands at `elevation`: its walls, the floor slab under it if any (its outline
/// less the level's slab openings, of no element: [`level_at`] gives it its storey's), its rooms' floors, its roofs,
/// and its objects', doors' and windows' meshes read from `files` (the bundle's) or, for our assets, from the bundle's
/// copies then `library` (journal/D-011); coloured after `materials` (the project's). Those of the elements the user
/// hid are left out (journal/D-005, R11). Alone, a level knows nothing of the storeys around it: its stairs, which
/// climb to the next storey's floor, the voids the stairs below open in its floor, and its slab cut by the walls
/// below that go through it (R18), are [`level_at`]'s.
#[must_use]
pub fn level(
    level: &Level,
    elevation: Length,
    floor: Option<&FloorSlab>,
    files: &BTreeMap<String, Vec<u8>>,
    materials: &[Material],
    library: &Library,
) -> Solids {
    let at = Placed {
        level,
        elevation,
        floor,
        slab: None,
        rise: None,
        below: None,
        bearing: Vec::new(),
        above: None,
        around: Vec::new(),
    };
    assembled(&at, files, materials, library)
}

/// The solids of the level at `index` among `project`'s levels (0 the site, then the storeys upwards), as [`level`]
/// derives them, with what the levels around it give: its stairs, climbing to the floor they reach
/// ([`Project::stair_rise`]), and the voids the stairs of the level below open in its floor slab and its rooms'
/// floors (journal/D-003, R3); a storey's floor slab's parts carry the storey's identifier, which selects the slab, no
/// element of its level (journal/D-009, R27). `None` past the last level.
#[must_use]
pub fn level_at(
    project: &Project,
    index: usize,
    files: &BTreeMap<String, Vec<u8>>,
    library: &Library,
) -> Option<Solids> {
    let around = roofs_around(project, index);
    let at = match index.checked_sub(1) {
        None => Placed {
            level: &project.site,
            elevation: Length::ZERO,
            floor: None,
            slab: None,
            rise: project.stair_rise(0),
            below: None,
            bearing: Vec::new(),
            above: project
                .storeys
                .first()
                .map(|above| (&above.level, above.elevation.in_metres())),
            around,
        },
        Some(storey) => {
            let below = project.levels().nth(storey);
            let below_elevation = storey
                .checked_sub(1)
                .and_then(|index| project.storeys.get(index))
                .map_or(Length::ZERO, |below| below.elevation);
            let storey = project.storeys.get(storey)?;
            let bearing = match (below, &storey.floor) {
                (Some(below), Some(_)) => {
                    // The walls below rise to their roofs where bound: their lowest top as drawn.
                    let over = crate::roofing::RoofsOver::at(project, index - 1);
                    let lowest = |wall: &crate::model::Wall| {
                        over.profile(wall)
                            .into_iter()
                            .map(|(_, height)| height)
                            .fold(Length::metres(f64::INFINITY), Length::min)
                    };
                    slab::bearing(below, below_elevation, storey.elevation, &lowest)
                }
                _ => Vec::new(),
            };
            Placed {
                level: &storey.level,
                elevation: storey.elevation,
                floor: storey.floor.as_ref(),
                slab: Some(storey.id),
                rise: project.stair_rise(index),
                below,
                bearing,
                above: project.storeys.get(index).map(|above| {
                    (
                        &above.level,
                        (above.elevation - storey.elevation).in_metres(),
                    )
                }),
                around,
            }
        }
    };
    Some(assembled(&at, files, &project.materials, library))
}

/// The triangles of the side `side`'s segment `segment` of the roof `roof` of the level `index` (among
/// [`Project::levels`]), from the eaves up (lot 11g): its top's faces and a vertical segment's outer face, for the front
/// end to draw again, tinted, over them; the very triangles of the roof's solid, joined to the roofs it crosses
/// (journal/D-008, R-new-roofsmeeting), so that the two never flicker in one plane. Empty for a segment with no top (a
/// gable, a hole); a flat roof's one face for every side's first segment. `None` when the level or the roof is not
/// there, the roof is not generated, or it keeps LH3D's faces, which it draws instead.
#[must_use]
pub fn roof_segment(
    project: &Project,
    index: usize,
    roof: Id,
    side: usize,
    segment: usize,
) -> Option<Mesh> {
    let level = project.levels().nth(index)?;
    let at = level.roofs.iter().position(|held| held.id == roof)?;
    let elevation = Length::metres(elevation_of(project, index));
    roof::joined_segment(
        level,
        elevation,
        &roofs_around(project, index),
        at,
        side,
        segment,
    )
}

/// The tops of `project`'s roofs, of every level, as a roof plan reads them (journal/D-014, R-new-roofplan): joined
/// as the 3D view draws them, the roofs their level hides left out.
#[must_use]
pub fn roof_tops(project: &Project) -> Vec<RoofTop> {
    project
        .levels()
        .enumerate()
        .flat_map(|(index, level)| {
            let elevation = elevation_of(project, index);
            let joined = roof::joined_roofs(
                level,
                Length::metres(elevation),
                &roofs_around(project, index),
            );
            roof::tops(level, elevation, &joined)
        })
        .collect()
}

/// The elevation of the level `index` among [`Project::levels`], metres above the ground: the site's is zero.
fn elevation_of(project: &Project, index: usize) -> f64 {
    index
        .checked_sub(1)
        .and_then(|storey| project.storeys.get(storey))
        .map_or(0.0, |storey| storey.elevation.in_metres())
}

/// The roofs of `project`'s levels but the one at `index` (as [`level_at`] counts them), those the user hid left out,
/// each with its level's elevation, metres above the ground (the site's 0).
fn roofs_around(project: &Project, index: usize) -> Vec<(&Roof, f64)> {
    project
        .levels()
        .enumerate()
        .filter(|&(at, _)| at != index)
        .flat_map(|(at, level)| {
            let elevation = elevation_of(project, at);
            let hidden = level.hidden_ids();
            level
                .roofs
                .iter()
                .filter(move |roof| !hidden.contains(&roof.id))
                .map(move |roof| (roof, elevation))
        })
        .collect()
}

/// A level placed among the others: its floor's elevation and slab, the identifier its slab's parts carry (its
/// storey's), how high its stairs climb, the level below, and the footprints of that level's walls that go through
/// its slab ([`slab::bearing`]).
struct Placed<'a> {
    level: &'a Level,
    elevation: Length,
    floor: Option<&'a FloorSlab>,
    slab: Option<Id>,
    rise: Option<Length>,
    below: Option<&'a Level>,
    /// The level above, and how far its floor stands over this one's, metres: its roofs a wall of this level may
    /// rise to (journal/D-005, R-new-bound).
    above: Option<(&'a Level, f64)>,
    bearing: Vec<Vec<DVec2>>,
    /// The roofs of the other levels its own are joined to, each with its level's elevation, metres above the ground
    /// (journal/D-008, R-new-roofsmeeting): those the user hid left out.
    around: Vec<(&'a Roof, f64)>,
}

/// The solids of the level `at` places, as [`level`] and [`level_at`] say.
fn assembled(
    at: &Placed<'_>,
    files: &BTreeMap<String, Vec<u8>>,
    materials: &[Material],
    library: &Library,
) -> Solids {
    let (level, elevation) = (at.level, at.elevation);
    let colours = Colours(materials);
    // A split level's floors, and openings and objects measured from the floor they stand on (journal/D-005).
    let floors = crate::floors::is_split(level).then(|| crate::floors::Floors::of(level));
    let standing = crate::floors::from_the_storey_floor(level, at.floor, floors.as_ref());
    let voids = slab::voids(level, at.below);
    let over = unders(at.level, at.above);
    let mut parts = wall::walls(&standing, elevation, floors.as_ref(), colours, &over);
    if let Some(floor) = at.floor {
        // The walls it rests on go through it, their faces and tops not doubled by its own (journal/D-008).
        let cuts = [voids.as_slice(), at.bearing.as_slice()].concat();
        parts.extend(slab::floor(
            floor,
            &cuts,
            floors.as_ref(),
            elevation,
            at.slab,
            colours,
        ));
    }
    parts.extend(slab::floors(level, &voids, elevation, colours));
    if let Some(floors) = &floors {
        parts.extend(riser::risers(floors, elevation));
    }
    let joined = roof::joined_roofs(level, elevation, &at.around);
    parts.extend(roof::roofs(level, elevation, &joined, colours));
    parts.extend(meshes::meshes(&standing, elevation, files, library));
    parts.extend(panel::panels(level, elevation, colours));
    if let Some(rise) = at.rise {
        parts.extend(stair::stairs(level, elevation, rise, colours));
    }
    parts.extend(roof::slope_windows(
        level, elevation, &joined, library, colours,
    ));
    // What the user hid is drawn in no 3D view (journal/D-005, R11).
    let hidden = level.hidden_ids();
    if !hidden.is_empty() {
        parts.retain(|part| {
            part.element
                .is_none_or(|element| !hidden.contains(&element))
        });
    }
    Solids { parts }
}

/// The colours of a project's materials, by identifier: what a part names and the project does not hold has none.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Colours<'a>(&'a [Material]);

impl Colours<'_> {
    /// The colour of the material `id` names, if any.
    pub(crate) fn of(self, id: Option<crate::id::Id>) -> Option<Colour> {
        let id = id?;
        self.0
            .iter()
            .find(|material| material.id == id)
            .map(|material| material.colour)
    }
}

/// The undersides of the roofs `level`'s walls rise to, of its own or of the level `above` (how far its floor stands
/// over this one's), their heights from this level's floor (journal/D-005, R-new-bound).
fn unders(level: &Level, above: Option<(&Level, f64)>) -> Vec<wall::Under> {
    let wanted: Vec<Id> = level.walls.iter().filter_map(|wall| wall.roof).collect();
    std::iter::once((level, 0.0))
        .chain(above)
        .flat_map(|(level, offset)| level.roofs.iter().map(move |roof| (roof, offset)))
        .filter(|(roof, _)| wanted.contains(&roof.id))
        .filter_map(|(roof, offset)| {
            Some(wall::Under {
                roof: roof.id,
                faces: roof::underside_faces(roof)?
                    .into_iter()
                    .map(|(shape, origin, slope)| (shape, origin + offset, slope))
                    .collect(),
            })
        })
        .collect()
}

/// The solids of every level, in [`Project::levels`]' order: the site, then the storeys upwards, each as
/// [`level_at`] derives it, the meshes read from `files` (the bundle's) and `library`.
#[must_use]
pub fn project(
    project: &Project,
    files: &BTreeMap<String, Vec<u8>>,
    library: &Library,
) -> Vec<Solids> {
    (0..project.levels().count())
        .filter_map(|index| level_at(project, index, files, library))
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::library::Library;
    use std::collections::BTreeMap;

    use glam::{DVec2, DVec3};
    use proptest::prelude::*;

    use super::{Surface, project};
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{
        Filling, FillingKind, FloorSlab, Leaf, Level, Opening, Roof, SlabOpening, Wall,
    };
    use crate::plan::footprints;
    use crate::sample;
    use crate::units::Length;

    /// Closed: no area left over and a volume that does not depend on where the origin is; facing out: a positive
    /// volume.
    fn assert_closed(mesh: &super::Mesh, what: &str) {
        assert!(mesh.is_closed(1e-9), "{what}: open");
        assert!(mesh.normals_agree(), "{what}: normals against the winding");
        assert!(mesh.volume() > 0.0, "{what}: faces in");
    }

    /// An opening's sill and head.
    type Heights = (f64, f64);

    /// Each wall of `level` closed, holding its footprint times its height less what the openings' cuts take of
    /// it, any wall's openings (journal/D-008, R4): its own a centimetre past its faces, a neighbour's between that
    /// neighbour's faces. The walls flat-topped, openings of different heights not overlapping in plan, outlines
    /// rectangles.
    fn assert_walls_hold_their_footprints_less_openings(level: &Level, solids: &super::Solids) {
        for footprint in footprints(&level.walls) {
            let wall = level
                .wall(footprint.wall)
                .expect("a footprint of a wall of the level");
            let mesh = whole(solids, wall.id);
            assert_closed(&mesh, &format!("wall {}", wall.id));
            let outline = footprint.outline().points().to_vec();
            let height = wall.height_start.in_metres();
            // Openings grouped by their heights: within a group their cuts merge.
            let mut groups: Vec<(Heights, Vec<Vec<DVec2>>)> = Vec::new();
            for opening in &level.openings {
                let (Some(e), Some(owner)) = (opening.extent(), level.wall(opening.wall)) else {
                    continue;
                };
                // Wholly past its wall's ends: it cuts nothing.
                if !opening.lies_along(owner) {
                    continue;
                }
                let heights = (e.sill.in_metres(), e.head.in_metres());
                // Its own wall a centimetre past both faces; a neighbour only between the owner's faces.
                let reach = owner.thickness.in_metres() / 2.0
                    + if owner.id == wall.id { 0.01 } else { 0.0 };
                let (along, across) = (owner.direction(), owner.direction().perp() * reach);
                let start = owner.start + along * e.start.in_metres();
                let end = start + along * e.width.in_metres();
                let rectangle = vec![start - across, end - across, end + across, start + across];
                match groups.iter_mut().find(|(h, _)| *h == heights) {
                    Some((_, rectangles)) => rectangles.push(rectangle),
                    None => groups.push((heights, vec![rectangle])),
                }
            }
            let cut: f64 = groups
                .iter()
                .map(|((sill, head), rectangles)| {
                    let mut union = crate::plan::shapes::union(rectangles);
                    let contours: Vec<Vec<DVec2>> = union.drain(..).map(|s| s.outline).collect();
                    let area: f64 = crate::plan::shapes::intersection(
                        std::slice::from_ref(&outline),
                        &contours,
                    )
                    .iter()
                    .map(crate::plan::Shape::area)
                    .sum();
                    area * overlap(*sill, *head, 0.0, height)
                })
                .sum();
            let expected = expected_volume(wall, &footprint.outline()) - cut;
            // The expectation's own booleans move points by nanometres.
            assert!(
                (mesh.volume() - expected).abs() < 1e-7 * expected.max(1.0),
                "wall {}: {} m³, {expected} m³ expected",
                wall.id,
                mesh.volume()
            );
        }
    }

    /// Each wall of `level` closed, holding its footprint times its height.
    fn assert_walls_hold_their_footprints(level: &Level, solids: &super::Solids) {
        let joined = footprints(&level.walls);
        assert_eq!(
            joined.len(),
            level.walls.len(),
            "every wall has a footprint"
        );
        for footprint in joined {
            let wall = level
                .wall(footprint.wall)
                .expect("a footprint of a wall of the level");
            let mesh = whole(solids, wall.id);
            assert_closed(&mesh, &format!("wall {}", wall.id));
            let expected = expected_volume(wall, &footprint.outline());
            assert!(
                (mesh.volume() - expected).abs() < 1e-9 * expected.max(1.0),
                "wall {}: {} m³, {expected} m³ expected",
                wall.id,
                mesh.volume()
            );
        }
    }

    /// A level's floor slab: all its parts as one mesh.
    fn slab_of(solids: &super::Solids) -> super::Mesh {
        let mut mesh = super::Mesh::default();
        for part in solids
            .parts
            .iter()
            .filter(|part| part.surface == Surface::Slab)
        {
            mesh.append(&part.mesh);
        }
        mesh
    }

    /// A wall's whole solid: all its parts as one mesh.
    fn whole(solids: &super::Solids, wall: Id) -> super::Mesh {
        let mut mesh = super::Mesh::default();
        for part in solids.of(wall) {
            mesh.append(&part.mesh);
        }
        mesh
    }

    /// A fresh identifier for each element a test makes.
    fn fresh() -> Id {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Id::from_u128(u128::from(
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ))
    }

    fn wall(start: [f64; 2], end: [f64; 2], thickness: f64, heights: [f64; 2]) -> Wall {
        Wall {
            id: fresh(),
            start: DVec2::from(start),
            end: DVec2::from(end),
            thickness: Length::metres(thickness),
            height_start: Length::metres(heights[0]),
            height_end: Length::metres(heights[1]),
            materials: crate::model::WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        }
    }

    /// A window in `wall`, `width` wide from `position` along it, from `sill` to `head` above the floor.
    fn opening(wall: &Wall, position: f64, width: f64, sill: f64, head: f64) -> Opening {
        Opening {
            id: fresh(),
            wall: wall.id,
            position: Length::metres(position),
            outline: Polygon::rectangle(DVec2::new(0.0, sill), DVec2::new(width, head - sill)),
            filling: Filling {
                kind: FillingKind::Window,
                name: String::new(),
                asset: None,
                leaf: Leaf::default(),
                leaves: 1,
                sliding: false,
                fitted: None,
                mesh_hanging: None,
                leaf_kind: crate::model::LeafKind::Rigid,
            },
        }
    }

    /// The area between `sill` and the lower of `head` and `top(s)`, over `s` from `a` to `b`: exact, the integrand
    /// being linear between the points where the slope crosses the sill or the head.
    fn cut_under_slope(
        (a, b): (f64, f64),
        (sill, head): (f64, f64),
        top: impl Fn(f64) -> f64,
    ) -> f64 {
        if b <= a {
            return 0.0;
        }
        let height = |s: f64| (top(s).min(head) - sill).max(0.0);
        let mut points = vec![a, b];
        for level in [sill, head] {
            let (ta, tb) = (top(a), top(b));
            if (ta - level) * (tb - level) < 0.0 {
                points.push(a + (b - a) * (level - ta) / (tb - ta));
            }
        }
        points.sort_by(f64::total_cmp);
        points
            .windows(2)
            .map(|w| (w[1] - w[0]) * (height(w[0]) + height(w[1])) / 2.0)
            .sum()
    }

    /// The length of `[a0, a1]` inside `[b0, b1]`.
    fn overlap(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
        (a1.min(b1) - a0.max(b0)).max(0.0)
    }

    /// A rectangle of walls, `w` by `h` metres on their axes.
    fn ring(w: f64, h: f64, thickness: f64, heights: [f64; 2]) -> Level {
        let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        Level {
            walls: (0..4)
                .map(|i| wall(corners[i], corners[(i + 1) % 4], thickness, heights))
                .collect(),
            ..Level::default()
        }
    }

    #[test]
    fn a_ray_names_the_surface_it_meets() {
        use crate::model::{MaterialSlot, SheetFace, WallFace};
        let house = sample::house();
        let solids = project(&house, &BTreeMap::new(), &Library::default());
        let (ground, level) = (&solids[1], &house.storeys[0].level);
        let slot = |origin: DVec3, direction: DVec3| {
            ground
                .hit_part(origin, direction)
                .and_then(|(part, _)| part.slot)
        };
        let east = level
            .walls
            .iter()
            .find(|wall| wall.start.x > 8.9 && wall.end.x > 8.9)
            .expect("the east wall")
            .id;
        // The outer walls run counter-clockwise: from inside, their left face.
        assert_eq!(
            slot(DVec3::new(8.0, 2.0, 1.0), DVec3::X),
            Some(MaterialSlot::WallFace {
                wall: east,
                face: WallFace::Left
            })
        );
        assert_eq!(
            slot(DVec3::new(20.0, 2.0, 1.0), -DVec3::X),
            Some(MaterialSlot::WallFace {
                wall: east,
                face: WallFace::Right
            })
        );
        assert_eq!(
            slot(DVec3::new(9.0, 2.0, 5.0), -DVec3::Z),
            Some(MaterialSlot::WallTop { wall: east })
        );
        let room = level
            .rooms
            .iter()
            .find(|room| room.outline.contains(DVec2::new(2.0, 2.0)))
            .expect("a room at (2, 2)");
        assert_eq!(
            slot(DVec3::new(2.0, 2.0, 2.0), -DVec3::Z),
            Some(MaterialSlot::Floor { room: room.id })
        );
        assert_eq!(
            slot(DVec3::new(2.0, 2.0, -5.0), DVec3::Z),
            Some(MaterialSlot::Slab(SheetFace::Under))
        );
    }

    #[test]
    fn a_wall_cut_a_hair_from_its_door_s_side_stays_closed() {
        use crate::edit::{Edit, History, LevelRef};
        // The door a few micrometres off, as LH3D's numbers are; the cut at its side, as a tap gives it.
        for shift in [-8e-6, -4e-6, -2e-6, 4e-6] {
            let mut house = sample::house();
            let door = &mut house.storeys[0].level.openings[0];
            door.position = door.position + Length::metres(shift);
            let south = house.storeys[0].level.walls[0].id;
            let edit = Edit::SplitWall {
                level: LevelRef::Storey(house.storeys[0].id),
                wall: south,
                at: Length::metres(1.93),
                new: Id::from_u128(0xc0_0001),
            };
            History::default().apply(&mut house, &edit).unwrap();
            let solids = project(&house, &BTreeMap::new(), &Library::default());
            for wall in [south, Id::from_u128(0xc0_0001)] {
                assert_closed(&whole(&solids[1], wall), &format!("{wall} shifted {shift}"));
            }
        }
    }

    #[test]
    fn a_hidden_element_has_no_solid() {
        let mut house = sample::house();
        let level = &house.storeys[0].level;
        let (south, east, living) = (level.walls[0].id, level.walls[1].id, level.rooms[0].id);
        house.storeys[0].level.hidden.extend([south, living]);
        let solids = project(&house, &BTreeMap::new(), &Library::default());
        assert_eq!(solids[1].of(south).count(), 0, "a wall");
        assert_eq!(solids[1].of(living).count(), 0, "a room's floor");
        assert!(solids[1].of(east).count() > 0, "the others drawn");
    }

    #[test]
    fn surfaces_have_their_texture_coordinates_in_metres() {
        // A 4 m wall, 2.5 m high, 0.2 m thick: its faces span 4 m along it (give or take the joins) and 2.5 m up.
        let level = ring(4.0, 3.0, 0.2, [2.5, 2.5]);
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        for part in &solids.parts {
            assert_eq!(
                part.mesh.uvs.len(),
                part.mesh.positions.len(),
                "{:?}",
                part.surface
            );
        }
        let face = solids
            .of(level.walls[0].id)
            .find(|part| matches!(part.surface, super::Surface::WallFace(_)))
            .expect("a face");
        let (low, high) = face
            .mesh
            .uvs
            .iter()
            .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(l, h), &p| {
                (l.min(p), h.max(p))
            });
        let span = high - low;
        assert!((span.y - 2.5).abs() < 1e-9, "{span}");
        assert!((span.x - 4.0).abs() < 0.2 + 1e-9, "{span}");
        // Each coordinate a distance on the face: two vertices as far apart in space as in texture.
        let mesh = &face.mesh;
        for i in 1..mesh.positions.len() {
            let apart = mesh.positions[i].distance(mesh.positions[0]);
            assert!((mesh.uvs[i].distance(mesh.uvs[0]) - apart).abs() < 1e-9);
        }
        // `v` runs down the picture, as textures are sampled: higher on the wall, smaller.
        let top = mesh
            .positions
            .iter()
            .zip(&mesh.uvs)
            .max_by(|a, b| a.0.z.total_cmp(&b.0.z))
            .unwrap();
        let bottom = mesh
            .positions
            .iter()
            .zip(&mesh.uvs)
            .min_by(|a, b| a.0.z.total_cmp(&b.0.z))
            .unwrap();
        assert!(top.1.y < bottom.1.y, "{top:?} {bottom:?}");
        // A sloping roof face: distances kept too, its `u` level along the eaves.
        let (sin, cos) = 30_f64.to_radians().sin_cos();
        let slope = roof(vec![vec![
            DVec3::new(0.0, 0.0, 2.0),
            DVec3::new(4.0, 0.0, 2.0),
            DVec3::new(4.0, 2.0 * cos, 2.0 + 2.0 * sin),
            DVec3::new(0.0, 2.0 * cos, 2.0 + 2.0 * sin),
        ]]);
        let level = Level {
            roofs: vec![slope.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = &solids.of(slope.id).next().expect("the roof").mesh;
        for i in 1..mesh.positions.len() {
            let apart = mesh.positions[i].distance(mesh.positions[0]);
            assert!((mesh.uvs[i].distance(mesh.uvs[0]) - apart).abs() < 1e-9);
            if (mesh.positions[i].z - mesh.positions[0].z).abs() < 1e-12 {
                assert!(
                    (mesh.uvs[i].y - mesh.uvs[0].y).abs() < 1e-9,
                    "the eaves level in texture"
                );
            }
        }
    }

    #[test]
    fn a_face_s_texture_runs_on_across_its_bands_and_openings() {
        // The sample's walls, cut by doors and windows into bands and pieces, arches' spandrels included: every
        // face of a wall laid out as one, a point of it in the same place in its texture whichever piece holds it.
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        for (level, solids) in house.levels().zip(&all) {
            for wall in &level.walls {
                for side in [crate::model::WallFace::Left, crate::model::WallFace::Right] {
                    let mut seen: Vec<(DVec3, DVec2)> = Vec::new();
                    for part in solids
                        .of(wall.id)
                        .filter(|part| part.surface == Surface::WallFace(side))
                    {
                        for (&p, &uv) in part.mesh.positions.iter().zip(&part.mesh.uvs) {
                            for &(q, uq) in &seen {
                                assert!(
                                    (uv.distance(uq) - p.distance(q)).abs() < 1e-9,
                                    "wall {}: {p} at {uv}, {q} at {uq}",
                                    wall.id.short()
                                );
                            }
                            seen.push((p, uv));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_panel_is_a_closed_slab_of_its_outline() {
        // A 1.5 × 0.8 m panel, 4.5 cm thick, its face on a 30° slope facing up it, 2 m over the floor of a storey
        // standing at 3 m.
        let (sin, cos) = 30_f64.to_radians().sin_cos();
        let on_slope = |x: f64, d: f64| DVec3::new(x, d * cos, 2.0 + d * sin);
        let panel = crate::model::Panel {
            id: fresh(),
            name: String::new(),
            face: vec![
                on_slope(0.0, 0.0),
                on_slope(1.5, 0.0),
                on_slope(1.5, 0.8),
                on_slope(0.0, 0.8),
            ],
            thickness: Length::metres(0.045),
            materials: crate::model::PanelMaterials {
                face: Some(Id::from_u128(1001)),
                rest: Some(Id::from_u128(1002)),
            },
        };
        let level = Level {
            panels: vec![panel.clone()],
            ..Level::default()
        };
        let materials = [
            material(1, [0.1, 0.2, 0.6, 1.0]),
            material(2, [0.7, 0.7, 0.7, 1.0]),
        ];
        let solids = super::level(
            &level,
            Length::metres(3.0),
            None,
            &BTreeMap::new(),
            &materials,
            &Library::default(),
        );
        let mut whole = super::Mesh::default();
        for part in solids.of(panel.id) {
            assert_eq!(part.surface, Surface::Panel);
            whole.append(&part.mesh);
        }
        assert_closed(&whole, "panel");
        assert!(
            (whole.volume() - 1.5 * 0.8 * 0.045).abs() < 1e-9,
            "{}",
            whole.volume()
        );
        assert_eq!(
            whole.uvs.len(),
            whole.positions.len(),
            "textured as derived faces are"
        );
        // A face with a point on one of its edges stays closed: the edge is one, not two meeting a corner.
        let mut straight = panel.clone();
        straight.face = vec![
            DVec3::new(0.0, 0.0, 1.0),
            DVec3::new(0.5, 0.0, 1.0),
            DVec3::new(1.0, 0.0, 1.0),
            DVec3::new(1.0, 1.0, 1.0),
            DVec3::new(0.0, 1.0, 1.0),
        ];
        let flat = Level {
            panels: vec![straight],
            ..Level::default()
        };
        let straight_solids = super::level(
            &flat,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mut straight_whole = super::Mesh::default();
        for part in straight_solids.of(panel.id) {
            straight_whole.append(&part.mesh);
        }
        assert_closed(&straight_whole, "panel with a point on an edge");
        // Its face in the face's material, facing out of the slope, at the storey's height.
        let normal = DVec3::new(0.0, -sin, cos);
        let face = solids
            .of(panel.id)
            .find(|part| part.material == panel.materials.face)
            .expect("its face");
        assert!((area(&face.mesh) - 1.5 * 0.8).abs() < 1e-9);
        assert!(face.mesh.normals.iter().all(|n| n.distance(normal) < 1e-9));
        assert!(
            face.mesh
                .positions
                .iter()
                .all(|p| (p.z - 3.0 - 2.0).abs() < 1.0)
        );
        let rest = solids
            .of(panel.id)
            .find(|part| part.material == panel.materials.rest)
            .expect("its back and edges");
        assert!(rest.colour.is_some());
    }

    #[test]
    fn a_ray_finds_the_nearest_element() {
        // A 6 × 4 m ring of walls 0.2 m thick, 2.5 m high: a ray from the west, through both long walls'
        // middle, meets the west wall first.
        let level = ring(6.0, 4.0, 0.2, [2.5, 2.5]);
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let west = level.walls[3].id;
        let (hit, distance) = solids
            .hit(DVec3::new(-5.0, 2.0, 1.0), DVec3::X)
            .expect("the ray meets the ring");
        assert_eq!(hit, Some(west));
        assert!((distance - 4.9).abs() < 1e-9, "{distance}");
        // From inside the west wall, as a walk through it stands: the wall's faces are seen from their back, which
        // the view culls; the east wall is what shows, and what a tap selects.
        let (hit, _) = solids
            .hit(DVec3::new(0.0, 2.0, 1.0), DVec3::X)
            .expect("the ray meets the east wall");
        assert_eq!(hit, Some(level.walls[1].id));
        // From inside, looking east, the east wall.
        let (hit, _) = solids
            .hit(DVec3::new(3.0, 2.0, 1.0), DVec3::X)
            .expect("the ray meets the east wall");
        assert_eq!(hit, Some(level.walls[1].id));
        // Over the walls, nothing; backwards, nothing.
        assert_eq!(solids.hit(DVec3::new(-5.0, 2.0, 3.0), DVec3::X), None);
        assert_eq!(solids.hit(DVec3::new(-5.0, 2.0, 1.0), -DVec3::X), None);
        // A part of no element (a floor slab built without its storey) stops the ray, and is no element.
        let mut covered = solids.clone();
        covered.parts.insert(
            0,
            super::Part {
                element: None,
                surface: super::Surface::Slab,
                colour: None,
                material: None,
                slot: None,
                picture: None,
                mesh: whole(&solids, west),
            },
        );
        covered.parts[0]
            .mesh
            .positions
            .iter_mut()
            .for_each(|p| p.x -= 1.0);
        let (hit, _) = covered
            .hit(DVec3::new(-5.0, 2.0, 1.0), DVec3::X)
            .expect("the ray meets the slab");
        assert_eq!(hit, None);
    }

    #[test]
    fn every_wall_is_a_closed_mesh() {
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        let mut walls = 0;
        for (level, solids) in house.levels().zip(&all) {
            assert_walls_hold_their_footprints_less_openings(level, solids);
            walls += level.walls.len();
        }
        assert!(walls > 8, "the sample has walls on two storeys");
    }

    #[test]
    fn a_wall_has_its_two_faces() {
        let level = ring(5.0, 4.0, 0.2, [2.5, 2.5]);
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        for wall in &level.walls {
            let surfaces: Vec<_> = solids.of(wall.id).map(|part| part.surface).collect();
            assert!(surfaces.contains(&Surface::WallFace(crate::model::WallFace::Left)));
            assert!(surfaces.contains(&Surface::WallFace(crate::model::WallFace::Right)));
            assert!(surfaces.contains(&Surface::WallEdge));
            // The right face looks to the right of the axis, from its start to its end.
            let d = wall.direction();
            let right = DVec3::new(d.y, -d.x, 0.0);
            let face = solids
                .of(wall.id)
                .find(|part| part.surface == Surface::WallFace(crate::model::WallFace::Right))
                .expect("a right face");
            assert!(face.mesh.normals.iter().all(|n| n.dot(right) > 0.99));
        }
    }

    #[test]
    fn a_slab_per_storey_with_its_voids() {
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        for (storey, solids) in house.storeys.iter().zip(&all[1..]) {
            let floor = storey
                .floor
                .as_ref()
                .expect("the sample's storeys have floors");
            // Its top, edge and underside, one solid together.
            let slab = &slab_of(solids);
            assert!(!slab.is_empty(), "a slab for {}", storey.name);
            assert_closed(slab, "slab");
            let voids: f64 = storey
                .level
                .slab_openings
                .iter()
                .map(|o| o.outline.area())
                .sum();
            let expected = (floor.outline.area() - voids) * floor.thickness.in_metres();
            assert!(
                (slab.volume() - expected).abs() < 1e-9,
                "{}: {} m³, {expected} m³ expected",
                storey.name,
                slab.volume()
            );
        }
        assert!(
            house
                .storeys
                .iter()
                .any(|s| !s.level.slab_openings.is_empty()),
            "the sample has a stair void"
        );
    }

    /// Two storeys as the user drew them (the user's check of 2b, `glitch.h3d`): four walls 2.5 m high around a 5 × 4 m
    /// room, `ground` high, and a storey on them whose slab, 0.2 m thick, the Slab tool laid under their outer faces.
    fn slab_on_walls(ground: f64) -> (crate::model::Project, Vec<Wall>) {
        let mut project = crate::model::Project::new("bearing");
        let corners = [[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]];
        let walls: Vec<Wall> = (0..4)
            .map(|i| wall(corners[i], corners[(i + 1) % 4], 0.2, [ground, ground]))
            .collect();
        project.storeys[0].level.walls.clone_from(&walls);
        project.storeys.push(crate::model::Storey {
            id: fresh(),
            name: "Storey 2".to_owned(),
            elevation: Length::metres(2.5),
            height: Length::metres(2.5),
            floor: Some(FloorSlab {
                outline: Polygon::rectangle(DVec2::new(-0.1, -0.1), DVec2::new(5.2, 4.2)),
                thickness: Length::metres(0.2),
                materials: crate::model::SlabMaterials::default(),
            }),
            level: Level::default(),
        });
        (project, walls)
    }

    #[test]
    fn a_slab_resting_on_walls_leaves_their_faces_and_tops_to_them() {
        // The walls rise to the slab's top: it is cut where they stand, its edge against their inner faces, out of
        // sight, and nothing of it in the plane of their outer faces or their tops, which the depth buffer could not
        // order against them.
        let (project, walls) = slab_on_walls(2.5);
        let all = super::project(&project, &BTreeMap::new(), &Library::default());
        let slab = slab_of(&all[2]);
        assert_closed(&slab, "slab");
        let inside = 4.8 * 3.8;
        // The booleans round to a micrometre or so.
        assert!(
            (slab.volume() - inside * 0.2).abs() < 1e-6,
            "{}",
            slab.volume()
        );
        let down = |x: f64, y: f64| slab.hit(DVec3::new(x, y, 10.0), DVec3::NEG_Z, true);
        assert!(down(2.5, 2.0).is_some(), "the slab inside the walls");
        assert!(down(2.5, 0.0).is_none(), "none over the south wall");
        assert!(
            down(5.05, 2.0).is_none(),
            "none over the east wall's outer half"
        );
        // The walls stay whole, their tops at the slab's top.
        for wall in &walls {
            let (_, high) = whole(&all[1], wall.id).bounds().expect("a wall's solid");
            assert!((high.z - 2.5).abs() < 1e-9, "{high}");
        }
        // Walls stopping under the slab hold it up, and it stays whole; so it does over walls stopping within it,
        // and over a wall sloping down into it at one end: no slot nor hole above their tops.
        for heights in [[2.3, 2.3], [2.4, 2.4], [2.6, 2.4]] {
            let (mut project, _) = slab_on_walls(2.3);
            for wall in &mut project.storeys[0].level.walls {
                wall.height_start = Length::metres(heights[0]);
                wall.height_end = Length::metres(heights[1]);
            }
            let all = super::project(&project, &BTreeMap::new(), &Library::default());
            let whole = slab_of(&all[2]).volume();
            assert!(
                (whole - 5.2 * 4.2 * 0.2).abs() < 1e-6,
                "{heights:?}: {whole}"
            );
        }
    }

    #[test]
    fn a_void_goes_through_its_slab() {
        let floor = FloorSlab {
            outline: Polygon::rectangle(DVec2::ZERO, DVec2::new(6.0, 4.0)),
            thickness: Length::metres(0.2),
            materials: crate::model::SlabMaterials::default(),
        };
        let level = Level {
            slab_openings: vec![SlabOpening {
                id: fresh(),
                outline: Polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(2.0, 1.0)),
            }],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::metres(3.0),
            Some(&floor),
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let slab = &slab_of(&solids);
        assert_closed(slab, "slab");
        assert!((slab.volume() - (24.0 - 2.0) * 0.2).abs() < 1e-9);
        // A vertical ray through the void meets nothing.
        let inside_void = |p: &DVec3| {
            p.x > 1.0 + 1e-9 && p.x < 3.0 - 1e-9 && p.y > 1.0 + 1e-9 && p.y < 2.0 - 1e-9
        };
        assert!(!slab.positions.iter().any(inside_void));
    }

    #[test]
    fn a_storey_s_floor_slab_is_hit_as_its_storey() {
        // No element of its level: its parts carry its storey's identifier, which selects it (lot 9u).
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        for (storey, solids) in house.storeys.iter().zip(&all[1..]) {
            let slab: Vec<_> = solids
                .parts
                .iter()
                .filter(|part| part.surface == Surface::Slab)
                .collect();
            assert_ne!(slab.len(), 0, "a slab under {}", storey.name);
            assert!(slab.iter().all(|part| part.element == Some(storey.id)));
        }
        // From under the ground floor, upwards: its slab's underside, which a tap selects as its storey.
        let (hit, _) = all[1]
            .hit(DVec3::new(4.5, 3.5, -5.0), DVec3::Z)
            .expect("the slab");
        assert_eq!(hit, Some(house.storeys[0].id));
    }

    #[test]
    fn a_roof_is_joined_to_the_roofs_of_the_other_levels_but_those_hidden() {
        use crate::roofing::{RoofSettings, RoofShape, over};
        use crate::units::Angle;
        let settings = |shape, degrees| RoofSettings {
            shape,
            pitch: Angle::degrees(degrees),
            overhang: Length::metres(0.4),
            thickness: Length::metres(0.25),
            turned: false,
            level_ridges: false,
        };
        // A porch on the ground floor, rising north into the eaves of the main roof, a storey up.
        let mut house = crate::model::Project::default();
        for (elevation, roof) in [
            (
                0.0,
                over(
                    fresh(),
                    Polygon::rectangle(DVec2::new(3.0, -3.0), DVec2::new(4.0, 3.0)),
                    Length::metres(2.5),
                    &settings(RoofShape::Shed, 10.0),
                ),
            ),
            (
                2.5,
                over(
                    fresh(),
                    Polygon::rectangle(DVec2::ZERO, DVec2::new(10.0, 8.0)),
                    Length::metres(1.0),
                    &settings(RoofShape::Gable, 35.0),
                ),
            ),
        ] {
            let mut level = Level::default();
            level.roofs.push(roof);
            house.storeys.push(crate::model::Storey {
                id: fresh(),
                name: format!("At {elevation}"),
                elevation: Length::metres(elevation),
                height: Length::metres(2.5),
                floor: None,
                level,
            });
        }
        let porch_reach = |house: &crate::model::Project| {
            let porch = house.storeys[0].level.roofs[0].id;
            project(house, &BTreeMap::new(), &Library::default())[1]
                .of(porch)
                .filter_map(|part| part.mesh.bounds())
                .fold(f64::NEG_INFINITY, |reach, (_, high)| reach.max(high.y))
        };
        // It stops at the main roof's eaves.
        assert!((porch_reach(&house) - -0.4).abs() < 2.0 * super::roof::WIDENING);
        // The main roof hidden, it runs whole under it.
        let main = house.storeys[1].level.roofs[0].id;
        house.storeys[1].level.hidden.insert(main);
        assert!((porch_reach(&house) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn storeys_stand_at_their_elevation() {
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        for (storey, solids) in house.storeys.iter().zip(&all[1..]) {
            let elevation = storey.elevation.in_metres();
            let walls = storey
                .level
                .walls
                .iter()
                .flat_map(|wall| solids.of(wall.id))
                .filter_map(|part| part.mesh.bounds());
            let (walls_low, walls_high) = walls
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), (low, high)| {
                    (l.min(low.z), h.max(high.z))
                });
            assert!(
                (walls_low - elevation).abs() < 1e-9,
                "{}: walls from {walls_low}",
                storey.name
            );
            let (low, _) = solids.bounds().expect("a storey has solids");
            let thickness = storey
                .floor
                .as_ref()
                .map_or(0.0, |f| f.thickness.in_metres());
            assert!(
                (low.z - (elevation - thickness)).abs() < 1e-9,
                "{}: slab under its floor",
                storey.name
            );
            let tallest = storey
                .level
                .walls
                .iter()
                .map(|w| w.height_start.in_metres().max(w.height_end.in_metres()))
                .fold(0.0, f64::max);
            assert!(
                (walls_high - (elevation + tallest)).abs() < 1e-9,
                "{}: walls to their top",
                storey.name
            );
        }
    }

    #[test]
    fn a_wall_of_no_length_has_no_solid() {
        let level = Level {
            walls: vec![wall([1.0, 1.0], [1.0, 1.0], 0.2, [2.5, 2.5])],
            ..Level::default()
        };
        assert_eq!(
            super::level(
                &level,
                Length::ZERO,
                None,
                &BTreeMap::new(),
                &[],
                &Library::default()
            )
            .parts,
            []
        );
        assert_eq!(
            super::level(
                &Level::default(),
                Length::ZERO,
                None,
                &BTreeMap::new(),
                &[],
                &Library::default()
            )
            .parts,
            []
        );
    }

    /// The volume under a sloping top over a footprint: its area times the height at its centroid, the top being a
    /// plane.
    fn expected_volume(wall: &Wall, outline: &Polygon) -> f64 {
        let points = outline.points();
        let n = points.len();
        let (mut area, mut centroid) = (0.0, DVec2::ZERO);
        for i in 0..n {
            let (a, b) = (points[i], points[(i + 1) % n]);
            let cross = a.perp_dot(b);
            area += cross / 2.0;
            centroid += (a + b) * cross / 6.0;
        }
        let centroid = centroid / area;
        let length = wall.start.distance(wall.end);
        let t = (centroid - wall.start).dot(wall.direction()) / length;
        let height = wall.height_start.in_metres()
            + (wall.height_end.in_metres() - wall.height_start.in_metres()) * t;
        area * height
    }

    #[test]
    fn a_door_cuts_down_to_the_floor() {
        let lone = wall([0.0, 0.0], [5.0, 0.0], 0.2, [2.5, 2.5]);
        let door = opening(&lone, 1.0, 0.9, 0.0, 2.1);
        let level = Level {
            walls: vec![lone.clone()],
            openings: vec![door],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, lone.id);
        assert_closed(&mesh, "wall with a door");
        assert!((mesh.volume() - (5.0 * 0.2 * 2.5 - 0.9 * 2.1 * 0.2)).abs() < 1e-9);
        // No floor under the door: the wall's bottom covers its footprint less the threshold.
        let bottom: f64 = mesh
            .corners()
            .filter(|c| c.iter().all(|p| p.z.abs() < 1e-12))
            .map(|[a, b, c]| -(b - a).cross(c - a).z / 2.0)
            .sum();
        assert!(
            (bottom - (5.0 - 0.9) * 0.2).abs() < 1e-9,
            "bottom {bottom} m²"
        );
        // Its jambs face into the opening, along the wall.
        let reveals = solids
            .of(lone.id)
            .find(|p| p.surface == Surface::Reveal)
            .expect("reveals");
        assert!(
            reveals
                .mesh
                .normals
                .iter()
                .any(|n| n.distance(DVec3::X) < 1e-12)
        );
        assert!(
            reveals
                .mesh
                .normals
                .iter()
                .any(|n| n.distance(DVec3::NEG_X) < 1e-12)
        );
    }

    #[test]
    fn an_opening_past_the_wall_end_cuts_the_corner() {
        // A window from before the ring's south-west corner: it cuts the corner, the west wall's end included, as
        // the plan's merged outline is cut.
        let level = {
            let mut level = ring(6.0, 4.0, 0.3, [2.5, 2.5]);
            let south = level.walls[0].clone();
            level.openings.push(opening(&south, -0.5, 1.5, 0.9, 2.1));
            level
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        assert_walls_hold_their_footprints_less_openings(&level, &solids);
        // The west wall loses the corner's share of the cut too.
        let west = whole(&solids, level.walls[3].id);
        let west_footprint = footprints(&level.walls)[3].outline();
        assert!(west.volume() < expected_volume(&level.walls[3], &west_footprint) - 1e-3);
    }

    #[test]
    fn a_sill_a_hair_off_the_floor_is_on_it() {
        // LH3D writes some doors' sills a few hundredths of a micrometre above the floor, and their heads over a
        // wall's top: the wall is cut in two, its bottom and top open, closed all the same.
        let lone = wall([0.0, 0.0], [4.0, 0.0], 0.2, [2.0, 2.0]);
        let level = Level {
            openings: vec![opening(&lone, 1.0, 1.0, 3.3e-8, 2.1)],
            walls: vec![lone.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, lone.id);
        assert_closed(&mesh, "wall cut in two");
        assert!((mesh.volume() - 3.0 * 0.2 * 2.0).abs() < 1e-9);
        assert!(
            mesh.positions
                .iter()
                .all(|p| p.z == 0.0 || p.z >= 2.0 - 1e-12)
        );
    }

    #[test]
    fn an_opening_above_the_top_cuts_it() {
        // A window reaching over a wall's top: the wall's top opens over it.
        let lone = wall([0.0, 0.0], [4.0, 0.0], 0.2, [2.5, 2.5]);
        let level = Level {
            openings: vec![opening(&lone, 1.0, 1.0, 1.0, 3.0)],
            walls: vec![lone.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, lone.id);
        assert_closed(&mesh, "wall open at its top");
        assert!((mesh.volume() - (4.0 * 0.2 * 2.5 - 1.0 * 1.5 * 0.2)).abs() < 1e-9);
    }

    #[test]
    fn the_sample_openings_are_cut() {
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        let mut cut = 0;
        for (level, solids) in house.levels().zip(&all) {
            for opening in &level.openings {
                assert!(
                    solids
                        .of(opening.wall)
                        .any(|part| part.surface == Surface::Reveal),
                    "opening {} has its reveals",
                    opening.id
                );
                cut += 1;
            }
        }
        assert!(cut >= 2, "the sample has doors and windows");
    }

    #[test]
    fn a_piece_of_wall_ringed_by_openings_keeps_its_faces() {
        // Four openings around a panel of wall: the panel stays, closed, with its reveals facing out of it.
        let lone = wall([0.0, 0.0], [6.0, 0.0], 0.2, [2.5, 2.5]);
        let level = Level {
            openings: vec![
                opening(&lone, 1.0, 3.0, 0.5, 0.8),
                opening(&lone, 1.0, 3.0, 1.8, 2.1),
                opening(&lone, 1.0, 0.5, 0.5, 2.1),
                opening(&lone, 3.5, 0.5, 0.5, 2.1),
            ],
            walls: vec![lone.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, lone.id);
        assert_closed(&mesh, "wall with a panel");
        let cut = 3.0 * 1.6 - 2.0 * 1.0;
        assert!(
            (mesh.volume() - (6.0 * 2.5 - cut) * 0.2).abs() < 1e-9,
            "{} m³",
            mesh.volume()
        );
    }

    #[test]
    fn a_cut_thinner_than_a_micrometre_cuts_nothing() {
        // Openings reaching past an end, or over the top, by less than the snap: nothing to cut, nothing left open.
        let lone = wall([0.0, 0.0], [4.0, 0.0], 0.2, [2.5, 2.5]);
        for thin in [
            opening(&lone, 4.0 - 5e-7, 1.0, 0.9, 2.1),
            opening(&lone, 1.0, 1.0, 2.5 - 5e-7, 3.0),
        ] {
            let level = Level {
                openings: vec![thin],
                walls: vec![lone.clone()],
                ..Level::default()
            };
            let mesh = whole(
                &super::level(
                    &level,
                    Length::ZERO,
                    None,
                    &BTreeMap::new(),
                    &[],
                    &Library::default(),
                ),
                lone.id,
            );
            assert_closed(&mesh, "wall with a sliver of a cut");
            assert!((mesh.volume() - 4.0 * 0.2 * 2.5).abs() < 1e-6);
        }
        // At a mitred corner, a cut overrunning the inner corner by less than the snap: closed all the same.
        let mut level = ring(6.0, 4.0, 0.3, [2.5, 2.5]);
        let south = level.walls[0].clone();
        level
            .openings
            .push(opening(&south, -1.0, 1.15 + 5e-7, 0.9, 2.1));
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        assert_walls_hold_their_footprints_less_openings(&level, &solids);
    }

    /// The sum of the triangles' areas.
    fn area(mesh: &super::Mesh) -> f64 {
        mesh.corners()
            .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
            .sum()
    }

    /// A planar polygon's area, by Newell's normal.
    fn polygon_area(points: &[DVec3]) -> f64 {
        let n = points.len();
        (0..n)
            .map(|i| points[i].cross(points[(i + 1) % n]))
            .sum::<DVec3>()
            .length()
            / 2.0
    }

    fn roof(faces: Vec<Vec<DVec3>>) -> Roof {
        Roof {
            id: fresh(),
            name: String::new(),
            outline: Polygon::rectangle(DVec2::ZERO, DVec2::ONE),
            base: Length::ZERO,
            sides: Vec::new(),
            imported_faces: faces
                .into_iter()
                .map(|points| crate::model::RoofFace {
                    points,
                    material: None,
                })
                .collect(),
            windows: Vec::new(),
        }
    }

    #[test]
    fn a_roof_face_is_triangulated_in_its_plane() {
        // An L-shaped face (concave) on a plane rising at 30° towards +y, its points given clockwise from above.
        let (sin, cos) = 30_f64.to_radians().sin_cos();
        let on_slope = |x: f64, d: f64| DVec3::new(x, d * cos, 2.0 + d * sin);
        let face = vec![
            on_slope(0.0, 0.0),
            on_slope(0.0, 3.0),
            on_slope(1.0, 3.0),
            on_slope(1.0, 1.0),
            on_slope(4.0, 1.0),
            on_slope(4.0, 0.0),
        ];
        let level = Level {
            roofs: vec![roof(vec![face])],
            ..Level::default()
        };
        let id = level.roofs[0].id;
        let solids = super::level(
            &level,
            Length::metres(3.0),
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let parts: Vec<_> = solids.of(id).collect();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].surface, Surface::Roof);
        let mesh = &parts[0].mesh;
        // Both sides, each its whole area: 3 + 3 m² on the slope.
        assert!((area(mesh) - 2.0 * 6.0).abs() < 1e-9, "{} m²", area(mesh));
        assert!(mesh.normals_agree());
        let normal = DVec3::new(0.0, -sin, cos);
        for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
            // In the face's plane, raised by the level's elevation.
            assert!((*p - DVec3::new(0.0, 0.0, 5.0)).dot(normal).abs() < 1e-9);
            assert!((n.dot(normal).abs() - 1.0).abs() < 1e-9);
        }
        assert!(mesh.normals.iter().any(|n| n.dot(normal) > 0.0));
        assert!(mesh.normals.iter().any(|n| n.dot(normal) < 0.0));
    }

    #[test]
    fn every_imported_face_is_drawn() {
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        let mut faces = 0;
        for (level, solids) in house.levels().zip(&all) {
            for roof in &level.roofs {
                let expected: f64 = roof
                    .imported_faces
                    .iter()
                    .map(|f| polygon_area(&f.points))
                    .sum();
                let drawn: f64 = solids.of(roof.id).map(|part| area(&part.mesh)).sum();
                assert!(
                    (drawn - 2.0 * expected).abs() < 1e-9,
                    "{drawn} m², 2 × {expected} expected"
                );
                faces += roof.imported_faces.len();
            }
        }
        assert!(faces > 0, "the sample's roof has its faces");
        // A face of no area, or of fewer than three points, draws nothing and breaks nothing.
        let level = Level {
            roofs: vec![roof(vec![
                vec![DVec3::ZERO, DVec3::X],
                vec![DVec3::ZERO, DVec3::X, DVec3::X * 2.0],
            ])],
            ..Level::default()
        };
        assert_eq!(
            super::level(
                &level,
                Length::ZERO,
                None,
                &BTreeMap::new(),
                &[],
                &Library::default()
            )
            .parts,
            []
        );
    }

    #[test]
    fn a_room_has_its_floor() {
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        let mut rooms = 0;
        for (storey, solids) in house.storeys.iter().zip(&all[1..]) {
            for room in &storey.level.rooms {
                let floors: Vec<_> = solids
                    .of(room.id)
                    .filter(|part| part.surface == Surface::Floor)
                    .collect();
                assert_eq!(floors.len(), 1, "room {}", room.name);
                let mesh = &floors[0].mesh;
                assert!((area(mesh) - room.area()).abs() < 1e-9);
                let z = storey.elevation.in_metres();
                // Just over the slab's top, facing up.
                assert!(mesh.positions.iter().all(|p| p.z > z && p.z < z + 0.01));
                assert!(mesh.normals.iter().all(|n| *n == DVec3::Z));
                assert!(mesh.normals_agree());
                rooms += 1;
            }
        }
        assert!(rooms >= 3);
    }

    #[test]
    fn a_room_over_a_void_has_no_floor_there() {
        // An L-shaped room drawn clockwise, as LH3D draws them, over a stair void: its floor is the room less the
        // void, facing up.
        let room = crate::model::Room {
            id: fresh(),
            name: String::new(),
            outline: Polygon::new(vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(0.0, 4.0),
                DVec2::new(2.0, 4.0),
                DVec2::new(2.0, 2.0),
                DVec2::new(5.0, 2.0),
                DVec2::new(5.0, 0.0),
            ]),
            floor: None,
            floor_offset: crate::units::Length::ZERO,
        };
        let level = Level {
            rooms: vec![room.clone()],
            slab_openings: vec![SlabOpening {
                id: fresh(),
                outline: Polygon::rectangle(DVec2::new(3.0, 0.5), DVec2::new(1.0, 1.0)),
            }],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::metres(2.7),
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let floor = &solids.of(room.id).next().expect("a floor").mesh;
        assert!(
            (area(floor) - (14.0 - 1.0)).abs() < 1e-9,
            "{} m²",
            area(floor)
        );
        assert!(floor.normals.iter().all(|n| *n == DVec3::Z));
        assert!(floor.normals_agree());
        let in_void = |p: &DVec3| {
            p.x > 3.0 + 1e-9 && p.x < 4.0 - 1e-9 && p.y > 0.5 + 1e-9 && p.y < 1.5 - 1e-9
        };
        assert!(!floor.positions.iter().any(in_void));
    }

    #[test]
    fn a_roof_face_with_its_first_point_repeated_draws_once() {
        // LH3D repeats closing points; imported faces are raw points.
        let square = vec![
            DVec3::ZERO,
            DVec3::ZERO,
            DVec3::X,
            DVec3::new(1.0, 1.0, 0.0),
            DVec3::Y,
            DVec3::ZERO,
        ];
        let level = Level {
            roofs: vec![roof(vec![square])],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        assert_eq!(solids.parts.len(), 1);
        let mesh = &solids.parts[0].mesh;
        assert!((area(mesh) - 2.0).abs() < 1e-12);
        assert!(mesh.normals_agree());
    }

    /// Whether the segment from `a` to `b` meets a triangle of `mesh` (Möller and Trumbore).
    fn crosses(mesh: &super::Mesh, from: DVec3, to: DVec3) -> bool {
        let direction = to - from;
        mesh.corners().any(|[first, second, third]| {
            let (edge1, edge2) = (second - first, third - first);
            let normal = direction.cross(edge2);
            let det = edge1.dot(normal);
            if det.abs() < 1e-15 {
                return false;
            }
            let offset = from - first;
            let along1 = offset.dot(normal) / det;
            let turn = offset.cross(edge1);
            let along2 = direction.dot(turn) / det;
            let at = edge2.dot(turn) / det;
            (0.0..=1.0).contains(&along1)
                && along2 >= 0.0
                && along1 + along2 <= 1.0
                && (0.0..=1.0).contains(&at)
        })
    }

    #[test]
    fn an_arched_opening_keeps_its_spandrels() {
        // A window with a pointed head: the bands cut its box, the spandrels beside the point stay.
        let lone = wall([0.0, 0.0], [4.0, 0.0], 0.3, [2.8, 2.8]);
        let mut arched = opening(&lone, 1.0, 1.0, 0.5, 2.5);
        arched.outline = Polygon::new(vec![
            DVec2::new(0.0, 0.5),
            DVec2::new(1.0, 0.5),
            DVec2::new(1.0, 2.0),
            DVec2::new(0.5, 2.5),
            DVec2::new(0.0, 2.0),
        ]);
        let level = Level {
            openings: vec![arched],
            walls: vec![lone.clone()],
            ..Level::default()
        };
        let mesh = whole(
            &super::level(
                &level,
                Length::ZERO,
                None,
                &BTreeMap::new(),
                &[],
                &Library::default(),
            ),
            lone.id,
        );
        assert_closed(&mesh, "wall with an arch");
        let cut = 1.0 * 1.5 + 0.5 * 1.0 * 0.5;
        assert!(
            (mesh.volume() - (4.0 * 2.8 - cut) * 0.3).abs() < 1e-9,
            "{} m³",
            mesh.volume()
        );
        // Beside the point the wall is whole; under it, open.
        assert!(crosses(
            &mesh,
            DVec3::new(1.1, -1.0, 2.4),
            DVec3::new(1.1, 1.0, 2.4)
        ));
        assert!(!crosses(
            &mesh,
            DVec3::new(1.5, -1.0, 2.3),
            DVec3::new(1.5, 1.0, 2.3)
        ));
    }

    #[test]
    fn a_wall_standing_against_an_opening_keeps_its_end() {
        // A wall across the room meets the south wall's face where a window is: its end stays whole.
        let mut level = ring(6.0, 4.0, 0.3, [2.5, 2.5]);
        let stem = wall([3.0, 0.15], [3.0, 3.85], 0.1, [2.5, 2.5]);
        let south = level.walls[0].clone();
        level.walls.push(stem.clone());
        level.openings.push(opening(&south, 2.5, 1.0, 0.9, 2.1));
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, stem.id);
        assert_closed(&mesh, "stem");
        let footprint = footprints(&level.walls)
            .into_iter()
            .find(|f| f.wall == stem.id)
            .expect("the stem has a footprint");
        let expected = expected_volume(&stem, &footprint.outline());
        assert!(
            (mesh.volume() - expected).abs() < 1e-9,
            "{} m³, {expected} expected",
            mesh.volume()
        );
    }

    #[test]
    fn a_long_mitre_in_front_of_an_opening_is_cut_too() {
        // A thick wall continuing a thinner one nearly in line: their long mitre gives the thinner wall's
        // footprint much of the thick one's right side. A door near their joint goes through both.
        let thin = wall([-4.0, 0.0], [0.0, 0.0], 0.4, [2.5, 2.5]);
        let turn = DVec2::from_angle(0.02);
        let thick = wall([0.0, 0.0], (turn * 4.0).to_array(), 0.5, [2.5, 2.5]);
        let door = opening(&thick, 0.9, 1.0, 0.0, 2.1);
        let level = Level {
            walls: vec![thin.clone(), thick.clone()],
            openings: vec![door],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        for wall in [&thin, &thick] {
            let mesh = whole(&solids, wall.id);
            assert_closed(&mesh, "wall");
            // Across the door, at mid-height and at its middle: nothing of either wall.
            let middle = (turn * 1.4).extend(1.0);
            let across = turn.perp().extend(0.0);
            assert!(
                !crosses(&mesh, middle - across, middle + across),
                "wall {}",
                wall.id
            );
        }
    }

    #[test]
    fn a_wall_with_an_apex_rises_to_it_and_takes_an_opening_across_it() {
        // A gable's wall 6 m long, 20 cm thick, from 0.5 m at its ends up to 2.5 m at its middle, a window 1 m wide
        // across the apex, from 0.8 m to 1.8 m.
        let mut gable = wall([0.0, 0.0], [6.0, 0.0], 0.2, [0.5, 0.5]);
        gable.apex = Some(crate::model::Apex {
            along: Length::metres(3.0),
            height: Length::metres(2.5),
        });
        let level = Level {
            openings: vec![opening(&gable, 2.5, 1.0, 0.8, 1.8)],
            walls: vec![gable.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, gable.id);
        assert_closed(&mesh, "the gable's wall");
        let (low, high) = mesh.bounds().expect("a solid");
        assert!((high.z - 2.5).abs() < 1e-9, "up to the apex: {high}");
        assert!(low.z.abs() < 1e-9);
        // Its triangle and the strip under it, less the window: (6 × 0.5 + 6 × 2 / 2 - 1) m², 20 cm thick.
        let volume = (6.0 * 0.5 + 6.0 * 2.0 / 2.0 - 1.0) * 0.2;
        assert!(
            (mesh.volume() - volume).abs() < 1e-6,
            "{} m³, {volume} m³ expected",
            mesh.volume()
        );
        // Its top's height along it: straight up to the apex and down from it.
        assert!((gable.top_at(Length::metres(1.5)).in_metres() - 1.5).abs() < 1e-12);
        assert!((gable.top_at(Length::metres(4.5)).in_metres() - 1.5).abs() < 1e-12);
    }

    /// A roof `id` over the rectangle from the origin to `size`, its base `base` above its level's floor, every side
    /// sloped at `pitch`, 40 cm out and 20 cm thick, but those `gables`.
    fn rectangle_roof(id: u128, size: [f64; 2], base: f64, pitch: f64, gables: &[usize]) -> Roof {
        let mut roof = crate::roofing::over(
            Id::from_u128(id),
            Polygon::rectangle(DVec2::ZERO, DVec2::from(size)),
            Length::metres(base),
            &crate::roofing::RoofSettings {
                shape: crate::roofing::RoofShape::Hip,
                pitch: crate::units::Angle::degrees(pitch),
                overhang: Length::metres(0.4),
                thickness: Length::metres(0.2),
                turned: false,
                level_ridges: true,
            },
        );
        for &k in gables {
            roof.sides[k].kind = crate::model::RoofSideKind::Gable;
            roof.sides[k].overhang = Length::metres(0.3);
        }
        roof
    }

    /// The height of `mesh`'s top over the plan point `at`, as a ray down from high above meets it.
    fn top_over(mesh: &super::Mesh, at: DVec2) -> f64 {
        let distance = mesh
            .hit(at.extend(100.0), DVec3::NEG_Z, true)
            .expect("the mesh under the point");
        100.0 - distance
    }

    /// The underside of `roof` along `from` to `to`, at the share `t`, metres above its level's floor.
    fn underside(roof: &Roof, from: DVec2, to: DVec2, t: f64) -> f64 {
        let profile = super::underside_along(roof, from, to).expect("under the roof");
        let k = profile
            .partition_point(|p| p.x < t)
            .clamp(1, profile.len() - 1);
        let (a, b) = (profile[k - 1], profile[k]);
        a.y + (b.y - a.y) * (t - a.x) / (b.x - a.x)
    }

    #[test]
    fn a_wall_bound_to_its_roof_follows_its_underside() {
        // A gable roof over 10 by 6 m at 2.5 m, sloped from its long sides, its east end a gable; the wall along that
        // end, 20 cm thick, stored 2.5 m high, rises to the roof: its top is the underside, up to the ridge's, and
        // follows the roof when its pitch, then its base, changes.
        let mut end = wall([10.0, 0.0], [10.0, 6.0], 0.2, [2.5, 2.5]);
        end.roof = Some(Id::from_u128(0x700));
        for (pitch, base, overhang) in [
            (35.0, 2.5, 0.4),
            (45.0, 2.5, 0.4),
            (20.0, 2.5, 0.4),
            (35.0, 3.0, 0.4),
            (35.0, 2.5, 0.9),
        ] {
            let mut roof = rectangle_roof(0x700, [10.0, 6.0], base, pitch, &[1, 3]);
            for k in [0, 2] {
                roof.sides[k].overhang = Length::metres(overhang);
            }
            let level = Level {
                walls: vec![end.clone()],
                roofs: vec![roof.clone()],
                ..Level::default()
            };
            let solids = super::level(
                &level,
                Length::ZERO,
                None,
                &BTreeMap::new(),
                &[],
                &Library::default(),
            );
            let mesh = whole(&solids, end.id);
            assert_closed(&mesh, "the gable's wall");
            let ridge = underside(&roof, end.start, end.end, 0.5);
            let (_, high) = mesh.bounds().expect("a solid");
            assert!(
                (high.z - ridge).abs() < 1e-6,
                "{pitch}°, base {base}: {} m, the ridge's underside {ridge} m",
                high.z
            );
            assert!(
                ridge > base + 0.5,
                "the ridge above the stored top: {ridge}"
            );
            for t in [0.1, 0.3, 0.7, 0.9] {
                let point = end.start + (end.end - end.start) * t;
                let expected = underside(&roof, end.start, end.end, t);
                // On the axis the top runs under the slope across the wall: within its slope over half its thickness.
                let slack = 0.1 * f64::to_radians(pitch).tan() + 1e-6;
                assert!(
                    (top_over(&mesh, point) - expected).abs() <= slack,
                    "{pitch}° at {t}"
                );
            }
        }
        // Not bound, its stored top.
        end.roof = None;
        let level = Level {
            walls: vec![end.clone()],
            roofs: vec![rectangle_roof(0x700, [10.0, 6.0], 2.5, 35.0, &[1, 3])],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let (_, high) = whole(&solids, end.id).bounds().expect("a solid");
        assert!((high.z - 2.5).abs() < 1e-9);
    }

    #[test]
    fn a_wall_above_a_lean_to_s_underside_running_past_its_gable_is_closed() {
        // A regression test, from lot 11c (the solid of such a wall was right already): a lean-to on a storey's
        // floor, its high side a gable; a wall along that side, stored higher than the underside there, bound to it
        // (Up to the roof) and running past its gable: under the roof, down to the underside; past it, up to its
        // stored top: closed.
        let roof = rectangle_roof(0x706, [3.0, 6.0], 0.0, 15.0, &[0, 2, 3]);
        for (start, end) in [
            ([0.0, 5.5], [0.0, -3.0]),
            ([-0.017, 5.5], [0.0, -3.0]),
            ([0.0, -3.0], [0.0, 5.5]),
        ] {
            let mut side = wall(start, end, 0.2, [4.0, 4.0]);
            side.roof = Some(roof.id);
            let level = Level {
                walls: vec![side.clone()],
                roofs: vec![roof.clone()],
                ..Level::default()
            };
            let solids = super::level(
                &level,
                Length::ZERO,
                None,
                &BTreeMap::new(),
                &[],
                &Library::default(),
            );
            let mesh = whole(&solids, side.id);
            assert_closed(&mesh, "the wall");
            assert!(
                (top_over(&mesh, DVec2::new(0.0, -2.0)) - 4.0).abs() < 1e-9,
                "past the gable"
            );
        }
    }

    #[test]
    fn a_wall_running_out_past_the_eaves_takes_the_underside_where_it_is_under() {
        // Found at 11b's review: the east gable's wall from y = -3 to 6, out past the south eaves at y = -0.4: under
        // the roof, up to its underside; past the eaves, its stored 2.5 m. The fit of an opening reads as the solid is
        // built.
        let roof = rectangle_roof(0x705, [10.0, 6.0], 2.5, 35.0, &[1, 3]);
        let mut end = wall([10.0, -3.0], [10.0, 6.0], 0.2, [2.5, 2.5]);
        end.roof = Some(roof.id);
        let level = Level {
            walls: vec![end.clone()],
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, end.id);
        assert_closed(&mesh, "the wall");
        assert!(
            (top_over(&mesh, DVec2::new(10.0, -2.0)) - 2.5).abs() < 1e-9,
            "past the eaves"
        );
        let under = |y: f64| {
            underside(
                &roof,
                DVec2::new(10.0, -0.4),
                DVec2::new(10.0, 6.0),
                (y + 0.4) / 6.4,
            )
        };
        assert!((top_over(&mesh, DVec2::new(10.0, 2.0)) - under(2.0)).abs() < 1e-6);
        let mut project = sample::house();
        project.storeys.truncate(1);
        project.storeys[0].level = level;
        let over = crate::roofing::RoofsOver::at(&project, 1);
        // From 3.2 to 3.8 m along it (y = 0.2 to 0.8): the underside's, rising from the eaves.
        let lowest = over.lowest(&end, Length::metres(3.2), Length::metres(3.8));
        assert!(
            (lowest.in_metres() - under(0.2)).abs() < 1e-6,
            "{lowest:?}, {} m",
            under(0.2)
        );
        // Wholly past the eaves: the stored top.
        assert_eq!(
            over.lowest(&end, Length::metres(0.5), Length::metres(1.5)),
            Length::metres(2.5)
        );
    }

    #[test]
    fn a_wall_rising_to_a_roof_under_the_slab_above_leaves_it_whole() {
        // Found at 11b's review: a ground-floor wall stored up to the slab above, risen to a hip roof standing on the
        // first floor: its top stops under the slab, which stays whole over it, no slot left.
        let mut project = sample::house();
        project.storeys.truncate(2);
        let height = (project.storeys[1].elevation - project.storeys[0].elevation).in_metres();
        let mut south = wall([0.0, 0.1], [10.0, 0.1], 0.2, [height, height]);
        south.id = Id::from_u128(0x706);
        south.roof = Some(Id::from_u128(0x707));
        project.storeys[0].level = Level {
            walls: vec![south.clone()],
            ..Level::default()
        };
        project.storeys[1].level.roofs = vec![rectangle_roof(0x707, [10.0, 6.0], 0.0, 30.0, &[])];
        let solids = super::project(&project, &BTreeMap::new(), &Library::default());
        let (_, high) = whole(&solids[1], south.id).bounds().expect("a solid");
        let top = project.storeys[1].elevation.in_metres();
        assert!(high.z < top - 0.05, "under the slab: {} m", high.z);
        let slab = solids[2]
            .parts
            .iter()
            .filter(|part| part.element == Some(project.storeys[1].id))
            .filter_map(|part| {
                part.mesh
                    .hit(DVec3::new(5.0, 0.1, top + 10.0), DVec3::NEG_Z, true)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            (slab - 10.0).abs() < 1e-6,
            "the slab whole over the wall: {slab} m down"
        );
    }

    #[test]
    fn a_partition_under_a_hip_roof_turns_at_each_of_its_hips() {
        // A hip roof over 10 by 6 m at 2.5 m, 30°; a partition along its middle from x = 1 to 9 rises to it: up the
        // hip to x = 3, along the ridge to x = 7, down the hip to x = 9.
        let roof = rectangle_roof(0x701, [10.0, 6.0], 2.5, 30.0, &[]);
        let mut partition = wall([1.0, 3.0], [9.0, 3.0], 0.1, [2.5, 2.5]);
        partition.roof = Some(roof.id);
        let level = Level {
            walls: vec![partition.clone()],
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let mesh = whole(&solids, partition.id);
        assert_closed(&mesh, "the partition");
        let tan = 30_f64.to_radians().tan();
        let depth = 0.2 / 30_f64.to_radians().cos();
        let height = |x: f64| 2.5 + tan * x.min(10.0 - x).min(3.0) - depth;
        for x in [1.0, 2.0, 3.0, 5.0, 7.0, 8.0, 9.0] {
            let found = top_over(&mesh, DVec2::new(x, 3.0));
            // Across the partition, the hips' slope over half its thickness.
            assert!(
                (found - height(x)).abs() <= 0.05 * tan + 1e-6,
                "{x}: {found} m, {} m",
                height(x)
            );
        }
    }

    #[test]
    fn a_wall_bound_to_a_roof_on_the_level_above() {
        // A storey of 2.5 m whose walls carry a roof standing on the floor of the storey above, as LH3D's main roof
        // does: the west wall, bound to it, rises from its storey through the floor above to the roof's underside.
        let mut project = sample::house();
        project.storeys.truncate(1);
        let height = project.storeys[0].height.in_metres();
        let mut west = wall([0.0, 0.0], [0.0, 6.0], 0.2, [height, height]);
        west.id = Id::from_u128(0x702);
        west.roof = Some(Id::from_u128(0x703));
        project.storeys[0].level = Level {
            walls: vec![west.clone()],
            ..Level::default()
        };
        let mut above = project.storeys[0].clone();
        above.id = Id::from_u128(0x704);
        above.elevation = project.storeys[0].elevation + project.storeys[0].height;
        above.floor = None;
        above.level = Level {
            roofs: vec![rectangle_roof(0x703, [10.0, 6.0], 0.0, 35.0, &[1, 3])],
            ..Level::default()
        };
        let roof = above.level.roofs[0].clone();
        project.storeys.push(above);
        let solids = super::project(&project, &BTreeMap::new(), &Library::default());
        let mesh = whole(&solids[1], west.id);
        assert_closed(&mesh, "the west wall");
        let (_, high) = mesh.bounds().expect("a solid");
        let ridge = height + underside(&roof, west.start, west.end, 0.5);
        assert!(
            (high.z - project.storeys[0].elevation.in_metres() - ridge).abs() < 1e-6,
            "{} m, {ridge} m",
            high.z
        );
    }

    #[test]
    fn sloping_rings_with_openings_of_every_height_hold_their_volume() {
        // Independent of the booleans: each wall's volume against a sum over a grid of columns, each the wall's
        // height there less the cuts above it.
        let mut level = ring(5.0, 4.0, 0.25, [2.4, 2.4]);
        level.walls[1].height_end = Length::metres(3.2);
        level.walls[2].height_start = Length::metres(3.2);
        let walls = level.walls.clone();
        level.openings = vec![
            opening(&walls[0], -0.4, 1.2, 0.0, 2.1),
            opening(&walls[1], 3.2, 1.2, 0.8, 2.9),
            opening(&walls[3], 1.0, 0.8, 1.0, 2.2),
        ];
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let step = 0.0025;
        for footprint in footprints(&level.walls) {
            let wall = level.wall(footprint.wall).expect("a wall");
            let mesh = whole(&solids, wall.id);
            assert_closed(&mesh, "wall");
            let outline = footprint.outline();
            let (low, high) = outline.bounds().expect("a footprint");
            let length = wall.length().in_metres();
            let top = |p: DVec2| {
                let t = (p - wall.start).dot(wall.direction()) / length;
                wall.height_start.in_metres()
                    + (wall.height_end - wall.height_start).in_metres() * t
            };
            let mut volume = 0.0;
            let mut north = low.y + step / 2.0;
            while north < high.y {
                let mut east = low.x + step / 2.0;
                while east < high.x {
                    let point = DVec2::new(east, north);
                    if inside(outline.points(), point) {
                        volume += column(&level, wall, point, top(point)) * step * step;
                    }
                    east += step;
                }
                north += step;
            }
            assert!(
                (mesh.volume() - volume).abs() < 0.01 * volume,
                "wall {}: {} m³, about {volume} m³ expected",
                wall.id,
                mesh.volume()
            );
        }
    }

    /// The height of `wall`'s material over `point`, its top being `top` there, less the cuts of the level's openings
    /// above it: its own a centimetre past its faces, a neighbour's between that neighbour's faces.
    fn column(level: &Level, wall: &Wall, point: DVec2, top: f64) -> f64 {
        let mut cuts: Vec<(f64, f64)> = level
            .openings
            .iter()
            .filter_map(|opening| {
                let owner = level.wall(opening.wall)?;
                let extent = opening.extent()?;
                let along = (point - owner.start).dot(owner.direction()) - extent.start.in_metres();
                let off = (point - owner.start).perp_dot(owner.direction()).abs();
                let reach = owner.thickness.in_metres() / 2.0
                    + if owner.id == wall.id { 0.01 } else { 0.0 };
                (along >= 0.0 && along <= extent.width.in_metres() && off <= reach)
                    .then(|| (extent.sill.in_metres(), extent.head.in_metres().min(top)))
            })
            .filter(|(sill, head)| head > sill)
            .collect();
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut removed, mut reached) = (0.0, f64::NEG_INFINITY);
        for (sill, head) in cuts {
            let from = sill.max(reached);
            if head > from {
                removed += head - from;
            }
            reached = reached.max(head);
        }
        top - removed
    }

    /// Whether `p` lies inside the polygon (even-odd).
    fn inside(points: &[DVec2], p: DVec2) -> bool {
        let n = points.len();
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (points[i], points[(i + n - 1) % n]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }

    /// A material of one colour, `seed` telling them apart.
    fn material(seed: u128, colour: [f32; 4]) -> crate::model::Material {
        crate::model::Material {
            id: Id::from_u128(1000 + seed),
            name: format!("material {seed}"),
            colour: crate::model::Colour::linear(colour),
            texture: None,
        }
    }

    #[test]
    fn a_wall_s_faces_are_coloured_after_its_materials() {
        let materials = vec![
            material(1, [1.0, 0.0, 0.0, 1.0]),
            material(2, [0.0, 1.0, 0.0, 1.0]),
            material(3, [0.0, 0.0, 1.0, 1.0]),
            material(4, [0.5, 0.5, 0.5, 1.0]),
        ];
        let mut lone = wall([0.0, 0.0], [4.0, 0.0], 0.2, [2.5, 2.5]);
        lone.materials = crate::model::WallMaterials {
            left: Some(materials[0].id),
            right: Some(materials[1].id),
            top: Some(materials[2].id),
            ends: Some(materials[3].id),
        };
        let level = Level {
            openings: vec![opening(&lone, 1.0, 1.0, 0.9, 2.1)],
            walls: vec![lone.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &materials,
            &Library::default(),
        );
        let colour_of = |surface: Surface| {
            solids
                .of(lone.id)
                .find(|part| part.surface == surface)
                .map(|part| part.colour)
                .expect("a part of that surface")
        };
        assert_eq!(
            colour_of(Surface::WallFace(crate::model::WallFace::Left)),
            Some(materials[0].colour)
        );
        assert_eq!(
            colour_of(Surface::WallFace(crate::model::WallFace::Right)),
            Some(materials[1].colour)
        );
        assert_eq!(colour_of(Surface::WallTop), Some(materials[2].colour));
        assert_eq!(colour_of(Surface::WallEdge), Some(materials[3].colour));
        assert_eq!(colour_of(Surface::Reveal), Some(materials[0].colour));
        // A material the project does not hold: the palette.
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        assert!(solids.of(lone.id).all(|part| part.colour.is_none()));
    }

    #[test]
    fn floors_slabs_and_roofs_take_their_materials() {
        let house = sample::house();
        let all = project(&house, &BTreeMap::new(), &Library::default());
        let colour = |id: Option<Id>| id.and_then(|id| house.material(id)).map(|m| m.colour);
        let mut checked = 0;
        for (storey, solids) in house.storeys.iter().zip(&all[1..]) {
            for room in &storey.level.rooms {
                let floor = solids.of(room.id).next().expect("a floor");
                assert_eq!(floor.colour, colour(room.floor));
                assert!(
                    floor.colour.is_some(),
                    "the sample's floors have their material"
                );
                checked += 1;
            }
            for roof in &storey.level.roofs {
                for part in solids.of(roof.id) {
                    assert!(part.colour.is_some());
                    assert!(
                        roof.imported_faces
                            .iter()
                            .any(|f| colour(f.material) == part.colour)
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 3);
        // A slab's top, edge and underside.
        let slab = FloorSlab {
            outline: Polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 3.0)),
            thickness: Length::metres(0.2),
            materials: crate::model::SlabMaterials {
                top: Some(Id::from_u128(1001)),
                edge: Some(Id::from_u128(1002)),
                under: Some(Id::from_u128(1003)),
            },
        };
        let materials = vec![
            material(1, [1.0, 0.0, 0.0, 1.0]),
            material(2, [0.0, 1.0, 0.0, 1.0]),
            material(3, [0.0, 0.0, 1.0, 1.0]),
        ];
        let solids = super::level(
            &Level::default(),
            Length::ZERO,
            Some(&slab),
            &BTreeMap::new(),
            &materials,
            &Library::default(),
        );
        let slab_parts: Vec<_> = solids
            .parts
            .iter()
            .filter(|p| p.surface == Surface::Slab)
            .collect();
        assert_eq!(slab_parts.len(), 3);
        // The top faces up, the edge sideways, the underside down: each in its material.
        let facing: [fn(&DVec3) -> bool; 3] =
            [|n| n.z > 0.99, |n| n.z.abs() < 1e-9, |n| n.z < -0.99];
        for ((part, expected), faces) in slab_parts.iter().zip(&materials).zip(facing) {
            assert_eq!(part.colour, Some(expected.colour));
            assert!(
                part.mesh.normals.iter().all(faces),
                "{:?}",
                part.mesh.normals[0]
            );
        }
        // A roof of two materials: a part each.
        let mut two = roof(vec![
            vec![DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.5)],
            vec![
                DVec3::Z,
                DVec3::new(1.0, 0.0, 1.0),
                DVec3::new(1.0, 1.0, 1.5),
            ],
        ]);
        two.imported_faces[0].material = Some(materials[0].id);
        two.imported_faces[1].material = Some(materials[1].id);
        let roofed = Level {
            roofs: vec![two],
            ..Level::default()
        };
        let roofs = super::level(
            &roofed,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &materials,
            &Library::default(),
        );
        let colours: Vec<_> = roofs.parts.iter().map(|part| part.colour).collect();
        assert_eq!(
            colours,
            [Some(materials[0].colour), Some(materials[1].colour)]
        );
        let mut union = super::Mesh::default();
        for part in &slab_parts {
            union.append(&part.mesh);
        }
        assert!(union.is_closed(1e-9));
    }

    #[test]
    fn a_roof_window_cuts_its_face() {
        // A 4 m square face on a 30° slope, the slope's underside 15 cm below it, a gable square to it, the far
        // slope's face parallel to it 6 m away; a 1 m square window halfway through the roof's thickness, as LH3D
        // places them.
        let (sin, cos) = 30_f64.to_radians().sin_cos();
        let normal = DVec3::new(0.0, -sin, cos);
        let on_slope = |x: f64, d: f64| DVec3::new(x, d * cos, 2.0 + d * sin);
        let square = |offset: DVec3| {
            [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]
                .map(|(x, d)| on_slope(x, d) + offset)
                .to_vec()
        };
        let gable = vec![
            on_slope(0.0, 0.0),
            on_slope(0.0, 4.0),
            DVec3::new(0.0, 4.0 * cos, 2.0),
        ];
        let mut skylit = roof(vec![
            square(DVec3::ZERO),
            square(-normal * 0.15),
            gable,
            square(normal * 6.0),
        ]);
        skylit.windows.push(crate::model::RoofWindow {
            id: fresh(),
            name: String::new(),
            outline: [(1.0, 1.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0)]
                .map(|(x, d)| on_slope(x, d) - normal * 0.075)
                .to_vec(),
            asset: None,
        });
        let level = Level {
            roofs: vec![skylit.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let drawn: f64 = solids.of(skylit.id).map(|part| area(&part.mesh)).sum();
        // The top and the underside less the window, the gable and the far face whole, each drawn twice.
        let gable_area = 4.0 * cos * 4.0 * sin / 2.0;
        let expected = 2.0 * (2.0 * (16.0 - 1.0) + gable_area + 16.0);
        assert!(
            (drawn - expected).abs() < 1e-6,
            "{drawn} m², {expected} m² expected"
        );
        // Through the window's middle, along the slope's normal: nothing of the roof's thickness.
        let middle = on_slope(1.5, 1.5);
        let roof_mesh = solids.of(skylit.id).next().expect("the roof").mesh.clone();
        assert!(!crosses(
            &roof_mesh,
            middle - normal * 0.5,
            middle + normal * 0.5
        ));
        assert!(crosses(
            &roof_mesh,
            on_slope(3.0, 3.0) - normal * 0.5,
            on_slope(3.0, 3.0) + normal * 0.5
        ));
        // The far face, parallel but out of reach, keeps its middle.
        assert!(crosses(
            &roof_mesh,
            middle + normal * 5.5,
            middle + normal * 6.5
        ));
    }

    #[test]
    fn a_roof_window_leaves_a_face_below_it_whole() {
        // A glazed bay pitched 15°, halfway through a roof 0.15 m thick, over the horizontal underside of the
        // roof's eaves 0.33 m below: nearly parallel, but no part of the roof's thickness round the window.
        let (sin, cos) = 15_f64.to_radians().sin_cos();
        let normal = DVec3::new(0.0, -sin, cos);
        let on_slope = |x: f64, d: f64| DVec3::new(x, d * cos, 3.0 + d * sin);
        let eaves = vec![
            DVec3::new(0.0, 0.0, 3.0 - 0.33),
            DVec3::new(4.0, 0.0, 3.0 - 0.33),
            DVec3::new(4.0, 1.0, 3.0 - 0.33),
            DVec3::new(0.0, 1.0, 3.0 - 0.33),
        ];
        let mut bay = roof(vec![eaves]);
        bay.windows.push(crate::model::RoofWindow {
            id: fresh(),
            name: String::new(),
            outline: [(1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0)]
                .map(|(x, d)| on_slope(x, d) - normal * 0.075)
                .to_vec(),
            asset: None,
        });
        let level = Level {
            roofs: vec![bay.clone()],
            ..Level::default()
        };
        let solids = super::level(
            &level,
            Length::ZERO,
            None,
            &BTreeMap::new(),
            &[],
            &Library::default(),
        );
        let drawn: f64 = solids.of(bay.id).map(|part| area(&part.mesh)).sum();
        assert!((drawn - 2.0 * 4.0).abs() < 1e-9, "{drawn} m²");
    }

    proptest! {
        #[test]
        fn an_opening_takes_its_volume_out_of_its_wall(
            length in 2.0..8.0_f64, thickness in 0.05..0.5_f64, height in 2.2..3.0_f64,
            rise in -1.0..1.0_f64, position in -1.0..8.0_f64, width in 0.3..2.0_f64,
            door in proptest::bool::ANY, sill in 0.2..1.2_f64, tall in 0.4..2.5_f64,
        ) {
            // A lone wall, its top sloping or not, an opening anywhere along it: inside, overrunning either end,
            // past its top, or off it.
            let lone = wall([0.0, 0.0], [length, 0.0], thickness, [height, height + rise]);
            let sill = if door { 0.0 } else { sill };
            let head = sill + tall;
            let level = Level {
                openings: vec![opening(&lone, position, width, sill, head)],
                walls: vec![lone.clone()],
                ..Level::default()
            };
            let solids = super::level(&level, Length::ZERO, None, &BTreeMap::new(), &[], &Library::default());
            let mesh = whole(&solids, lone.id);
            assert_closed(&mesh, "wall");
            let top = |s: f64| height + rise * s / length;
            let cut = cut_under_slope((position.max(0.0), (position + width).min(length)), (sill, head), top);
            let expected = (length * (height + rise / 2.0) - cut) * thickness;
            prop_assert!((mesh.volume() - expected).abs() < 1e-9 * expected.max(1.0),
                "{} m³, {expected} m³ expected", mesh.volume());
        }

        #[test]
        fn openings_in_a_ring_keep_its_walls_closed(
            w in 3.0..10.0_f64, h in 3.0..10.0_f64, thickness in 0.1..0.4_f64,
            at in proptest::array::uniform4(-0.2..1.0_f64), width in 0.5..1.5_f64, sill in 0.0..1.0_f64,
            tall in 0.5..3.0_f64,
        ) {
            // Openings anywhere, past the corners, from the floor or not, over the top or not.
            let mut level = ring(w, h, thickness, [2.5, 2.5]);
            let walls = level.walls.clone();
            for (wall, at) in walls.iter().zip(at) {
                let length = wall.length().in_metres();
                level.openings.push(opening(wall, at * length, width, sill, sill + tall));
            }
            let solids = super::level(&level, Length::ZERO, None, &BTreeMap::new(), &[], &Library::default());
            assert_walls_hold_their_footprints_less_openings(&level, &solids);
        }

        #[test]
        fn a_wall_holds_its_footprint_times_its_height(
            w in 1.0..12.0_f64, h in 1.0..12.0_f64, thickness in 0.05..0.5_f64,
            low in 2.0..3.0_f64, rise in -1.0..1.5_f64, elevation in -3.0..9.0_f64,
            angle in -0.6..0.6_f64,
        ) {
            // A ring, its last wall sloping, turned by `angle` to leave the axes.
            let mut level = ring(w, h, thickness, [low, low]);
            level.walls[3].height_end = Length::metres(low + rise);
            let turn = DVec2::from_angle(angle);
            for wall in &mut level.walls {
                wall.start = turn.rotate(wall.start);
                wall.end = turn.rotate(wall.end);
            }
            let solids = super::level(&level, Length::metres(elevation), None, &BTreeMap::new(), &[], &Library::default());
            assert_walls_hold_their_footprints(&level, &solids);
        }

        #[test]
        fn a_wall_across_a_room_joins_in_two_ts(
            w in 2.0..12.0_f64, h in 2.0..12.0_f64, outer in 0.1..0.5_f64, inner in 0.05..0.3_f64,
            at in 0.2..0.8_f64, height in 2.0..3.0_f64,
        ) {
            // A ring and a thinner or thicker wall across it, its ends on the ring's axes: a T at each.
            let mut level = ring(w, h, outer, [height, height]);
            level.walls.push(wall([w * at, 0.0], [w * at, h], inner, [height, height]));
            let solids = super::level(&level, Length::ZERO, None, &BTreeMap::new(), &[], &Library::default());
            assert_walls_hold_their_footprints(&level, &solids);
        }

        #[test]
        fn three_walls_meeting_at_a_point_close_their_node(
            first in -3.2..3.2_f64, gap1 in 0.9..2.4_f64, gap2 in 0.9..2.4_f64,
            lengths in proptest::array::uniform3(1.0..5.0_f64),
            thicknesses in proptest::array::uniform3(0.05..0.4_f64),
            heights in proptest::array::uniform3(2.0..3.5_f64),
        ) {
            // A Y: three walls from one point, no two closer than about 50°, each of its own thickness and height.
            prop_assume!(std::f64::consts::TAU - gap1 - gap2 > 0.9);
            let centre = DVec2::new(3.0, -2.0);
            let angles = [first, first + gap1, first + gap1 + gap2];
            let level = Level {
                walls: (0..3)
                    .map(|i| {
                        let end = centre + DVec2::from_angle(angles[i]) * lengths[i];
                        wall(centre.to_array(), end.to_array(), thicknesses[i], [heights[i]; 2])
                    })
                    .collect(),
                ..Level::default()
            };
            let joined = footprints(&level.walls);
            prop_assert!(joined.iter().all(|f| f.start.centre.is_some()), "a node of three has its centre");
            let solids = super::level(&level, Length::ZERO, None, &BTreeMap::new(), &[], &Library::default());
            assert_walls_hold_their_footprints(&level, &solids);
        }
    }

    #[test]
    fn a_roof_s_segment_is_the_very_triangles_of_its_joined_solid() {
        // The user's check of 11i: a roof's segment, drawn again tinted over it in the edit mode, was read from the
        // roof alone; joined to another, its triangles were not the solid's, and the two flickered in one plane.
        use crate::roofing::{RoofSettings, RoofShape};
        let roof = |id: u128, low: [f64; 2], high: [f64; 2]| {
            crate::roofing::over(
                Id::from_u128(id),
                Polygon::rectangle(DVec2::from(low), DVec2::from(high) - DVec2::from(low)),
                crate::units::Length::metres(2.7),
                &RoofSettings {
                    shape: RoofShape::Gable,
                    pitch: crate::units::Angle::degrees(35.0),
                    overhang: crate::units::Length::metres(0.4),
                    thickness: crate::units::Length::metres(0.25),
                    turned: false,
                    level_ridges: false,
                },
            )
        };
        let mut project = sample::house();
        project.storeys[0].level.roofs = vec![
            roof(0x71, [0.0, 0.0], [10.0, 8.0]),
            roof(0x72, [3.0, 4.0], [7.0, 14.0]),
        ];
        let wing = Id::from_u128(0x72);
        let solids = super::level_at(&project, 1, &BTreeMap::new(), &Library::default())
            .expect("the storey's solids");
        let key = |corners: [DVec3; 3]| corners.map(|p| p.to_array().map(f64::to_bits));
        let drawn: std::collections::BTreeSet<_> = solids
            .of(wing)
            .flat_map(|part| part.mesh.corners().map(key))
            .collect();
        // Each sloped side's first segment: the wing's sides 1 and 3 slope (its gables at its ends).
        for side in 0..4 {
            let segment = super::roof_segment(&project, 1, wing, side, 0).expect("generated");
            for corners in segment.corners() {
                assert!(drawn.contains(&key(corners)), "side {side}: {corners:?}");
            }
        }
        for side in [1, 3] {
            let sloped = super::roof_segment(&project, 1, wing, side, 0).expect("generated");
            assert!(sloped.triangles() > 0);
        }
        // Found at the review: the same across levels, the main roof on the storey above, lowered by its elevation to
        // stand where it stood, the wing joined to it there.
        let mut main = project.storeys[0].level.roofs.remove(0);
        let above = project.storeys[1].elevation;
        main.base = main.base - above;
        project.storeys[1].level.roofs.push(main);
        let solids = super::level_at(&project, 1, &BTreeMap::new(), &Library::default())
            .expect("the storey's solids");
        let drawn: std::collections::BTreeSet<_> = solids
            .of(wing)
            .flat_map(|part| part.mesh.corners().map(key))
            .collect();
        for side in [1, 3] {
            let segment = super::roof_segment(&project, 1, wing, side, 0).expect("generated");
            assert!(segment.triangles() > 0);
            for corners in segment.corners() {
                assert!(drawn.contains(&key(corners)), "side {side}: {corners:?}");
            }
        }
        // Cut by it: the wing's top stops short of its own south end, under the main roof.
        let alone = super::level_at(
            &{
                let mut alone = project.clone();
                alone.storeys[1].level.roofs.clear();
                alone
            },
            1,
            &BTreeMap::new(),
            &Library::default(),
        )
        .expect("the storey's solids");
        assert_ne!(
            alone
                .of(wing)
                .map(|part| part.mesh.triangles())
                .sum::<usize>(),
            solids
                .of(wing)
                .map(|part| part.mesh.triangles())
                .sum::<usize>()
        );
    }
}
