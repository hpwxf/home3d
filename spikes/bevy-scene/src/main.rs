//! Lot-0c spike, Bevy side (journal/D-002): a side panel with `bevy_egui`, a perspective camera for the 3D view
//! and an orthographic one looking down for the plan, both on the walls of `spike_scene`.
//!
//! Bevy is `y` up, the model `z` up: `to_bevy` converts at the edge.

// Bevy systems take their parameters by value and spell their queries' types in full: that is the ECS's calling
// convention, not a choice this code could make otherwise.
#![allow(clippy::needless_pass_by_value, clippy::type_complexity)]

use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraOutputMode, ScalingMode, Viewport};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::light::GlobalAmbientLight;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::BlendState;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::PrimaryWindow;
use bevy::winit::{UpdateMode, WinitSettings};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext, egui,
};
use spike_scene::{FrameStats, MeshData, Orbit, PlanView, Wall};

/// Model (`z` up) → Bevy (`y` up), keeping the frame right-handed.
fn to_bevy(point: [f32; 3]) -> Vec3 {
    Vec3::new(point[0], point[2], -point[1])
}

fn glam_to_bevy(point: glam::Vec3) -> Vec3 {
    to_bevy(point.to_array())
}

fn bevy_mesh(data: &MeshData) -> Mesh {
    let positions: Vec<[f32; 3]> = data
        .positions
        .iter()
        .map(|&p| to_bevy(p).to_array())
        .collect();
    let normals: Vec<[f32; 3]> = data
        .normals
        .iter()
        .map(|&n| to_bevy(n).to_array())
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(data.indices.clone()))
}

/// Where each view sits in the window, logical pixels, as the side panel left it.
#[derive(Debug, Clone, Copy, Default)]
struct Area {
    min: Vec2,
    max: Vec2,
}

impl Area {
    fn contains(self, point: Vec2) -> bool {
        point.cmpge(self.min).all() && point.cmplt(self.max).all()
    }

    fn size(self) -> Vec2 {
        self.max - self.min
    }

    fn centre(self) -> Vec2 {
        (self.min + self.max) / 2.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Scene,
    Plan,
}

// Independent flags of a throwaway spike; a state machine would hide nothing.
#[allow(clippy::struct_excessive_bools)]
#[derive(Resource, Debug)]
struct Spike {
    walls: Vec<Wall>,
    selected: Option<usize>,
    orbit: Orbit,
    plan: PlanView,
    scene_area: Area,
    plan_area: Area,
    /// The view a mouse drag started in.
    dragging: Option<View>,
    /// How far the current mouse drag went, to tell a click from a drag.
    drag_distance: f32,
    stats: FrameStats,
    last_frame_ms: Option<f64>,
    first_frame_ms: Option<f64>,
    continuous: bool,
    walls_changed: bool,
    selection_changed: bool,
    /// Whether the plan view still follows its area's size: the canvas takes its size over the first frames,
    /// and a rotated tablet changes it; the first pan or zoom stops it.
    plan_auto_fit: bool,
}

#[derive(Component, Debug)]
struct WallIndex(usize);

#[derive(Component, Debug)]
struct SceneCamera;

#[derive(Component, Debug)]
struct PlanCamera;

#[derive(Resource, Debug)]
struct Materials {
    wall: Handle<StandardMaterial>,
    selected: Handle<StandardMaterial>,
}

fn main() {
    spike_scene::mark_start();
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.96, 0.96, 0.94)))
        .insert_resource(GlobalAmbientLight {
            brightness: 600.0,
            ..default()
        })
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "home3d spike — Bevy".into(),
                canvas: Some("#canvas".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .add_systems(Startup, setup)
        .add_systems(EguiPrimaryContextPass, side_panel)
        .add_systems(
            Update,
            (time_frame, input, apply_changes, place_cameras).chain(),
        )
        .run();
}

