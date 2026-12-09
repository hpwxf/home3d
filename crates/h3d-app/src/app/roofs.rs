//! Roofs made in the plan (lot 9l, journal/D-009, R-new-roofs): the Roof tool puts a roof over a storey's walls (their
//! outer faces) or over one of its rooms, tapped inside, its sides set from a shape, a pitch, an overhang and a
//! thickness, standing on the storey's top; or, its third choice, places a window on the slope tapped. A roof selected
//! shows its sides one at a time, each set in the side panel; a window on a slope, its size. The generator's refusal
//! is said in the status bar, the edit refused (journal/D-008, R12).

use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::{Roof, RoofSideKind};
use h3d_core::roofing::{self, RoofSettings, RoofShape};
use h3d_core::solid::{Refused, generates};
use h3d_core::units::{Angle, Length};

use super::App;

/// What a tap with the Roof tool makes: one choice among three, a radio for a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Making {
    /// A roof over the walls' outer faces around the tap.
    OverWalls,
    /// A roof over the room the tap is in.
    OverRoom,
    /// A window on the roof's slope under the tap.
    Window,
}

/// The Roof tool's settings, and the side of the roof selected that the side panel shows.
#[derive(Debug)]
pub(super) struct Roofs {
    /// What a tap makes.
    making: Making,
    /// The shape of the roofs it makes.
    shape: RoofShape,
    /// Their sloped sides' pitch, degrees as typed.
    pitch: f64,
    /// Their overhang, metres.
    overhang: f64,
    /// Their thickness, metres.
    thickness: f64,
    /// Whether a gable roof's ridge is turned square to the outline's longest edge.
    turned: bool,
    /// The size of the windows the tool places, metres: along the edge, up the slope.
    window: DVec2,
    /// The side of the roof selected shown in the side panel, by its index among the roof's sides.
    side: usize,
    /// The roof whose side that is: another roof selected shows its first side.
    side_of: Option<Id>,
}

impl Default for Roofs {
    fn default() -> Self {
        Self {
            making: Making::OverWalls,
            shape: RoofShape::Gable,
            pitch: 35.0,
            overhang: 0.4,
            thickness: 0.25,
            // The roof window kit's modelled size (journal/D-011, R2).
            window: DVec2::new(0.78, 1.18),
            turned: false,
            side: 0,
            side_of: None,
        }
    }
}

/// The steepest pitch typed or dragged, degrees: the generator's (journal/D-008, R12).
const STEEPEST: f64 = 75.0;

/// A roof side's pitch (degrees, greyed unless `sloped`), overhang and thickness (metres), shown as `values` are, in
/// a grid of its own for the roof and side `grid` names: the one the user typed or dragged, as [`super::length_fields`]
/// tells it, so that a drag is one edit.
fn side_fields(
    ui: &mut egui::Ui,
    grid: (Id, usize),
    values: [f64; 3],
    sloped: bool,
) -> Option<super::Touched> {
    let mut touched = None;
    egui::Grid::new(("roof side", grid)).show(ui, |ui| {
        for (index, (name, range, speed)) in [
            ("Side pitch (°)", 0.0..=STEEPEST, 0.25),
            ("Side overhang (m)", 0.0..=5.0, 0.005),
            ("Side thickness (m)", 0.01..=2.0, 0.005),
        ]
        .into_iter()
        .enumerate()
        {
            let label = ui.label(name);
            let mut value = values[index];
            let response = ui
                .add_enabled(
                    index != 0 || sloped,
                    egui::DragValue::new(&mut value)
                        .speed(speed)
                        .range(range)
                        // Shown, a roof is never edited: only what the user types or drags.
                        .clamp_existing_to_range(false)
                        .update_while_editing(false)
                        .max_decimals(2),
                )
                .on_disabled_hover_text("A gable has no pitch")
                .labelled_by(label.id);
            if (value - values[index]).abs() > 1e-9 || response.drag_stopped() {
                touched = Some(super::Touched {
                    index,
                    value,
                    dragging: response.dragged(),
                    stopped: response.drag_stopped(),
                });
            }
            ui.end_row();
        }
    });
    touched
}

