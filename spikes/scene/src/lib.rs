//! The framework-free half of the lot-0c spike (journal/D-002).
//!
//! Both front ends draw the same walls, move their cameras with the same rules and report the same timings, so
//! that what differs between them is the framework alone. The model is in metres, `z` up, as Live Home 3D's
//! (`docs/lh3d-format.md`); a front end with another convention converts at its edge.

use glam::{Mat4, Vec2, Vec3};

/// A straight wall: an axis on the floor, a thickness across it and a height above it.
#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub start: Vec2,
    pub end: Vec2,
    pub thickness: f32,
    pub height: f32,
}

/// A synthetic two-room house, 9 m by 7 m: never the user's own, the repository being public.
#[must_use]
pub fn sample_house() -> Vec<Wall> {
    let outer = |start: [f32; 2], end: [f32; 2]| Wall {
        start: start.into(),
        end: end.into(),
        thickness: 0.25,
        height: 2.6,
    };
    let inner = |start: [f32; 2], end: [f32; 2]| Wall {
        thickness: 0.1,
        ..outer(start, end)
    };
    vec![
        outer([0.0, 0.0], [9.0, 0.0]),
        outer([9.0, 0.0], [9.0, 7.0]),
        outer([9.0, 7.0], [0.0, 7.0]),
        outer([0.0, 7.0], [0.0, 0.0]),
        inner([4.0, 0.0], [4.0, 7.0]),
        inner([4.0, 3.5], [9.0, 3.5]),
    ]
}

/// The centre of the walls' bounding box, where the cameras start looking.
#[must_use]
pub fn centre(walls: &[Wall]) -> Vec2 {
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    for wall in walls {
        for corner in wall.footprint() {
            min = min.min(corner);
            max = max.max(corner);
        }
    }
    if min.x > max.x {
        Vec2::ZERO
    } else {
        (min + max) / 2.0
    }
}

