//! Walls and rooms cut, rooms merged (lot 4p, journal/D-new-editing): the Split tool cuts a wall where tapped, or a
//! room along a line drawn from its outline to its outline; Merge with… in a room's panel, then a tap on a room
//! touching it, makes one of both.

use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, LevelRef};
use h3d_core::snap::{LENGTH_STEP, Snapped};
use h3d_core::units::Length;

use super::App;

/// The Split tool's state, and a merge asked for.
#[derive(Debug, Default)]
pub(super) struct Splits {
    /// The room's cut being drawn.
    cut: Option<Cut>,
    /// Where the cut's next point would go, as the pointer hovers or a finger aims.
    pub(super) preview: Option<Snapped>,
    /// The room Merge with… was asked for: the next tap on a room merges it into this one.
    pub(super) merging: Option<Id>,
}

/// A cut through a room, being drawn: its first point on the room's outline, then those inside.
#[derive(Debug, Clone)]
struct Cut {
    level: LevelRef,
    room: Id,
    points: Vec<DVec2>,
}

impl Splits {
    /// Whether a cut is being drawn.
    pub(super) fn cutting(&self) -> bool {
        self.cut.is_some()
    }

    /// Ends the cut being drawn, cutting nothing.
    pub(super) fn end(&mut self) {
        self.cut = None;
        self.preview = None;
    }
}

