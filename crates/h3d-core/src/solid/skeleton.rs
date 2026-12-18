//! The weighted straight skeleton of a simple polygon (journal/D-008): a roof's slopes rising from a line, each edge
//! of the polygon moving inwards, square to itself, at its own speed, the vertices sliding where their two edges' lines
//! cross. Where the moving edges meet, the faces part: an edge shrinking to nothing (an edge event), a vertex running
//! into an edge across (a split event, the wavefront parting in two; two vertices meeting, a vertex event, is one of
//! them at an edge's end). Each edge's face is the region its line swept; a roof's height at a point is the time the
//! wavefront passed it, the face's plane giving it exactly.
//!
//! Every event is found afresh after each one, over the whole wavefront: a roof has a few dozen edges, and nothing
//! is kept that an event could leave stale. Edges that never move (gables) let the vertices slide along them.
//!
//! An edge may change speed at a time given (a side's segments stacked from the eaves up, journal/D-008,
//! R-new-bands): from then on its line is a new one, from where the old one stands, and sweeps a face of its own.

use glam::DVec2;

/// Why the wavefront gave no skeleton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failed {
    /// A part of the wavefront never closes: edges that do not move enclose it.
    Unbounded,
    /// Two edges in line meet moving at different speeds, or the events run past their bound: no skeleton is defined
    /// there.
    Degenerate,
}

/// Under this sine of the angle between them, two edges' lines run in line (or back to back): rounding, not a
/// modelling choice, as a point computed on a line lies a few ulps off it.
pub(super) const PARALLEL: f64 = 1e-12;

/// The slack, in the polygon's size, within which a vertex running into an edge's end still hits the edge, and two
/// points of a face are one: rounding of the positions the events compute.
const SLACK: f64 = 1e-9;

/// The skeleton of the counter-clockwise simple polygon `points`, edge `k` from `points[k]` to the next moving
/// inwards (to its left) at `speeds[k]` (none for a gable), up to the time `stop` if given: each edge's faces, in plan,
/// counter-clockwise; none for an edge that swept nothing (one that never moved). Walked clockwise, the polygon's
/// edges move outwards, and a stop is then needed.
///
/// # Errors
///
/// [`Failed`] where no skeleton is defined.
pub(super) fn skeleton(
    points: &[DVec2],
    speeds: &[f64],
    stop: Option<f64>,
) -> Result<Vec<Vec<Vec<DVec2>>>, Failed> {
    Ok(banded(points, speeds, &[], stop)?.faces)
}

/// An edge of the polygon taking a new speed at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Change {
    /// When, in the wavefront's time.
    pub(super) time: f64,
    /// The edge, its index in the polygon.
    pub(super) edge: usize,
    /// Its speed from then on.
    pub(super) speed: f64,
}

/// A line the wavefront moved, an edge's from its start or from a [`Change`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Swept {
    /// The polygon's edge it moved.
    pub(super) edge: usize,
    /// Its inward unit normal.
    pub(super) normal: DVec2,
    /// `normal · x` for the points `x` of the line at time 0, where it would have stood had it always moved at its
    /// speed: at time `t` it holds the points where `normal · x` is `offset + speed · t`.
    pub(super) offset: f64,
    /// How far it moves inwards per unit of time.
    pub(super) speed: f64,
    /// From when it moves (0 for the polygon's own edges).
    pub(super) since: f64,
}

/// A skeleton whose edges may change speed: the faces each line swept, in [`Banded::lines`]' order.
#[derive(Debug, Clone)]
pub(super) struct Banded {
    /// Each line's faces, as [`skeleton`]'s.
    pub(super) faces: Vec<Vec<Vec<DVec2>>>,
    /// The lines: the polygon's edges first, in order, then one per change that met its edge still on the wavefront.
    pub(super) lines: Vec<Swept>,
}

