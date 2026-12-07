//! Lot-0c spike, egui side (journal/D-002): a side panel, a 3D view drawn by our own `wgpu` pipeline, and a plan
//! view drawn with egui's painter, all on the walls of `spike_scene`.

mod renderer;

use std::sync::Arc;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};
use glam::Vec2;
use renderer::{SceneCallback, SceneMesh};
use spike_scene::{FrameStats, Orbit, PlanView, Wall};

struct SpikeApp {
    walls: Vec<Wall>,
    selected: Option<usize>,
    orbit: Orbit,
    plan: Option<PlanView>,
    /// The width the plan was last fitted to, while it still follows its area; `None` once the user moved it.
    plan_fit_width: Option<f32>,
    mesh: Arc<SceneMesh>,
    revision: u64,
    stats: FrameStats,
    last_frame_ms: Option<f64>,
    first_frame_ms: Option<f64>,
    continuous: bool,
    backend: String,
}

impl SpikeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let backend = cc.wgpu_render_state.as_ref().map_or_else(
            || "no wgpu".to_owned(),
            |state| {
                renderer::install(state);
                let info = state.adapter.get_info();
                format!("{:?} — {}", info.backend, info.name)
            },
        );
        let walls = spike_scene::sample_house();
        let orbit = Orbit::looking_at(spike_scene::centre(&walls));
        let mesh = Arc::new(SceneMesh::build(&walls, None, 0));
        Self {
            walls,
            selected: None,
            orbit,
            plan: None,
            plan_fit_width: Some(0.0),
            mesh,
            revision: 0,
            stats: FrameStats::default(),
            last_frame_ms: None,
            first_frame_ms: None,
            continuous: true,
            backend,
        }
    }

    /// Rebuilds the scene mesh after a change of walls or selection.
    fn rebuild(&mut self) {
        self.revision += 1;
        self.mesh = Arc::new(SceneMesh::build(&self.walls, self.selected, self.revision));
    }

    fn time_frame(&mut self) {
        let now = spike_scene::since_start_ms();
        if self.first_frame_ms.is_none() {
            self.first_frame_ms = Some(now);
            spike_scene::log(&format!(
                "egui spike: first frame at {now:.0} ms ({})",
                self.backend
            ));
        }
        if let Some(last) = self.last_frame_ms {
            self.stats.push((now - last) as f32);
        }
        self.last_frame_ms = Some(now);
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("home3d — egui");
        ui.label(&self.backend);
        if let Some(first) = self.first_frame_ms {
            ui.label(format!("first frame: {first:.0} ms"));
        }
        let mean = self.stats.mean();
        ui.label(format!(
            "frame: {mean:.1} ms mean, {:.1} ms p95 ({:.0} fps)",
            self.stats.p95(),
            if mean > 0.0 { 1000.0 / mean } else { 0.0 }
        ));
        ui.checkbox(&mut self.continuous, "redraw continuously");
        if ui.button("reset views").clicked() {
            self.orbit = Orbit::looking_at(spike_scene::centre(&self.walls));
            self.plan = None;
            self.plan_fit_width = Some(0.0);
        }
        ui.separator();
        ui.label("Walls");
        let mut changed = false;
        for (index, wall) in self.walls.iter().enumerate() {
            let label = format!(
                "wall {} — {:.2} m",
                index + 1,
                wall.start.distance(wall.end)
            );
            if ui
                .selectable_label(self.selected == Some(index), label)
                .clicked()
            {
                self.selected = if self.selected == Some(index) {
                    None
                } else {
                    Some(index)
                };
                changed = true;
            }
        }
        if let Some(wall) = self.selected.and_then(|index| self.walls.get_mut(index)) {
            ui.separator();
            changed |= ui
                .add(egui::Slider::new(&mut wall.thickness, 0.05..=0.6).text("thickness (m)"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut wall.height, 1.0..=4.0).text("height (m)"))
                .changed();
        }
        if changed {
            self.rebuild();
        }
    }

    fn view_3d(&mut self, ui: &egui::Ui, rect: Rect) {
        let response = ui.interact(rect, ui.scope_id().with("3d"), Sense::click_and_drag());
        if response.hovered() || response.dragged() {
            let (multi_touch, zoom, scroll) = ui.input(|input| {
                (
                    input.multi_touch(),
                    input.zoom_delta(),
                    input.smooth_scroll_delta(),
                )
            });
            if let Some(touch) = multi_touch {
                self.orbit.zoom(touch.zoom_delta);
                self.orbit
                    .pan(to_glam(touch.translation_delta), rect.height());
            } else {
                if response.dragged_by(egui::PointerButton::Primary) {
                    self.orbit.rotate(to_glam(response.drag_delta()));
                }
                if response.dragged_by(egui::PointerButton::Secondary)
                    || response.dragged_by(egui::PointerButton::Middle)
                {
                    self.orbit
                        .pan(to_glam(response.drag_delta()), rect.height());
                }
                self.orbit.zoom(zoom * (scroll.y * 0.002).exp());
            }
        }
        let callback = SceneCallback {
            view_projection: self.orbit.view_projection(rect.width() / rect.height()),
            mesh: Arc::clone(&self.mesh),
        };
        let painter = ui.painter_at(rect);
        painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
            rect, callback,
        ));
        painter.text(
            rect.left_top() + egui::vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            "3D",
            egui::FontId::proportional(14.0),
            Color32::DARK_GRAY,
        );
    }

    fn view_plan(&mut self, ui: &egui::Ui, rect: Rect) {
        // The first frames can come before the canvas has its size: fit the plan only to a real one.
        if rect.width() < 50.0 {
            return;
        }
        let walls_centre = spike_scene::centre(&self.walls);
        // Follow the area's size (the canvas settling, a rotated tablet) until the first pan or zoom.
        if let Some(width) = self.plan_fit_width
            && (width - rect.width()).abs() > 1.0
        {
            self.plan = Some(PlanView::new(walls_centre, rect.width()));
            self.plan_fit_width = Some(rect.width());
        }
        let plan = self
            .plan
            .get_or_insert_with(|| PlanView::new(walls_centre, rect.width()));
        let plan_before = plan.clone();
        let response = ui.interact(rect, ui.scope_id().with("plan"), Sense::click_and_drag());
        let offset = |pos: Pos2| to_glam(pos - rect.center());
        if response.hovered() || response.dragged() {
            let (multi_touch, zoom, scroll, pointer) = ui.input(|input| {
                (
                    input.multi_touch(),
                    input.zoom_delta(),
                    input.smooth_scroll_delta(),
                    input.pointer.hover_pos(),
                )
            });
            if let Some(touch) = multi_touch {
                plan.pan(to_glam(touch.translation_delta));
                plan.zoom_at(offset(touch.center_pos), touch.zoom_delta);
            } else {
                if response.dragged() {
                    plan.pan(to_glam(response.drag_delta()));
                }
                let anchor = pointer.map_or(Vec2::ZERO, offset);
                plan.zoom_at(anchor, zoom * (scroll.y * 0.002).exp());
            }
        }
        if *plan != plan_before {
            self.plan_fit_width = None;
        }
        let mut picked = None;
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            picked = Some(spike_scene::pick_wall(
                &self.walls,
                plan.to_model(offset(pos)),
                6.0 / plan.scale,
            ));
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(250, 250, 246));
        let to_pos = |point: Vec2| {
            rect.center() + egui::vec2(plan.to_screen(point).x, plan.to_screen(point).y)
        };
        let grid = Stroke::new(1.0, Color32::from_gray(228));
        let (low, high) = (
            plan.to_model(to_glam(rect.left_bottom() - rect.center())),
            plan.to_model(to_glam(rect.right_top() - rect.center())),
        );
        for x in (low.x.floor() as i32)..=(high.x.ceil() as i32) {
            let x = x as f32;
            painter.line_segment(
                [to_pos(Vec2::new(x, low.y)), to_pos(Vec2::new(x, high.y))],
                grid,
            );
        }
        for y in (low.y.floor() as i32)..=(high.y.ceil() as i32) {
            let y = y as f32;
            painter.line_segment(
                [to_pos(Vec2::new(low.x, y)), to_pos(Vec2::new(high.x, y))],
                grid,
            );
        }
        for (index, wall) in self.walls.iter().enumerate() {
            let fill = if self.selected == Some(index) {
                Color32::from_rgb(242, 140, 50)
            } else {
                Color32::from_gray(90)
            };
            let points = wall.footprint().map(to_pos).to_vec();
            painter.add(egui::Shape::convex_polygon(
                points,
                fill,
                Stroke::new(1.0, Color32::BLACK),
            ));
        }
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, Color32::GRAY),
            StrokeKind::Inside,
        );
        painter.text(
            rect.left_top() + egui::vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            "Plan",
            egui::FontId::proportional(14.0),
            Color32::DARK_GRAY,
        );
        if let Some(picked) = picked {
            self.selected = picked;
            self.rebuild();
        }
    }
}

