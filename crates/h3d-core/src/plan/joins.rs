//! Wall joins (journal/D-007): where walls meet, the corners of their footprints.
//!
//! Wall ends closer than half the thicker wall, or free ends whose axes cross within a thickness of both, form a
//! **node** (journal/D-007, R1). A wall that runs through a node (the node lies on it, away from its ends) takes part as two rays, one each way, that are not cut: the walls ending there are
//! trimmed at its face (a T). Around a node, the walls are sorted by angle, and the facing sides of each pair of
//! neighbours are intersected: that corner belongs to both. A node of three walls or more also gives each wall the
//! node's centre, so that the footprints tile the node without a gap (Y, X). Sides that do not meet near the node
//! (parallel walls, a very acute angle) are cut square.

use glam::DVec2;

use crate::geometry::Polygon;
use crate::id::Id;
use crate::model::Wall;

/// The slack added to every distance that decides a join, metres: float noise, not a design rule. A wall shorter
/// than this has no footprint.
pub const NODE_TOLERANCE: f64 = 0.001;

/// A corner farther from its node than this many times the thicker wall's thickness is not a mitre.
pub const MITRE_LIMIT: f64 = 2.0;

/// The sine of the angle under which two directions count as parallel (about 2.9°).
const PARALLEL: f64 = 0.05;

/// A wall's footprint: its outline in plan once joined to its neighbours.
#[derive(Debug, Clone, PartialEq)]
pub struct Footprint {
    /// The wall.
    pub wall: Id,
    /// The corners at its start.
    pub start: WallEnd,
    /// The corners at its end.
    pub end: WallEnd,
}

/// The corners of one end of a wall. Left and right are the sides of the wall seen from its start towards its end,
/// at both ends, so that a side's two corners pair up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallEnd {
    /// The corner on the wall's left side.
    pub left: DVec2,
    /// The corner on the wall's right side.
    pub right: DVec2,
    /// The point that closes the node between the two corners, when three walls or more meet there: on the face of
    /// a wall running through the node (a T), the mean of the ends met otherwise.
    pub centre: Option<DVec2>,
}

impl Footprint {
    /// The outline, counter-clockwise: the right side from start to end, the end's cap, the left side back, the
    /// start's cap.
    #[must_use]
    pub fn outline(&self) -> Polygon {
        let mut points = vec![self.start.right, self.end.right];
        points.extend(self.end.centre);
        points.extend([self.end.left, self.start.left]);
        points.extend(self.start.centre);
        Polygon::new(points)
    }
}

/// The footprints of a level's walls, in the walls' order. A wall shorter than [`NODE_TOLERANCE`] has none.
#[must_use]
pub fn footprints(walls: &[Wall]) -> Vec<Footprint> {
    let mut ends: Vec<[Option<WallEnd>; 2]> = vec![[None, None]; walls.len()];
    for node in nodes(walls) {
        for (member, end) in join(&node) {
            if let Some(wall) = member.wall {
                let slot = match member.which {
                    Which::Start => 0,
                    Which::End => 1,
                };
                ends[wall][slot] = Some(end);
            }
        }
    }
    walls
        .iter()
        .zip(ends)
        .filter_map(|(wall, [start, end])| {
            let mut footprint = Footprint {
                wall: wall.id,
                start: start?,
                end: end?,
            };
            untangle(wall, &mut footprint);
            Some(footprint)
        })
        .collect()
}

/// Cuts a side square at both ends when its two corners have crossed: long mitres at both ends of a short wall,
/// on the same face, each reaching past the other. The neighbours keep their corners; the wall stays a simple
/// polygon. LH3D leaves such sides crossed: to compare with its corners, apply this to them first.
pub fn untangle(wall: &Wall, footprint: &mut Footprint) {
    let direction = wall.direction();
    let half = wall.thickness.in_metres() / 2.0;
    let along = |point: DVec2| (point - wall.start).dot(direction);
    let start = &mut footprint.start;
    let end = &mut footprint.end;
    if along(start.left) > along(end.left) {
        start.left = wall.start + direction.perp() * half;
        end.left = wall.end + direction.perp() * half;
    }
    if along(start.right) > along(end.right) {
        start.right = wall.start - direction.perp() * half;
        end.right = wall.end - direction.perp() * half;
    }
}