/// [`skeleton`], each of `changes` giving its edge a new speed from its time on (none past `stop`, nor for an edge
/// gone by then).
///
/// # Errors
///
/// [`Failed`] where no skeleton is defined.
pub(super) fn banded(
    points: &[DVec2],
    speeds: &[f64],
    changes: &[Change],
    stop: Option<f64>,
) -> Result<Banded, Failed> {
    let n = points.len();
    assert_eq!(n, speeds.len(), "a speed per edge");
    let mut changes: Vec<Change> = changes
        .iter()
        .copied()
        .filter(|change| stop.is_none_or(|stop| change.time < stop))
        .collect();
    changes.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut changes = changes.into_iter().peekable();
    let mut front = Wavefront::new(points, speeds)?;
    // An event at least removes a vertex or parts the wavefront, a change replaces a line: a bound well past what they
    // need.
    let bound = 8 * n * n + 64 + changes.len();
    for _ in 0..bound {
        let event = front.next();
        // A change at the time of an event goes first: the event then sees the new speeds.
        if let Some(change) =
            changes.next_if(|change| event.is_none_or(|(time, _)| change.time <= time))
        {
            let time = change.time;
            front.advance(time);
            front.change(change);
            // Those at the same time all made before the vertices move again: two edges in line changing together
            // stay in line, never one moving at its new speed beside the other at its old.
            while let Some(change) = changes.next_if(|change| change.time <= time) {
                front.change(change);
            }
            front.refresh()?;
            continue;
        }
        match event {
            Some((time, event)) if stop.is_none_or(|stop| time < stop) => {
                front.advance(time);
                match event {
                    Event::Edge(i) => front.collapse(i),
                    Event::Split(r, i) => front.split(r, i),
                }
                front.refresh()?;
            }
            _ if stop.is_some() => {
                front.advance(stop.unwrap_or(0.0));
                front.stop();
                return Ok(front.banded());
            }
            _ => {
                return if front.alive().next().is_some() {
                    Err(Failed::Unbounded)
                } else {
                    Ok(front.banded())
                };
            }
        }
    }
    Err(Failed::Degenerate)
}

/// The velocity of a point staying on two lines of inward normals `a` and `b` (unit) moving inwards at `sa` and `sb`;
/// `None` for lines in line moving at different speeds, where no skeleton is defined. Lines back to back (the region
/// between them closed to nothing) give none: the vertex waits for its neighbours, which reach it at once.
pub(super) fn velocity(a: DVec2, b: DVec2, sa: f64, sb: f64) -> Option<DVec2> {
    let det = a.perp_dot(b);
    if sa.to_bits() == sb.to_bits() && a.dot(b) > 0.0 {
        // Moving together (speeds from one side's values, bit for bit), not back to back: along their bisector, as
        // far as keeps it on both, `sa / cos(half the angle)`; exact where their lines run nearly in line, which
        // dividing by the sine between them is not.
        Some((a + b) * (sa / (1.0 + a.dot(b))))
    } else if det.abs() > PARALLEL {
        Some(DVec2::new(sa * b.y - sb * a.y, a.x * sb - b.x * sa) / det)
    } else if a.dot(b) < 0.0 {
        Some(DVec2::ZERO)
    } else if sa.to_bits() == sb.to_bits() {
        // In line, moving together (speeds from one side's values, bit for bit): square to them.
        Some(a * sa)
    } else {
        None
    }
}

/// The line an edge of the polygon keeps as it moves.
#[derive(Debug, Clone, Copy)]
struct Line {
    /// Along the edge, from its first point to its second.
    direction: DVec2,
    /// Square to it, inwards (to its left, the polygon turning counter-clockwise).
    normal: DVec2,
    /// `normal · x` for the points `x` of the line at time 0 (where it starts, for the polygon's own edges).
    offset: f64,
    /// How far it moves inwards per unit of time.
    speed: f64,
    /// The polygon's edge it moves.
    edge: usize,
    /// From when it moves.
    since: f64,
}

impl Line {
    /// `normal · x` for its points at `time`.
    fn offset_at(&self, time: f64) -> f64 {
        self.offset + self.speed * time
    }
}

/// A vertex of the wavefront, where its edge `left` (before it, counter-clockwise) meets its edge `right`.
#[derive(Debug, Clone, Copy)]
struct Vertex {
    /// Where it is at the wavefront's time.
    at: DVec2,
    /// How it moves; `None` until worked out.
    velocity: Option<DVec2>,
    left: usize,
    right: usize,
    /// The node its trace started from.
    node: usize,
    prev: usize,
    next: usize,
    alive: bool,
}

