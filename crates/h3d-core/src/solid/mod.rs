//! A level in 3D (journal/D-008): each element's solid as meshes in the project's frame, derived from the model and
//! never stored (journal/D-003). Walls are their joined footprints (journal/D-007) extruded from the floor to their
//! top; a storey's floor slab is its outline less its slab openings, extruded down by its thickness.

mod mesh;
mod roof;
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
    /// The faces of a wall around its openings, across its thickness: jambs, sills and heads.
    Reveal,
    /// A floor slab: its top, its bottom and its edges.
    Slab,
    /// A room's floor, the surface walked on, over its storey's slab.
    Floor,
    /// A roof's faces, seen from both sides.
    Roof,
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

    /// The parts of one element.
    pub fn of(&self, element: Id) -> impl Iterator<Item = &Part> {
        self.parts
            .iter()
            .filter(move |part| part.element == Some(element))
    }
}

/// The solids of `level`, whose floor stands at `elevation`: its walls, the floor slab under it if any (its outline
/// less the level's slab openings), its rooms' floors and its roofs.
#[must_use]
pub fn level(level: &Level, elevation: Length, floor: Option<&FloorSlab>) -> Solids {
    let mut parts = wall::walls(level, elevation);
    parts.extend(floor.and_then(|floor| slab::floor(floor, &level.slab_openings, elevation)));
    parts.extend(slab::floors(level, elevation));
    parts.extend(roof::roofs(level, elevation));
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

    /// Each wall of `level` closed, holding its footprint times its height less its openings' cuts, the walls being
    /// straight (their faces parallel to their axes) and flat-topped.
    fn assert_walls_hold_their_footprints_less_openings(level: &Level, solids: &super::Solids) {
        for footprint in footprints(&level.walls) {
            let wall = level
                .wall(footprint.wall)
                .expect("a footprint of a wall of the level");
            let mesh = whole(solids, wall.id);
            assert_closed(&mesh, &format!("wall {}", wall.id));
            let along = |p: DVec2| (p - wall.start).dot(wall.direction());
            let low = along(footprint.start.left).max(along(footprint.start.right));
            let high = along(footprint.end.left).min(along(footprint.end.right));
            let height = wall.height_start.in_metres();
            let cut: f64 = level
                .openings
                .iter()
                .filter(|o| o.wall == wall.id)
                .filter_map(|o| {
                    let e = o.extent()?;
                    let start = e.start.in_metres();
                    Some(
                        overlap(start, start + e.width.in_metres(), low, high)
                            * overlap(e.sill.in_metres(), e.head.in_metres(), 0.0, height),
                    )
                })
                .sum();
            let expected =
                expected_volume(wall, &footprint.outline()) - cut * wall.thickness.in_metres();
            assert!(
                (mesh.volume() - expected).abs() < 1e-9 * expected.max(1.0),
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
    fn every_wall_is_a_closed_mesh() {
        let house = sample::house();
        let all = project(&house);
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

    #[test]
    fn a_door_cuts_down_to_the_floor() {
        let lone = wall([0.0, 0.0], [5.0, 0.0], 0.2, [2.5, 2.5]);
        let door = opening(&lone, 1.0, 0.9, 0.0, 2.1);
        let level = Level {
            walls: vec![lone.clone()],
            openings: vec![door],
            ..Level::default()
        };
        let solids = super::level(&level, Length::ZERO, None);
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
        // Its reveals: two jambs and a head, facing into the opening.
        let reveals: Vec<_> = solids
            .of(lone.id)
            .filter(|p| p.surface == Surface::Reveal)
            .collect();
        assert_eq!(reveals.len(), 1);
        assert_eq!(reveals[0].mesh.triangles(), 3 * 2);
    }

    #[test]
    fn an_opening_past_the_wall_end_is_clipped() {
        // A window from before the ring's south-west corner: it stops at the inner corner, where both faces run.
        let level = {
            let mut level = ring(6.0, 4.0, 0.3, [2.5, 2.5]);
            let south = level.walls[0].clone();
            level.openings.push(opening(&south, -0.5, 1.5, 0.9, 2.1));
            level
        };
        let solids = super::level(&level, Length::ZERO, None);
        assert_walls_hold_their_footprints_less_openings(&level, &solids);
        let south = whole(&solids, level.walls[0].id);
        // The cut runs from the inner corner (0.15 along the axis) to 1.0.
        let footprint = footprints(&level.walls)[0].outline();
        let expected = expected_volume(&level.walls[0], &footprint) - 0.85 * 1.2 * 0.3;
        assert!(
            (south.volume() - expected).abs() < 1e-9,
            "{} m³, {expected} expected",
            south.volume()
        );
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
        let solids = super::level(&level, Length::ZERO, None);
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
        let solids = super::level(&level, Length::ZERO, None);
        let mesh = whole(&solids, lone.id);
        assert_closed(&mesh, "wall open at its top");
        assert!((mesh.volume() - (4.0 * 0.2 * 2.5 - 1.0 * 1.5 * 0.2)).abs() < 1e-9);
    }

    #[test]
    fn the_sample_openings_are_cut() {
        let house = sample::house();
        let all = project(&house);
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
        let solids = super::level(&level, Length::ZERO, None);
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
            let mesh = whole(&super::level(&level, Length::ZERO, None), lone.id);
            assert_closed(&mesh, "wall with a sliver of a cut");
            assert!((mesh.volume() - 4.0 * 0.2 * 2.5).abs() < 1e-6);
        }
        // At a mitred corner: no pair of reveals back to back.
        let mut level = ring(6.0, 4.0, 0.3, [2.5, 2.5]);
        let south = level.walls[0].clone();
        level
            .openings
            .push(opening(&south, -1.0, 1.15 + 5e-7, 0.9, 2.1));
        let solids = super::level(&level, Length::ZERO, None);
        assert!(
            !solids
                .of(south.id)
                .any(|part| part.surface == Surface::Reveal)
        );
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
            imported_faces: faces,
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
        let solids = super::level(&level, Length::metres(3.0), None);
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
        let all = project(&house);
        let mut faces = 0;
        for (level, solids) in house.levels().zip(&all) {
            for roof in &level.roofs {
                let expected: f64 = roof.imported_faces.iter().map(|f| polygon_area(f)).sum();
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
        assert_eq!(super::level(&level, Length::ZERO, None).parts, []);
    }

    #[test]
    fn a_room_has_its_floor() {
        let house = sample::house();
        let all = project(&house);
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
        };
        let level = Level {
            rooms: vec![room.clone()],
            slab_openings: vec![SlabOpening {
                id: fresh(),
                outline: Polygon::rectangle(DVec2::new(3.0, 0.5), DVec2::new(1.0, 1.0)),
            }],
            ..Level::default()
        };
        let solids = super::level(&level, Length::metres(2.7), None);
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
        let solids = super::level(&level, Length::ZERO, None);
        assert_eq!(solids.parts.len(), 1);
        let mesh = &solids.parts[0].mesh;
        assert!((area(mesh) - 2.0).abs() < 1e-12);
        assert!(mesh.normals_agree());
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
            let solids = super::level(&level, Length::ZERO, None);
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
            let solids = super::level(&level, Length::ZERO, None);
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
