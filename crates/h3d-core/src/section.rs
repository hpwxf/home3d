//! Sections (journal/D-014): the solids of a project cut by a vertical plane, what it cuts filled (poché) and
//! what lies beyond drawn in the painter's order, as a drawing in the plane's own frame: metres along the plane, `y` the
//! height above the project's zero. Derived at export, never stored (journal/D-003).

use std::collections::{BTreeMap, HashMap};

use glam::{DVec2, DVec3};

use crate::id::Id;
use crate::model::Project;
use crate::plan::shapes::{Shape, union, wound};
use crate::plan::{Anchor, Drawing, Family, Item, Primitive, Size};
use crate::solid::{Mesh, Solids, Surface};
use crate::units::Angle;

/// The grid a cut's points are rounded to, metres, those on one point of it one: the meshes' own rounding, far under
/// a millimetre.
const SAME_POINT: f64 = 1e-6;
/// How close to the plane a corner lies to be on it, metres.
const ON_PLANE: f64 = 1e-9;
/// A hairline, as the plan's: the print style turns it into its family's pen.
const HAIRLINE: Size = Size::Points(1.0);
/// A level mark's value.
const MARK_TEXT: Size = Size::Points(9.0);
/// How far left of the section its level marks stand, and how long their line runs, metres of the model.
const MARK_LENGTH: f64 = 0.6;

/// A vertical cut plane, placed in plan by two points: looking to the left of `from` → `to`, so that `from` lies on the
/// paper's left; what lies within `depth` metres beyond it is seen, everything beyond when `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutPlane {
    /// The plane's first point in plan, on the paper's left.
    pub from: DVec2,
    /// Its second point in plan, on the paper's right.
    pub to: DVec2,
    /// How far beyond the plane what is seen reaches, metres; everything when `None`.
    pub depth: Option<f64>,
}

/// What a cut goes through, for its fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cut {
    /// A wall: filled black.
    Wall,
    /// A slab, a roof, a stair: filled grey. An imported roof's faces, which LH3D gives without closing them, are
    /// drawn as their lines.
    Slab,
    /// A room's floor: a surface over its slab, drawn as its line.
    Surface,
    /// A mesh (a door, a window, an object) or a panel: its outline only.
    Mesh,
}

impl Cut {
    fn of(surface: Surface) -> Self {
        match surface {
            Surface::WallFace(_) | Surface::WallEdge | Surface::WallTop | Surface::Reveal => {
                Cut::Wall
            }
            Surface::Slab | Surface::Roof | Surface::Stair | Surface::Riser => Cut::Slab,
            Surface::Floor => Cut::Surface,
            Surface::Mesh | Surface::Panel => Cut::Mesh,
        }
    }

    /// The family its fill and outline are drawn in.
    fn family(self) -> Family {
        match self {
            Cut::Wall => Family::Cut,
            Cut::Slab => Family::CutSlab,
            // A floor's line on its slab: thin, as what is seen, not a second heavy line.
            Cut::Surface => Family::Beyond,
            Cut::Mesh => Family::Openings,
        }
    }
}

/// What the plane cuts of one element: its outlines in the plane's frame (metres along the plane from its first point,
/// `y` the height above the project's zero), filled where its solid closes, open runs where it does not.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The element cut; `None` for a part of no element.
    pub element: Option<Id>,
    /// What it is.
    pub cut: Cut,
    /// Its closed outlines, merged.
    pub shapes: Vec<Shape>,
    /// The runs that do not close: a solid open there.
    pub open: Vec<Vec<DVec2>>,
}

/// The plane's frame: along it from its first point, and the way it looks.
#[derive(Debug, Clone, Copy)]
struct Frame {
    from: DVec2,
    along: DVec2,
    look: DVec2,
    depth: f64,
}

impl Frame {
    fn new(plane: &CutPlane) -> Option<Self> {
        let along = (plane.to - plane.from).try_normalize()?;
        Some(Frame {
            from: plane.from,
            along,
            look: along.perp(),
            depth: plane.depth.unwrap_or(f64::INFINITY),
        })
    }

    /// How far beyond the plane `p` lies: negative on the viewer's side.
    fn beyond(&self, p: DVec3) -> f64 {
        (p.truncate() - self.from).dot(self.look)
    }

    /// Where `p` lands on the plane: along it, and its height.
    fn on_plane(&self, p: DVec3) -> DVec2 {
        DVec2::new((p.truncate() - self.from).dot(self.along), p.z)
    }
}

/// What `plane` cuts of `solids` (each level's, as `solid::project` derives them), element by element; nothing for a
/// plane whose two points are one.
#[must_use]
pub fn cut(solids: &[Solids], plane: &CutPlane) -> Vec<Piece> {
    let Some(frame) = Frame::new(plane) else {
        return Vec::new();
    };
    // Each element's parts together, as its solid closes only with all of them (a wall's faces, ends, top, reveals).
    let mut groups: BTreeMap<(Option<Id>, Cut, usize), Crossings> = BTreeMap::new();
    for (index, part) in solids.iter().flat_map(|solids| &solids.parts).enumerate() {
        let cut = Cut::of(part.surface);
        // A part of no element stands alone.
        let alone = if part.element.is_some() { 0 } else { index + 1 };
        let crossings = groups.entry((part.element, cut, alone)).or_default();
        crossings.add(&part.mesh, &frame);
    }
    let found: Vec<(Option<Id>, Cut, Vec<Segment>)> = groups
        .into_iter()
        .map(|((element, cut, _), crossings)| (element, cut, crossings.segments()))
        .filter(|(_, _, segments)| !segments.is_empty())
        .collect();
    joined(&found)
        .into_iter()
        .map(|(element, cut, segments)| {
            let (loops, mut open) = chained(&cancelled(&segments));
            if loops.is_empty() {
                // Faces that close nothing (an imported roof's, seen from both sides, each face twice): their lines,
                // each once.
                open = chained(&once(&segments)).1;
            }
            Piece {
                element,
                cut,
                shapes: if loops.is_empty() {
                    Vec::new()
                } else {
                    wound(&loops)
                },
                open,
            }
        })
        .collect()
}

