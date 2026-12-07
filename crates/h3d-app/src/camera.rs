//! The two ways the app looks at a house: an orbit camera for the 3D view and a plan view seen from above.
//!
//! The model is in metres, `z` up (`docs/lh3d-format.md`); screen offsets are in egui points, `y` down.

use glam::{Mat4, Vec2, Vec3};

/// An orbit camera around a target, `z` up.
#[derive(Debug, Clone, PartialEq)]
pub struct Orbit {
    /// The point the camera turns around and looks at.
    pub target: Vec3,
    /// Angle around `z`, radians.
    pub yaw: f32,
    /// Angle above the floor, radians, kept between grazing and straight down.
    pub pitch: f32,
    /// Distance from the target, metres.
    pub distance: f32,
    /// Vertical field of view, radians.
    pub fov: f32,
}

/// How far one point of drag turns the orbit camera, radians.
const RADIANS_PER_POINT: f32 = 0.006;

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

    /// A three-quarter view of the box from `low` to `high` (metres), whole with a margin in a view `aspect` times
    /// wider than tall.
    #[must_use]
    pub fn fitting(low: Vec3, high: Vec3, aspect: f32) -> Self {
        let mut orbit = Self::looking_at(Vec2::ZERO);
        orbit.target = (low + high) / 2.0;
        let radius = ((high - low).length() / 2.0).max(1.0);
        // The narrower of the two half-angles: the vertical field, or the horizontal one a narrow view gives.
        let half = (orbit.fov / 2.0).min(((orbit.fov / 2.0).tan() * aspect.max(0.01)).atan());
        orbit.distance = (radius / half.sin() * 1.1).clamp(1.0, 200.0);
        orbit
    }

    /// Turns the camera by a drag of `delta` points.
    pub fn rotate(&mut self, delta: Vec2) {
        self.yaw -= delta.x * RADIANS_PER_POINT;
        self.pitch = (self.pitch + delta.y * RADIANS_PER_POINT).clamp(0.05, 1.5);
    }

    /// Moves towards the target by `factor` (above 1 zooms in), as a pinch or a wheel gives it.
    pub fn zoom(&mut self, factor: f32) {
        if factor > 0.0 {
            self.distance = (self.distance / factor).clamp(1.0, 200.0);
        }
    }

    /// Slides the target with a drag of `delta` points in a view `viewport_height` points high, so that the point
    /// under the finger stays under it.
    pub fn pan(&mut self, delta: Vec2, viewport_height: f32) {
        let metres_per_point =
            2.0 * self.distance * (self.fov / 2.0).tan() / viewport_height.max(1.0);
        let forward = (self.target - self.eye()).normalize_or_zero();
        let right = forward.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(forward);
        self.target += (-right * delta.x + up * delta.y) * metres_per_point;
    }

    /// The camera's position.
    #[must_use]
    pub fn eye(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        self.target + Vec3::new(cos_pitch * cos_yaw, cos_pitch * sin_yaw, sin_pitch) * self.distance
    }

    /// The view-projection matrix for a viewport of the given aspect ratio, with `wgpu`'s depth range
    /// (`[0, 1]`, the DirectX convention in glam's terms).
    #[must_use]
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        let view = glam::camera::rh::view::look_at_mat4(self.eye(), self.target, Vec3::Z);
        let projection =
            glam::camera::rh::proj::directx::perspective(self.fov, aspect.max(0.01), 0.1, 500.0);
        projection * view
    }
}

/// A plan view: the floor seen from above, `scale` points per metre around `centre`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanView {
    /// The model point at the middle of the view.
    pub centre: Vec2,
    /// Points per metre.
    pub scale: f32,
}

impl PlanView {
    /// A view of `centre` at a scale that shows about 12 m across `width` points.
    #[must_use]
    pub fn new(centre: Vec2, width: f32) -> Self {
        Self {
            centre,
            scale: (width / 12.0).max(1.0),
        }
    }

    /// A view showing the box from `low` to `high` whole, with a margin, in a view of `size` points.
    #[must_use]
    pub fn fitting(low: Vec2, high: Vec2, size: Vec2) -> Self {
        let extent = (high - low).max(Vec2::splat(1.0));
        let scale = (size.x / extent.x).min(size.y / extent.y) * 0.9;
        Self {
            centre: (low + high) / 2.0,
            scale: scale.clamp(2.0, 2000.0),
        }
    }