/// Which end of a wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Which {
    Start,
    End,
}

/// What is joined to the wall `walls[wall]`, by the rules that join footprints: the other walls' ends at the node of
/// its start, at the node of its end, and those whose node lies on it away from its ends (a T). Indices into `walls`.
#[derive(Debug, Default)]
pub(crate) struct Joined {
    pub(crate) at_start: Vec<(usize, Which)>,
    pub(crate) at_end: Vec<(usize, Which)>,
    pub(crate) standing: Vec<(usize, Which)>,
}

/// A place where walls join, by the rules that join footprints: the wall ends meeting there, their centre, and the
/// walls running through it (a T, an X).
#[derive(Debug)]
pub(crate) struct Joint {
    pub(crate) ends: Vec<(usize, Which)>,
    pub(crate) centre: DVec2,
    pub(crate) through: Vec<usize>,
}

/// Every joint of `walls`, a wall end alone included (with what it stands on, if anything).
pub(crate) fn joints(walls: &[Wall]) -> Vec<Joint> {
    groups(walls)
        .into_iter()
        .map(|group| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a joint holds a handful of wall ends"
            )]
            let count = group.len() as f64;
            let centre = group.iter().map(|&(_, _, point)| point).sum::<DVec2>() / count;
            let through = (0..walls.len())
                .filter(|&index| group.iter().all(|&(other, _, _)| other != index))
                .filter(|&index| through(&walls[index], centre).is_some())
                .collect();
            Joint {
                ends: group
                    .iter()
                    .map(|&(index, which, _)| (index, which))
                    .collect(),
                centre,
                through,
            }
        })
        .collect()
}

/// What is joined to the wall `walls[wall]` (journal/D-009: an edit moving its ends carries them).
pub(crate) fn joined(walls: &[Wall], wall: usize) -> Joined {
    let mut joined = Joined::default();
    for group in groups(walls) {
        let others = || {
            group
                .iter()
                .filter(|&&(index, _, _)| index != wall)
                .map(|&(index, which, _)| (index, which))
        };
        match group.iter().find(|&&(index, _, _)| index == wall) {
            Some((_, Which::Start, _)) => joined.at_start.extend(others()),
            Some((_, Which::End, _)) => joined.at_end.extend(others()),
            None => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a node holds a handful of wall ends"
                )]
                let count = group.len() as f64;
                let centre = group.iter().map(|&(_, _, point)| point).sum::<DVec2>() / count;
                if through(&walls[wall], centre).is_some() {
                    joined.standing.extend(others());
                }
            }
        }
    }
    joined
}

/// A wall seen from a node: a wall ending there, or one half of a wall running through it.
#[derive(Debug, Clone, Copy)]
struct Member {
    /// The wall ending at the node (its index), `None` for a ray of a wall running through.
    wall: Option<usize>,
    /// Which of its ends is at the node.
    which: Which,
    /// A point of its axis at the node.
    origin: DVec2,
    /// Its direction, away from the node.
    direction: DVec2,
    /// Half its thickness.
    half: f64,
    /// How far it runs from the node.
    reach: f64,
}

impl Member {
    /// A point of the face on the member's left, looking away from the node.
    fn left_face(&self) -> DVec2 {
        self.origin + self.direction.perp() * self.half
    }

    /// A point of the face on the member's right, looking away from the node.
    fn right_face(&self) -> DVec2 {
        self.origin - self.direction.perp() * self.half
    }
}

/// A node: the wall ends that meet there, and the walls running through it.
#[derive(Debug)]
struct Node {
    centre: DVec2,
    members: Vec<Member>,
}

/// A wall end: the wall's index, which end, where.
type End = (usize, Which, DVec2);

