//! The edit mode in the plan (journal/D-new-editing): a toggle and its tools over the plan; in it, a drag moves what
//! it starts on (a handle of the selection, else a wall, an opening or an object), as one edit of the history,
//! snapped in the core; outside it, the plan is only viewed.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{AxisEnd, Edit, Element, LevelRef, carried};
use h3d_core::geometry::Polygon;
use h3d_core::model::Level;
use h3d_core::snap::{Snapped, Target, Targets};

use super::App;
use crate::camera::PlanView;

/// The edit mode's state.
#[derive(Debug, Default)]
pub(super) struct Editing {
    /// Whether the plan is in the edit mode.
    pub(super) on: bool,
    /// What the drag under way moves, if any.
    grab: Option<Grab>,
    /// Where the drag's point snapped last, for its guide.
    snapped: Option<Snapped>,
}

impl Editing {
    /// Forgets the drag under way, which the history ended or another project replaced: later pointer moves pan.
    pub(super) fn forget_gesture(&mut self) {
        self.grab = self.grab.as_ref().map(|_| Grab::Pan);
        self.snapped = None;
    }
}

/// What a drag moves, as it was when the drag started.
#[derive(Debug, Clone)]
enum Grab {
    /// A wall's end, from its other end.
    WallEnd {
        level: LevelRef,
        wall: Id,
        end: AxisEnd,
        other: DVec2,
        targets: Targets,
    },
    /// A wall whole, by its end `at` nearest where the drag started.
    Wall {
        level: LevelRef,
        wall: Id,
        at: DVec2,
        start: DVec2,
        targets: Targets,
    },
    /// An opening along its wall, or an object: by the drag.
    Element {
        level: LevelRef,
        id: Id,
        start: DVec2,
    },
    /// A corner of a room or a slab opening, by its index, from the corner before it.
    Corner {
        level: LevelRef,
        polygon: Movable,
        index: usize,
        targets: Targets,
    },
    /// Nothing: the drag pans.
    Pan,
}

/// A polygon a corner of which moves: the element it outlines, as it was.
#[derive(Debug, Clone)]
enum Movable {
    Room(h3d_core::model::Room),
    SlabOpening(h3d_core::model::SlabOpening),
}

impl Movable {
    fn outline(&self) -> &Polygon {
        match self {
            Self::Room(room) => &room.outline,
            Self::SlabOpening(hole) => &hole.outline,
        }
    }

    fn id(&self) -> Id {
        match self {
            Self::Room(room) => room.id,
            Self::SlabOpening(hole) => hole.id,
        }
    }

    /// The element, its corner `index` at `at`.
    fn with_corner(&self, index: usize, at: DVec2) -> Element {
        let mut points = self.outline().points().to_vec();
        points[index] = at;
        match self {
            Self::Room(room) => Element::Room(h3d_core::model::Room {
                outline: Polygon::new(points),
                ..room.clone()
            }),
            Self::SlabOpening(hole) => Element::SlabOpening(h3d_core::model::SlabOpening {
                outline: Polygon::new(points),
                ..hole.clone()
            }),
        }
    }
}

/// The handles of an element of `level`, as the edit mode draws them: a wall's ends, a polygon's corners.
fn handles(level: &Level, id: Id) -> Vec<DVec2> {
    if let Some(wall) = level.wall(id) {
        return vec![wall.start, wall.end];
    }
    level
        .rooms
        .iter()
        .find(|room| room.id == id)
        .map(|room| &room.outline)
        .or_else(|| {
            level
                .slab_openings
                .iter()
                .find(|hole| hole.id == id)
                .map(|hole| &hole.outline)
        })
        .map_or_else(Vec::new, |outline| outline.points().to_vec())
}

impl App {
    /// The edit mode's toggle, and its tools while it is on, over the plan's top-left corner.
    pub(super) fn edit_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if self.opened.is_none() {
            return;
        }
        let bar = Rect::from_min_size(rect.min + egui::vec2(8.0, 24.0), egui::vec2(240.0, 28.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(bar));
        ui.horizontal(|ui| {
            if ui.selectable_label(self.editing.on, "Edit").clicked() {
                self.editing.on = !self.editing.on;
                self.end_gesture(ui.ctx());
            }
            if self.editing.on {
                // The tools to come (walls, openings, rooms) join Select here, lot by lot.
                let _ = ui.selectable_label(true, "Select");
            }
        });
    }

