//! Annotations (lot 9q, journal/D-009): the Measure tool, a free measurement by two taps snapped as a wall's ends are
//! and a third giving its offset (or the offset typed); the Text tool, a free text placed by a tap; the side panel's
//! fields of a measurement, a text and a room's name. The Select tool drags a text and a measurement's line
//! (`app/editing/select.rs`).

use crate::app::typing::TypedFields as _;
use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::{Measurement, Project, Room, Text};
use h3d_core::snap::Snapped;
use h3d_core::units::{Angle, Length};

use super::{App, Touched, length_fields};

/// What a new text says, until the side panel changes it.
const NEW_TEXT: &str = "Text";

/// The Measure and Text tools' state, and the text of the fields being typed.
#[derive(Debug)]
pub(super) struct Annotations {
    /// The measurement being made, once its first end is given.
    measuring: Option<Measuring>,
    /// Where the pointer hovers, snapped as the next end is, or as it is when both ends are given.
    preview: Option<Snapped>,
    /// The Measure tool's offset field, as its text stands while it is edited.
    offset_field: String,
    /// The height of the letters of the texts the Text tool places.
    text_size: Length,
    /// A text's content and a room's name, as they stand while they are edited.
    content_field: String,
    name_field: String,
}

impl Default for Annotations {
    fn default() -> Self {
        Self {
            measuring: None,
            preview: None,
            offset_field: String::new(),
            text_size: Length::metres(0.3),
            content_field: String::new(),
            name_field: String::new(),
        }
    }
}

/// A measurement being made: its level and the ends given.
#[derive(Debug, Clone, Copy)]
struct Measuring {
    level: LevelRef,
    start: DVec2,
    /// Its second end, once given: the next tap or the offset typed puts it.
    end: Option<DVec2>,
}

impl Annotations {
    /// Forgets the measurement being made.
    pub(super) fn end(&mut self) {
        self.measuring = None;
        self.preview = None;
    }

    /// Whether a measurement is being made: Escape is its own.
    pub(super) fn measuring(&self) -> bool {
        self.measuring.is_some()
    }

    /// The offset that puts the line of the measurement being made through the point hovered, its two ends given.
    fn offset_hovered(&self) -> Option<Length> {
        let measuring = self.measuring?;
        let end = measuring.end?;
        let point = self.preview?.point;
        Some(Measurement::offset_through(measuring.start, end, point))
    }
}

/// The level and the measurement `id` of `project`.
fn measurement(project: &Project, id: Id) -> Option<(LevelRef, Measurement)> {
    let level = LevelRef::holding(project, id)?;
    let found = project
        .levels()
        .find_map(|level| level.measurements.iter().find(|m| m.id == id))?;
    Some((level, found.clone()))
}

/// The level and the free text `id` of `project`.
fn text(project: &Project, id: Id) -> Option<(LevelRef, Text)> {
    let level = LevelRef::holding(project, id)?;
    let found = project
        .levels()
        .find_map(|level| level.texts.iter().find(|t| t.id == id))?;
    Some((level, found.clone()))
}

/// The level and the room `id` of `project`.
fn room(project: &Project, id: Id) -> Option<(LevelRef, Room)> {
    let level = LevelRef::holding(project, id)?;
    let found = project
        .levels()
        .find_map(|level| level.rooms.iter().find(|r| r.id == id))?;
    Some((level, found.clone()))
}

/// A one-line field named `name` showing `shown` unless it is being typed into, its text kept in `field`: what was
/// typed when it is left (Enter, or a tap elsewhere) and differs from `shown`.
fn text_field(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    name: &str,
    field: &mut String,
    shown: &str,
    enabled: bool,
) -> Option<String> {
    let mut typed = None;
    egui::Grid::new(("text field", name)).show(ui, |ui| {
        let label = ui.label(name);
        let id = egui::Id::unique(("annotation field", name, id));
        if !ui.memory(|memory| memory.has_focus(id)) {
            shown.clone_into(field);
        }
        let response = ui
            .add_enabled_typed(
                enabled,
                egui::TextEdit::singleline(field).id(id).desired_width(96.0),
            )
            .labelled_by(label.id);
        if response.lost_focus() && field.as_str() != shown {
            typed = Some(field.clone());
        }
        ui.end_row();
    });
    typed
}