/// The elements' crossings `found`, those of one solid kind (a wall, a slab) left open where they meet joined, as one
/// solid's: a roof and the
/// linings of the windows on its slopes, each a part of its window's, which close its holes (lot 11c). A group joined
/// takes the element of its member with the most segments.
fn joined(found: &[(Option<Id>, Cut, Vec<Segment>)]) -> Vec<(Option<Id>, Cut, Vec<Segment>)> {
    let ends: Vec<std::collections::HashSet<Key>> = found
        .iter()
        .map(|(_, _, segments)| {
            chained(&cancelled(segments))
                .1
                .iter()
                .filter_map(|run| Some([*run.first()?, *run.last()?]))
                .flatten()
                .map(key)
                .collect()
        })
        .collect();
    let mut root: Vec<usize> = (0..found.len()).collect();
    for one in 0..found.len() {
        for other in one + 1..found.len() {
            let solid = matches!(found[one].1, Cut::Wall | Cut::Slab);
            if solid && found[one].1 == found[other].1 && !ends[one].is_disjoint(&ends[other]) {
                let (a, b) = (find(&mut root, one), find(&mut root, other));
                root[b] = a;
            }
        }
    }
    let mut merged: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..found.len() {
        let at = find(&mut root, index);
        merged.entry(at).or_default().push(index);
    }
    merged
        .into_values()
        .map(|members| {
            let lead = *members
                .iter()
                .max_by_key(|&&index| found[index].2.len())
                .expect("a group has a member");
            let segments = members
                .iter()
                .flat_map(|&index| found[index].2.iter().copied())
                .collect();
            (found[lead].0, found[lead].1, segments)
        })
        .collect()
}

/// The group `at` belongs to in the forest `root` (each index's parent, a root its own), the paths halved on the way.
fn find(root: &mut [usize], mut at: usize) -> usize {
    while root[at] != at {
        root[at] = root[root[at]];
        at = root[at];
    }
    at
}

/// A segment of a cut, directed so that its solid lies on its left: its outer loops turn counter-clockwise, its holes
/// clockwise.
type Segment = [DVec2; 2];

/// Where an element's triangles cross the plane: the segments, and the edges lying in the plane, with the side of the
/// triangles they bound.
#[derive(Debug, Default)]
struct Crossings {
    segments: Vec<Segment>,
    /// An edge in the plane, by its two ends' keys in order, the segment, and whether a triangle beyond it and one
    /// before it have it.
    edges: BTreeMap<(Key, Key), (Segment, bool, bool)>,
}

/// A point of the plane to a micrometre, for finding the segments that meet.
type Key = (i64, i64);

fn key(p: DVec2) -> Key {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a house's coordinates in micrometres, far inside i64"
    )]
    let round = |value: f64| (value / SAME_POINT).round() as i64;
    (round(p.x), round(p.y))
}

impl Crossings {
    /// Adds where `mesh`'s triangles cross the plane. A corner within [`ON_PLANE`] of it is on it: a triangle crossing
    /// it there is cut from that corner; an edge on it counts only once a triangle on either side has it (a face
    /// crossing the plane along a diagonal), never for a solid touching it by a face alone.
    fn add(&mut self, mesh: &Mesh, frame: &Frame) {
        for corners in mesh.corners() {
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            // The outward normal within the plane: the solid lies to the right of it, turned a quarter.
            let within = DVec2::new(normal.truncate().dot(frame.along), normal.z);
            if within.length_squared() < 1e-24 {
                continue;
            }
            let directed = |a: DVec2, b: DVec2| -> Segment {
                if (b - a).dot(within.perp()) >= 0.0 {
                    [a, b]
                } else {
                    [b, a]
                }
            };
            let distance = corners.map(|corner| frame.beyond(corner));
            let side = distance.map(|s| {
                if s.abs() < ON_PLANE {
                    0
                } else if s > 0.0 {
                    1
                } else {
                    -1
                }
            });
            let on = |k: usize| frame.on_plane(corners[k]);
            let crossing = |a: usize, b: usize| {
                let t = distance[a] / (distance[a] - distance[b]);
                frame.on_plane(corners[a] + (corners[b] - corners[a]) * t)
            };
            let zeros: Vec<usize> = (0..3).filter(|&k| side[k] == 0).collect();
            match zeros[..] {
                [_, _, _] => {}
                [a, b] => {
                    let third = 3 - a - b;
                    let segment = directed(on(a), on(b));
                    let (ka, kb) = (key(on(a)), key(on(b)));
                    let edge = self
                        .edges
                        .entry(if ka <= kb { (ka, kb) } else { (kb, ka) })
                        .or_insert((segment, false, false));
                    if side[third] > 0 {
                        edge.1 = true;
                    } else {
                        edge.2 = true;
                    }
                }
                [z] => {
                    let (p, q) = ((z + 1) % 3, (z + 2) % 3);
                    if side[p] != side[q] {
                        self.push(directed(on(z), crossing(p, q)));
                    }
                }
                _ => {
                    let points: Vec<DVec2> = (0..3)
                        .filter(|&k| side[k] != side[(k + 1) % 3])
                        .map(|k| crossing(k, (k + 1) % 3))
                        .collect();
                    if let [a, b] = points[..] {
                        self.push(directed(a, b));
                    }
                }
            }
        }
    }

