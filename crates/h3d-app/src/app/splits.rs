//! Walls and rooms cut and merged (lots 4p, 4r and 4x, journal/D-new-editing): with a wall or a room selected, the
//! Split tool cuts that wall where tapped, or that room along a line drawn from its outline to its outline; the Merge
//! with… tool merges into it the room tapped next, touching it, or the wall, in line with it, end to end.

use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, EditError, LevelRef};
use h3d_core::snap::{LENGTH_STEP, Snapped, Target};
use h3d_core::units::Length;

use super::{App, Hidden};

/// The Split tool's state.
#[derive(Debug, Default)]
pub(super) struct Splits {
    /// The room's cut being drawn.
    cut: Option<Cut>,
    /// Where the cut's next point would go, or where the selected wall would be cut, as the pointer hovers or a
    /// finger aims.
    pub(super) preview: Option<Snapped>,
    /// A merge of walls refused as out of line, apart or unlike, waiting for Force merge (lot 4y): the wall kept, the
    /// wall tapped.
    pub(super) forcing: Option<(Id, Id)>,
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

    /// The room the cut being drawn goes through.
    pub(super) fn cut_room(&self) -> Option<Id> {
        self.cut.as_ref().map(|cut| cut.room)
    }

    /// Ends the cut being drawn, cutting nothing.
    pub(super) fn end(&mut self) {
        self.cut = None;
        self.preview = None;
        self.forcing = None;
    }
}

/// What the selection is to the Split and Merge with… tools: a wall or a room of the level shown, not hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cuttable {
    /// A wall: Split cuts it, Merge with… merges another in line with it.
    Wall,
    /// A room: Split cuts it, Merge with… merges another into it.
    Room,
}

impl App {
    /// The selection, if the Split and Merge with… tools act on it: a wall or a room of the level shown, on a layer
    /// the plan shows, not hidden.
    pub(super) fn cuttable(&self) -> Option<Cuttable> {
        let (Some(opened), Some(id)) = (&self.opened, self.shown_selection()) else {
            return None;
        };
        if self.hidden_state(id) != Hidden::Shown {
            return None;
        }
        let shown = opened.shown();
        if shown.wall(id).is_some() {
            Some(Cuttable::Wall)
        } else if shown.rooms.iter().any(|room| room.id == id) {
            Some(Cuttable::Room)
        } else {
            None
        }
    }

    /// Where a tap at `point` would cut the selected wall: along its axis, to the centimetre, from its start
    /// (metres); `None` off the wall, beyond `reach` of its faces or past its ends.
    fn wall_cut(&self, point: DVec2, reach: f64) -> Option<(Id, f64)> {
        let (opened, id) = (self.opened.as_ref()?, self.selected?);
        let wall = opened.shown().wall(id)?;
        let along = (point - wall.start).dot(wall.direction());
        let off = (point - wall.start - wall.direction() * along).length();
        let inside = (0.0..=wall.length().in_metres()).contains(&along)
            && off <= wall.thickness.in_metres() / 2.0 + reach;
        let step = LENGTH_STEP.in_metres();
        inside.then(|| (id, (along / step).round() * step))
    }