/// `roof` made ours to build, as its first edit does (journal/D-005, R14): LH3D's faces dropped, and its sides of a
/// kind the generator does not build (LH3D's other kinds) made gables. How many were.
fn ours(roof: &mut Roof) -> usize {
    if roof.imported_faces.is_empty() {
        return 0;
    }
    roof.imported_faces.clear();
    let mut made = 0;
    for side in &mut roof.sides {
        if matches!(side.kind, RoofSideKind::Other { .. }) {
            side.kind = RoofSideKind::Gable;
            made += 1;
        }
    }
    made
}

/// `roof`'s side `side`'s overhang and thickness given to every side, its pitch to every sloped one.
fn alike(roof: &mut Roof, side: usize) {
    let model = roof.sides[side].clone();
    for other in &mut roof.sides {
        other.overhang = model.overhang;
        other.thickness = model.thickness;
        if let (RoofSideKind::Slope { .. }, RoofSideKind::Slope { pitch }) =
            (other.kind, model.kind)
        {
            other.kind = RoofSideKind::Slope { pitch };
        }
    }
}

/// An error and its causes on one line, as the status bar says them: "the roof cannot be built: its outline …".
pub(super) fn told(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text.push_str(": ");
        text.push_str(&error.to_string());
        cause = error.source();
    }
    text
}

impl App {
    /// A tap at `point` with the Roof tool: a roof over the walls' outer faces around it, or over the room it is in,
    /// put on the storey shown at its height; or a window on the slope there; or why not.
    pub(super) fn roof_tap(&mut self, point: DVec2, ctx: &egui::Context) {
        if self.editing.roofs.making == Making::Window {
            self.roof_window_tap(point, ctx);
            return;
        }
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(storey) = opened
            .level
            .checked_sub(1)
            .and_then(|index| project.storeys.get(index))
        else {
            self.error = Some("a roof stands on a storey: show one".to_owned());
            return;
        };
        let roofs = &self.editing.roofs;
        let outline = if roofs.making == Making::OverRoom {
            roofing::over_room(&storey.level, point).ok_or_else(|| "tap inside a room".to_owned())
        } else {
            roofing::over_walls(&storey.level, point).map_err(|roofing::NotRoofed::Leaks(gaps)| {
                gaps.first().map_or_else(
                    || "tap inside or on the walls, which must close all round".to_owned(),
                    |gap| {
                        let middle = (gap.from + gap.to) / 2.0;
                        format!(
                            "the walls leak through a gap of {:.2} m at ({:.2}, {:.2}): close it to roof them",
                            gap.width().in_metres(),
                            middle.x,
                            middle.y
                        )
                    },
                )
            })
        };
        let outline = match outline {
            Ok(outline) => outline,
            Err(why) => {
                self.error = Some(why);
                return;
            }
        };
        let settings = RoofSettings {
            shape: roofs.shape,
            pitch: Angle::degrees(roofs.pitch.min(STEEPEST)),
            overhang: Length::metres(roofs.overhang),
            thickness: Length::metres(roofs.thickness),
            turned: roofs.turned,
        };
        let (id, height, level) = (
            project.fresh_id(),
            storey.height,
            LevelRef::Storey(storey.id),
        );
        let mut roof = roofing::over(id, outline.clone(), height, &settings);
        // Walls a hair off square: their outline squared, said so, rather than refused as neither convex nor of right
        // angles (the generator asks right angles to 10 µm).
        let mut squared = None;
        if generates(&roof) == Err(Refused::Shape) {
            if let Some((square, turned)) = roofing::squared(&outline) {
                roof = roofing::over(id, square, height, &settings);
                squared = Some(turned);
            } else if let Some((at, degrees)) = roofing::least_square_corner(&outline) {
                self.error = Some(format!(
                    "the roof cannot be built: its outline is neither convex nor made of right angles: the corner \
                     at ({:.2}, {:.2}) is {degrees:.1}°",
                    at.x, at.y
                ));
                return;
            }
        }
        if let (Err(refused), RoofShape::Gable) = (generates(&roof), settings.shape) {
            self.error = Some(format!(
                "no gable roof over this outline ({refused}): Hip roofs it"
            ));
            return;
        }
        if self.put_roof(level, roof, Some(id), ctx)
            && let Some(turned) = squared
        {
            self.saving.notice = Some(format!(
                "Roofed over the walls squared: an edge turned by {turned:.1}° at most"
            ));
        }
    }