    fn push(&mut self, segment: Segment) {
        if segment[0].distance(segment[1]) > SAME_POINT {
            self.segments.push(segment);
        }
    }

    /// The segments, with the edges in the plane that triangles on both sides have.
    fn segments(mut self) -> Vec<Segment> {
        let edges = std::mem::take(&mut self.edges);
        for (segment, beyond, before) in edges.into_values() {
            if beyond && before {
                self.push(segment);
            }
        }
        self.segments
    }
}

/// `segments` less the pairs that run opposite ways along one another (a face between two closed pieces of one
/// solid, a face seen from both sides), and each repeated once; each first cut at the ends of the others lying on it
/// (to [`SAME_POINT`]), so that such a face cancels whichever way either side's triangles cut it (lot 11c).
fn cancelled(segments: &[Segment]) -> Vec<Segment> {
    // The ends by `x`, so that each segment looks only at those within its own span.
    let mut ends: Vec<DVec2> = segments.iter().flatten().copied().collect();
    ends.sort_by(|p, q| p.x.total_cmp(&q.x));
    let mut pieces: Vec<Segment> = Vec::with_capacity(segments.len());
    for &[a, b] in segments {
        let run = b - a;
        let length = run.length_squared();
        let (low, high) = (a.x.min(b.x) - SAME_POINT, a.x.max(b.x) + SAME_POINT);
        let within =
            &ends[ends.partition_point(|p| p.x < low)..ends.partition_point(|p| p.x <= high)];
        // Cut at the others' ends themselves, not at their projections, which may round to another cell of the grid.
        let mut at: Vec<(f64, DVec2)> = within
            .iter()
            .filter_map(|&point| {
                let t = (point - a).dot(run) / length;
                (t > 0.0 && t < 1.0 && (a + run * t).distance(point) <= SAME_POINT / 2.0)
                    .then_some((t, point))
            })
            .collect();
        at.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = a;
        for (_, to) in at {
            if key(to) != key(from) && key(to) != key(b) {
                pieces.push([from, to]);
                from = to;
            }
        }
        pieces.push([from, b]);
    }
    let mut count: BTreeMap<(Key, Key), (i64, Segment)> = BTreeMap::new();
    for &[a, b] in &pieces {
        let (ka, kb) = (key(a), key(b));
        if let Some(reverse) = count.get_mut(&(kb, ka))
            && reverse.0 > 0
        {
            reverse.0 -= 1;
            continue;
        }
        count.entry((ka, kb)).or_insert((0, [a, b])).0 = 1;
    }
    count
        .into_values()
        .filter(|(n, _)| *n > 0)
        .map(|(_, segment)| segment)
        .collect()
}

/// `segments` each once, whichever way they run.
fn once(segments: &[Segment]) -> Vec<Segment> {
    let mut seen = std::collections::BTreeSet::new();
    segments
        .iter()
        .filter(|[a, b]| {
            let (ka, kb) = (key(*a), key(*b));
            seen.insert(if ka <= kb { (ka, kb) } else { (kb, ka) })
        })
        .copied()
        .collect()
}

/// `segments` chained end to end, each from the end of the one before (points on one micrometre of the grid one):
/// the loops they close, turning as their segments run, and the runs that do not, walked back from their first point
/// too.
fn chained(segments: &[Segment]) -> (Vec<Vec<DVec2>>, Vec<Vec<DVec2>>) {
    let mut starting: HashMap<Key, Vec<usize>> = HashMap::new();
    let mut ending: HashMap<Key, Vec<usize>> = HashMap::new();
    for (index, [a, b]) in segments.iter().enumerate() {
        starting.entry(key(*a)).or_default().push(index);
        ending.entry(key(*b)).or_default().push(index);
    }
    let unused = |at: &HashMap<Key, Vec<usize>>, point: DVec2, used: &[bool]| {
        at.get(&key(point))
            .and_then(|indices| indices.iter().copied().find(|&index| !used[index]))
    };
    let mut used = vec![false; segments.len()];
    let (mut loops, mut open) = (Vec::new(), Vec::new());
    for index in 0..segments.len() {
        if used[index] {
            continue;
        }
        used[index] = true;
        let [first, second] = segments[index];
        let mut run = vec![first, second];
        let mut end = second;
        while key(end) != key(first) {
            let Some(next) = unused(&starting, end, &used) else {
                break;
            };
            used[next] = true;
            end = segments[next][1];
            run.push(end);
        }
        if run.len() > 3 && key(end) == key(first) {
            run.pop();
            loops.push(run);
            continue;
        }
        let mut start = first;
        let mut before = Vec::new();
        while let Some(previous) = unused(&ending, start, &used) {
            used[previous] = true;
            start = segments[previous][0];
            before.push(start);
        }
        before.reverse();
        before.extend(run);
        open.push(before);
    }
    (loops, open)
}

