//! The Wall tool (lots 4g, 9n): walls drawn tap by tap in a chain, by their left face, their right face or their
//! axis; their length and angle typed, or their points' coordinates; snapped, squared by shift or Right angle; an undo
//! taking back the last wall and going on from its start.

use crate::app::typing::TypedFields as _;
use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::Wall;
use h3d_core::snap::{Constraint, Snapped};
use h3d_core::units::{Angle, Length};

use super::{App, Chain, Tool};
use crate::app::side::in_column;

/// Which line of a wall the Wall tool's points give (journal/D-009, R24): left and right looking along the
/// wall, from its start to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DrawnBy {
    /// Its left face: the wall lies right of the points.
    LeftFace,
    /// Its axis, as before lot 9n: the wall lies astride the points.
    Axis,
    /// Its right face: the wall lies left of the points.
    RightFace,
}

impl DrawnBy {
    /// How far a wall `thickness` thick has its axis left of the line through its points (metres; negative, right).
    fn offset(self, thickness: Length) -> f64 {
        let half = thickness.in_metres() / 2.0;
        match self {
            Self::LeftFace => -half,
            Self::Axis => 0.0,
            Self::RightFace => half,
        }
    }
}

/// How two walls drawn one after the other meet at the point between them.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meeting {
    /// Their axes cross there: each ends at that point.
    At(DVec2),
    /// In line, or their axes on the points' line turning back: each beside the point, square to its own line.
    InLine,
    /// Their axes cross too far from the point (a corner nearly turning back), or never cross, turning straight back
    /// beside the points: no mitre at that point (D-007's `MITRE_LIMIT`).
    TooSharp,
}

/// How walls meet at the point `at` between them, the first coming in along `before`, the second going out along
/// `after` (unit vectors), each with its axis that many metres left of the line through its points; `thicker`, the
/// thicker one's thickness (metres).
fn corner(at: DVec2, before: (DVec2, f64), after: (DVec2, f64), thicker: f64) -> Meeting {
    let ((before, off_before), (after, off_after)) = (before, after);
    let cross = before.perp_dot(after);
    if cross.abs() < 1e-9 {
        return if before.dot(after) > 0.0 || off_before == 0.0 && off_after == 0.0 {
            Meeting::InLine
        } else {
            Meeting::TooSharp
        };
    }
    if off_before == 0.0 && off_after == 0.0 {
        return Meeting::At(at);
    }
    let (on_before, on_after) = (
        at + before.perp() * off_before,
        at + after.perp() * off_after,
    );
    let point = on_before + before * ((on_after - on_before).perp_dot(after) / cross);
    if point.distance(at) > h3d_core::plan::joins::MITRE_LIMIT * thicker {
        Meeting::TooSharp
    } else {
        Meeting::At(point)
    }
}

/// Whether `wall` would run inside a wall of `level` along it: the two nearly parallel (within D-007's 2.9°), their
/// bodies overlapping across and along by more than a centimetre. Such a wall is no wall of its own; its neighbour's
/// end lying on it is then read as standing on it, its face slanted (the user's walls drawn by a face from a point on
/// a thick wall's axis, 2026-12-09).
fn lies_inside(wall: &Wall, level: &h3d_core::model::Level) -> bool {
    let Some(along) = (wall.end - wall.start).try_normalize() else {
        return false;
    };
    level
        .walls
        .iter()
        .filter(|other| other.id != wall.id)
        .any(|other| {
            let Some(direction) = (other.end - other.start).try_normalize() else {
                return false;
            };
            let across = (wall.thickness + other.thickness).in_metres() / 2.0 - 0.01;
            let off = |at: DVec2| (at - other.start).perp_dot(direction).abs();
            let at = |point: DVec2| (point - other.start).dot(direction);
            let (low, high) = (
                at(wall.start).min(at(wall.end)),
                at(wall.start).max(at(wall.end)),
            );
            let length = (other.end - other.start).length();
            along.perp_dot(direction).abs() < 0.05
                && off(wall.start).max(off(wall.end)) < across
                && high.min(length) - low.max(0.0) > 0.01
        })
}

/// The message for a wall refused by [`lies_inside`].
const INSIDE: &str = "the wall would run inside another wall along it: start it on that wall's face, or change its \
                      alignment";

/// The message for a corner refused as [`Meeting::TooSharp`].
const TOO_SHARP: &str =
    "the corner is too sharp for walls drawn by a face: turn less, or draw them by their axis";