/// A stretch of a vertex's trace, between two nodes: it parts the faces of its two edges.
#[derive(Debug, Clone, Copy)]
struct Arc {
    from: usize,
    to: usize,
    left: usize,
    right: usize,
}

/// What happens next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    /// The edge after vertex `i` shrinks to nothing.
    Edge(usize),
    /// Vertex `r` runs into the edge after vertex `i`.
    Split(usize, usize),
}

impl Event {
    /// Which of events at the same time goes first: an edge shrinking before a vertex hitting it.
    fn rank(self) -> u8 {
        match self {
            Event::Edge(_) => 0,
            Event::Split(..) => 1,
        }
    }
}

/// The moving polygons, and the traces their vertices leave.
#[derive(Debug, Clone)]
struct Wavefront {
    lines: Vec<Line>,
    vertices: Vec<Vertex>,
    nodes: Vec<DVec2>,
    arcs: Vec<Arc>,
    /// Stretches of the wavefront where it stopped, or where a line gave way to another, as `(line, from, to)`
    /// between nodes, its line's face on the left going from `from` to `to`.
    stopped: Vec<(usize, usize, usize)>,
    /// Stretches where a line starts, as `(line, from, to)` between nodes, its face on the left: the polygon's edges,
    /// and the wavefront where a line takes over from another.
    starts: Vec<(usize, usize, usize)>,
    /// Each edge of the polygon's line now.
    current: Vec<usize>,
    time: f64,
    /// The polygon's size: its box's diagonal.
    size: f64,
}