/// The section of `project` by `plane`, from `solids` (each level's, as `solid::project` derives them): what lies
/// beyond the plane (within its depth) in the painter's order, each planar face of a wall, a slab or a roof filled
/// white and outlined, a mesh's or a panel's by its outline seen; then what the plane cuts, filled by what it is
/// (walls black, slabs, roofs and stairs grey; rooms' floors and meshes outlined only); then each storey's floor marked with its
/// elevation, left of the section, its decimal separator the thread's language's (`h3d_l10n::install`; English
/// where none is installed). Empty for a plane whose two points are one.
#[must_use]
pub fn drawing(project: &Project, solids: &[Solids], plane: &CutPlane) -> Drawing {
    let mut drawing = Drawing::default();
    let Some(frame) = Frame::new(plane) else {
        return drawing;
    };
    beyond(&mut drawing, solids, &frame);
    for piece in cut(solids, plane) {
        let family = piece.cut.family();
        for shape in piece.shapes {
            if matches!(piece.cut, Cut::Wall | Cut::Slab) {
                drawing
                    .items
                    .push(item(family, piece.element, Primitive::fill(shape.clone())));
            }
            for contour in shape.contours() {
                drawing.items.push(item(
                    family,
                    piece.element,
                    Primitive::line(contour.to_vec(), true, HAIRLINE),
                ));
            }
        }
        for run in piece.open {
            drawing.items.push(item(
                family,
                piece.element,
                Primitive::line(run, false, HAIRLINE),
            ));
        }
    }
    marks(&mut drawing, project);
    drawing
}

/// The elevation of `project` seen looking along `look`, a direction in plan (`(0, 1)`, north, for its south façade;
/// any other, square to a wall): what `solids` hold seen from a plane before them all, none cut, in the painter's order
/// as [`drawing`] draws what lies beyond a section; the ground a heavy line at the project's zero, under what is drawn
/// and a metre past it either side; each storey's floor marked. Empty for a direction of no length, or no solids.
#[must_use]
pub fn elevation(project: &Project, solids: &[Solids], look: DVec2) -> Drawing {
    let mut drawing = Drawing::default();
    let Some(look) = look.try_normalize() else {
        return drawing;
    };
    // The plane a metre before the nearest corner, running so that it looks along `look`.
    let nearest = solids
        .iter()
        .flat_map(|solids| &solids.parts)
        .flat_map(|part| part.mesh.positions.iter())
        .map(|p| p.truncate().dot(look))
        .fold(f64::INFINITY, f64::min);
    if !nearest.is_finite() {
        return drawing;
    }
    let along = -look.perp();
    let from = look * (nearest - 1.0);
    let Some(frame) = Frame::new(&CutPlane {
        from,
        to: from + along,
        depth: None,
    }) else {
        return drawing;
    };
    beyond(&mut drawing, solids, &frame);
    if let Some((low, high)) = drawing.bounds() {
        drawing.items.push(item(
            Family::Walls,
            None,
            Primitive::line(
                vec![DVec2::new(low.x - 1.0, 0.0), DVec2::new(high.x + 1.0, 0.0)],
                false,
                HAIRLINE,
            ),
        ));
    }
    marks(&mut drawing, project);
    drawing
}

fn item(family: Family, element: Option<Id>, primitive: Primitive) -> Item {
    Item {
        family,
        element,
        primitive,
        selects: true,
    }
}

/// What lies beyond the plane, far first: each group's faces turned to the viewer, clipped to the depth seen, merged
/// on the plane, filled white and outlined.
fn beyond(drawing: &mut Drawing, solids: &[Solids], frame: &Frame) {
    // A group: an element's part's faces in one plane (a wall's face, a slab's top), or a mesh's part whole (its
    // outline seen, not its triangles); by the part's index and its plane, in a fixed order.
    let mut groups: BTreeMap<(usize, [i64; 4]), Seen> = BTreeMap::new();
    for (index, part) in solids.iter().flat_map(|solids| &solids.parts).enumerate() {
        let whole = Cut::of(part.surface) == Cut::Mesh;
        for corners in part.mesh.corners() {
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let Some(normal) = normal.try_normalize() else {
                continue;
            };
            // Facing the viewer: its normal back against the way the plane looks.
            if normal.truncate().dot(frame.look) > -1e-6 {
                continue;
            }
            let clipped = clip(&corners, frame);
            if clipped.len() < 3 {
                continue;
            }
            let plane = if whole {
                [0; 4]
            } else {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a plane's normal and offset in thousandths, far inside i64"
                )]
                let q = |value: f64| (value * 1000.0).round() as i64;
                [
                    q(normal.x),
                    q(normal.y),
                    q(normal.z),
                    q(normal.dot(corners[0])),
                ]
            };
            let seen = groups.entry((index, plane)).or_insert_with(|| Seen {
                element: part.element,
                polygons: Vec::new(),
                distance: 0.0,
                nearest: f64::INFINITY,
                corners: 0,
            });
            for &corner in &clipped {
                let distance = frame.beyond(corner);
                seen.distance += distance;
                seen.nearest = seen.nearest.min(distance);
                seen.corners += 1;
            }
            seen.polygons
                .push(clipped.iter().map(|&p| frame.on_plane(p)).collect());
        }
    }
    let mut faces: Vec<Seen> = groups.into_values().collect();
    // Far first, by their nearest corner, then their mean distance: a roof's eave before a wall's face is drawn over
    // it, though most of the roof lies beyond; the sort keeps the groups' fixed order between equals.
    faces.sort_by(|a, b| {
        b.nearest
            .total_cmp(&a.nearest)
            .then_with(|| b.mean().total_cmp(&a.mean()))
    });
    for seen in faces {
        for shape in union(&seen.polygons) {
            let contours: Vec<Vec<DVec2>> = shape.contours().map(<[DVec2]>::to_vec).collect();
            drawing
                .items
                .push(item(Family::Beyond, seen.element, Primitive::fill(shape)));
            for contour in contours {
                drawing.items.push(item(
                    Family::Beyond,
                    seen.element,
                    Primitive::line(contour, true, HAIRLINE),
                ));
            }
        }
    }
}

