//! The Wall tool (lot 4g): walls drawn tap by tap in a chain, their length and angle typed, snapped.

use eframe::egui;
use glam::DVec2;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::snap::Snapped;
use h3d_core::units::Length;

use super::{App, Chain};

impl App {
    /// The Wall tool's settings in the side panel, as [`App::tool_panel`] says.
    pub(super) fn wall_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Wall tool");
        let mut drawn = None;
        egui::Grid::new("wall tool").show(ui, |ui| {
            for (name, value) in [
                ("Wall thickness (m)", &mut self.editing.wall_thickness),
                ("Wall height (m)", &mut self.editing.wall_height),
            ] {
                let label = ui.label(name);
                let mut metres = value.in_metres();
                ui.add(
                    egui::DragValue::new(&mut metres)
                        .speed(0.005)
                        .range(0.01..=5.0)
                        .clamp_existing_to_range(false)
                        .max_decimals(3),
                )
                .labelled_by(label.id);
                *value = Length::metres(metres);
                ui.end_row();
            }
            // The next wall's fields, greyed until a chain starts: in their places all the while, the selection's
            // under them does not move when it does (lot 9f).
            let chain = self.editing.chain;
            let aimed = chain.and_then(|chain| {
                self.editing
                    .preview
                    .map(|p| p.point)
                    .filter(|p| p.distance(chain.last) > 1e-9)
                    .map(|point| point.distance(chain.last))
            });
            let length = aimed.unwrap_or(0.0);
            let angle = chain
                .and_then(|chain| chain.aim)
                .map_or(0.0, |aim| aim.y.atan2(aim.x).to_degrees());
            for (name, field, shown) in [
                (
                    "Next length (m)",
                    &mut self.editing.length_field,
                    format!("{length:.3}"),
                ),
                (
                    "Next angle (°)",
                    &mut self.editing.angle_field,
                    format!("{angle:.1}"),
                ),
            ] {
                let label = ui.label(name);
                let id = egui::Id::unique(name);
                if !ui.memory(|memory| memory.has_focus(id)) {
                    *field = shown;
                }
                let response = ui
                    .add_enabled(
                        chain.is_some(),
                        egui::TextEdit::singleline(field).id(id).desired_width(80.0),
                    )
                    .labelled_by(label.id);
                let entered =
                    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if let (true, Ok(value)) = (entered, field.trim().replace(',', ".").parse::<f64>())
                {
                    drawn = Some((name, value));
                }
                ui.end_row();
            }
        });
        match drawn {
            Some(("Next length (m)", length)) => self.draw_length(length, ui.ctx()),
            Some((_, degrees)) => {
                if let Some(chain) = &mut self.editing.chain {
                    chain.aim = Some(DVec2::from_angle(degrees.to_radians()));
                }
            }
            None => {}
        }
    }

    /// Draws the next wall `length` metres long along the chain's aim, if it has one.
    fn draw_length(&mut self, length: f64, ctx: &egui::Context) {
        let Some(chain) = self.editing.chain else {
            return;
        };
        match chain.aim {
            Some(aim) if length > 0.0 => self.draw_to(chain.last + aim * length, ctx),
            _ => self.error = Some("aim the wall first: point or drag where it goes".to_owned()),
        }
    }

    /// The Wall tool's tap at `point`, as [`App::edit_tap`] says; whether it was the tool's.
    pub(super) fn wall_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) -> bool {
        let snapped = self.snap_for_walls(point, reach);
        match self.editing.chain {
            None => {
                let Some(opened) = &self.opened else {
                    return true;
                };
                if let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) {
                    self.editing.chain = Some(Chain {
                        level,
                        first: snapped.point,
                        last: snapped.point,
                        walls: 0,
                        aim: None,
                    });
                }
            }
            Some(chain) if snapped.point.distance(chain.last) <= reach => self.editing.end_chain(),
            // On the first point: closing from two walls on; after one, going back over it would only double it.
            Some(chain) if snapped.point.distance(chain.first) <= reach => {
                if chain.walls >= 2 {
                    self.draw_to(chain.first, ctx);
                }
                self.editing.end_chain();
            }
            Some(_) => self.draw_to(snapped.point, ctx),
        }
        true
    }

    /// The pointer's point snapped as the Wall tool snaps it: to the level's points and lines (the storey's floor's
    /// corners included), steps from the chain's last point.
    fn snap_for_walls(&self, point: DVec2, reach: f64) -> Snapped {
        self.snap_from(point, reach, self.editing.chain.map(|chain| chain.last))
    }

    /// Draws a wall from the chain's last point to `to`, with the tool's thickness and height, as an edit; the chain
    /// goes on from `to`.
    fn draw_to(&mut self, to: DVec2, ctx: &egui::Context) {
        let (Some(chain), Some(opened)) = (self.editing.chain, &mut self.opened) else {
            return;
        };
        let wall = h3d_core::model::Wall {
            id: opened.bundle.project.fresh_id(),
            start: chain.last,
            end: to,
            thickness: self.editing.wall_thickness,
            height_start: self.editing.wall_height,
            height_end: self.editing.wall_height,
            materials: h3d_core::model::WallMaterials::default(),
        };
        match opened.apply(&Edit::Put {
            level: chain.level,
            element: Element::Wall(wall),
        }) {
            Ok(levels) => {
                self.editing.chain = Some(Chain {
                    last: to,
                    walls: chain.walls + 1,
                    aim: Some((to - chain.last).normalize_or_zero())
                        .filter(|aim| *aim != DVec2::ZERO),
                    ..chain
                });
                self.editing.preview = None;
                self.editing.typed.clear();
                self.editing.drawing = true;
                self.changed(ctx, &levels);
                self.editing.drawing = false;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The Wall tool's hover, as [`App::edit_hover`] says.
    pub(super) fn wall_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        if !self.editing.has_the_keys() {
            return;
        }
        if let Some(point) = point {
            let snapped = self.snap_for_walls(point, reach);
            if let Some(chain) = &mut self.editing.chain
                && snapped.point.distance(chain.last) > 1e-9
            {
                chain.aim = Some((snapped.point - chain.last).normalize());
            }
            self.editing.preview = Some(snapped);
        }
        if ui.ctx().text_edit_focused() || self.taken.keys {
            return;
        }
        let (escape, enter, backspace, text) = ui.input(|input| {
            let text: String = input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            (
                input.key_pressed(egui::Key::Escape),
                input.key_pressed(egui::Key::Enter),
                input.key_pressed(egui::Key::Backspace),
                text,
            )
        });
        if escape {
            if self.editing.typed.is_empty() {
                self.editing.end_chain();
            } else {
                self.editing.typed.clear();
            }
            return;
        }
        if point.is_some() {
            self.editing.typed.extend(
                text.chars()
                    .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',')),
            );
        }
        if backspace {
            self.editing.typed.pop();
        }
        if enter && !self.editing.typed.is_empty() {
            let typed = std::mem::take(&mut self.editing.typed).replace(',', ".");
            match typed.parse::<f64>() {
                Ok(length) => self.draw_length(length, ui.ctx()),
                Err(_) => self.error = Some(format!("not a length: {typed}")),
            }
        }
    }
}