/// The message for a length that has no point to go on from.
const NO_CHAIN: &str =
    "a length goes on from the last point drawn: tap where the wall starts first";

impl App {
    /// The Wall tool's settings in the side panel, as [`App::tool_panel`] says: its rows the same while it is chosen,
    /// greyed where they do not apply, within the field column (journal/D-010, R6).
    pub(super) fn wall_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Wall tool");
        egui::Grid::new("wall tool").show(ui, |ui| {
            for (name, value) in [
                ("Wall thickness (m)", &mut self.editing.wall_thickness),
                ("Wall height (m)", &mut self.editing.wall_height),
            ] {
                let label = ui.label(name);
                let mut metres = value.in_metres();
                ui.add_typed(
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
        });
        // The line the points give, greyed while a chain goes on: its walls keep the line they started with.
        let free = self.editing.chain.is_none();
        ui.label("Alignment");
        in_column(ui, |ui| {
            for (by, name, hover) in [
                (
                    DrawnBy::LeftFace,
                    "Left",
                    "The points give the wall's left face, looking along it: the wall lies right of them",
                ),
                (
                    DrawnBy::Axis,
                    "Axis",
                    "The points give the wall's axis: the wall lies astride them",
                ),
                (
                    DrawnBy::RightFace,
                    "Right",
                    "The points give the wall's right face, looking along it: the wall lies left of them",
                ),
            ] {
                let chosen = self.editing.wall_choices.by == by;
                if ui
                    .add_enabled(free, egui::RadioButton::new(chosen, name))
                    .on_hover_text(hover)
                    .on_disabled_hover_text("The walls being drawn keep the line they started with")
                    .clicked()
                {
                    self.editing.wall_choices.by = by;
                }
            }
        });
        ui.checkbox(&mut self.editing.wall_choices.square, "Right angle")
            .on_hover_text(
                "Each wall square to the one before, the first to the plan's axes; shift does as much",
            );
        self.next_wall_fields(ui);
    }

    /// The next wall's length and angle (degrees, counter-clockwise from the plan's `x` axis), greyed until a chain
    /// starts, Enter on a length drawing the wall that way, on an angle aiming it; the next point's `x` and `y`,
    /// showing where it would land, Enter on either starting a chain there or ending a wall there.
    fn next_wall_fields(&mut self, ui: &mut egui::Ui) {
        let mut entered = None;
        let mut point_entered = false;
        egui::Grid::new("next wall").show(ui, |ui| {
            // In their places all the while, the selection's under them does not move when a chain starts (lot 9f).
            let chain = self.editing.chain.as_ref();
            let preview = self.editing.preview.map(|p| p.point);
            let aimed = chain.and_then(|chain| {
                preview
                    .filter(|p| p.distance(chain.last()) > 1e-9)
                    .map(|point| point.distance(chain.last()))
            });
            let length = aimed.unwrap_or(0.0);
            let angle = chain
                .and_then(|chain| chain.aim)
                .map_or(0.0, |aim| aim.y.atan2(aim.x).to_degrees());
            let chaining = chain.is_some();
            let point = preview.or_else(|| chain.map(Chain::last));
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
                    .add_enabled_typed(
                        chaining,
                        egui::TextEdit::singleline(field).id(id).desired_width(80.0),
                    )
                    .labelled_by(label.id);
                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    entered = Some((name, field.clone()));
                }
                ui.end_row();
            }
            let typed = self.editing.point_fields.typed;
            for (index, name) in ["x (m)", "y (m)"].into_iter().enumerate() {
                let label = ui.label(name);
                let id = egui::Id::unique(name);
                let field = &mut self.editing.point_fields.text[index];
                if !typed && !ui.memory(|memory| memory.has_focus(id)) {
                    *field = point.map_or_else(String::new, |point| {
                        format!("{:.3}", if index == 0 { point.x } else { point.y })
                    });
                }
                let response = ui
                    .add_typed(egui::TextEdit::singleline(field).id(id).desired_width(80.0))
                    .labelled_by(label.id);
                if response.changed() {
                    self.editing.point_fields.typed = true;
                }
                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    point_entered = true;
                }
                ui.end_row();
            }
        });
        match entered {
            Some(("Next length (m)", text)) => match number(&text) {
                Some(length) => self.draw_length(length, ui.ctx()),
                None => self.error = Some(format!("not a length: {}", text.trim())),
            },
            Some((_, text)) => match number(&text) {
                Some(degrees) => {
                    if let Some(chain) = &mut self.editing.chain {
                        chain.aim = Some(DVec2::from_angle(degrees.to_radians()));
                    }
                }
                None => self.error = Some(format!("not an angle: {}", text.trim())),
            },
            None => {}
        }
        if point_entered {
            self.editing.point_fields.typed = false;
            let [x, y] = self.editing.point_fields.text.clone();
            match (number(&x), number(&y)) {
                // Typed, exact: within a micrometre is the same point.
                (Some(x), Some(y)) => self.wall_point(DVec2::new(x, y), 1e-6, ui.ctx()),
                (None, _) => self.error = Some(format!("not a coordinate: {}", x.trim())),
                (_, None) => self.error = Some(format!("not a coordinate: {}", y.trim())),
            }
        }
    }

    /// Draws the next wall `length` metres long along the chain's aim, if it has one.
    fn draw_length(&mut self, length: f64, ctx: &egui::Context) {
        let Some(chain) = &self.editing.chain else {
            self.error = Some(NO_CHAIN.to_owned());
            return;
        };
        match chain.aim {
            Some(aim) if length > 0.0 => self.draw_to(chain.last() + aim * length, false, ctx),
            _ => self.error = Some("aim the wall first: point or drag where it goes".to_owned()),
        }
    }

    /// The Wall tool's tap at `point`, as [`App::edit_tap`] says; whether it was the tool's.
    pub(super) fn wall_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) -> bool {
        let snapped = self.snap_for_walls(point, reach, self.squaring(ctx));
        self.wall_point(snapped.point, reach, ctx);
        true
    }

    /// The Wall tool given `point`, tapped and snapped or typed: the first starts a chain; each next ends a wall there
    /// and starts the next; one within `reach` of the last point ends the chain, of the first closes it.
    fn wall_point(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        match &self.editing.chain {
            None => {
                let Some(opened) = &self.opened else {
                    return;
                };
                if let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) {
                    // What was typed before the chain had no point to go from: gone, not the start of a length.
                    self.editing.typed.clear();
                    self.editing.point_fields.typed = false;
                    self.editing.chain = Some(Chain {
                        level,
                        by: self.editing.wall_choices.by,
                        points: vec![point],
                        walls: Vec::new(),
                        revision: opened.revision,
                        aim: None,
                    });
                }
            }
            Some(chain) if point.distance(chain.last()) <= reach => self.editing.end_chain(),
            // On the first point: closing from two walls on; after one, going back over it would only double it.
            Some(chain) if point.distance(chain.first()) <= reach => {
                if chain.walls.len() >= 2 {
                    self.draw_to(chain.first(), true, ctx);
                }
                self.editing.end_chain();
            }
            Some(_) => self.draw_to(point, false, ctx),
        }
    }

    /// Whether the next wall is squared: Right angle on, or shift held.
    fn squaring(&self, ctx: &egui::Context) -> bool {
        self.editing.wall_choices.square || ctx.input(|input| input.modifiers.shift)
    }

    /// The pointer's point snapped as the Wall tool snaps it: to the level's points and lines (the storey's floor's
    /// corners included), steps from the chain's last point; `square`, on the line square to the last wall or along
    /// it, the plan's axes for the first, the targets met along it.
    fn snap_for_walls(&self, point: DVec2, reach: f64, square: bool) -> Snapped {
        let chain = self.editing.chain.as_ref();
        match chain {
            Some(chain) if square => {
                let to = chain
                    .last_direction()
                    .map_or(Angle::ZERO, |along| Angle::radians(along.y.atan2(along.x)));
                self.snap_forced(point, reach, chain.last(), Constraint::Square { to })
            }
            _ => self.snap_from(point, reach, chain.map(Chain::last)),
        }
    }

    /// Draws a wall from the chain's last point to `to`, with the tool's thickness and height, its axis beside the
    /// points as the chain's line says; the wall before it ends where their axes meet, and the first starts there too
    /// when `closing` ([`chain_walls`]); all as one edit. The chain goes on from `to`.
    fn draw_to(&mut self, to: DVec2, closing: bool, ctx: &egui::Context) {
        let (Some(chain), Some(opened)) = (self.editing.chain.clone(), &mut self.opened) else {
            return;
        };
        let Some(along) = (to - chain.last()).try_normalize() else {
            return;
        };
        let id = opened.bundle.project.fresh_id();
        let new = Wall {
            id,
            start: chain.last(),
            end: to,
            thickness: self.editing.wall_thickness,
            height_start: self.editing.wall_height,
            height_end: self.editing.wall_height,
            materials: h3d_core::model::WallMaterials::default(),
            apex: None,
            closes: None,
        };
        let mut elements = match chain_walls(&chain, opened.shown(), new, closing) {
            Ok(walls) => walls.into_iter().map(Element::Wall).collect::<Vec<_>>(),
            Err(refused) => {
                self.error = Some(refused);
                return;
            }
        };
        let edit = if elements.len() == 1 {
            Edit::Put {
                level: chain.level,
                element: elements.remove(0),
            }
        } else {
            Edit::PutSeveral {
                level: chain.level,
                elements,
            }
        };
        match opened.apply(&edit) {
            Ok(levels) => {
                let mut chain = chain;
                chain.points.push(to);
                chain.walls.push(id);
                chain.aim = Some(along);
                self.editing.chain = Some(chain);
                self.editing.preview = None;
                self.editing.typed.clear();
                self.editing.point_fields.typed = false;
                self.editing.drawing = true;
                self.changed(ctx, &levels);
                self.editing.drawing = false;
                if let (Some(chain), Some(opened)) = (&mut self.editing.chain, &self.opened) {
                    chain.revision = opened.revision;
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The Wall tool's hover, as [`App::edit_hover`] says: where the next point would land, snapped, before the first
    /// tap too, its target shown and said.
    pub(super) fn wall_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        if !self.editing.on || self.editing.tool() != Tool::Wall {
            return;
        }
        match point {
            Some(point) => {
                let squared = self.squaring(ui.ctx());
                self.editing.wall_choices.squared = squared;
                let snapped = self.snap_for_walls(point, reach, squared);
                if let Some(chain) = &mut self.editing.chain
                    && snapped.point.distance(chain.last()) > 1e-9
                {
                    chain.aim = Some((snapped.point - chain.last()).normalize());
                }
                self.editing.preview = Some(snapped);
            }
            // A finger lifted keeps its aim while a chain goes on.
            None if self.editing.chain.is_none() => self.editing.preview = None,
            None => {}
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
        if point.is_some() {
            self.editing.typed.extend(
                text.chars()
                    .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',')),
            );
        }
        if !self.editing.has_the_keys() {
            // No chain under way: a length typed has no point to go on from, said rather than dropped (lot 9n).
            if escape || enter && !self.editing.typed.is_empty() {
                if enter {
                    self.error = Some(NO_CHAIN.to_owned());
                }
                self.editing.typed.clear();
            }
            return;
        }
        if escape {
            if self.editing.typed.is_empty() {
                self.editing.end_chain();
            } else {
                self.editing.typed.clear();
            }
            return;
        }
        if backspace {
            self.editing.typed.pop();
        }
        if enter && !self.editing.typed.is_empty() {
            let typed = std::mem::take(&mut self.editing.typed);
            match number(&typed) {
                Some(length) => self.draw_length(length, ui.ctx()),
                None => self.error = Some(format!("not a length: {typed}")),
            }
        }
    }

    /// The wall being drawn, over the plan: its body beside the line from the chain's last point to where it would
    /// end, as the chain's line puts it, and its length, or the length being typed, beside its end.
    pub(super) fn paint_wall_preview(
        &self,
        painter: &egui::Painter,
        to_pos: &impl Fn(DVec2) -> Pos2,
    ) {
        let (Some(chain), Some(preview)) = (&self.editing.chain, self.editing.preview) else {
            return;
        };
        let orange = Color32::from_rgb(230, 120, 20);
        let (from, to) = (chain.last(), preview.point);
        if let Some(along) = (to - from).try_normalize() {
            let offset = chain.by.offset(self.editing.wall_thickness);
            let half = self.editing.wall_thickness.in_metres() / 2.0;
            let (near, far) = (
                along.perp() * (offset - half),
                along.perp() * (offset + half),
            );
            painter.add(egui::Shape::convex_polygon(
                [from + near, to + near, to + far, from + far]
                    .map(to_pos)
                    .to_vec(),
                orange.gamma_multiply(0.25),
                Stroke::NONE,
            ));
        }
        let (start, end) = (to_pos(from), to_pos(to));
        painter.line_segment([start, end], Stroke::new(2.0, orange));
        let label = if self.editing.typed.is_empty() {
            format!("{:.2} m", from.distance(to))
        } else {
            format!("{}_ m", self.editing.typed)
        };
        painter.text(
            end + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            label,
            egui::FontId::proportional(12.0),
            orange,
        );
    }

    /// What the Wall tool does now, for the status bar: the gesture, then where the next point would land and what
    /// it snapped to, the storey below's said so (journal/D-009, R24).
    pub(in crate::app) fn wall_status(&self) -> String {
        let base = if self.editing.chaining() {
            "Wall: tap where it ends, or type its length then Enter; tap the last point to stop, the first to close; \
             shift or Right angle squares it"
        } else {
            "Wall: tap where the wall starts; shift or Right angle squares it"
        };
        let Some(preview) = self.editing.preview else {
            return base.to_owned();
        };
        let at = format!(
            "{base}. At ({:.2}, {:.2}) m",
            preview.point.x, preview.point.y
        );
        match self.target_words(&preview.target) {
            Some((said, _, true)) => format!("{at}, on {said}, on the storey below"),
            Some((said, _, false)) => format!("{at}, on {said}"),
            None => at,
        }
    }
}

/// The walls to put for `new`, a wall from `chain`'s last point to the point given (its `start` and `end`) on
/// `level`: its axis beside those points by its own thickness, as the chain's line says; the wall before put again
/// ending where their axes meet, and the first starting there too when `closing`, each beside its points by its own
/// thickness, which may differ from the tool's now; the new wall last, the edit named after it. Why it is refused
/// otherwise: a corner too sharp, a wall too short for its thickness at it.
fn chain_walls(
    chain: &Chain,
    level: &h3d_core::model::Level,
    mut new: Wall,
    closing: bool,
) -> Result<Vec<Wall>, String> {
    let (from, to) = (new.start, new.end);
    let along = (to - from).normalize();
    let offset = chain.by.offset(new.thickness);
    let beside = |at: DVec2| at + along.perp() * offset;
    // The wall before, or the first, with the way its points go and its line's offset.
    let neighbour = |id: Option<&h3d_core::Id>, direction: Option<DVec2>| {
        let wall = level.wall(*id?)?.clone();
        let offset = chain.by.offset(wall.thickness);
        Some((wall, direction?, offset))
    };
    let thicker = |wall: &Wall| wall.thickness.max(new.thickness).in_metres();
    let mut walls = Vec::new();
    new.start = match neighbour(chain.walls.last(), chain.last_direction()) {
        Some((mut wall, before, its)) => {
            match corner(from, (before, its), (along, offset), thicker(&wall)) {
                Meeting::At(at) => {
                    if wall.end != at {
                        wall.end = at;
                        walls.push((wall, before, "the wall before"));
                    }
                    at
                }
                Meeting::InLine => beside(from),
                Meeting::TooSharp => return Err(TOO_SHARP.to_owned()),
            }
        }
        None => beside(from),
    };
    let first = neighbour(chain.walls.first(), chain.direction(0)).filter(|_| closing);
    new.end = match first {
        Some((mut wall, after, its)) => {
            match corner(to, (along, offset), (after, its), thicker(&wall)) {
                Meeting::At(at) => {
                    if wall.start != at {
                        wall.start = at;
                        walls.push((wall, after, "the first wall"));
                    }
                    at
                }
                Meeting::InLine => beside(to),
                Meeting::TooSharp => return Err(TOO_SHARP.to_owned()),
            }
        }
        None => beside(to),
    };
    if lies_inside(&new, level) {
        return Err(INSIDE.to_owned());
    }
    walls.push((new, along, "the wall"));
    // A corner past a wall's other end would turn it round: too short for its thickness at that angle.
    if let Some((_, _, which)) = walls
        .iter()
        .find(|(wall, along, _)| (wall.end - wall.start).dot(*along) <= 1e-6)
    {
        return Err(if *which == "the wall" {
            "the wall would be too short for its thickness at this corner: tap farther on"
                .to_owned()
        } else {
            format!(
                "{which} would be too short for its thickness at this corner: turn less sharply here"
            )
        });
    }
    Ok(walls.into_iter().map(|(wall, _, _)| wall).collect())
}

/// `text` read as a number, a comma taken for the decimal point; `None` if it is not one, or not finite ("inf",
/// "NaN").
fn number(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|number: &f64| number.is_finite())
}