/// A group of faces seen beyond the plane: whose, on the plane, how far beyond it its corners lie in all, and its
/// nearest.
#[derive(Debug)]
struct Seen {
    element: Option<Id>,
    polygons: Vec<Vec<DVec2>>,
    distance: f64,
    nearest: f64,
    corners: u32,
}

impl Seen {
    /// How far beyond the plane its corners lie, on average.
    fn mean(&self) -> f64 {
        self.distance / f64::from(self.corners.max(1))
    }
}

/// The triangle `corners` within what is seen: beyond the plane, within its depth.
fn clip(corners: &[DVec3; 3], frame: &Frame) -> Vec<DVec3> {
    let keep = |polygon: Vec<DVec3>, inside: &dyn Fn(f64) -> bool, edge: f64| -> Vec<DVec3> {
        let n = polygon.len();
        let mut out = Vec::with_capacity(n + 1);
        for k in 0..n {
            let (a, b) = (polygon[k], polygon[(k + 1) % n]);
            let (sa, sb) = (frame.beyond(a), frame.beyond(b));
            if inside(sa) {
                out.push(a);
            }
            if inside(sa) != inside(sb) {
                out.push(a + (b - a) * ((edge - sa) / (sb - sa)));
            }
        }
        out
    };
    let near = keep(corners.to_vec(), &|s| s >= 0.0, 0.0);
    if frame.depth.is_finite() {
        keep(near, &|s| s <= frame.depth, frame.depth)
    } else {
        near
    }
}

/// Each storey's floor marked with its elevation, left of what the drawing holds.
fn marks(drawing: &mut Drawing, project: &Project) {
    let Some((low, _)) = drawing.bounds() else {
        return;
    };
    let left = low.x - MARK_LENGTH;
    for storey in &project.storeys {
        let z = storey.elevation.in_metres();
        let (from, to) = (DVec2::new(left - MARK_LENGTH, z), DVec2::new(left, z));
        drawing.items.push(item(
            Family::Dimensions,
            None,
            Primitive::line(vec![from, to], false, HAIRLINE),
        ));
        drawing.items.push(item(
            Family::Dimensions,
            None,
            Primitive::Text {
                at: (from + to) / 2.0,
                text: h3d_l10n::signed(z, 2),
                height: MARK_TEXT,
                rotation: Angle::ZERO,
                anchor: Anchor::Bottom,
            },
        ));
    }
}

/// A point of the compass, as a façade faces it (journal/D-014): its name titles an elevation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wind {
    /// North.
    North,
    /// North-east.
    NorthEast,
    /// East.
    East,
    /// South-east.
    SouthEast,
    /// South.
    South,
    /// South-west.
    SouthWest,
    /// West.
    West,
    /// North-west.
    NorthWest,
}

impl Wind {
    /// Every point, clockwise from north.
    pub const ALL: [Wind; 8] = [
        Wind::North,
        Wind::NorthEast,
        Wind::East,
        Wind::SouthEast,
        Wind::South,
        Wind::SouthWest,
        Wind::West,
        Wind::NorthWest,
    ];

    /// Its name, capitalised, as a title starts: `South-west`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Wind::North => "North",
            Wind::NorthEast => "North-east",
            Wind::East => "East",
            Wind::SouthEast => "South-east",
            Wind::South => "South",
            Wind::SouthWest => "South-west",
            Wind::West => "West",
            Wind::NorthWest => "North-west",
        }
    }
}

/// The direction in plan the compass gives `wind`, `north` the project's (counter-clockwise from the plan's `+y`).
#[must_use]
pub fn compass(north: Angle, wind: Wind) -> DVec2 {
    let index = Wind::ALL
        .iter()
        .position(|&point| point == wind)
        .unwrap_or(0);
    let eighths = f64::from(u32::try_from(index).unwrap_or(0));
    // Clockwise from north by eighths of a turn.
    DVec2::from_angle(
        north.in_radians() + std::f64::consts::FRAC_PI_2 - eighths * std::f64::consts::FRAC_PI_4,
    )
}

/// The point of the compass `facing` (a direction in plan) faces, to the nearest of eight, `north` the project's.
#[must_use]
pub fn wind(north: Angle, facing: DVec2) -> Wind {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
    // Clockwise from north to `facing`, in eighths of a turn.
    let bearing = (north.in_radians() + FRAC_PI_2 - facing.to_angle()).rem_euclid(TAU);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a bearing in eighths of a turn, 0 to 8"
    )]
    let eighth = (bearing / FRAC_PI_4).round() as usize % 8;
    Wind::ALL[eighth]
}

