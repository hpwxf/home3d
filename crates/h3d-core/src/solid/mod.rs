//! A level in 3D (journal/D-008): each element's solid as meshes in the project's frame, derived from the model and
//! never stored (journal/D-003). Walls are their joined footprints (journal/D-007) extruded from the floor to their
//! top; a storey's floor slab is its outline less its slab openings, extruded down by its thickness.

mod mesh;
mod slab;
mod wall;

use glam::DVec3;

pub use mesh::Mesh;

use crate::id::Id;
use crate::model::{FloorSlab, Level, Project, WallFace};
use crate::units::Length;

/// What a part of a solid is, for the front end's palette and, later, the model's materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// A wall's face along its axis, on one side.
    WallFace(WallFace),
    /// The rest of a wall's outside: its ends at the joins, its top and its bottom.
    WallEdge,
    /// A floor slab: its top, its bottom and its edges.
    Slab,
}

/// A piece of a level's solids: one surface of one element.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The element it belongs to; `None` for what is not an element of the level (a storey's floor slab).
    pub element: Option<Id>,
    /// What it is.
    pub surface: Surface,
    /// Its triangles.
    pub mesh: Mesh,
}

/// A level's solids, as the 3D view draws them and picking searches them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Solids {
    /// The parts, walls first, then the floor slab.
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

    /// The parts of one element.
    pub fn of(&self, element: Id) -> impl Iterator<Item = &Part> {
        self.parts
            .iter()
            .filter(move |part| part.element == Some(element))
    }
}

/// The solids of `level`, whose floor stands at `elevation`, with the floor slab under it if any: its outline less
/// the level's slab openings.
#[must_use]
pub fn level(level: &Level, elevation: Length, floor: Option<&FloorSlab>) -> Solids {
    let mut parts = wall::walls(level, elevation);
    parts.extend(floor.and_then(|floor| slab::floor(floor, &level.slab_openings, elevation)));
    Solids { parts }
}

/// The solids of every level, in [`Project::levels`]' order: the site, then the storeys upwards.
#[must_use]
pub fn project(project: &Project) -> Vec<Solids> {
    std::iter::once(level(&project.site, Length::ZERO, None))
        .chain(
            project
                .storeys
                .iter()
                .map(|storey| level(&storey.level, storey.elevation, storey.floor.as_ref())),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};
    use proptest::prelude::*;

    use super::{Surface, project};
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::model::{FloorSlab, Level, SlabOpening, Wall};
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
        }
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
    fn every_wall_is_a_closed_mesh() {
        let house = sample::house();
        let all = project(&house);
        let mut walls = 0;
        for (level, solids) in house.levels().zip(&all) {
            assert_walls_hold_their_footprints(level, solids);
            walls += level.walls.len();
        }
        assert!(walls > 8, "the sample has walls on two storeys");
    }

    #[test]
    fn a_wall_has_its_two_faces() {
        let level = ring(5.0, 4.0, 0.2, [2.5, 2.5]);
        let solids = super::level(&level, Length::ZERO, None);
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
        let all = project(&house);
        for (storey, solids) in house.storeys.iter().zip(&all[1..]) {
            let floor = storey
                .floor
                .as_ref()
                .expect("the sample's storeys have floors");
            let slabs: Vec<_> = solids
                .parts
                .iter()
                .filter(|part| part.surface == Surface::Slab)
                .collect();
            assert_eq!(slabs.len(), 1, "one slab for {}", storey.name);
            let slab = &slabs[0].mesh;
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

    #[test]
    fn a_void_goes_through_its_slab() {
        let floor = FloorSlab {
            outline: Polygon::rectangle(DVec2::ZERO, DVec2::new(6.0, 4.0)),
            thickness: Length::metres(0.2),
        };
        let level = Level {
            slab_openings: vec![SlabOpening {
                id: fresh(),
                outline: Polygon::rectangle(DVec2::new(1.0, 1.0), DVec2::new(2.0, 1.0)),
            }],
            ..Level::default()
        };
        let solids = super::level(&level, Length::metres(3.0), Some(&floor));
        let slab = &solids.parts[0].mesh;
        assert_closed(slab, "slab");
        assert!((slab.volume() - (24.0 - 2.0) * 0.2).abs() < 1e-9);
        // A vertical ray through the void meets nothing.
        let inside_void = |p: &DVec3| {
            p.x > 1.0 + 1e-9 && p.x < 3.0 - 1e-9 && p.y > 1.0 + 1e-9 && p.y < 2.0 - 1e-9
        };
        assert!(!slab.positions.iter().any(inside_void));
    }

    #[test]
    fn storeys_stand_at_their_elevation() {
        let house = sample::house();
        let all = project(&house);
        for (storey, solids) in house.storeys.iter().zip(&all[1..]) {
            let elevation = storey.elevation.in_metres();
            let walls_low = storey
                .level
                .walls
                .iter()
                .flat_map(|wall| solids.of(wall.id))
                .filter_map(|part| part.mesh.bounds())
                .map(|(low, _)| low.z)
                .fold(f64::INFINITY, f64::min);
            assert!(
                (walls_low - elevation).abs() < 1e-9,
                "{}: walls from {walls_low}",
                storey.name
            );
            let (low, high) = solids.bounds().expect("a storey has solids");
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
                (high.z - (elevation + tallest)).abs() < 1e-9,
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
        assert_eq!(super::level(&level, Length::ZERO, None).parts, []);
        assert_eq!(
            super::level(&Level::default(), Length::ZERO, None).parts,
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

    proptest! {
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
            let solids = super::level(&level, Length::metres(elevation), None);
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
            let solids = super::level(&level, Length::ZERO, None);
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
            let solids = super::level(&level, Length::ZERO, None);
            assert_walls_hold_their_footprints(&level, &solids);
        }
    }
}