fn to_glam(vector: egui::Vec2) -> Vec2 {
    Vec2::new(vector.x, vector.y)
}

impl eframe::App for SpikeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.time_frame();
        egui::Panel::left("side")
            .exact_size(250.0)
            .resizable(false)
            .show(ui, |ui| self.side_panel(ui));
        let area = ui.available_rect_before_wrap();
        let (first, second) = if area.width() >= area.height() {
            area.split_left_right_at_fraction(0.5)
        } else {
            area.split_top_bottom_at_fraction(0.5)
        };
        self.view_3d(ui, first);
        self.view_plan(ui, second);
        if self.continuous {
            ui.ctx().request_repaint();
        }
    }
}

fn options_depth() -> u8 {
    renderer::DEPTH_BITS
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    spike_scene::mark_start();
    let options = eframe::NativeOptions {
        depth_buffer: options_depth(),
        ..Default::default()
    };
    eframe::run_native(
        "home3d spike — egui",
        options,
        Box::new(|cc| Ok(Box::new(SpikeApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("canvas"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("the page has a <canvas id=\"canvas\">");
        let options = eframe::WebOptions {
            depth_buffer: options_depth(),
            ..Default::default()
        };
        eframe::WebRunner::new()
            .start(
                canvas,
                options,
                Box::new(|cc| Ok(Box::new(SpikeApp::new(cc)))),
            )
            .await
            .expect("eframe starts");
    });
}