    /// In the edit mode, a drag of the plan: what it starts on is grabbed, moved as the pointer goes, recorded when
    /// it ends; Escape or a second finger cancels it. Whether the drag pans the plan instead.
    pub(super) fn edit_drag(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: Rect,
        plan: &PlanView,
    ) -> bool {
        if !self.editing.on {
            return true;
        }
        let model = |pos: Pos2| {
            plan.to_model(super::to_glam(pos - rect.center()))
                .as_dvec2()
        };
        let touch = ui.input(egui::InputState::any_touches);
        let reach = f64::from(super::tap_tolerance(touch) / plan.scale);
        if response.drag_started()
            && let Some(origin) = ui.input(|input| input.pointer.press_origin())
        {
            let grab = self.grab_at(model(origin), reach);
            if let Some(id) = grab_element(&grab) {
                self.select(Some(id));
            }
            self.editing.grab = Some(grab);
        }
        let cancelled =
            ui.input(|input| input.key_pressed(egui::Key::Escape) || input.multi_touch().is_some());
        if cancelled {
            self.cancel_gesture();
            return true;
        }
        let Some(grab) = self.editing.grab.clone() else {
            return true;
        };
        if matches!(grab, Grab::Pan) {
            if response.drag_stopped() {
                self.editing.grab = None;
            }
            return true;
        }
        if response.dragged()
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.follow(&grab, model(pos), reach);
        }
        if response.drag_stopped() {
            self.end_gesture(ui.ctx());
        }
        false
    }

    /// The selection, if the plan shows it on a visible layer: only then has it handles.
    fn shown_selection(&self) -> Option<Id> {
        let (id, plans) = (self.selected?, self.plans.as_ref()?);
        plans
            .level
            .items
            .iter()
            .any(|item| item.element == Some(id) && self.layers.contains(&item.layer))
            .then_some(id)
    }

    /// What a drag starting at `point` grabs: a handle of the selection, else a wall, an opening or an object under
    /// it (on a visible layer); a room's or a slab opening's inside is no handle, and pans.
    fn grab_at(&self, point: DVec2, reach: f64) -> Grab {
        let (Some(opened), Some(plans)) = (&self.opened, &self.plans) else {
            return Grab::Pan;
        };
        let Some(level_ref) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return Grab::Pan;
        };
        let level = opened.shown();
        // The storey's floor slab: its corners are targets too.
        let floor = opened
            .level
            .checked_sub(1)
            .and_then(|index| opened.bundle.project.storeys.get(index))
            .and_then(|storey| Some((storey.id, storey.floor.as_ref()?.outline.points())));
        let polygons: Vec<(Id, &[DVec2])> = floor.into_iter().collect();
        if let Some(id) = self.shown_selection() {
            let nearest = handles(level, id)
                .into_iter()
                .enumerate()
                .map(|(index, at)| (at.distance(point), index, at))
                .filter(|(distance, ..)| *distance <= reach)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, index, _)) = nearest {
                if let Some(wall) = level.wall(id) {
                    let (end, other) = if index == 0 {
                        (AxisEnd::Start, wall.end)
                    } else {
                        (AxisEnd::End, wall.start)
                    };
                    let moving = carried(level, id, Some(end));
                    return Grab::WallEnd {
                        level: level_ref,
                        wall: id,
                        end,
                        other,
                        targets: Targets::of(level, &polygons, &moving),
                    };
                }
                let targets = Targets::of(level, &polygons, &[id]);
                let polygon = level
                    .rooms
                    .iter()
                    .find(|room| room.id == id)
                    .map(|room| Movable::Room(room.clone()))
                    .or_else(|| {
                        level
                            .slab_openings
                            .iter()
                            .find(|hole| hole.id == id)
                            .map(|hole| Movable::SlabOpening(hole.clone()))
                    });
                if let Some(polygon) = polygon {
                    return Grab::Corner {
                        level: level_ref,
                        polygon,
                        index,
                        targets,
                    };
                }
            }
        }
        let layers = &self.layers;
        let Some(id) = plans
            .level
            .hit(point, reach, |layer| layers.contains(&layer))
        else {
            return Grab::Pan;
        };
        if let Some(wall) = level.wall(id) {
            let at = if wall.start.distance(point) <= wall.end.distance(point) {
                wall.start
            } else {
                wall.end
            };
            return Grab::Wall {
                level: level_ref,
                wall: id,
                at,
                start: point,
                targets: Targets::of(level, &polygons, &carried(level, id, None)),
            };
        }
        let movable =
            level.openings.iter().any(|o| o.id == id) || level.objects.iter().any(|o| o.id == id);
        if movable {
            return Grab::Element {
                level: level_ref,
                id,
                start: point,
            };
        }
        Grab::Pan
    }

    /// Moves what `grab` holds to follow the pointer at `point`, snapped: one step of the drag's edit.
    fn follow(&mut self, grab: &Grab, point: DVec2, reach: f64) {
        let (edit, snapped) = match grab {
            Grab::WallEnd {
                level,
                wall,
                end,
                other,
                targets,
            } => {
                let snapped = targets.snap(point, reach, Some(*other));
                let edit = Edit::MoveWallEnd {
                    level: *level,
                    wall: *wall,
                    end: *end,
                    to: snapped.point,
                };
                (edit, Some(snapped))
            }
            Grab::Wall {
                level,
                wall,
                at,
                start,
                targets,
            } => {
                let snapped = targets.snap(*at + (point - *start), reach, Some(*at));
                let edit = Edit::Move {
                    level: *level,
                    id: *wall,
                    by: snapped.point - *at,
                };
                (edit, Some(snapped))
            }
            Grab::Element { level, id, start } => {
                let edit = Edit::Move {
                    level: *level,
                    id: *id,
                    by: point - *start,
                };
                (edit, None)
            }
            Grab::Corner {
                level,
                polygon,
                index,
                targets,
            } => {
                let points = polygon.outline().points();
                let before = points[(index + points.len() - 1) % points.len()];
                let snapped = targets.snap(point, reach, Some(before));
                let edit = Edit::Put {
                    level: *level,
                    element: polygon.with_corner(*index, snapped.point),
                };
                (edit, Some(snapped))
            }
            Grab::Pan => return,
        };
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Ok(levels) = opened.history.drag(&mut opened.bundle.project, &edit) {
            self.editing.snapped = snapped;
            self.redraw(&levels);
        }
    }

    /// Records the drag under way, if any, as one edit.
    fn end_gesture(&mut self, ctx: &egui::Context) {
        self.editing.grab = None;
        self.editing.snapped = None;
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Some(levels) = opened.history.end_drag(&opened.bundle.project) {
            self.changed(ctx, &levels);
        }
    }

    /// Drops the drag under way, if any, the project put back as it was before it.
    fn cancel_gesture(&mut self) {
        self.editing.grab = None;
        self.editing.snapped = None;
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Some(levels) = opened.history.cancel_drag(&mut opened.bundle.project) {
            self.redraw(&levels);
        }
    }

    /// In the edit mode, the selection's handles and the snap's guide, over the plan.
    pub(super) fn paint_edit(&self, painter: &egui::Painter, rect: Rect, plan: &PlanView) {
        if !self.editing.on {
            return;
        }
        let to_pos = |point: DVec2| {
            let offset = plan.to_screen(point.as_vec2());
            rect.center() + egui::vec2(offset.x, offset.y)
        };
        let orange = Color32::from_rgb(230, 120, 20);
        if let (Some(opened), Some(id)) = (&self.opened, self.shown_selection()) {
            for handle in handles(opened.shown(), id) {
                let square = Rect::from_center_size(to_pos(handle), egui::vec2(9.0, 9.0));
                painter.rect_filled(square, 1.0, Color32::WHITE);
                painter.rect_stroke(
                    square,
                    1.0,
                    Stroke::new(1.5, orange),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let Some(snapped) = self.editing.snapped else {
            return;
        };
        let guide = Stroke::new(1.0, Color32::from_rgb(40, 150, 220));
        match snapped.target {
            Target::Point { .. } => {
                painter.circle_stroke(to_pos(snapped.point), 7.0, guide);
            }
            Target::Line { start, end, .. } => {
                painter.line_segment([to_pos(start), to_pos(end)], guide);
                painter.circle_stroke(to_pos(snapped.point), 4.0, guide);
            }
            Target::Step { from } => {
                painter.line_segment([to_pos(from), to_pos(snapped.point)], guide);
            }
            Target::Free => {}
        }
    }
}

/// The element a grab holds, to select it.
fn grab_element(grab: &Grab) -> Option<Id> {
    match grab {
        Grab::WallEnd { wall, .. } | Grab::Wall { wall, .. } => Some(*wall),
        Grab::Element { id, .. } => Some(*id),
        Grab::Corner { polygon, .. } => Some(polygon.id()),
        Grab::Pan => None,
    }
}