    /// Model point → offset from the view's centre, points.
    #[must_use]
    pub fn to_screen(&self, point: Vec2) -> Vec2 {
        let offset = (point - self.centre) * self.scale;
        Vec2::new(offset.x, -offset.y)
    }

    /// Offset from the view's centre, points → model point.
    #[must_use]
    pub fn to_model(&self, offset: Vec2) -> Vec2 {
        self.centre + Vec2::new(offset.x, -offset.y) / self.scale
    }

    /// Slides the view with a drag of `delta` points.
    pub fn pan(&mut self, delta: Vec2) {
        self.centre -= Vec2::new(delta.x, -delta.y) / self.scale;
    }

    /// Zooms by `factor` (above 1 zooms in), keeping the model point under `anchor` (an offset from the view's
    /// centre) where it is.
    pub fn zoom_at(&mut self, anchor: Vec2, factor: f32) {
        if factor <= 0.0 {
            return;
        }
        let fixed = self.to_model(anchor);
        self.scale = (self.scale * factor).clamp(2.0, 2000.0);
        self.centre += fixed - self.to_model(anchor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_zoom_keeps_the_anchor_fixed() {
        let mut view = PlanView::new(Vec2::new(4.5, 3.5), 600.0);
        let anchor = Vec2::new(120.0, -40.0);
        let before = view.to_model(anchor);
        view.zoom_at(anchor, 1.7);
        assert!(view.to_model(anchor).distance(before) < 1e-4);
    }

    #[test]
    fn a_plan_fits_its_box() {
        let view = PlanView::fitting(
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 10.0),
            Vec2::new(400.0, 400.0),
        );
        assert_eq!(view.centre, Vec2::new(10.0, 5.0));
        // 20 m across 400 points, with a tenth to spare.
        assert!((view.scale - 18.0).abs() < 1e-4);
    }

    #[test]
    fn plan_round_trip() {
        let view = PlanView::new(Vec2::new(1.0, 2.0), 300.0);
        let point = Vec2::new(3.0, -1.5);
        assert!(view.to_model(view.to_screen(point)).distance(point) < 1e-5);
    }

    #[test]
    fn plan_pan_follows_the_finger() {
        let mut view = PlanView::new(Vec2::ZERO, 600.0);
        let point = Vec2::new(2.0, 1.0);
        let before = view.to_screen(point);
        view.pan(Vec2::new(30.0, -12.0));
        assert!((view.to_screen(point) - before - Vec2::new(30.0, -12.0)).length() < 1e-3);
    }

    #[test]
    fn orbit_pitch_stays_above_the_floor() {
        let mut orbit = Orbit::looking_at(Vec2::ZERO);
        orbit.rotate(Vec2::new(0.0, -10_000.0));
        assert!(orbit.eye().z > orbit.target.z);
    }

    #[test]
    fn a_fitted_orbit_sees_its_whole_box() {
        let (low, high) = (Vec3::new(-2.0, 1.0, 0.0), Vec3::new(14.0, 11.0, 9.0));
        // Wide, square and narrow views: an iPad held either way beside the plan.
        for aspect in [2.0, 1.0, 0.5] {
            let orbit = Orbit::fitting(low, high, aspect);
            for x in [low.x, high.x] {
                for y in [low.y, high.y] {
                    for z in [low.z, high.z] {
                        let clip = orbit.view_projection(aspect) * Vec3::new(x, y, z).extend(1.0);
                        let ndc = clip.truncate() / clip.w;
                        assert!(
                            ndc.x.abs() < 1.0 && ndc.y.abs() < 1.0,
                            "{aspect}: {x} {y} {z} at {ndc}"
                        );
                        assert!((0.0..=1.0).contains(&ndc.z));
                    }
                }
            }
        }
    }

    #[test]
    fn orbit_target_projects_to_the_centre() {
        let orbit = Orbit::looking_at(Vec2::new(4.0, 3.0));
        let clip = orbit.view_projection(1.5) * orbit.target.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1e-4 && ndc.y.abs() < 1e-4);
        assert!((0.0..=1.0).contains(&ndc.z));
    }
}