impl App {
    /// A tap at `point` with the Split tool: in a wall (not hidden), a cut of it there, snapped to the centimetre
    /// along it; else on a room's edge, a cut through the room begun or, begun, ended there, cutting it; inside the
    /// room, the cut's next point.
    pub(super) fn split_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let shown = opened.shown();
        let from = self
            .editing
            .splits
            .cut
            .as_ref()
            .and_then(|cut| cut.points.last().copied());
        let snapped = self.snap_from(point, reach, from).point;
        let Some(cut) = self.editing.splits.cut.clone() else {
            let hidden = shown.hidden_ids();
            // The nearest edge of a room shown, within reach.
            let edge = shown
                .rooms
                .iter()
                .filter(|room| !hidden.contains(&room.id))
                .filter_map(|room| {
                    let on = edge_point(&room.outline, snapped, reach)?;
                    Some((on.distance(snapped), room.id, on))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            // The wall the tap is in, nearest its axis.
            let wall = shown
                .walls
                .iter()
                .filter_map(|wall| {
                    let along = (point - wall.start).dot(wall.direction());
                    let off = (point - wall.start - wall.direction() * along).length();
                    let inside = (0.0..=wall.length().in_metres()).contains(&along)
                        && off <= wall.thickness.in_metres() / 2.0;
                    inside.then_some((off, wall, along))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            // A room's edge lies on its walls' faces: an edge counts on the tap's side of the wall's axis only, and a
            // tap nearer that face than the axis begins the room's cut.
            // Which side of the wall's axis a point lies on.
            let side = |wall: &h3d_core::model::Wall, at: DVec2| {
                (at - wall.start).perp_dot(wall.direction()) > 0.0
            };
            let edge = edge.filter(|(_, _, on)| {
                wall.is_none_or(|(_, wall, _)| side(wall, *on) == side(wall, point))
            });
            let in_wall = wall
                .filter(|(off, wall, _)| edge.is_none() || *off < wall.thickness.in_metres() / 4.0);
            if let Some((_, wall, along)) = in_wall {
                if hidden.contains(&wall.id) {
                    self.error = Some("a hidden wall is not cut: show it first".to_owned());
                    return;
                }
                let step = LENGTH_STEP.in_metres();
                let edit = Edit::SplitWall {
                    level,
                    wall: wall.id,
                    at: Length::metres((along / step).round() * step),
                    new: opened.bundle.project.fresh_id(),
                };
                self.apply_split(&edit, ctx);
                return;
            }
            match edge {
                Some((_, room, on)) => {
                    self.editing.splits.cut = Some(Cut {
                        level,
                        room,
                        points: vec![on],
                    });
                }
                None => {
                    self.error =
                        Some("tap a wall to cut it, or a room's edge to begin a cut".to_owned());
                }
            }
            return;
        };
        let Some(room) = shown.rooms.iter().find(|room| room.id == cut.room) else {
            self.editing.splits.end();
            return;
        };
        if let Some(on) = edge_point(&room.outline, snapped, reach) {
            let mut points = cut.points.clone();
            points.push(on);
            let edit = Edit::SplitRoom {
                level: cut.level,
                room: cut.room,
                cut: points,
                new: opened.bundle.project.fresh_id(),
            };
            self.editing.splits.end();
            self.apply_split(&edit, ctx);
        } else if room.outline.contains(snapped) {
            if let Some(cut) = &mut self.editing.splits.cut {
                cut.points.push(snapped);
            }
        } else {
            self.error = Some("a cut stays inside its room".to_owned());
        }
    }

    /// With a cut being drawn, where its next point would go as the pointer hovers or a finger aims at `point`;
    /// Backspace takes back a point, Escape ends it. The keys a text field, a menu or the settings have are theirs.
    pub(super) fn split_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        let Some(cut) = &self.editing.splits.cut else {
            return;
        };
        let from = cut.points.last().copied();
        if let Some(point) = point {
            self.editing.splits.preview = Some(self.snap_from(point, reach, from));
        }
        if ui.ctx().text_edit_focused() || self.taken.keys {
            return;
        }
        let (escape, backspace) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::Escape),
                input.key_pressed(egui::Key::Backspace),
            )
        });
        let splits = &mut self.editing.splits;
        if escape {
            splits.end();
        } else if backspace && let Some(cut) = &mut splits.cut {
            cut.points.pop();
            if cut.points.is_empty() {
                splits.end();
            }
        }
    }

    /// The cut being drawn, its points joined and the next one shown.
    pub(super) fn paint_splits(&self, painter: &egui::Painter, to_pos: &dyn Fn(DVec2) -> Pos2) {
        let Some(cut) = &self.editing.splits.cut else {
            return;
        };
        let red = Color32::from_rgb(210, 60, 40);
        let mut points: Vec<Pos2> = cut.points.iter().map(|p| to_pos(*p)).collect();
        if let Some(preview) = self.editing.splits.preview {
            points.push(to_pos(preview.point));
        }
        painter.add(egui::Shape::dashed_line(
            &points,
            Stroke::new(2.0, red),
            6.0,
            4.0,
        ));
        for point in points {
            painter.circle_filled(point, 3.0, red);
        }
    }

    /// With Merge with… asked, a tap at `point`: the room under it merged into the one asked for; or, on none, the
    /// merge forgotten. Whether the tap was the merge's.
    pub(super) fn merge_tap(&mut self, point: DVec2, ctx: &egui::Context) -> bool {
        let Some(keep) = self.editing.splits.merging.take() else {
            return false;
        };
        let Some(opened) = &self.opened else {
            return true;
        };
        let project = &opened.bundle.project;
        let (Some(level), Some(holding)) = (
            LevelRef::holding(project, keep),
            project
                .levels()
                .find(|level| level.rooms.iter().any(|room| room.id == keep)),
        ) else {
            return true;
        };
        let hidden = holding.hidden_ids();
        let other = holding
            .rooms
            .iter()
            .filter(|room| room.id != keep && !hidden.contains(&room.id))
            .find(|room| room.outline.contains(point))
            .map(|room| room.id);
        match other {
            Some(other) => self.apply_split(&Edit::MergeRooms { level, keep, other }, ctx),
            None => self.error = Some("no other room there: merge forgotten".to_owned()),
        }
        true
    }

    /// Applies a cut or a merge, the selection then the element kept; or says why it was refused.
    fn apply_split(&mut self, edit: &Edit, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        match opened.apply(edit) {
            Ok(levels) => self.changed(ctx, &levels),
            Err(error) => self.error = Some(error.to_string()),
        }
    }
}

/// The point of `outline` a tap at `point` means, within `reach`: a corner first, else the nearest of its edges.
fn edge_point(outline: &h3d_core::geometry::Polygon, point: DVec2, reach: f64) -> Option<DVec2> {
    let corner = outline
        .points()
        .iter()
        .copied()
        .filter(|corner| corner.distance(point) <= reach)
        .min_by(|a, b| a.distance(point).total_cmp(&b.distance(point)));
    corner.or_else(|| {
        outline
            .closest(point)
            .filter(|on| on.distance(point) <= reach)
    })
}