fn setup(
    mut commands: Commands<'_, '_>,
    mut egui_settings: ResMut<'_, EguiGlobalSettings>,
    mut meshes: ResMut<'_, Assets<Mesh>>,
    mut materials: ResMut<'_, Assets<StandardMaterial>>,
) {
    egui_settings.auto_create_primary_context = false;
    let walls = spike_scene::sample_house();
    let centre = spike_scene::centre(&walls);

    let wall = materials.add(StandardMaterial {
        base_color: Color::srgb(0.92, 0.9, 0.86),
        perceptual_roughness: 0.9,
        ..default()
    });
    let selected = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.55, 0.2),
        perceptual_roughness: 0.9,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(bevy_mesh(&spike_scene::floor_mesh(&walls)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.57, 0.52),
            perceptual_roughness: 1.0,
            ..default()
        })),
    ));
    for (index, data) in walls.iter().map(Wall::mesh).enumerate() {
        commands.spawn((
            Mesh3d(meshes.add(bevy_mesh(&data))),
            MeshMaterial3d(wall.clone()),
            WallIndex(index),
        ));
    }
    commands.insert_resource(Materials { wall, selected });

    commands.spawn((
        DirectionalLight {
            illuminance: 6000.0,
            ..default()
        },
        Transform::from_translation(glam_to_bevy(glam::Vec3::new(0.4, -0.6, 0.8)))
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        SceneCamera,
        Camera3d::default(),
        Camera {
            order: 0,
            ..default()
        },
    ));
    commands.spawn((
        PlanCamera,
        Camera3d::default(),
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Projection::Orthographic(OrthographicProjection::default_3d()),
    ));
    // egui gets a camera of its own over the whole window, drawing nothing of the scene.
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 2,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));

    commands.insert_resource(Spike {
        orbit: Orbit::looking_at(centre),
        plan: PlanView::new(centre, 600.0),
        walls,
        selected: None,
        scene_area: Area::default(),
        plan_area: Area::default(),
        dragging: None,
        drag_distance: 0.0,
        stats: FrameStats::default(),
        last_frame_ms: None,
        first_frame_ms: None,
        continuous: true,
        walls_changed: false,
        selection_changed: false,
        plan_auto_fit: true,
    });
}

fn time_frame(mut spike: ResMut<'_, Spike>, adapter: Option<Res<'_, RenderAdapterInfo>>) {
    let now = spike_scene::since_start_ms();
    if spike.first_frame_ms.is_none() {
        spike.first_frame_ms = Some(now);
        let backend = adapter.map_or_else(
            || "unknown".to_owned(),
            |info| format!("{:?}", info.backend),
        );
        spike_scene::log(&format!(
            "bevy spike: first frame at {now:.0} ms ({backend})"
        ));
    }
    if let Some(last) = spike.last_frame_ms {
        spike.stats.push((now - last) as f32);
    }
    spike.last_frame_ms = Some(now);
}