impl Wavefront {
    fn new(points: &[DVec2], speeds: &[f64]) -> Result<Self, Failed> {
        let n = points.len();
        let lines = (0..n)
            .map(|k| {
                let direction = (points[(k + 1) % n] - points[k]).normalize();
                let normal = direction.perp();
                Line {
                    direction,
                    normal,
                    offset: normal.dot(points[k]),
                    speed: speeds[k],
                    edge: k,
                    since: 0.0,
                }
            })
            .collect();
        let vertices = (0..n)
            .map(|k| Vertex {
                at: points[k],
                velocity: None,
                left: (k + n - 1) % n,
                right: k,
                node: k,
                prev: (k + n - 1) % n,
                next: (k + 1) % n,
                alive: true,
            })
            .collect();
        let (low, high) = points.iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(low, high), &p| (low.min(p), high.max(p)),
        );
        let mut front = Self {
            lines,
            vertices,
            nodes: points.to_vec(),
            arcs: Vec::new(),
            stopped: Vec::new(),
            starts: (0..n).map(|k| (k, k, (k + 1) % n)).collect(),
            current: (0..n).collect(),
            time: 0.0,
            size: (high - low).length(),
        };
        front.refresh()?;
        Ok(front)
    }

    fn alive(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.vertices.len()).filter(|&i| self.vertices[i].alive)
    }

    fn velocity(&self, i: usize) -> DVec2 {
        self.vertices[i].velocity.unwrap_or(DVec2::ZERO)
    }

    /// The velocity of a vertex between the edges `left` and `right` at the wavefront's time: it stays on both lines.
    fn velocity_between(&self, left: usize, right: usize) -> Result<DVec2, Failed> {
        let (a, b) = (&self.lines[left], &self.lines[right]);
        velocity(a.normal, b.normal, a.speed, b.speed).ok_or(Failed::Degenerate)
    }

    /// The next event, with its time; `None` when nothing more happens.
    fn next(&self) -> Option<(f64, Event)> {
        let mut best: Option<(f64, Event)> = None;
        let mut consider = |time: f64, event: Event| {
            let better = best.is_none_or(|(t, e)| {
                time.total_cmp(&t).then(event.rank().cmp(&e.rank())) == std::cmp::Ordering::Less
            });
            if better {
                best = Some((time, event));
            }
        };
        let slack = SLACK * self.size;
        for i in self.alive() {
            let vertex = self.vertices[i];
            let j = vertex.next;
            let direction = self.lines[vertex.right].direction;
            // The edge after `i` shrinking to nothing.
            let length = (self.vertices[j].at - vertex.at).dot(direction);
            let shrinking = (self.velocity(j) - self.velocity(i)).dot(direction);
            if shrinking < 0.0 {
                consider(self.time + (length / -shrinking).max(0.0), Event::Edge(i));
            } else if length <= slack {
                // Already nothing, whether or not its ends part (a vertex event leaves such an edge): gone now.
                consider(self.time, Event::Edge(i));
            }
            // `i` running into an edge of its polygon that is not its own.
            let velocity = self.velocity(i);
            let mut k = j;
            while k != i {
                let after = self.vertices[k].next;
                if after != i {
                    let line = &self.lines[self.vertices[k].right];
                    let inside = line.normal.dot(vertex.at) - line.offset_at(self.time);
                    let closing = line.normal.dot(velocity) - line.speed;
                    if closing < 0.0 && inside >= -slack {
                        let wait = inside.max(0.0) / -closing;
                        let hit = vertex.at + velocity * wait;
                        let from = self.vertices[k].at + self.velocity(k) * wait;
                        let to = self.vertices[after].at + self.velocity(after) * wait;
                        let along = (hit - from).dot(line.direction);
                        let length = (to - from).dot(line.direction);
                        if along >= -slack && along <= length + slack {
                            consider(self.time + wait, Event::Split(i, k));
                        }
                    }
                }
                k = after;
            }
        }
        best
    }

    /// Moves every vertex on to `time`.
    fn advance(&mut self, time: f64) {
        let step = (time - self.time).max(0.0);
        for i in 0..self.vertices.len() {
            if self.vertices[i].alive {
                let velocity = self.velocity(i);
                self.vertices[i].at += velocity * step;
            }
        }
        self.time = self.time.max(time);
    }

    fn node(&mut self, at: DVec2) -> usize {
        self.nodes.push(at);
        self.nodes.len() - 1
    }

    /// Ends the stretch of vertex `i`'s trace since its node where it stands, if it moved.
    fn close(&mut self, i: usize) {
        let vertex = self.vertices[i];
        if vertex.at != self.nodes[vertex.node] {
            let node = self.node(vertex.at);
            self.trace(vertex, node);
            self.vertices[i].node = node;
        }
    }

    fn trace(&mut self, vertex: Vertex, to: usize) {
        self.arcs.push(Arc {
            from: vertex.node,
            to,
            left: vertex.left,
            right: vertex.right,
        });
    }

    fn add(&mut self, vertex: Vertex) -> usize {
        self.vertices.push(vertex);
        let added = self.vertices.len() - 1;
        self.vertices[vertex.prev].next = added;
        self.vertices[vertex.next].prev = added;
        added
    }

    /// The edge after vertex `i` shrinks to nothing: its two vertices become one.
    fn collapse(&mut self, i: usize) {
        let j = self.vertices[i].next;
        self.close(i);
        self.close(j);
        let (one, other) = (self.vertices[i], self.vertices[j]);
        let at = one.at.midpoint(other.at);
        let node = self.node(at);
        self.trace(one, node);
        self.trace(other, node);
        self.vertices[i].alive = false;
        self.vertices[j].alive = false;
        let added = self.add(Vertex {
            at,
            velocity: None,
            left: one.left,
            right: other.right,
            node,
            prev: one.prev,
            next: other.next,
            alive: true,
        });
        self.settle(added);
    }

    /// Vertex `r` runs into the edge after vertex `i`: the polygon parts in two there.
    fn split(&mut self, r: usize, i: usize) {
        self.close(r);
        let vertex = self.vertices[r];
        let node = self.node(vertex.at);
        self.trace(vertex, node);
        self.vertices[r].alive = false;
        let edge = self.vertices[i].right;
        let j = self.vertices[i].next;
        let first = self.add(Vertex {
            at: vertex.at,
            velocity: None,
            left: vertex.left,
            right: edge,
            node,
            prev: vertex.prev,
            next: j,
            alive: true,
        });
        let second = self.add(Vertex {
            at: vertex.at,
            velocity: None,
            left: edge,
            right: vertex.right,
            node,
            prev: i,
            next: vertex.next,
            alive: true,
        });
        self.settle(first);
        self.settle(second);
    }

    /// Closes the polygon of vertex `i` if it is down to two vertices: its two edges lie on one line, the trace
    /// from one vertex to the other (a ridge) parting their faces.
    fn settle(&mut self, i: usize) {
        if !self.vertices[i].alive {
            return;
        }
        let j = self.vertices[i].next;
        if j == i {
            self.vertices[i].alive = false;
        } else if self.vertices[j].next == i {
            self.close(i);
            self.close(j);
            let (one, other) = (self.vertices[i], self.vertices[j]);
            self.trace(one, other.node);
            self.vertices[i].alive = false;
            self.vertices[j].alive = false;
        }
    }

    /// Works out every vertex's velocity again, after an event; a vertex whose velocity changes turns there.
    fn refresh(&mut self) -> Result<(), Failed> {
        for i in 0..self.vertices.len() {
            if !self.vertices[i].alive {
                continue;
            }
            let vertex = self.vertices[i];
            let velocity = self.velocity_between(vertex.left, vertex.right)?;
            if vertex.velocity != Some(velocity) {
                self.close(i);
                self.vertices[i].velocity = Some(velocity);
            }
        }
        Ok(())
    }

    /// The wavefront stops where it is: its stretches close the faces of their edges.
    fn stop(&mut self) {
        let alive: Vec<usize> = self.alive().collect();
        for &i in &alive {
            self.close(i);
        }
        for &i in &alive {
            let (vertex, after) = (self.vertices[i], self.vertices[self.vertices[i].next]);
            // The edge after `i`, its face on its inner side: walked back, from its end to its start.
            self.stopped.push((vertex.right, after.node, vertex.node));
        }
        for i in alive {
            self.vertices[i].alive = false;
        }
    }

    /// From now on, `change`'s edge moves at its speed: a new line where its line stands, the wavefront there the
    /// end of the old line's face and the start of the new one's.
    fn change(&mut self, change: Change) {
        let old = self.current[change.edge];
        let along: Vec<usize> = self
            .alive()
            .filter(|&i| self.vertices[i].right == old)
            .collect();
        if along.is_empty() {
            return;
        }
        for &i in &along {
            self.close(i);
            let next = self.vertices[i].next;
            self.close(next);
        }
        let line = self.lines[old];
        let new = self.lines.len();
        self.lines.push(Line {
            offset: line.offset_at(self.time) - change.speed * self.time,
            speed: change.speed,
            since: self.time,
            ..line
        });
        self.current[change.edge] = new;
        for i in along {
            let (from, to) = (
                self.vertices[i].node,
                self.vertices[self.vertices[i].next].node,
            );
            self.stopped.push((old, to, from));
            self.starts.push((new, from, to));
            self.vertices[i].right = new;
            let next = self.vertices[i].next;
            self.vertices[next].left = new;
        }
    }

    /// Its faces and lines, once it has stopped or closed.
    fn banded(&self) -> Banded {
        Banded {
            faces: self.faces(),
            lines: self
                .lines
                .iter()
                .map(|line| Swept {
                    edge: line.edge,
                    normal: line.normal,
                    offset: line.offset,
                    speed: line.speed,
                    since: line.since,
                })
                .collect(),
        }
    }

    /// Each line's faces, from the traces round it: where it starts (its own stretch of the polygon, or the wavefront
    /// where it took over), the traces of the vertices at its end walked forwards and those at its start backwards,
    /// the wavefront where it stopped.
    fn faces(&self) -> Vec<Vec<Vec<DVec2>>> {
        let lines = self.lines.len();
        let mut stretches: Vec<Vec<(usize, usize)>> = vec![Vec::new(); lines];
        for &(line, from, to) in &self.starts {
            stretches[line].push((from, to));
        }
        for arc in &self.arcs {
            stretches[arc.left].push((arc.from, arc.to));
            stretches[arc.right].push((arc.to, arc.from));
        }
        for &(edge, from, to) in &self.stopped {
            stretches[edge].push((from, to));
        }
        stretches
            .into_iter()
            .map(|stretches| {
                cycles(&stretches)
                    .into_iter()
                    .map(|cycle| {
                        let points: Vec<DVec2> = cycle.iter().map(|&k| self.nodes[k]).collect();
                        cleaned(points, SLACK * self.size)
                    })
                    .filter(|face| face.len() >= 3)
                    .collect()
            })
            .collect()
    }
}