/// An indexed triangle mesh with flat normals, in the model's frame (`z` up).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl MeshData {
    /// Appends a quad whose corners are given counter-clockwise seen from outside.
    fn quad(&mut self, corners: [Vec3; 4]) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or_zero();
        let base = u32::try_from(self.positions.len())
            .expect("a spike mesh stays far below u32::MAX vertices");
        for corner in corners {
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

impl Wall {
    /// The unit vector across the wall, to the left of its axis.
    fn across(&self) -> Vec2 {
        (self.end - self.start).normalize_or_zero().perp()
    }

    /// The four corners of the wall's footprint, counter-clockwise when the wall runs left to right.
    #[must_use]
    pub fn footprint(&self) -> [Vec2; 4] {
        let half = self.across() * (self.thickness / 2.0);
        [
            self.start - half,
            self.end - half,
            self.end + half,
            self.start + half,
        ]
    }

    /// Whether a point of the floor lies on the wall, within `tolerance` metres of its faces.
    #[must_use]
    pub fn contains(&self, point: Vec2, tolerance: f32) -> bool {
        let axis = self.end - self.start;
        let along = (point - self.start).dot(axis) / axis.length_squared().max(f32::EPSILON);
        let nearest = self.start + axis * along.clamp(0.0, 1.0);
        point.distance(nearest) <= self.thickness / 2.0 + tolerance
    }

    /// The wall as a closed box. Joins between walls are left as overlaps: the spike measures frameworks, not
    /// geometry.
    #[must_use]
    pub fn mesh(&self) -> MeshData {
        let [a, b, c, d] = self.footprint();
        let low = |p: Vec2| p.extend(0.0);
        let high = |p: Vec2| p.extend(self.height);
        let mut mesh = MeshData::default();
        mesh.quad([low(a), low(b), high(b), high(a)]);
        mesh.quad([low(b), low(c), high(c), high(b)]);
        mesh.quad([low(c), low(d), high(d), high(c)]);
        mesh.quad([low(d), low(a), high(a), high(d)]);
        mesh.quad([high(a), high(b), high(c), high(d)]);
        mesh.quad([low(d), low(c), low(b), low(a)]);
        mesh
    }
}

/// A floor under the walls' bounding box, a metre wider on each side, just below `z = 0` so that it never
/// fights with the walls' bottom faces.
#[must_use]
pub fn floor_mesh(walls: &[Wall]) -> MeshData {
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    for corner in walls.iter().flat_map(Wall::footprint) {
        min = min.min(corner);
        max = max.max(corner);
    }
    let mut mesh = MeshData::default();
    if min.x <= max.x {
        let (min, max) = (min - Vec2::ONE, max + Vec2::ONE);
        let z = -0.01;
        mesh.quad([
            Vec3::new(min.x, min.y, z),
            Vec3::new(max.x, min.y, z),
            Vec3::new(max.x, max.y, z),
            Vec3::new(min.x, max.y, z),
        ]);
    }
    mesh
}

/// The index of the wall under a point of the floor, the first one if walls overlap.
#[must_use]
pub fn pick_wall(walls: &[Wall], point: Vec2, tolerance: f32) -> Option<usize> {
    walls
        .iter()
        .position(|wall| wall.contains(point, tolerance))
}

/// An orbit camera around a target, `z` up.
#[derive(Debug, Clone, PartialEq)]
pub struct Orbit {
    pub target: Vec3,
    /// Angle around `z`, radians.
    pub yaw: f32,
    /// Angle above the floor, radians.
    pub pitch: f32,
    pub distance: f32,
    /// Vertical field of view, radians.
    pub fov: f32,
}

/// How far one pixel of drag turns the orbit camera, radians.
const RADIANS_PER_PIXEL: f32 = 0.006;

impl Orbit {
    /// A three-quarter view of a house centred on `centre`.
    #[must_use]
    pub fn looking_at(centre: Vec2) -> Self {
        Self {
            target: centre.extend(1.0),
            yaw: -2.2,
            pitch: 0.6,
            distance: 18.0,
            fov: 50_f32.to_radians(),
        }
    }

    /// Turns the camera by a drag of `delta` pixels.
    pub fn rotate(&mut self, delta: Vec2) {
        self.yaw -= delta.x * RADIANS_PER_PIXEL;
        self.pitch = (self.pitch + delta.y * RADIANS_PER_PIXEL).clamp(0.05, 1.5);
    }

    /// Moves towards the target by `factor` (above 1 zooms in), as a pinch or a wheel gives it.
    pub fn zoom(&mut self, factor: f32) {
        if factor > 0.0 {
            self.distance = (self.distance / factor).clamp(1.0, 200.0);
        }
    }

    /// Slides the target with a drag of `delta` pixels in a view `viewport_height` pixels high, so that the
    /// point under the finger stays under it.
    pub fn pan(&mut self, delta: Vec2, viewport_height: f32) {
        let metres_per_pixel =
            2.0 * self.distance * (self.fov / 2.0).tan() / viewport_height.max(1.0);
        let forward = (self.target - self.eye()).normalize_or_zero();
        let right = forward.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(forward);
        self.target += (-right * delta.x + up * delta.y) * metres_per_pixel;
    }

    /// The camera's position.
    #[must_use]
    pub fn eye(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        self.target + Vec3::new(cos_pitch * cos_yaw, cos_pitch * sin_yaw, sin_pitch) * self.distance
    }

    /// The view matrix, right-handed, `z` up.
    #[must_use]
    pub fn view(&self) -> Mat4 {
        glam::camera::rh::view::look_at_mat4(self.eye(), self.target, Vec3::Z)
    }

    /// The view-projection matrix for a viewport of the given aspect ratio, with wgpu's depth range.
    #[must_use]
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        glam::camera::rh::proj::directx::perspective(self.fov, aspect.max(0.01), 0.1, 500.0)
            * self.view()
    }
}

/// A plan view: the floor seen from above, `scale` pixels per metre around `centre`. Screen `y` points down,
/// the model's `y` up.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanView {
    pub centre: Vec2,
    pub scale: f32,
}

impl PlanView {
    /// A view of `centre` at a scale that shows about 12 m across `width` pixels.
    #[must_use]
    pub fn new(centre: Vec2, width: f32) -> Self {
        Self {
            centre,
            scale: (width / 12.0).max(1.0),
        }
    }

    /// Model point → pixel offset from the view's centre.
    #[must_use]
    pub fn to_screen(&self, point: Vec2) -> Vec2 {
        let offset = (point - self.centre) * self.scale;
        Vec2::new(offset.x, -offset.y)
    }

    /// Pixel offset from the view's centre → model point.
    #[must_use]
    pub fn to_model(&self, offset: Vec2) -> Vec2 {
        self.centre + Vec2::new(offset.x, -offset.y) / self.scale
    }

    /// Slides the view with a drag of `delta` pixels.
    pub fn pan(&mut self, delta: Vec2) {
        self.centre -= Vec2::new(delta.x, -delta.y) / self.scale;
    }

    /// Zooms by `factor` (above 1 zooms in), keeping the model point under `anchor` (an offset from the view's
    /// centre) fixed.
    pub fn zoom_at(&mut self, anchor: Vec2, factor: f32) {
        if factor <= 0.0 {
            return;
        }
        let fixed = self.to_model(anchor);
        self.scale = (self.scale * factor).clamp(2.0, 2000.0);
        self.centre += fixed - self.to_model(anchor);
    }
}