fn side_panel(
    mut contexts: EguiContexts<'_, '_>,
    mut spike: ResMut<'_, Spike>,
    mut winit: ResMut<'_, WinitSettings>,
    adapter: Option<Res<'_, RenderAdapterInfo>>,
    window: Single<'_, '_, &Window, With<PrimaryWindow>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut root = egui::Ui::new(
        ctx.clone(),
        "root".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    let spike = &mut *spike;
    let panel = egui::Panel::left("side")
        .exact_size(250.0)
        .resizable(false)
        .show(&mut root, |ui| {
            ui.heading("home3d — Bevy");
            if let Some(info) = &adapter {
                ui.label(format!("{:?} — {}", info.backend, info.name));
            }
            if let Some(first) = spike.first_frame_ms {
                ui.label(format!("first frame: {first:.0} ms"));
            }
            let mean = spike.stats.mean();
            ui.label(format!(
                "frame: {mean:.1} ms mean, {:.1} ms p95 ({:.0} fps)",
                spike.stats.p95(),
                if mean > 0.0 { 1000.0 / mean } else { 0.0 }
            ));
            if ui
                .checkbox(&mut spike.continuous, "redraw continuously")
                .changed()
            {
                winit.focused_mode = if spike.continuous {
                    UpdateMode::Continuous
                } else {
                    UpdateMode::reactive(Duration::from_secs(5))
                };
            }
            if ui.button("reset views").clicked() {
                let centre = spike_scene::centre(&spike.walls);
                spike.orbit = Orbit::looking_at(centre);
                spike.plan = PlanView::new(centre, spike.plan_area.size().x);
                spike.plan_auto_fit = true;
            }
            ui.separator();
            ui.label("Walls");
            for (index, wall) in spike.walls.iter().enumerate() {
                let label = format!(
                    "wall {} — {:.2} m",
                    index + 1,
                    wall.start.distance(wall.end)
                );
                if ui
                    .selectable_label(spike.selected == Some(index), label)
                    .clicked()
                {
                    spike.selected = if spike.selected == Some(index) {
                        None
                    } else {
                        Some(index)
                    };
                    spike.selection_changed = true;
                }
            }
            if let Some(wall) = spike.selected.and_then(|index| spike.walls.get_mut(index)) {
                ui.separator();
                let thickness = ui
                    .add(egui::Slider::new(&mut wall.thickness, 0.05..=0.6).text("thickness (m)"));
                let height =
                    ui.add(egui::Slider::new(&mut wall.height, 1.0..=4.0).text("height (m)"));
                spike.walls_changed |= thickness.changed() || height.changed();
            }
        });

    // The rest of the window, split like the egui spike: side by side, or stacked when taller than wide.
    let left = panel.response.rect.width();
    let size = window.size();
    let min = Vec2::new(left, 0.0);
    let rest = size - min;
    let (first, second) = if rest.x >= rest.y {
        let middle = min.x + rest.x / 2.0;
        (
            Area {
                min,
                max: Vec2::new(middle, size.y),
            },
            Area {
                min: Vec2::new(middle, 0.0),
                max: size,
            },
        )
    } else {
        let middle = rest.y / 2.0;
        (
            Area {
                min,
                max: Vec2::new(size.x, middle),
            },
            Area {
                min: Vec2::new(left, middle),
                max: size,
            },
        )
    };
    let resized = (spike.plan_area.size() - second.size()).abs().max_element() > 1.0;
    spike.scene_area = first;
    spike.plan_area = second;
    if spike.plan_auto_fit && resized && second.size().x > 50.0 {
        spike.plan = PlanView::new(spike_scene::centre(&spike.walls), second.size().x);
    }
    Ok(())
}

/// Mouse and touch: one finger or the left button orbits the 3D view and pans the plan; two fingers pinch and
/// pan both; the wheel zooms; a click or a tap on the plan selects a wall.
fn input(
    mut spike: ResMut<'_, Spike>,
    buttons: Res<'_, ButtonInput<MouseButton>>,
    motion: Res<'_, AccumulatedMouseMotion>,
    scroll: Res<'_, AccumulatedMouseScroll>,
    touches: Res<'_, Touches>,
    window: Single<'_, '_, &Window, With<PrimaryWindow>>,
) {
    let spike = &mut *spike;
    let plan_before = spike.plan.clone();
    let view_at = |spike: &Spike, point: Vec2| {
        if spike.scene_area.contains(point) {
            Some(View::Scene)
        } else if spike.plan_area.contains(point) {
            Some(View::Plan)
        } else {
            None
        }
    };
    let mut tap = None;

    // Touch first; a touch also moves Bevy's cursor on some platforms, so the mouse is ignored meanwhile.
    let active: Vec<&bevy::input::touch::Touch> = touches.iter().collect();
    match active.as_slice() {
        [one] => {
            let delta = to_glam(one.delta());
            match view_at(spike, one.start_position()) {
                Some(View::Scene) => spike.orbit.rotate(delta),
                Some(View::Plan) => spike.plan.pan(delta),
                None => {}
            }
        }
        [a, b, ..] => {
            let (now_a, now_b) = (a.position(), b.position());
            let (was_a, was_b) = (a.previous_position(), b.previous_position());
            let zoom = now_a.distance(now_b) / was_a.distance(was_b).max(1.0);
            let centre = (now_a + now_b) / 2.0;
            let pan = to_glam(centre - (was_a + was_b) / 2.0);
            match view_at(spike, a.start_position()) {
                Some(View::Scene) => {
                    spike.orbit.zoom(zoom);
                    spike.orbit.pan(pan, spike.scene_area.size().y);
                }
                Some(View::Plan) => {
                    spike.plan.pan(pan);
                    let anchor = to_glam(centre - spike.plan_area.centre());
                    spike.plan.zoom_at(anchor, zoom);
                }
                None => {}
            }
        }
        [] => {}
    }
    for touch in touches.iter_just_released() {
        if touch.start_position().distance(touch.position()) < 10.0 {
            tap = Some(touch.position());
        }
    }

    if active.is_empty() {
        let cursor = window.cursor_position();
        if buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right) {
            spike.dragging = cursor.and_then(|point| view_at(spike, point));
            spike.drag_distance = 0.0;
        }
        let delta = to_glam(motion.delta);
        if buttons.pressed(MouseButton::Left) || buttons.pressed(MouseButton::Right) {
            spike.drag_distance += delta.length();
            let height = spike.scene_area.size().y;
            match (spike.dragging, buttons.pressed(MouseButton::Left)) {
                (Some(View::Scene), true) => spike.orbit.rotate(delta),
                (Some(View::Scene), false) => spike.orbit.pan(delta, height),
                (Some(View::Plan), _) => spike.plan.pan(delta),
                (None, _) => {}
            }
        }
        if buttons.just_released(MouseButton::Left) && spike.drag_distance < 4.0 {
            tap = cursor;
        }
        let lines = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y * 0.15,
            MouseScrollUnit::Pixel => scroll.delta.y * 0.002,
        };
        if lines != 0.0 {
            let factor = lines.exp();
            match cursor.and_then(|point| view_at(spike, point)) {
                Some(View::Scene) => spike.orbit.zoom(factor),
                Some(View::Plan) => {
                    let anchor = to_glam(cursor.unwrap_or_default() - spike.plan_area.centre());
                    spike.plan.zoom_at(anchor, factor);
                }
                None => {}
            }
        }
    }

    if spike.plan != plan_before {
        spike.plan_auto_fit = false;
    }
    if let Some(point) = tap.filter(|&point| spike.plan_area.contains(point)) {
        let model = spike
            .plan
            .to_model(to_glam(point - spike.plan_area.centre()));
        spike.selected = spike_scene::pick_wall(&spike.walls, model, 6.0 / spike.plan.scale);
        spike.selection_changed = true;
    }
}