/// The plan's axis (`±x`, `±y`) nearest `direction`: a house is drawn square to its plan, whatever the compass says.
#[must_use]
pub fn nearest_axis(direction: DVec2) -> DVec2 {
    if direction.x.abs() >= direction.y.abs() {
        DVec2::new(direction.x.signum(), 0.0)
    } else {
        DVec2::new(0.0, direction.y.signum())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glam::DVec2;

    use super::{Cut, CutPlane, Piece, cut};
    use crate::geometry::Polygon;
    use crate::id::Id;
    use crate::library::Library;
    use crate::model::{
        FillingKind, FloorSlab, Level, Opening, Project, Storey, Wall, WallMaterials,
    };
    use crate::plan::{Family, Primitive};
    use crate::units::Length;

    fn wall(id: u128, start: [f64; 2], end: [f64; 2]) -> Wall {
        Wall {
            id: Id::from_u128(id),
            start: start.into(),
            end: end.into(),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        }
    }

    /// A project of one storey at elevation 0 holding `level`, with a floor slab under `slab` if any.
    fn project(level: Level, slab: Option<Polygon>) -> Project {
        Project {
            storeys: vec![Storey {
                id: Id::from_u128(100),
                name: "Ground floor".to_owned(),
                elevation: Length::ZERO,
                height: Length::metres(2.5),
                floor: slab.map(|outline| FloorSlab {
                    outline,
                    thickness: Length::metres(0.2),
                    materials: crate::model::SlabMaterials::default(),
                }),
                level,
            }],
            ..Project::default()
        }
        .with_layers()
    }

    fn pieces(project: &Project, plane: &CutPlane) -> Vec<Piece> {
        let solids = crate::solid::project(project, &BTreeMap::new(), &Library::default());
        cut(&solids, plane)
    }

    /// A loop's width and height, and its lowest point (to a micrometre in the tests: the union's grid).
    fn extent(points: &[DVec2]) -> (DVec2, DVec2) {
        let (low, high) = points.iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(low, high), &p| (low.min(p), high.max(p)),
        );
        (high - low, low)
    }

    /// Across the wall along `x` at `x`, looking west: `from` south of it, on the paper's left.
    fn across(x: f64) -> CutPlane {
        CutPlane {
            from: DVec2::new(x, -1.0),
            to: DVec2::new(x, 1.0),
            depth: None,
        }
    }

    #[test]
    fn a_section_through_a_wall_gives_its_thickness_and_height() {
        let level = Level {
            walls: vec![wall(1, [0.0, 0.0], [4.0, 0.0])],
            ..Level::default()
        };
        let found = pieces(&project(level, None), &across(2.0));
        let walls: Vec<&Piece> = found
            .iter()
            .filter(|piece| piece.cut == Cut::Wall)
            .collect();
        assert_eq!(walls.len(), 1, "{found:?}");
        assert_eq!(walls[0].element, Some(Id::from_u128(1)));
        assert_eq!(walls[0].shapes.len(), 1, "{:?}", walls[0]);
        assert!(walls[0].open.is_empty(), "{:?}", walls[0]);
        let (size, low) = extent(&walls[0].shapes[0].outline);
        assert!(
            (size.x - 0.2).abs() < 1e-6 && (size.y - 2.5).abs() < 1e-6,
            "{size}"
        );
        // Along the plane from its first point, 1 m south of the wall's axis: the wall from 0.9 m to 1.1 m.
        assert!((low.x - 0.9).abs() < 1e-6 && low.y.abs() < 1e-6, "{low}");
    }

    #[test]
    fn a_face_between_two_pieces_split_differently_cancels() {
        // Found at lot 11c: a wall cut lengthwise where its roof's edge runs along it, its strip under the roof lower
        // than the other; the face between them, each piece's own, triangulated at other heights on either side.
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let segments = [
            // The low strip, from x = 0 to 1, 1 high: its side at x = 1 cut at 0.4.
            [p(0.0, 0.0), p(1.0, 0.0)],
            [p(1.0, 0.0), p(1.0, 0.4)],
            [p(1.0, 0.4), p(1.0, 1.0)],
            [p(1.0, 1.0), p(0.0, 1.0)],
            [p(0.0, 1.0), p(0.0, 0.0)],
            // The high strip, from x = 1 to 2, 2 high: its side at x = 1 cut at 0.7.
            [p(1.0, 0.0), p(2.0, 0.0)],
            [p(2.0, 0.0), p(2.0, 2.0)],
            [p(2.0, 2.0), p(1.0, 2.0)],
            [p(1.0, 2.0), p(1.0, 0.7)],
            [p(1.0, 0.7), p(1.0, 0.0)],
        ];
        let (loops, open) = super::chained(&super::cancelled(&segments));
        assert!(open.is_empty(), "{open:?}");
        assert_eq!(loops.len(), 1, "{loops:?}");
    }

    #[test]
    fn a_roof_cut_through_a_window_on_its_slope_is_closed() {
        // Found at lot 11c on the user's roofs: the window's lining, a part of the window's, closes the roof's hole;
        // cut through the window, the roof is one closed piece with its lining, not two open ones.
        let mut roof = crate::roofing::over(
            Id::from_u128(0x700),
            Polygon::rectangle(DVec2::ZERO, DVec2::new(8.0, 6.0)),
            Length::metres(2.5),
            &crate::roofing::RoofSettings {
                shape: crate::roofing::RoofShape::Gable,
                pitch: crate::units::Angle::degrees(35.0),
                overhang: Length::metres(0.4),
                thickness: Length::metres(0.2),
                turned: false,
                level_ridges: true,
            },
        );
        let side = (0..roof.sides.len())
            .find(|&k| crate::roofing::frame(&roof, k).is_some())
            .expect("a slope");
        let frame = crate::roofing::frame(&roof, side).expect("a slope");
        let centre = frame.at(DVec2::new(3.0, 1.5)).truncate();
        let window = crate::roofing::window_at(
            &roof,
            side,
            centre,
            DVec2::new(1.0, 1.2),
            Id::from_u128(0x701),
        )
        .expect("on the slope");
        roof.sides[side].windows.push(window);
        let level = Level {
            roofs: vec![roof.clone()],
            ..Level::default()
        };
        // Square to the slope's edge, through the window's middle.
        let across = frame.along.truncate().perp();
        let plane = CutPlane {
            from: centre - across * 10.0,
            to: centre + across * 10.0,
            depth: None,
        };
        let pieces = pieces(&project(level, None), &plane);
        let open: Vec<_> = pieces
            .iter()
            .filter(|piece| !piece.open.is_empty())
            .collect();
        assert!(open.is_empty(), "{open:#?}");
        let roofs: Vec<_> = pieces
            .iter()
            .filter(|piece| piece.element == Some(roof.id))
            .collect();
        assert_eq!(roofs.len(), 1);
        assert_ne!(roofs[0].shapes.len(), 0, "filled");
    }

    #[test]
    fn a_slab_cut_is_closed() {
        let slab = Polygon::rectangle(DVec2::ZERO, DVec2::new(4.0, 3.0));
        let found = pieces(&project(Level::default(), Some(slab)), &across(2.0));
        let slabs: Vec<&Piece> = found
            .iter()
            .filter(|piece| piece.cut == Cut::Slab)
            .collect();
        assert!(!slabs.is_empty(), "{found:?}");
        for slab in &slabs {
            assert!(slab.open.is_empty(), "{slab:?}");
        }
        let points: Vec<DVec2> = slabs
            .iter()
            .flat_map(|slab| slab.shapes.iter().flat_map(|shape| shape.outline.clone()))
            .collect();
        let (size, low) = extent(&points);
        // From the plane's first point at y = -1: the slab from 1 m to 4 m along it, 0.2 m thick under the floor.
        assert!(
            (size.x - 3.0).abs() < 1e-6 && (size.y - 0.2).abs() < 1e-6,
            "{size}"
        );
        assert!(
            (low.x - 1.0).abs() < 1e-6 && (low.y + 0.2).abs() < 1e-6,
            "{low}"
        );
    }

    /// Along the wall `(0,0)` → `(4,0)`, `y` metres off its axis, looking north: `x` + 1 along the plane.
    fn along(y: f64) -> CutPlane {
        CutPlane {
            from: DVec2::new(-1.0, y),
            to: DVec2::new(5.0, y),
            depth: None,
        }
    }

    #[test]
    fn a_plane_along_a_wall_leaves_its_window_open() {
        let south = wall(1, [0.0, 0.0], [4.0, 0.0]);
        let window = Opening::new(
            Id::from_u128(2),
            &south,
            FillingKind::Window,
            Length::metres(2.0),
        );
        let level = Level {
            walls: vec![south],
            openings: vec![window],
            ..Level::default()
        };
        let found = pieces(&project(level, None), &along(0.0));
        let wall = found
            .iter()
            .find(|piece| piece.cut == Cut::Wall)
            .expect("the wall cut along its axis");
        assert_eq!(wall.shapes.len(), 1, "{wall:?}");
        // The window a hole: 1.2 m by 1.25 m, from 1.4 m to 2.6 m along the wall, 2.4 m to 3.6 m along the plane.
        assert_eq!(wall.shapes[0].holes.len(), 1, "{wall:?}");
        let (size, low) = extent(&wall.shapes[0].holes[0]);
        assert!(
            (size.x - 1.2).abs() < 1e-6 && (size.y - 1.25).abs() < 1e-6,
            "{size}"
        );
        assert!(
            (low.x - 2.4).abs() < 1e-6 && (low.y - 0.9).abs() < 1e-6,
            "{low}"
        );
    }

    #[test]
    fn a_plane_on_a_wall_s_face_cuts_nothing() {
        let level = Level {
            walls: vec![wall(1, [0.0, 0.0], [4.0, 0.0])],
            ..Level::default()
        };
        let project = project(level, None);
        // On its north face, the wall in front; on its south face, the wall beyond; on its ends.
        for plane in [
            along(0.1),
            along(-0.1),
            CutPlane {
                from: DVec2::new(0.0, -1.0),
                to: DVec2::new(0.0, 1.0),
                depth: None,
            },
            CutPlane {
                from: DVec2::new(4.0, -1.0),
                to: DVec2::new(4.0, 1.0),
                depth: None,
            },
        ] {
            let found = pieces(&project, &plane);
            assert!(
                found
                    .iter()
                    .all(|piece| piece.shapes.is_empty() && piece.open.is_empty()),
                "{plane:?}: {found:?}"
            );
        }
    }

    #[test]
    fn an_elevation_shows_a_window_at_its_sill_and_size() {
        let south = wall(1, [0.0, 0.0], [4.0, 0.0]);
        // 1.2 m wide, its middle 2 m along: from 1.4 m to 2.6 m, from a sill at 0.9 m to a head at 2.15 m.
        let window = Opening::new(
            Id::from_u128(2),
            &south,
            FillingKind::Window,
            Length::metres(2.0),
        );
        let level = Level {
            walls: vec![south],
            openings: vec![window],
            ..Level::default()
        };
        let project = project(level, None);
        let solids = crate::solid::project(&project, &BTreeMap::new(), &Library::default());
        // The south façade, looking north: `x` runs left to right on the paper.
        let drawing = super::elevation(&project, &solids, DVec2::new(0.0, 1.0));
        let holes: Vec<(DVec2, DVec2)> = drawing
            .items
            .iter()
            .filter(|item| item.family == Family::Beyond)
            .filter_map(|item| match &item.primitive {
                Primitive::Fill { shape, .. } => Some(shape.holes.iter().map(|hole| extent(hole))),
                _ => None,
            })
            .flatten()
            .collect();
        let window = holes
            .iter()
            .find(|(size, _)| (size.x - 1.2).abs() < 1e-6 && (size.y - 1.25).abs() < 1e-6)
            .unwrap_or_else(|| panic!("the window's opening in the wall's face: {holes:?}"));
        assert!(
            (window.1.x - 1.4).abs() < 1e-6 && (window.1.y - 0.9).abs() < 1e-6,
            "{window:?}"
        );
        // Nothing cut; the ground a heavy line at 0, the storey's floor marked.
        assert!(
            drawing
                .items
                .iter()
                .all(|item| !matches!(item.family, Family::Cut | Family::CutSlab))
        );
        let ground = drawing.items.iter().any(|item| {
            item.family == Family::Walls
                && matches!(&item.primitive, Primitive::Line { points, .. } if points.iter().all(|p| p.y.abs() < 1e-9))
        });
        assert!(ground, "a ground line");
        assert!(drawing.items.iter().any(
            |item| matches!(&item.primitive, Primitive::Text { text, .. } if text == "+0.00")
        ));
    }

    #[test]
    fn level_marks_read_with_a_comma_in_french() {
        let bundle = crate::sample::bundle();
        let solids = crate::solid::project(&bundle.project, &bundle.files, &Library::default());
        let catalogue = h3d_l10n::Catalogue::built_in();
        h3d_l10n::install(catalogue.localizer(&["fr".parse().unwrap()]));
        let drawing = super::elevation(&bundle.project, &solids, DVec2::new(0.0, 1.0));
        h3d_l10n::install(catalogue.localizer(&[]));
        let marks: Vec<&str> = drawing
            .items
            .iter()
            .filter_map(|item| match &item.primitive {
                Primitive::Text { text, .. } if text.starts_with('+') => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            marks.contains(&"+0,00") && marks.contains(&"+2,70"),
            "{marks:?}"
        );
    }

    #[test]
    fn facades_are_named_by_the_compass() {
        use super::{Wind, compass, nearest_axis, wind};
        use crate::units::Angle;
        let north = Angle::ZERO;
        assert_eq!(wind(north, DVec2::new(0.0, -1.0)), Wind::South);
        assert_eq!(wind(north, DVec2::new(1.0, 0.0)), Wind::East);
        assert_eq!(wind(north, DVec2::new(1.0, 1.0)), Wind::NorthEast);
        // North a third of a quarter turn counter-clockwise from `+y`: the plan's `-y` faces south-west, its `+x`
        // south-east; the façade asked for as south is the plan's nearest axis to the compass's south.
        let turned = Angle::degrees(30.0);
        assert_eq!(wind(turned, DVec2::new(0.0, -1.0)), Wind::SouthWest);
        assert_eq!(wind(turned, DVec2::new(1.0, 0.0)), Wind::SouthEast);
        assert_eq!(
            nearest_axis(compass(turned, Wind::South)),
            DVec2::new(0.0, -1.0)
        );
        assert_eq!(
            nearest_axis(compass(turned, Wind::East)),
            DVec2::new(1.0, 0.0)
        );
        for point in Wind::ALL {
            assert_eq!(wind(turned, compass(turned, point)), point);
        }
    }

    #[test]
    fn a_window_cut_leaves_its_sill_and_head() {
        let south = wall(1, [0.0, 0.0], [4.0, 0.0]);
        // 1.2 m wide, its middle 2 m along: from a sill at 0.9 m to a head at 2.15 m.
        let window = Opening::new(
            Id::from_u128(2),
            &south,
            FillingKind::Window,
            Length::metres(2.0),
        );
        let level = Level {
            walls: vec![south],
            openings: vec![window],
            ..Level::default()
        };
        let found = pieces(&project(level, None), &across(2.0));
        let wall = found
            .iter()
            .find(|piece| piece.cut == Cut::Wall)
            .expect("the wall cut");
        assert!(wall.open.is_empty(), "{wall:?}");
        let mut bands: Vec<(f64, f64)> = wall
            .shapes
            .iter()
            .map(|shape| {
                let (size, low) = extent(&shape.outline);
                (low.y, low.y + size.y)
            })
            .collect();
        bands.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(bands.len(), 2, "{bands:?}");
        assert!(
            bands[0].0.abs() < 1e-6 && (bands[0].1 - 0.9).abs() < 1e-6,
            "{bands:?}"
        );
        assert!(
            (bands[1].0 - 2.15).abs() < 1e-6 && (bands[1].1 - 2.5).abs() < 1e-6,
            "{bands:?}"
        );
    }
}