    /// A tap at `point` placing a roof window: a window of the tool's size centred there, on the slope of the
    /// shown level's roof under it; or why not.
    fn roof_window_tap(&mut self, point: DVec2, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(level) = LevelRef::at(project, opened.level) else {
            return;
        };
        let shown = opened.shown();
        let found = shown
            .roofs
            .iter()
            .filter(|roof| roof.imported_faces.is_empty())
            .find_map(|roof| Some((roof, h3d_core::solid::roof_side_at(roof, point)?)));
        let Some((roof, side)) = found else {
            let imported = shown
                .roofs
                .iter()
                .any(|roof| !roof.imported_faces.is_empty() && roof.outline.contains(point));
            self.error = Some(if imported {
                "this roof keeps Live Home 3D's shape: change one of its sides first".to_owned()
            } else {
                "no roof's slope under the tap".to_owned()
            });
            return;
        };
        let id = project.fresh_id();
        let Some(window) = roofing::window_at(roof, side, point, self.editing.roofs.window, id)
        else {
            return;
        };
        let mut roof = roof.clone();
        roof.sides[side].windows.push(window);
        self.put_roof(level, roof, Some(id), ctx);
    }

    /// Puts `roof` in `level`, then selects `selected` if any; or says why the edit was refused. Whether it was put.
    fn put_roof(
        &mut self,
        level: LevelRef,
        roof: Roof,
        selected: Option<Id>,
        ctx: &egui::Context,
    ) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        match opened.apply(&Edit::Put {
            level,
            element: Element::Roof(roof),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                if selected.is_some() {
                    self.select(selected);
                }
                true
            }
            Err(error) => {
                self.error = Some(told(&error));
                false
            }
        }
    }

    /// The Roof tool's settings in the side panel, in their places whatever is chosen (journal/D-010, R6):
    /// a roof over the walls or a room, or a window on a slope; the shape, the pitch, overhang and thickness of the
    /// roofs it makes, greyed while it places windows; the windows' size, greyed while it makes roofs.
    pub(super) fn roof_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Roof tool");
        let roofs = &mut self.editing.roofs;
        ui.radio_value(&mut roofs.making, Making::OverWalls, "Over the walls");
        ui.radio_value(&mut roofs.making, Making::OverRoom, "Over a room");
        ui.radio_value(&mut roofs.making, Making::Window, "A window on a slope");
        let windows = roofs.making == Making::Window;
        ui.add_enabled_ui(!windows, |ui| {
            super::side::in_column(ui, |ui| {
                for (shape, name) in [
                    (RoofShape::Gable, "Gable"),
                    (RoofShape::Hip, "Hip"),
                    (RoofShape::Shed, "Shed"),
                    (RoofShape::Flat, "Flat"),
                ] {
                    ui.radio_value(&mut roofs.shape, shape, name);
                }
            });
        });
        ui.add_enabled(
            !windows && roofs.shape == RoofShape::Gable,
            egui::Checkbox::new(&mut roofs.turned, "Turn the ridge"),
        )
        .on_hover_text("Over a rectangle or a square, the ridge square to the longest side");
        egui::Grid::new("roof tool").show(ui, |ui| {
            for (name, value, range, speed, enabled) in [
                (
                    "Pitch (°)",
                    &mut roofs.pitch,
                    0.0..=STEEPEST,
                    0.25,
                    !windows,
                ),
                (
                    "Overhang (m)",
                    &mut roofs.overhang,
                    0.0..=5.0,
                    0.005,
                    !windows,
                ),
                (
                    "Thickness (m)",
                    &mut roofs.thickness,
                    0.01..=2.0,
                    0.005,
                    !windows,
                ),
                (
                    "Window width (m)",
                    &mut roofs.window.x,
                    0.2..=5.0,
                    0.005,
                    windows,
                ),
                (
                    "Window length (m)",
                    &mut roofs.window.y,
                    0.2..=5.0,
                    0.005,
                    windows,
                ),
            ] {
                let label = ui.label(name);
                ui.add_enabled(
                    enabled,
                    egui::DragValue::new(value)
                        .speed(speed)
                        .range(range)
                        .max_decimals(2),
                )
                .labelled_by(label.id);
                ui.end_row();
            }
        });
    }

    /// The roof `id` selected: one of its sides at a time, chosen by Previous side and Next side, sloped or a gable,
    /// its pitch, overhang and thickness; Same for every side copying them to the others. A window on a slope: its
    /// size. Each change an edit, refused with the generator's reason where it would build no roof; an imported
    /// roof's faces are dropped by the first (journal/D-005, R14).
    pub(super) fn roof_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(level) = LevelRef::holding(project, id) else {
            return;
        };
        let roof = project
            .levels()
            .flat_map(|level| &level.roofs)
            .find(|roof| roof.id == id)
            .cloned();
        let found = project
            .levels()
            .flat_map(|level| &level.roofs)
            .find_map(|roof| {
                roof.sides.iter().enumerate().find_map(|(side, s)| {
                    let index = s.windows.iter().position(|window| window.id == id)?;
                    Some((roof.clone(), side, index))
                })
            });
        if let Some(roof) = roof {
            self.roof_sides(ui, level, &roof);
        } else if let Some((roof, side, index)) = found {
            self.slope_window_values(ui, level, &roof, (side, index));
        }
    }

    /// The fields of the side chosen of `roof`, in `level`: its first side when the roof was not the one shown. An
    /// imported side of a kind not built here is shown as neither sloped nor a gable.
    fn roof_sides(&mut self, ui: &mut egui::Ui, level: LevelRef, roof: &Roof) {
        let count = roof.sides.len();
        if count == 0 {
            return;
        }
        let roofs = &mut self.editing.roofs;
        if roofs.side_of != Some(roof.id) {
            roofs.side_of = Some(roof.id);
            roofs.side = 0;
        }
        let side = roofs.side.min(count - 1);
        let mut chosen = side;
        super::side::in_column(ui, |ui| {
            if ui.button("Previous side").clicked() {
                chosen = (side + count - 1) % count;
            }
            if ui.button("Next side").clicked() {
                chosen = (side + 1) % count;
            }
        });
        roofs.side = chosen;
        let side = chosen;
        ui.label(format!("Side {} of {count}", side + 1));
        let mut changed = roof.clone();
        let current = &roof.sides[side];
        let sloped = matches!(current.kind, RoofSideKind::Slope { .. });
        let gable = current.kind == RoofSideKind::Gable;
        let pitch = match current.kind {
            RoofSideKind::Slope { pitch } => pitch.in_degrees(),
            _ => roofs.pitch.min(STEEPEST),
        };
        super::side::in_column(ui, |ui| {
            if ui.radio(sloped, "Sloped side").clicked() && !sloped {
                changed.sides[side].kind = RoofSideKind::Slope {
                    pitch: Angle::degrees(pitch),
                };
            }
            if ui.radio(gable, "Gable side").clicked() && !gable {
                changed.sides[side].kind = RoofSideKind::Gable;
            }
        });
        if let RoofSideKind::Other { code } = current.kind {
            ui.label(format!(
                "A side of a kind Live Home 3D gave ({code}), not built here: a gable once the roof is edited"
            ));
        }
        if ui
            .button("Same for every side")
            .on_hover_text(
                "This side's overhang and thickness for every side, its pitch for every sloped one",
            )
            .clicked()
        {
            alike(&mut changed, side);
        }
        let values = [
            pitch,
            current.overhang.in_metres(),
            current.thickness.in_metres(),
        ];
        if let Some(touched) = side_fields(ui, (roof.id, side), values, sloped) {
            let side_of = &mut changed.sides[side];
            match touched.index {
                0 => {
                    side_of.kind = RoofSideKind::Slope {
                        pitch: Angle::degrees(touched.value),
                    };
                }
                1 => side_of.overhang = Length::metres(touched.value),
                _ => side_of.thickness = Length::metres(touched.value),
            }
            let made = ours(&mut changed);
            let edit = Edit::Put {
                level,
                element: Element::Roof(changed),
            };
            self.field_edit(ui.ctx(), &edit, touched);
            self.say_made_gables(roof.id, made);
            return;
        }
        if changed != *roof {
            let made = ours(&mut changed);
            if self.put_roof(level, changed, None, ui.ctx()) {
                self.say_made_gables(roof.id, made);
            }
        }
    }

    /// Says that `made` sides of LH3D's other kinds became gables, once the roof `id` holds no imported faces.
    fn say_made_gables(&mut self, id: Id, made: usize) {
        let edited = self.opened.as_ref().is_some_and(|opened| {
            opened
                .bundle
                .project
                .levels()
                .flat_map(|level| &level.roofs)
                .any(|roof| roof.id == id && roof.imported_faces.is_empty())
        });
        if made > 0 && edited {
            self.saving.notice = Some(format!(
                "The roof is built from its sides now: {made} of a kind Live Home 3D gave made gables"
            ));
        }
    }

    /// The size of the window `index` on the side `side` of `roof`, in `level`.
    fn slope_window_values(
        &mut self,
        ui: &mut egui::Ui,
        level: LevelRef,
        roof: &Roof,
        (side, index): (usize, usize),
    ) {
        let window = &roof.sides[side].windows[index];
        let Some(touched) = super::length_fields(
            ui,
            ("slope window", window.id),
            &["Width (m)", "Length up the slope (m)"],
            &[window.size.x, window.size.y],
            0.05,
        ) else {
            return;
        };
        let mut changed = roof.clone();
        let extent = &mut changed.sides[side].windows[index].size;
        if touched.index == 0 {
            extent.x = touched.value;
        } else {
            extent.y = touched.value;
        }
        let edit = Edit::Put {
            level,
            element: Element::Roof(changed),
        };
        self.field_edit(ui.ctx(), &edit, touched);
    }

    /// The side of the roof selected that the side panel shows, drawn along its edge in the plan.
    pub(super) fn paint_roof_side(&self, painter: &egui::Painter, to_pos: &dyn Fn(DVec2) -> Pos2) {
        let (Some(opened), Some(id)) = (&self.opened, self.selected) else {
            return;
        };
        let Some(roof) = opened.shown().roofs.iter().find(|roof| roof.id == id) else {
            return;
        };
        let points = roof.outline.points();
        if points.is_empty() {
            return;
        }
        let side = self.editing.roofs.side.min(points.len() - 1);
        let (first, second) = (points[side], points[(side + 1) % points.len()]);
        let orange = Color32::from_rgb(230, 120, 20);
        painter.line_segment([to_pos(first), to_pos(second)], Stroke::new(3.0, orange));
        // Its first point, from which a window's place along it is measured.
        painter.circle_filled(to_pos(first), 4.0, orange);
    }

    /// What the Roof tool does with a tap, for the status bar.
    pub(super) fn roof_status(&self) -> String {
        let making = self.editing.roofs.making;
        if making == Making::Window {
            "Roof: tap a roof's slope to place a window there, centred on the tap".to_owned()
        } else if making == Making::OverRoom {
            "Roof: tap inside a room to roof it, on the storey's top".to_owned()
        } else {
            "Roof: tap inside the walls to roof them, along their outer faces, on the storey's top"
                .to_owned()
        }
    }
}