fn to_glam(vector: Vec2) -> glam::Vec2 {
    glam::Vec2::new(vector.x, vector.y)
}

/// Pushes wall edits and the selection to the meshes and materials.
fn apply_changes(
    mut spike: ResMut<'_, Spike>,
    materials: Res<'_, Materials>,
    mut meshes: ResMut<'_, Assets<Mesh>>,
    mut walls: Query<'_, '_, (&WallIndex, &Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if !spike.walls_changed && !spike.selection_changed {
        return;
    }
    for (index, mesh, mut material) in &mut walls {
        if spike.walls_changed
            && Some(index.0) == spike.selected
            && let Some(mut target) = meshes.get_mut(&mesh.0)
        {
            *target = bevy_mesh(&spike.walls[index.0].mesh());
        }
        let wanted = if spike.selected == Some(index.0) {
            &materials.selected
        } else {
            &materials.wall
        };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
    spike.walls_changed = false;
    spike.selection_changed = false;
}

/// Gives each camera its viewport and its pose from the orbit and the plan view.
fn place_cameras(
    spike: Res<'_, Spike>,
    window: Single<'_, '_, &Window, With<PrimaryWindow>>,
    mut scene: Single<
        '_,
        '_,
        (&mut Camera, &mut Transform, &mut Projection),
        (With<SceneCamera>, Without<PlanCamera>),
    >,
    mut plan: Single<
        '_,
        '_,
        (&mut Camera, &mut Transform, &mut Projection),
        (With<PlanCamera>, Without<SceneCamera>),
    >,
) {
    let scale = window.scale_factor();
    let viewport = |area: Area| {
        let position = (area.min * scale).as_uvec2();
        let size = ((area.size() * scale).as_uvec2()).max(UVec2::ONE);
        Viewport {
            physical_position: position,
            physical_size: size,
            ..default()
        }
    };
    if spike.scene_area.size().min_element() < 1.0 {
        return;
    }

    let (camera, transform, projection) = &mut *scene;
    camera.viewport = Some(viewport(spike.scene_area));
    **transform = Transform::from_translation(glam_to_bevy(spike.orbit.eye()))
        .looking_at(glam_to_bevy(spike.orbit.target), Vec3::Y);
    if let Projection::Perspective(perspective) = &mut **projection {
        perspective.fov = spike.orbit.fov;
    }

    let (camera, transform, projection) = &mut *plan;
    camera.viewport = Some(viewport(spike.plan_area));
    let centre = spike.plan.centre;
    **transform = Transform::from_translation(Vec3::new(centre.x, 50.0, -centre.y))
        .looking_at(Vec3::new(centre.x, 0.0, -centre.y), Vec3::NEG_Z);
    if let Projection::Orthographic(orthographic) = &mut **projection {
        orthographic.scaling_mode = ScalingMode::FixedVertical {
            viewport_height: spike.plan_area.size().y / spike.plan.scale,
        };
        orthographic.far = 100.0;
    }
}