/// The last frames' durations, for a mean and a 95th percentile.
#[derive(Debug, Clone, Default)]
pub struct FrameStats {
    durations_ms: Vec<f32>,
    next: usize,
}

/// How many frames the statistics cover: two seconds at 60 Hz.
const WINDOW: usize = 120;

impl FrameStats {
    /// Records one frame's duration.
    pub fn push(&mut self, milliseconds: f32) {
        if self.durations_ms.len() < WINDOW {
            self.durations_ms.push(milliseconds);
        } else {
            self.durations_ms[self.next] = milliseconds;
        }
        self.next = (self.next + 1) % WINDOW;
    }

    /// The mean duration, milliseconds.
    #[must_use]
    pub fn mean(&self) -> f32 {
        if self.durations_ms.is_empty() {
            return 0.0;
        }
        self.durations_ms.iter().sum::<f32>() / self.durations_ms.len() as f32
    }

    /// The 95th percentile duration, milliseconds: what a stutter looks like.
    #[must_use]
    pub fn p95(&self) -> f32 {
        let mut sorted = self.durations_ms.clone();
        sorted.sort_by(f32::total_cmp);
        sorted
            .get((sorted.len() * 95 / 100).min(sorted.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0)
    }
}

pub use clock::{log, mark_start, since_start_ms};

#[cfg(not(target_arch = "wasm32"))]
mod clock {
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();

    /// Marks the process start; call it first in `main`.
    pub fn mark_start() {
        START.get_or_init(Instant::now);
    }

    /// Milliseconds since `mark_start`.
    #[must_use]
    pub fn since_start_ms() -> f64 {
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }

    /// A line on standard error.
    pub fn log(message: &str) {
        eprintln!("{message}");
    }
}

#[cfg(target_arch = "wasm32")]
mod clock {
    /// Nothing to do in a browser: time counts from the page's navigation start, download and compile included.
    pub fn mark_start() {}

    /// Milliseconds since the page's navigation started.
    #[must_use]
    pub fn since_start_ms() -> f64 {
        web_sys::window()
            .and_then(|window| window.performance())
            .map_or(0.0, |performance| performance.now())
    }

    /// A line on the browser console.
    pub fn log(message: &str) {
        web_sys::console::log_1(&message.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_box_has_six_faces() {
        let mesh = sample_house()[0].mesh();
        assert_eq!(mesh.positions.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
    }

    #[test]
    fn faces_point_outwards() {
        let wall = &sample_house()[0];
        let mesh = wall.mesh();
        let middle = ((wall.start + wall.end) / 2.0).extend(wall.height / 2.0);
        for face in mesh.indices.chunks(6) {
            let position = Vec3::from(mesh.positions[face[0] as usize]);
            let normal = Vec3::from(mesh.normals[face[0] as usize]);
            assert!(
                (position - middle).dot(normal) > 0.0,
                "face at {position} points inwards"
            );
        }
    }

    #[test]
    fn picking_finds_the_wall_under_the_point() {
        let walls = sample_house();
        assert_eq!(pick_wall(&walls, Vec2::new(4.5, 0.05), 0.0), Some(0));
        assert_eq!(pick_wall(&walls, Vec2::new(4.02, 5.0), 0.0), Some(4));
        assert_eq!(pick_wall(&walls, Vec2::new(2.0, 2.0), 0.1), None);
    }

    #[test]
    fn plan_zoom_keeps_the_anchor_fixed() {
        let mut view = PlanView::new(Vec2::new(4.5, 3.5), 600.0);
        let anchor = Vec2::new(120.0, -40.0);
        let before = view.to_model(anchor);
        view.zoom_at(anchor, 1.7);
        assert!(view.to_model(anchor).distance(before) < 1e-4);
    }

    #[test]
    fn plan_round_trip() {
        let view = PlanView::new(Vec2::new(1.0, 2.0), 300.0);
        let point = Vec2::new(3.0, -1.5);
        assert!(view.to_model(view.to_screen(point)).distance(point) < 1e-5);
    }

    #[test]
    fn orbit_pitch_stays_above_the_floor() {
        let mut orbit = Orbit::looking_at(Vec2::ZERO);
        orbit.rotate(Vec2::new(0.0, -10_000.0));
        assert!(orbit.eye().z > orbit.target.z);
    }

    #[test]
    fn p95_ignores_a_single_spike_in_a_long_run() {
        let mut stats = FrameStats::default();
        for _ in 0..119 {
            stats.push(16.0);
        }
        stats.push(100.0);
        assert!((stats.p95() - 16.0).abs() < f32::EPSILON);
        assert!(stats.mean() > 16.0);
    }
}