impl App {
    /// The Measure tool's tap at `point`: the first gives the measurement's start, the second its end (each snapped
    /// as a wall's end is, the second by steps from the first; on the first, the measurement is dropped), the third
    /// the point its line goes through, which puts it.
    pub(super) fn measure_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        let measuring = self.editing.annotations.measuring;
        let snapped = self.snap_from(point, reach, measuring.map(|m| m.start));
        match measuring {
            None => {
                let Some(opened) = &self.opened else { return };
                let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
                    return;
                };
                self.editing.annotations.measuring = Some(Measuring {
                    level,
                    start: snapped.point,
                    end: None,
                });
            }
            Some(Measuring {
                end: None, start, ..
            }) if snapped.point.distance(start) <= reach => {
                self.editing.annotations.end();
            }
            Some(measuring @ Measuring { end: None, .. }) => {
                self.editing.annotations.measuring = Some(Measuring {
                    end: Some(snapped.point),
                    ..measuring
                });
            }
            Some(Measuring {
                start,
                end: Some(end),
                ..
            }) => {
                let offset = Measurement::offset_through(start, end, point);
                self.put_measurement(offset, ctx);
            }
        }
        self.editing.annotations.preview = None;
    }

    /// Puts the measurement being made, both its ends given, at `offset`, as an edit, and selects it.
    fn put_measurement(&mut self, offset: Length, ctx: &egui::Context) {
        let Some(Measuring {
            level,
            start,
            end: Some(end),
        }) = self.editing.annotations.measuring
        else {
            return;
        };
        let Some(opened) = &mut self.opened else {
            return;
        };
        let made = Measurement::free(opened.bundle.project.fresh_id(), start, end, offset);
        let id = made.id;
        self.editing.annotations.end();
        match opened.apply(&Edit::Put {
            level,
            element: Element::Measurement(made),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(id));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The Measure tool's hover: where the next end would go, snapped, or the line through the point hovered once
    /// both ends are given; Escape drops the measurement being made.
    pub(super) fn measure_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        let Some(measuring) = self.editing.annotations.measuring else {
            return;
        };
        if let Some(point) = point {
            let snapped = match measuring.end {
                None => self.snap_from(point, reach, Some(measuring.start)),
                // The line goes where the pointer is: no target for it.
                Some(_) => Snapped {
                    point,
                    target: h3d_core::snap::Target::Free,
                },
            };
            self.editing.annotations.preview = Some(snapped);
        }
        if !ui.ctx().text_edit_focused()
            && !self.taken.keys
            && ui.input(|input| input.key_pressed(egui::Key::Escape))
        {
            self.editing.annotations.end();
        }
    }

    /// The Text tool's tap at `point`: a text placed there, centred on it, saying [`NEW_TEXT`] at the tool's size,
    /// selected for the side panel to change what it says.
    pub(super) fn text_tap(&mut self, point: DVec2, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let placed = Text {
            id: opened.bundle.project.fresh_id(),
            content: NEW_TEXT.to_owned(),
            position: point,
            size: self.editing.annotations.text_size,
            rotation: Angle::ZERO,
        };
        let id = placed.id;
        match opened.apply(&Edit::Put {
            level,
            element: Element::Text(placed),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(id));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The Measure tool's settings in the side panel: the offset of the measurement being made, greyed until both its
    /// ends are given, following the pointer; typed then Enter, it puts the measurement there.
    pub(super) fn measure_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Measure tool");
        let annotations = &mut self.editing.annotations;
        let ready = annotations.measuring.is_some_and(|m| m.end.is_some());
        let shown = format!(
            "{:.3}",
            annotations.offset_hovered().map_or(0.0, Length::in_metres)
        );
        let typed = text_field(
            ui,
            "measure",
            "Next offset (m)",
            &mut annotations.offset_field,
            &shown,
            ready,
        );
        let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
        if let (Some(typed), true) = (typed, entered) {
            match typed.trim().replace(',', ".").parse::<f64>() {
                Ok(metres) if metres.is_finite() => {
                    self.put_measurement(Length::metres(metres), ui.ctx());
                }
                _ => self.error = Some(format!("not a length: {typed}")),
            }
        }
    }

    /// The Text tool's settings in the side panel: the height of the letters of the texts it places.
    pub(super) fn text_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Text tool");
        let size = &mut self.editing.annotations.text_size;
        egui::Grid::new("text tool").show(ui, |ui| {
            let label = ui.label("Text size (m)");
            let mut metres = size.in_metres();
            ui.add_typed(
                egui::DragValue::new(&mut metres)
                    .speed(0.005)
                    .range(0.01..=10.0)
                    .clamp_existing_to_range(false)
                    .max_decimals(3),
            )
            .labelled_by(label.id);
            *size = Length::metres(metres);
            ui.end_row();
        });
    }

    /// The selection's fields that annotate: a room's name, a free text's content, size and angle, a measurement's
    /// offset; each an edit, a drag one edit. Each kind's rows the same whatever the element (journal/D-010).
    pub(super) fn annotation_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        if let Some((level, room)) = room(project, id) {
            let annotations = &mut self.editing.annotations;
            let shown = room.name.clone();
            if let Some(name) = text_field(
                ui,
                id,
                "Room name",
                &mut annotations.name_field,
                &shown,
                true,
            ) {
                let edit = Edit::Put {
                    level,
                    element: Element::Room(Room {
                        name: name.trim().to_owned(),
                        ..room
                    }),
                };
                self.apply_typed(&edit, ui.ctx());
            }
        } else if let Some((level, text)) = text(project, id) {
            self.text_values(ui, level, text);
        } else if let Some((level, measurement)) = measurement(project, id) {
            let names = ["Offset (m)"];
            let offset = measurement.offset.in_metres();
            if let Some(touched) =
                length_fields(ui, ("measurement offset", id), &names, &[offset], -100.0)
            {
                let edit = Edit::Put {
                    level,
                    element: Element::Measurement(Measurement {
                        offset: Length::metres(touched.value),
                        ..measurement
                    }),
                };
                self.field_edit(ui.ctx(), &edit, touched);
            }
        }
    }

    /// A free text's content, the height of its letters (metres) and its angle (degrees, counter-clockwise from the
    /// plan's `x` axis), each an edit.
    fn text_values(&mut self, ui: &mut egui::Ui, level: LevelRef, text: Text) {
        let id = text.id;
        let annotations = &mut self.editing.annotations;
        // Every row laid out each frame, whichever is changed: the rows stay where they are (journal/D-010).
        let content = text_field(
            ui,
            id,
            "Content",
            &mut annotations.content_field,
            &text.content,
            true,
        );
        let names = ["Size (m)"];
        let sized = length_fields(
            ui,
            ("text size", id),
            &names,
            &[text.size.in_metres()],
            0.01,
        );
        let turned = angle_field(ui, ("text angle", id), text.rotation);
        let put = |changed: Text| Edit::Put {
            level,
            element: Element::Text(changed),
        };
        if let Some(content) = content {
            // Trimmed as a room's name is; nothing left, the core refuses it and says why.
            let edit = put(Text {
                content: content.trim().to_owned(),
                ..text.clone()
            });
            self.apply_typed(&edit, ui.ctx());
        } else if let Some(touched) = sized {
            let edit = put(Text {
                size: Length::metres(touched.value),
                ..text.clone()
            });
            self.field_edit(ui.ctx(), &edit, touched);
        } else if let Some(touched) = turned {
            let edit = put(Text {
                rotation: Angle::degrees(touched.value),
                ..text
            });
            self.field_edit(ui.ctx(), &edit, touched);
        }
    }

    /// Applies `edit`, from a field typed, as one edit; its refusal said.
    fn apply_typed(&mut self, edit: &Edit, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        match opened.apply(edit) {
            Ok(levels) => self.changed(ctx, &levels),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The measurement being made, over the plan: from its start to the point hovered, then, both ends given, its
    /// line through the point hovered and its extension lines, its length beside it.
    pub(super) fn paint_measuring(&self, painter: &egui::Painter, to_pos: &impl Fn(DVec2) -> Pos2) {
        let annotations = &self.editing.annotations;
        let Some(measuring) = annotations.measuring else {
            return;
        };
        let orange = Color32::from_rgb(230, 120, 20);
        let guide = Stroke::new(1.0, Color32::from_rgb(40, 150, 220));
        painter.circle_filled(to_pos(measuring.start), 3.0, orange);
        let hovered = annotations.preview.map(|snapped| snapped.point);
        let (a, b) = match (measuring.end, hovered) {
            (Some(end), _) => (measuring.start, end),
            (None, Some(point)) => (measuring.start, point),
            (None, None) => return,
        };
        let offset = annotations.offset_hovered().map_or(0.0, Length::in_metres);
        let normal = (b - a).normalize_or_zero().perp() * offset;
        let (line_a, line_b) = (a + normal, b + normal);
        if offset.abs() > 0.0 {
            painter.line_segment([to_pos(a), to_pos(line_a)], guide);
            painter.line_segment([to_pos(b), to_pos(line_b)], guide);
        }
        painter.line_segment([to_pos(line_a), to_pos(line_b)], Stroke::new(2.0, orange));
        painter.text(
            to_pos((line_a + line_b) / 2.0) + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            // As the drawing will write it (`plan/level.rs`).
            format!("{:.2}", a.distance(b)),
            egui::FontId::proportional(12.0),
            orange,
        );
        if measuring.end.is_none()
            && let Some(snapped) = annotations.preview
            && !matches!(snapped.target, h3d_core::snap::Target::Free)
        {
            painter.circle_stroke(to_pos(snapped.point), 7.0, guide);
        }
    }

    /// What the Measure or the Text tool does, for the status bar.
    pub(super) fn annotation_status(&self, measure: bool) -> String {
        if !measure {
            return "Text: tap where a text goes; the side panel changes what it says, its size and its angle"
                .to_owned();
        }
        match self.editing.annotations.measuring {
            None => "Measure: tap where the measurement starts".to_owned(),
            Some(Measuring { end: None, .. }) => {
                "Measure: tap where it ends; Escape or a tap on its start drops it".to_owned()
            }
            Some(_) => {
                "Measure: tap where its line goes, or type its offset then Enter; Escape or another tool drops it"
                    .to_owned()
            }
        }
    }
}

/// An angle in degrees, counter-clockwise from the plan's `x` axis, typed or dragged: its value if the user changed
/// it.
fn angle_field(
    ui: &mut egui::Ui,
    grid: impl std::hash::Hash + std::fmt::Debug + Copy,
    angle: Angle,
) -> Option<Touched> {
    let degrees = angle.in_degrees();
    let mut touched = None;
    egui::Grid::new(grid).show(ui, |ui| {
        let label = ui.label("Angle (°)");
        let mut value = degrees;
        let response = ui
            .push_id(grid, |ui| {
                ui.add_typed(
                    egui::DragValue::new(&mut value)
                        .speed(1.0)
                        .range(-360.0..=360.0)
                        .clamp_existing_to_range(false)
                        .update_while_editing(false)
                        .max_decimals(1),
                )
            })
            .inner
            .labelled_by(label.id);
        if (value - degrees).abs() > 1e-9 || response.drag_stopped() {
            touched = Some(Touched {
                index: 0,
                value,
                dragging: response.dragged(),
                stopped: response.drag_stopped(),
            });
        }
        ui.end_row();
    });
    touched
}