/// The closed walks through `stretches` (from a node to a node), each stretch walked once, as the nodes they pass.
fn cycles(stretches: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut used = vec![false; stretches.len()];
    let mut cycles = Vec::new();
    for first in 0..stretches.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let (start, mut at) = stretches[first];
        let mut cycle = vec![start];
        while at != start {
            cycle.push(at);
            let Some(next) = (0..stretches.len()).find(|&k| !used[k] && stretches[k].0 == at)
            else {
                break;
            };
            used[next] = true;
            at = stretches[next].1;
        }
        // A face touching itself at a node (parted by a split, its two pieces meeting there) walks through it twice:
        // each loop through it a face of its own.
        let mut walked: Vec<usize> = Vec::new();
        for node in cycle {
            if let Some(at) = walked.iter().position(|&seen| seen == node) {
                cycles.push(walked.split_off(at));
            }
            walked.push(node);
        }
        cycles.push(walked);
    }
    cycles
}

/// `points` without points repeated (within `slack`) nor spikes, where the outline runs back along itself (an edge
/// waiting while its neighbour's vertex slides along it).
fn cleaned(mut points: Vec<DVec2>, slack: f64) -> Vec<DVec2> {
    loop {
        let n = points.len();
        if n < 3 {
            return points;
        }
        let repeated = (0..n).find(|&k| points[k].distance(points[(k + 1) % n]) <= slack);
        if let Some(k) = repeated {
            points.remove(k);
            continue;
        }
        let spike = (0..n).find(|&k| {
            let (before, at, after) = (points[(k + n - 1) % n], points[k], points[(k + 1) % n]);
            let (into, out) = (at - before, after - at);
            into.dot(out) < 0.0
                && into.perp_dot(out).abs() <= slack * (into.length() + out.length())
        });
        match spike {
            Some(k) => {
                points.remove(k);
            }
            None => return points,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{Failed, skeleton};
    use crate::plan::shapes::{signed_area, union};

    fn points(corners: &[[f64; 2]]) -> Vec<DVec2> {
        corners.iter().map(|&c| DVec2::from(c)).collect()
    }

    /// Each edge's swept area; and checks the faces tile `polygon` once.
    fn areas(polygon: &[DVec2], faces: &[Vec<Vec<DVec2>>]) -> Vec<f64> {
        let all: Vec<Vec<DVec2>> = faces.iter().flatten().cloned().collect();
        let sum: f64 = all.iter().map(|f| signed_area(f)).sum();
        let covered: f64 = union(&all).iter().map(crate::plan::Shape::area).sum();
        let area = signed_area(polygon);
        assert!(
            (sum - area).abs() < 1e-9 * area,
            "{sum} m² of faces over {area} m²"
        );
        assert!(
            (covered - area).abs() < 1e-9 * area,
            "{covered} m² covered of {area} m²"
        );
        faces
            .iter()
            .map(|f| f.iter().map(|f| signed_area(f)).sum())
            .collect()
    }

    #[test]
    fn a_square_s_faces_are_four_triangles_meeting_in_its_middle() {
        let square = points(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
        let faces = skeleton(&square, &[1.0; 4], None).expect("a square");
        for face in &faces {
            assert_eq!(face.len(), 1);
            assert_eq!(face[0].len(), 3, "{face:?}");
            assert!(face[0].iter().any(|p| p.distance(DVec2::splat(2.0)) < 1e-9));
        }
        assert_eq!(areas(&square, &faces), [4.0; 4]);
    }

    #[test]
    fn a_rectangle_between_two_still_edges_is_two_faces_meeting_at_a_ridge() {
        let rectangle = points(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]);
        let faces = skeleton(&rectangle, &[1.0, 0.0, 1.0, 0.0], None).expect("a gable roof");
        assert!(faces[1].is_empty() && faces[3].is_empty());
        for k in [0, 2] {
            let face = &faces[k][0];
            assert!(face.iter().any(|p| p.distance(DVec2::new(0.0, 2.0)) < 1e-9));
            assert!(face.iter().any(|p| p.distance(DVec2::new(6.0, 2.0)) < 1e-9));
        }
        assert_eq!(areas(&rectangle, &faces), [12.0, 0.0, 12.0, 0.0]);
    }

    #[test]
    fn edges_of_different_speeds_meet_where_their_lines_do() {
        // The bottom edge twice as fast as the top: the ridge 4 m up a 6 m rectangle between still ends.
        let rectangle = points(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let faces = skeleton(&rectangle, &[2.0, 0.0, 1.0, 0.0], None).expect("two speeds");
        assert!(
            faces[0][0]
                .iter()
                .any(|p| p.distance(DVec2::new(0.0, 4.0)) < 1e-9)
        );
        assert_eq!(areas(&rectangle, &faces), [40.0, 0.0, 20.0, 0.0]);
    }

    #[test]
    fn a_vertex_running_into_an_edge_parts_the_wavefront() {
        // A T: its stem's top corners are reflex, the bar's bottom edges split as the stem's sides run into them; each
        // edge's face covers what its line swept first.
        let tee = points(&[
            [4.0, 0.0],
            [6.0, 0.0],
            [6.0, 6.0],
            [10.0, 6.0],
            [10.0, 8.0],
            [0.0, 8.0],
            [0.0, 6.0],
            [4.0, 6.0],
        ]);
        let faces = skeleton(&tee, &[1.0; 8], None).expect("a T");
        let swept = areas(&tee, &faces);
        // The bar's top edge sweeps a trapezium 1 m deep: 10 m long at the eaves, 8 m at its ridge line.
        assert!((swept[4] - 9.0).abs() < 1e-9, "{swept:?}");
    }

    #[test]
    fn two_vertices_meeting_head_on_part_the_wavefront_at_once() {
        // Two notches facing each other across a waist 2 m wide: their reflex corners meet in the middle (a vertex
        // event), the wavefront parting into two squares.
        let waist = points(&[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 1.0],
            [3.0, 2.0],
            [4.0, 3.0],
            [4.0, 4.0],
            [0.0, 4.0],
            [0.0, 3.0],
            [1.0, 2.0],
            [0.0, 1.0],
        ]);
        let faces = skeleton(&waist, &[1.0; 10], None).expect("a waist");
        areas(&waist, &faces);
        let gathered: Vec<DVec2> = faces.iter().flatten().flatten().copied().collect();
        assert!(
            gathered
                .iter()
                .any(|p| p.distance(DVec2::new(2.0, 2.0)) < 1e-9)
        );
    }

    #[test]
    fn edges_that_never_move_round_a_part_leave_it_unbounded() {
        let square = points(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
        assert_eq!(skeleton(&square, &[0.0; 4], None), Err(Failed::Unbounded));
    }

    #[test]
    fn edges_in_line_part_square_to_them_or_are_refused() {
        // A point in the middle of the bottom edge: the two halves move together, their faces parted square to them;
        // moving at different speeds, no skeleton is defined.
        let split = points(&[[0.0, 0.0], [3.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]);
        let faces = skeleton(&split, &[1.0; 5], None).expect("in line");
        let swept = areas(&split, &faces);
        assert!((swept[0] - swept[1]).abs() < 1e-9, "{swept:?}");
        assert_eq!(
            skeleton(&split, &[1.0, 2.0, 1.0, 1.0, 1.0], None),
            Err(Failed::Degenerate)
        );
    }

    #[test]
    fn a_polygon_walked_clockwise_grows_until_it_stops() {
        // A square walked the other way: its edges move out, 1 m by the stop, each sweeping a trapezium.
        let square = points(&[[0.0, 0.0], [0.0, 4.0], [4.0, 4.0], [4.0, 0.0]]);
        let faces = skeleton(&square, &[1.0; 4], Some(1.0)).expect("grown");
        for face in &faces {
            assert_eq!(face.len(), 1);
            assert!((signed_area(&face[0]) - 5.0).abs() < 1e-9, "{face:?}");
        }
    }
}