    /// A tap at `point` with the Split tool: with a wall selected, a cut of it there, to the centimetre along it; with
    /// a room selected, on its edge, its cut begun or, begun, ended there, cutting it; inside it, the cut's next point.
    pub(super) fn split_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let fresh = opened.bundle.project.fresh_id();
        let from = self
            .editing
            .splits
            .cut
            .as_ref()
            .and_then(|cut| cut.points.last().copied());
        let snapped = self.snap_from(point, reach, from).point;
        let room = self.selected.and_then(|id| {
            opened
                .shown()
                .rooms
                .iter()
                .find(|room| room.id == id)
                .cloned()
        });
        match (self.cuttable(), room) {
            (Some(Cuttable::Wall), _) => match self.wall_cut(point, reach) {
                Some((wall, at)) => self.apply_split(
                    &Edit::SplitWall {
                        level,
                        wall,
                        at: Length::metres(at),
                        new: fresh,
                    },
                    ctx,
                ),
                None => {
                    self.error =
                        Some("not on the selected wall: tap it where to cut it".to_owned());
                }
            },
            (Some(Cuttable::Room), Some(room)) => {
                let on = edge_point(&room.outline, snapped, reach);
                match (self.editing.splits.cut.as_mut(), on) {
                    (None, Some(on)) => {
                        self.editing.splits.cut = Some(Cut {
                            level,
                            room: room.id,
                            points: vec![on],
                        });
                    }
                    (None, None) => {
                        self.error = Some("tap the room's edge where the cut begins".to_owned());
                    }
                    (Some(cut), Some(on)) => {
                        let mut points = cut.points.clone();
                        points.push(on);
                        let edit = Edit::SplitRoom {
                            level: cut.level,
                            room: cut.room,
                            cut: points,
                            new: fresh,
                        };
                        self.editing.splits.end();
                        self.apply_split(&edit, ctx);
                    }
                    (Some(cut), None) if room.outline.contains(snapped) => cut.points.push(snapped),
                    (Some(_), None) => self.error = Some("a cut stays inside its room".to_owned()),
                }
            }
            _ => {}
        }
    }

    /// With the Split or Merge with… tool: where the cut's next point would go, as the pointer hovers or a finger
    /// aims at `point`, or where the selected wall would be cut, as the pointer hovers (a finger's drag pans); Backspace takes back a point of a cut; Escape ends the
    /// cut, else goes back to Select. The keys a text field, a menu or the settings have are theirs.
    pub(super) fn split_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        if let Some(point) = point {
            self.editing.splits.preview = match &self.editing.splits.cut {
                Some(cut) => Some(self.snap_from(point, reach, cut.points.last().copied())),
                None => self.wall_cut(point, reach).and_then(|(id, at)| {
                    let wall = self.opened.as_ref()?.shown().wall(id)?;
                    Some(Snapped {
                        point: wall.start + wall.direction() * at,
                        target: Target::Free,
                    })
                }),
            };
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
        if escape && splits.cutting() {
            splits.end();
        } else if escape {
            self.editing.back_to_select();
        } else if backspace && let Some(cut) = &mut splits.cut {
            cut.points.pop();
            if cut.points.is_empty() {
                splits.end();
            }
        }
    }

    /// The cut being drawn, its points joined and the next one shown.
    pub(super) fn paint_splits(&self, painter: &egui::Painter, to_pos: &dyn Fn(DVec2) -> Pos2) {
        let red = Color32::from_rgb(210, 60, 40);
        let Some(cut) = &self.editing.splits.cut else {
            // Where the selected wall would be cut.
            if let Some(preview) = self.editing.splits.preview {
                painter.circle_filled(to_pos(preview.point), 4.0, red);
            }
            return;
        };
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

    /// A tap at `point` with the Merge with… tool: the room under it, shown, merged into the room selected; or the
    /// wall under it, within `reach`, into the wall selected.
    pub(super) fn merge_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        let (Some(opened), Some(keep)) = (&self.opened, self.selected) else {
            return;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let shown = opened.shown();
        let hidden = shown.hidden_ids();
        if let Some(kept) = shown.wall(keep) {
            // Near a joint, a wall running the kept one's way first.
            let way = kept.direction();
            let other = shown
                .walls
                .iter()
                .filter(|wall| wall.id != keep && !hidden.contains(&wall.id))
                .filter_map(|wall| {
                    let along = (point - wall.start).dot(wall.direction());
                    let off = (point - wall.start - wall.direction() * along).length();
                    let inside = (0.0..=wall.length().in_metres()).contains(&along)
                        && off <= wall.thickness.in_metres() / 2.0 + reach;
                    let askew = way.perp_dot(wall.direction()).abs() > 1f64.to_radians().sin();
                    inside.then_some(((askew, off), wall.id))
                })
                .min_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)))
                .map(|(_, id)| id);
            self.editing.splits.forcing = None;
            let Some(other) = other else {
                self.error = Some("no other wall there".to_owned());
                return;
            };
            let edit = Edit::MergeWalls {
                level,
                keep,
                other,
                force: false,
            };
            let Some(opened) = &mut self.opened else {
                return;
            };
            match opened.apply(&edit) {
                Ok(levels) => {
                    self.changed(ctx, &levels);
                    self.editing.back_to_select();
                }
                // Out of line, apart or unlike: merged only once confirmed, if forcing would merge them (tried on a
                // copy: too far or too askew, it says so at once).
                Err(
                    error @ (EditError::WallsNotInLine
                    | EditError::ThicknessDiffers
                    | EditError::TopsDiffer),
                ) => {
                    let forced = Edit::MergeWalls {
                        level,
                        keep,
                        other,
                        force: true,
                    };
                    let mut trial = opened.bundle.project.clone();
                    match h3d_core::edit::History::default().apply(&mut trial, &forced) {
                        Ok(_) => {
                            self.editing.splits.forcing = Some((keep, other));
                            self.error =
                                Some(format!("{error}: tap Force merge to merge them anyway"));
                        }
                        Err(refused) => self.error = Some(refused.to_string()),
                    }
                }
                Err(error) => self.error = Some(error.to_string()),
            }
            return;
        }
        let other = shown
            .rooms
            .iter()
            .filter(|room| room.id != keep && !hidden.contains(&room.id))
            .find(|room| room.outline.contains(point))
            .map(|room| room.id);
        match other {
            Some(other) => self.apply_split(&Edit::MergeRooms { level, keep, other }, ctx),
            None => self.error = Some("no other room there".to_owned()),
        }
    }

    /// Force merge tapped: the walls waiting for it merged anyway, straight from the far end of one to the other's.
    pub(super) fn force_merge(&mut self, ctx: &egui::Context) {
        let (Some((keep, other)), Some(opened)) =
            (self.editing.splits.forcing.take(), &self.opened)
        else {
            return;
        };
        let Some(level) = LevelRef::holding(&opened.bundle.project, keep) else {
            return;
        };
        let edit = Edit::MergeWalls {
            level,
            keep,
            other,
            force: true,
        };
        self.apply_split(&edit, ctx);
    }

    /// Applies a cut or a merge, the selection then the element kept, the tool done: back to Select. Or says why it
    /// was refused, the tool kept for another tap.
    fn apply_split(&mut self, edit: &Edit, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        match opened.apply(edit) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.editing.back_to_select();
            }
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