/// Wall ends grouped by node, as LH3D joins them. Two ends meet when they are closer than half the thicker wall, so
/// that an end drawn to the other wall's face, or anywhere within it, still joins. Two free ends also meet when their
/// axes cross within a thickness of both (an L whose walls overshoot each other). The nearest ends meet first, and a
/// node never takes both ends of one wall.
fn groups(walls: &[Wall]) -> Vec<Vec<End>> {
    let ends: Vec<End> = walls
        .iter()
        .enumerate()
        .filter(|(_, wall)| wall.length().in_metres() >= NODE_TOLERANCE)
        .flat_map(|(index, wall)| {
            [
                (index, Which::Start, wall.start),
                (index, Which::End, wall.end),
            ]
        })
        .collect();
    let half = |end: &End| walls[end.0].thickness.in_metres() / 2.0;
    // (distance, one end, the other, whether only free ends may meet that way)
    let mut pairs = Vec::new();
    for (i, a) in ends.iter().enumerate() {
        for (j, b) in ends.iter().enumerate().skip(i + 1) {
            if a.0 == b.0 {
                continue;
            }
            let reach = half(a).max(half(b));
            let distance = a.2.distance(b.2);
            if distance <= reach + NODE_TOLERANCE {
                pairs.push((distance, i, j, false));
            } else if let Some(cross) = crossing(&walls[a.0], &walls[b.0]) {
                let distance = cross.distance(a.2).max(cross.distance(b.2));
                if distance <= 2.0 * reach + NODE_TOLERANCE {
                    pairs.push((distance, i, j, true));
                }
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut group: Vec<usize> = (0..ends.len()).collect();
    for (_, i, j, free_only) in pairs {
        let (keep, merge) = (group[i], group[j]);
        let size = |g: usize| group.iter().filter(|&&other| other == g).count();
        let shares_a_wall = (0..ends.len()).any(|k| {
            group[k] == keep && (0..ends.len()).any(|l| group[l] == merge && ends[k].0 == ends[l].0)
        });
        if keep == merge || shares_a_wall || (free_only && (size(keep) > 1 || size(merge) > 1)) {
            continue;
        }
        for g in &mut group {
            if *g == merge {
                *g = keep;
            }
        }
    }
    let mut groups: Vec<Vec<End>> = Vec::new();
    let mut seen: Vec<usize> = Vec::new();
    for (k, end) in ends.into_iter().enumerate() {
        if let Some(at) = seen.iter().position(|&g| g == group[k]) {
            groups[at].push(end);
        } else {
            seen.push(group[k]);
            groups.push(vec![end]);
        }
    }
    groups
}

/// Where two walls' axes cross, unless they are nearly parallel.
fn crossing(a: &Wall, b: &Wall) -> Option<DVec2> {
    let (da, db) = (a.direction(), b.direction());
    let cross = da.perp_dot(db);
    (cross.abs() > PARALLEL).then(|| a.start + da * ((b.start - a.start).perp_dot(db) / cross))
}

/// Every wall end, grouped into nodes, with the walls that run through each node.
fn nodes(walls: &[Wall]) -> Vec<Node> {
    let mut nodes = Vec::new();
    for here in groups(walls) {
        let (sum, count) = here
            .iter()
            .fold((DVec2::ZERO, 0.0), |(sum, count), &(_, _, point)| {
                (sum + point, count + 1.0)
            });
        let centre = sum / count;
        let mut members: Vec<Member> = here
            .iter()
            .map(|&(index, which, point)| {
                let wall = &walls[index];
                let direction = match which {
                    Which::Start => wall.direction(),
                    Which::End => -wall.direction(),
                };
                Member {
                    wall: Some(index),
                    which,
                    origin: point,
                    direction,
                    half: wall.thickness.in_metres() / 2.0,
                    reach: wall.length().in_metres(),
                }
            })
            .collect();
        for (index, wall) in walls.iter().enumerate() {
            if here.iter().any(|&(other, _, _)| other == index) {
                continue;
            }
            if let Some(origin) = through(wall, centre) {
                let along = origin.distance(wall.start);
                for (direction, reach) in [
                    (wall.direction(), wall.length().in_metres() - along),
                    (-wall.direction(), along),
                ] {
                    members.push(Member {
                        wall: None,
                        which: Which::Start,
                        origin,
                        direction,
                        half: wall.thickness.in_metres() / 2.0,
                        reach,
                    });
                }
            }
        }
        members.sort_by(|a, b| a.direction.to_angle().total_cmp(&b.direction.to_angle()));
        nodes.push(Node { centre, members });
    }
    nodes
}

/// Where `point` falls on `wall`'s axis, when it lies within the wall's thickness and away from its ends: the wall
/// runs through it.
fn through(wall: &Wall, point: DVec2) -> Option<DVec2> {
    let direction = wall.direction();
    let along = (point - wall.start).dot(direction);
    let across = (point - wall.start).dot(direction.perp());
    let inside = along >= NODE_TOLERANCE
        && along <= wall.length().in_metres() - NODE_TOLERANCE
        && across.abs() <= wall.thickness.in_metres() / 2.0 + NODE_TOLERANCE;
    inside.then(|| wall.start + direction * along)
}

/// The corners of each wall ending at a node.
fn join(node: &Node) -> Vec<(Member, WallEnd)> {
    let members = &node.members;
    let count = members.len();
    // The corner on each member's left and right, looking away from the node.
    let mut left: Vec<DVec2> = members.iter().map(Member::left_face).collect();
    let mut right: Vec<DVec2> = members.iter().map(Member::right_face).collect();
    if count > 1 {
        for i in 0..count {
            let j = (i + 1) % count;
            if let Some(corner) = corner(&members[i], &members[j], node.centre) {
                left[i] = corner;
                right[j] = corner;
            }
        }
    }
    let ending = members.iter().filter(|m| m.wall.is_some()).count();
    let running = members.iter().find(|m| m.wall.is_none());
    members
        .iter()
        .enumerate()
        .filter_map(|(i, member)| {
            member.wall?;
            // The centre that closes the node between the walls ending there: on the face of a wall running
            // through, on the member's side; the node itself otherwise.
            let centre = match running {
                Some(through) if ending >= 2 => {
                    let side = member.direction.dot(through.direction.perp()).signum();
                    Some(through.origin + through.direction.perp() * through.half * side)
                }
                None if ending >= 3 => Some(node.centre),
                _ => None,
            };
            // Looking away from the node, a wall's start looks along it, its end back along it.
            let (wall_left, wall_right) = match member.which {
                Which::Start => (left[i], right[i]),
                Which::End => (right[i], left[i]),
            };
            Some((
                *member,
                WallEnd {
                    left: wall_left,
                    right: wall_right,
                    centre,
                },
            ))
        })
        .collect()
}

/// Where the left face of `a` meets the right face of `b`, its neighbour counter-clockwise; `None` to cut both
/// square. Faces meeting near the node make a mitre. Walls continuing each other (nearly in line) meet where their
/// faces cross as long as that lies along both walls, a long thin mitre; when it does not, they share a corner on
/// the inner of the two faces, so the thicker end narrows to the thinner wall. Both are what LH3D draws. Other faces
/// meeting too far away (a very acute angle) are cut square.
fn corner(a: &Member, b: &Member, centre: DVec2) -> Option<DVec2> {
    let (p, q) = (a.left_face(), b.right_face());
    let continuing = a.direction.dot(b.direction) < -(1.0 - PARALLEL * PARALLEL).sqrt();
    let cross = a.direction.perp_dot(b.direction);
    if cross.abs() > 1e-9 {
        let point = p + a.direction * ((q - p).perp_dot(b.direction) / cross);
        let near = point.distance(centre) <= MITRE_LIMIT * 2.0 * a.half.max(b.half);
        let along = |m: &Member| (point - m.origin).dot(m.direction) <= m.reach;
        if near || (continuing && along(a) && along(b)) {
            return Some(point);
        }
    }
    if !continuing {
        return None;
    }
    let side = a.direction.perp();
    let offset = a.half.min((q - a.origin).dot(side));
    let base = a.origin + a.direction * (centre - a.origin).dot(a.direction);
    Some(base + side * offset)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{Footprint, footprints};
    use crate::id::Id;
    use crate::model::Wall;
    use crate::units::Length;

    fn wall(id: u128, start: [f64; 2], end: [f64; 2], thickness: f64) -> Wall {
        Wall {
            id: Id::from_u128(id),
            start: start.into(),
            end: end.into(),
            thickness: Length::metres(thickness),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: crate::model::WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        }
    }

    fn close(a: DVec2, b: [f64; 2]) -> bool {
        a.distance(b.into()) < 1e-9
    }

    fn total_area(footprints: &[Footprint]) -> f64 {
        footprints.iter().map(|f| f.outline().area()).sum()
    }

    fn assert_simple(footprints: &[Footprint]) {
        for footprint in footprints {
            let outline = footprint.outline();
            assert!(outline.is_simple(), "{footprint:?}");
            assert!(outline.signed_area() > 0.0, "{footprint:?}");
        }
    }

    #[test]
    fn a_free_wall_is_a_rectangle() {
        let [f] = &footprints(&[wall(1, [0.0, 0.0], [4.0, 0.0], 0.2)])[..] else {
            panic!()
        };
        assert!(close(f.start.right, [0.0, -0.1]) && close(f.start.left, [0.0, 0.1]));
        assert!(close(f.end.right, [4.0, -0.1]) && close(f.end.left, [4.0, 0.1]));
        assert!((f.outline().area() - 0.8).abs() < 1e-9);
        assert_simple(&footprints(&[wall(1, [0.0, 0.0], [4.0, 0.0], 0.2)]));
    }

    #[test]
    fn an_l_shares_its_mitre() {
        let walls = [
            wall(1, [0.0, 0.0], [4.0, 0.0], 0.2),
            wall(2, [4.0, 0.0], [4.0, 3.0], 0.2),
        ];
        let f = footprints(&walls);
        // The outer corner and the inner corner, shared by both walls.
        assert!(close(f[0].end.right, [4.1, -0.1]) && close(f[0].end.left, [3.9, 0.1]));
        assert!(close(f[1].start.right, [4.1, -0.1]) && close(f[1].start.left, [3.9, 0.1]));
        assert!(f[0].end.centre.is_none());
        // The footprints tile the L: a bar of 4.1 × 0.2, and 2.9 × 0.2 above it.
        assert!((total_area(&f) - (4.1 * 0.2 + 2.9 * 0.2)).abs() < 1e-9);
        assert_simple(&f);
    }

    #[test]
    fn an_l_of_two_thicknesses_meets_on_both_faces() {
        let walls = [
            wall(1, [0.0, 0.0], [4.0, 0.0], 0.3),
            wall(2, [4.0, 0.0], [4.0, 3.0], 0.1),
        ];
        let f = footprints(&walls);
        assert!(close(f[0].end.right, [4.05, -0.15]) && close(f[0].end.left, [3.95, 0.15]));
        assert!(close(f[1].start.right, [4.05, -0.15]) && close(f[1].start.left, [3.95, 0.15]));
        assert_simple(&f);
    }

    #[test]
    fn a_t_stops_at_the_face() {
        let walls = [
            wall(1, [0.0, 0.0], [6.0, 0.0], 0.2),
            wall(2, [3.0, 0.0], [3.0, 4.0], 0.1),
        ];
        let f = footprints(&walls);
        // The running wall is untouched.
        assert!(close(f[0].start.right, [0.0, -0.1]) && close(f[0].end.left, [6.0, 0.1]));
        // The other is trimmed at its face, with no centre poking into it.
        assert!(close(f[1].start.right, [3.05, 0.1]) && close(f[1].start.left, [2.95, 0.1]));
        assert!(f[1].start.centre.is_none());
        assert!((total_area(&f) - (6.0 * 0.2 + 3.9 * 0.1)).abs() < 1e-9);
        assert_simple(&f);
    }

    #[test]
    fn a_t_drawn_to_the_face_is_found_too() {
        let walls = [
            wall(1, [0.0, 0.0], [6.0, 0.0], 0.2),
            wall(2, [3.0, 4.0], [3.0, 0.1], 0.1),
        ];
        let f = footprints(&walls);
        assert!(close(f[1].end.left, [3.05, 0.1]) && close(f[1].end.right, [2.95, 0.1]));
    }

    #[test]
    fn two_walls_ending_on_a_third_close_the_gap_on_its_face() {
        let walls = [
            wall(1, [0.0, 0.0], [6.0, 0.0], 0.2),
            wall(2, [3.0, 0.0], [3.0, 4.0], 0.1),
            wall(3, [3.0, 0.0], [6.0, 3.0], 0.1),
        ];
        let f = footprints(&walls);
        let centre = f[1].start.centre.unwrap();
        assert!(close(centre, [3.0, 0.1]));
        assert_eq!(f[2].start.centre, Some(centre));
        // The two ending walls share the corner between them.
        assert!(close(
            f[1].start.right,
            [f[2].start.left.x, f[2].start.left.y]
        ));
        assert_simple(&f);
    }

    #[test]
    fn an_x_tiles_around_its_centre() {
        let walls = [
            wall(1, [0.0, 0.0], [2.0, 0.0], 0.2),
            wall(2, [0.0, 0.0], [0.0, 2.0], 0.2),
            wall(3, [0.0, 0.0], [-2.0, 0.0], 0.2),
            wall(4, [0.0, 0.0], [0.0, -2.0], 0.2),
        ];
        let f = footprints(&walls);
        assert!(f.iter().all(|f| f.start.centre == Some(DVec2::ZERO)));
        // Two crossing bars of 4 × 0.2, overlapping on 0.2 × 0.2.
        assert!((total_area(&f) - (2.0 * 4.0 * 0.2 - 0.04)).abs() < 1e-9);
        assert_simple(&f);
    }

    #[test]
    fn a_y_tiles_around_its_centre() {
        let arm = |id, angle: f64| {
            let end = DVec2::from_angle(angle) * 3.0;
            wall(id, [0.0, 0.0], [end.x, end.y], 0.2)
        };
        let walls = [
            arm(1, 0.0),
            arm(2, 2.0 * std::f64::consts::FRAC_PI_3),
            arm(3, 4.0 * std::f64::consts::FRAC_PI_3),
        ];
        let f = footprints(&walls);
        // Neighbours share their corner.
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            assert!(f[a].start.left.distance(f[b].start.right) < 1e-9);
        }
        // Each arm: a rectangle from its corners (0.1 / tan 60° out) to its end, and the triangle back to the centre.
        let s = 0.1 / std::f64::consts::FRAC_PI_3.tan();
        assert!((total_area(&f) - 3.0 * ((3.0 - s) * 0.2 + 0.1 * s)).abs() < 1e-9);
        assert_simple(&f);
    }

    #[test]
    fn walls_in_line_continue_straight() {
        let walls = [
            wall(1, [0.0, 0.0], [2.0, 0.0], 0.2),
            wall(2, [2.0, 0.0], [5.0, 0.0], 0.2),
        ];
        let f = footprints(&walls);
        assert!(close(f[0].end.right, [2.0, -0.1]) && close(f[0].end.left, [2.0, 0.1]));
        assert!(close(f[1].start.right, [2.0, -0.1]) && close(f[1].start.left, [2.0, 0.1]));
    }

    #[test]
    fn an_end_within_the_other_wall_still_joins() {
        // The second wall starts 6 cm off the first one's end, inside its thickness.
        let walls = [
            wall(1, [0.0, 0.0], [4.0, 0.0], 0.2),
            wall(2, [3.96, 0.04], [3.96, 3.0], 0.2),
        ];
        let f = footprints(&walls);
        assert!(close(f[0].end.right, [4.06, -0.1]) && close(f[0].end.left, [3.86, 0.1]));
        assert_eq!(f[0].end.right, f[1].start.right);
        assert_eq!(f[0].end.left, f[1].start.left);
    }

    #[test]
    fn an_l_whose_walls_overshoot_joins_where_the_axes_cross() {
        // The first wall runs 10 cm past the second's axis, which starts 12 cm before the first's.
        let walls = [
            wall(1, [0.0, 0.0], [4.0, 0.0], 0.2),
            wall(2, [3.9, -0.12], [3.9, 3.0], 0.2),
        ];
        let f = footprints(&walls);
        assert!(close(f[0].end.right, [4.0, -0.1]) && close(f[0].end.left, [3.8, 0.1]));
        assert!(close(f[1].start.right, [4.0, -0.1]) && close(f[1].start.left, [3.8, 0.1]));
    }

    #[test]
    fn walls_in_line_but_offset_share_the_inner_faces() {
        let walls = [
            wall(1, [0.0, 0.0], [4.0, 0.0], 0.2),
            wall(2, [4.0, 0.03], [8.0, 0.03], 0.2),
        ];
        let f = footprints(&walls);
        assert!(close(f[0].end.left, [4.0, 0.1]) && close(f[0].end.right, [4.0, -0.07]));
        assert_eq!(f[0].end.left, f[1].start.left);
        assert_eq!(f[0].end.right, f[1].start.right);
    }

    #[test]
    fn a_thick_wall_continued_by_a_thin_one_narrows_to_it() {
        let walls = [
            wall(1, [0.0, 0.0], [4.0, 0.0], 0.4),
            wall(2, [4.0, 0.0], [8.0, 0.0], 0.2),
        ];
        let f = footprints(&walls);
        assert!(close(f[0].end.left, [4.0, 0.1]) && close(f[0].end.right, [4.0, -0.1]));
        assert!(close(f[1].start.left, [4.0, 0.1]) && close(f[1].start.right, [4.0, -0.1]));
        assert!(close(f[0].start.left, [0.0, 0.2]));
    }

    #[test]
    fn a_very_acute_angle_is_cut_square() {
        let tip = DVec2::from_angle(3f64.to_radians()) * 4.0;
        let walls = [
            wall(1, [0.0, 0.0], [4.0, 0.0], 0.2),
            wall(2, [0.0, 0.0], [tip.x, tip.y], 0.2),
        ];
        let f = footprints(&walls);
        for footprint in &f {
            for corner in [footprint.start.left, footprint.start.right] {
                assert!(corner.length() <= 0.2 * 2.0 * 2.0 + 1e-9, "{corner}");
            }
        }
    }

    #[test]
    fn a_wall_of_no_length_has_no_footprint() {
        let f = footprints(&[
            wall(1, [1.0, 1.0], [1.0, 1.0], 0.2),
            wall(2, [0.0, 0.0], [1.0, 0.0], 0.2),
        ]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].wall, Id::from_u128(2));
    }

    #[test]
    fn the_sample_house_has_simple_footprints() {
        let project = crate::sample::house();
        for level in project.levels() {
            let f = footprints(&level.walls);
            assert_eq!(f.len(), level.walls.len());
            assert_simple(&f);
        }
    }

    /// A thick wall continued at both ends by thin walls bent the same way, `bend` radians below it.
    fn bent_at_both_ends(length: f64, bend: f64, thin: f64) -> [Wall; 3] {
        let away = DVec2::from_angle(-bend) * thin;
        [
            wall(
                1,
                (DVec2::ZERO - DVec2::new(away.x, -away.y)).into(),
                [0.0, 0.0],
                0.1,
            ),
            wall(2, [0.0, 0.0], [length, 0.0], 0.3),
            wall(
                3,
                [length, 0.0],
                (DVec2::new(length, 0.0) + away).into(),
                0.1,
            ),
        ]
    }

    #[test]
    fn a_wall_continued_at_both_ends_keeps_a_simple_footprint() {
        // Long mitres at both ends on the same face would cross each other.
        for (length, bend) in [(10.0, 1.0_f64), (4.0, 2.0), (3.0, 2.0)] {
            assert_simple(&footprints(&bent_at_both_ends(
                length,
                bend.to_radians(),
                3.0,
            )));
        }
    }

    /// The outline's points, each rounded to the micrometre, sorted: outlines compared whatever their first point.
    fn points(footprint: &Footprint) -> Vec<(i64, i64)> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "micrometres of a house, far inside i64"
        )]
        let mut points: Vec<(i64, i64)> = footprint
            .outline()
            .points()
            .iter()
            .map(|p| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64))
            .collect();
        points.sort_unstable();
        points
    }

    /// A rectangular room of four walls, `width` by `depth` on their axes, cut in two by an inner wall at `split`
    /// of its width (two T joins).
    fn room(width: f64, depth: f64, thickness: f64, split: f64) -> Vec<Wall> {
        vec![
            wall(1, [0.0, 0.0], [width, 0.0], thickness),
            wall(2, [width, 0.0], [width, depth], thickness),
            wall(3, [width, depth], [0.0, depth], thickness),
            wall(4, [0.0, depth], [0.0, 0.0], thickness),
            wall(
                5,
                [width * split, 0.0],
                [width * split, depth],
                thickness / 2.0,
            ),
        ]
    }

    // Generators at a house's scale: walls 5 to 50 cm thick, at least twice as long as thick; an inner wall inside its
    // room.
    proptest::proptest! {
        #[test]
        fn a_room_s_footprints_are_simple_and_tile_its_walls(
            width in 2.0..12.0_f64, depth in 2.0..12.0_f64, thickness in 0.05..0.4_f64, split in 0.3..0.7_f64,
        ) {
            let walls = room(width, depth, thickness, split);
            let f = footprints(&walls);
            proptest::prop_assert_eq!(f.len(), walls.len());
            assert_simple(&f);
            let ring = (width + thickness) * (depth + thickness) - (width - thickness) * (depth - thickness);
            let inner = (depth - thickness) * thickness / 2.0;
            proptest::prop_assert!((total_area(&f) - ring - inner).abs() < 1e-6 * ring);
        }

        #[test]
        fn footprints_follow_the_walls_moved(
            width in 1.0..12.0_f64, depth in 1.0..12.0_f64, thickness in 0.05..0.5_f64,
            dx in -100.0..100.0_f64, dy in -100.0..100.0_f64,
        ) {
            let walls = room(width, depth, thickness, 0.5);
            let offset = DVec2::new(dx, dy);
            let moved: Vec<Wall> = walls
                .iter()
                .map(|w| Wall { start: w.start + offset, end: w.end + offset, ..w.clone() })
                .collect();
            for (a, b) in footprints(&walls).iter().zip(footprints(&moved)) {
                let shifted = a.outline().translated(offset);
                for (p, q) in shifted.points().iter().zip(b.outline().points()) {
                    proptest::prop_assert!(p.distance(*q) < 1e-6, "{p} {q}");
                }
            }
        }

        #[test]
        fn a_wall_drawn_the_other_way_keeps_its_footprint(
            width in 1.0..12.0_f64, depth in 1.0..12.0_f64, thickness in 0.05..0.5_f64, which in 0..5_usize,
        ) {
            let walls = room(width, depth, thickness, 0.5);
            let mut reversed = walls.clone();
            let w = &mut reversed[which];
            std::mem::swap(&mut w.start, &mut w.end);
            for (a, b) in footprints(&walls).iter().zip(footprints(&reversed)) {
                proptest::prop_assert_eq!(points(a), points(&b));
            }
        }

        #[test]
        fn two_walls_at_any_angle_have_simple_footprints(
            angle in 1.0..359.0_f64, a in 1.0..10.0_f64, b in 1.0..10.0_f64,
            ta in 0.05..0.5_f64, tb in 0.05..0.5_f64,
        ) {
            let turn = DVec2::from_angle(angle.to_radians()) * b;
            let walls = [
                wall(1, [-a, 0.0], [0.0, 0.0], ta),
                wall(2, [0.0, 0.0], turn.into(), tb),
            ];
            assert_simple(&footprints(&walls));
        }

        #[test]
        fn a_wall_nearly_in_line_at_both_ends_stays_simple(
            length in 0.5..12.0_f64, bend in -3.0..3.0_f64, thin in 0.5..6.0_f64,
        ) {
            assert_simple(&footprints(&bent_at_both_ends(length, bend.to_radians(), thin)));
        }
    }
}
