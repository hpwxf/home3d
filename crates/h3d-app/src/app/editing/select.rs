//! The Select tool (journal/D-009): a drag moves what it starts on (a handle of the selection, else a wall, an
//! opening or an object), as one edit of the history.

use eframe::egui::{self, Pos2, Rect};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{AxisEnd, Edit, LevelRef, carried};
use h3d_core::model::{Level, Object};
use h3d_core::units::Length;

use super::snap::floor_polygons;
use super::{App, Grab, Movable, Picking, Tool};
use crate::app::regions::Region;
use crate::camera::PlanView;

/// The handles of an element of `level`, as the edit mode draws them: a wall's ends, a polygon's corners, an object's
/// turning handle.
pub(super) fn handles(level: &Level, id: Id) -> Vec<DVec2> {
    if let Some(wall) = level.wall(id) {
        return vec![wall.start, wall.end];
    }
    if let Some(object) = level.objects.iter().find(|object| object.id == id) {
        return vec![crate::app::objects::turn_handle(object)];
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
    /// The Select tool's drag (and the Floor tool's, on the floor's corners), as [`App::edit_drag`] says.
    pub(super) fn select_drag(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: Rect,
        plan: &PlanView,
    ) -> bool {
        let model = |pos: Pos2| {
            plan.to_model(crate::app::to_glam(pos - rect.center()))
                .as_dvec2()
        };
        let touch = ui.input(egui::InputState::any_touches);
        let reach = f64::from(crate::app::tap_tolerance(touch) / plan.scale);
        if response.drag_started() && self.taken.press {
            // A press that closed a menu moves nothing: it pans.
            self.editing.grab = Some(Grab::Pan);
        } else if response.drag_started()
            && let Some(origin) = ui.input(|input| input.pointer.press_origin())
        {
            // The Floor tool grabs the floor's corners alone; with shift, command or Select several, a drag draws a
            // rectangle.
            let rectangle = self.editing.tool == Tool::Select
                && (self.editing.picking == Picking::Several
                    || ui.input(|input| input.modifiers.shift || input.modifiers.command));
            let grab = if rectangle {
                Grab::Rectangle {
                    from: model(origin),
                    to: model(origin),
                }
            } else if self.editing.tool == Tool::Region(Region::Floor) {
                self.floor_corner(model(origin), reach)
            } else {
                self.grab_at(model(origin), reach)
            };
            if let Some(id) = grab_element(&grab) {
                self.select(Some(id));
            }
            self.editing.grab = Some(grab);
        }
        let cancelled = ui.input(|input| {
            !self.taken.keys && input.key_pressed(egui::Key::Escape)
                || input.multi_touch().is_some()
        });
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
        if let Grab::Rectangle { from, .. } = grab {
            let to = response.interact_pointer_pos().map_or(from, model);
            self.editing.grab = Some(Grab::Rectangle { from, to });
            if response.drag_stopped() {
                self.editing.grab = None;
                self.select_held(from, to);
            }
            return false;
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

    /// Adds to the selection what the rectangle from `from` to `to` holds whole, as a tap would take it
    /// (journal/D-009, R-new-several): the level shown's elements on a visible layer, then the site's objects drawn
    /// under the storey; not underlays, which no tap selects.
    fn select_held(&mut self, from: DVec2, to: DVec2) {
        let Some(plans) = &self.plans else {
            return;
        };
        let (low, high) = (from.min(to), from.max(to));
        let layers = &self.layers;
        let mut held = plans.level.held(low, high, |layer| {
            layer != h3d_core::plan::Layer::Underlays && layers.contains(&layer)
        });
        if let (Some(site), Some(drawing)) = (self.site_under_storey(), &plans.site) {
            held.extend(
                drawing
                    .held(low, high, |layer| {
                        layer == h3d_core::plan::Layer::Objects && layers.contains(&layer)
                    })
                    .into_iter()
                    .filter(|&id| site.objects.iter().any(|object| object.id == id)),
            );
        }
        self.add_to_selection(&held);
    }

    /// The selection, if the plan shows it on a visible layer: only then has it handles. A site's object drawn under
    /// the storey shown counts, its handles being the storey's plan's to drag. With several selected, none: they
    /// move one by one.
    pub(in crate::app) fn shown_selection(&self) -> Option<Id> {
        if self.several_selected() {
            return None;
        }
        let (id, plans) = (self.selected?, self.plans.as_ref()?);
        let drawn = |drawing: &h3d_core::plan::Drawing| {
            drawing
                .items
                .iter()
                .any(|item| item.element == Some(id) && self.layers.contains(&item.layer))
        };
        let under = self.site_under_storey().is_some_and(|site| {
            site.objects.iter().any(|object| object.id == id)
                && plans.site.as_ref().is_some_and(drawn)
        });
        (drawn(&plans.level) || under).then_some(id)
    }

    /// The site, when the plan shows a storey with the site drawn under it: its objects are the storey's plan's to
    /// select, move and delete too, a tree or the car going on the site whatever the storey shown.
    fn site_under_storey(&self) -> Option<&Level> {
        let opened = self.opened.as_ref()?;
        (self.site_under && opened.level > 0).then_some(&opened.bundle.project.site)
    }

    /// The site's object under `point`, within `reach`, where the plan draws the site under the storey shown, its
    /// objects' layer visible.
    pub(in crate::app) fn site_object_at(&self, point: DVec2, reach: f64) -> Option<&Object> {
        let site = self.site_under_storey()?;
        let layers = &self.layers;
        let id = self
            .plans
            .as_ref()?
            .site
            .as_ref()?
            .hit(point, reach, |layer| {
                layer == h3d_core::plan::Layer::Objects && layers.contains(&layer)
            })?;
        site.objects.iter().find(|object| object.id == id)
    }

    /// What a drag starting at `point` grabs among the site's objects drawn under the storey shown: the one under it,
    /// else nothing, and the drag pans.
    fn site_grab(&self, point: DVec2, reach: f64) -> Grab {
        self.site_object_at(point, reach)
            .map_or(Grab::Pan, |object| Grab::Element {
                level: LevelRef::Site,
                object: object.clone(),
                start: point,
            })
    }

    /// The level among those the plan draws that holds `id`, and its reference: the site under the storey shown for
    /// one of the site's objects, else the level shown; `None` when neither holds it.
    pub(in crate::app) fn holding_level(&self, id: Id) -> Option<(&Level, LevelRef)> {
        let opened = self.opened.as_ref()?;
        if let Some(site) = self.site_under_storey()
            && site.objects.iter().any(|object| object.id == id)
        {
            return Some((site, LevelRef::Site));
        }
        let shown = opened.shown();
        LevelRef::holding(&opened.bundle.project, id)
            .filter(|_| shown.ids().any(|held| held == id))
            .map(|level| (shown, level))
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
        let polygons = floor_polygons(opened);
        // What the grab moves, and what the plan does not draw, are no targets.
        let hidden = self.hidden_out();
        let targets =
            |moving: Vec<Id>| self.targets(opened, &polygons, &[moving, hidden.clone()].concat());
        if let Some(id) = self.shown_selection()
            && let Some((level, level_ref)) = self.holding_level(id)
        {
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
                        targets: targets(moving),
                    };
                }
                if let Some(grab) = turn_grab(level, level_ref, id, point) {
                    return grab;
                }
                let targets = targets(vec![id]);
                if let Some(polygon) = outlined(level, id) {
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
            return self.site_grab(point, reach);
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
                targets: targets(carried(level, id, None)),
            };
        }
        if let Some(opening) = level.openings.iter().find(|o| o.id == id)
            && let (Some(extent), Some(wall)) = (opening.extent(), level.wall(opening.wall))
        {
            return Grab::Opening {
                level: level_ref,
                id,
                start: point,
                first: extent.start.in_metres(),
                direction: wall.direction(),
            };
        }
        if let Some(object) = level.objects.iter().find(|o| o.id == id) {
            return Grab::Element {
                level: level_ref,
                object: object.clone(),
                start: point,
            };
        }
        // A storey's element no drag moves (a room's inside, a roof): a site's object under it, else a pan.
        self.site_grab(point, reach)
    }

    /// With the Floor tool, what a drag starting at `point` grabs: the storey's floor slab's corner within `reach`,
    /// else nothing, and the drag pans.
    fn floor_corner(&self, point: DVec2, reach: f64) -> Grab {
        let Some(opened) = &self.opened else {
            return Grab::Pan;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return Grab::Pan;
        };
        let storey = opened
            .level
            .checked_sub(1)
            .and_then(|index| opened.bundle.project.storeys.get(index));
        let Some((storey, floor)) =
            storey.and_then(|storey| Some((storey.id, storey.floor.clone()?)))
        else {
            return Grab::Pan;
        };
        let nearest = floor
            .outline
            .points()
            .iter()
            .enumerate()
            .map(|(index, at)| (at.distance(point), index))
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.map_or(Grab::Pan, |(_, index)| Grab::Corner {
            level,
            targets: self.targets(opened, &[], &self.hidden_out()),
            polygon: Movable::Floor(storey, floor),
            index,
        })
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
            Grab::Opening {
                level,
                id,
                start,
                first,
                direction,
            } => {
                let wanted = Length::metres(first + direction.dot(point - *start));
                let slide = self.opened.as_ref().and_then(|opened| {
                    h3d_core::snap::along_wall(opened.shown(), *id, wanted, reach)
                });
                let at = slide.map_or(wanted, |slide| slide.start);
                let edit = Edit::Move {
                    level: *level,
                    id: *id,
                    by: *direction * (at.in_metres() - first),
                };
                (edit, slide.map(|slide| slide.snapped))
            }
            Grab::Element {
                level,
                object,
                start,
            } => (
                self.object_moved(*level, object, point - *start, reach),
                None,
            ),
            Grab::Turn { level, object } => {
                (crate::app::objects::turned(*level, object, point), None)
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
                let edit = polygon.with_corner(*level, *index, snapped.point);
                (edit, Some(snapped))
            }
            Grab::Rectangle { .. } | Grab::Pan => return,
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
    pub(in crate::app) fn end_gesture(&mut self, ctx: &egui::Context) {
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
}

/// Grabbing the turning handle of the object `id` of `level`, if it is one, unless `point` is on the object itself:
/// zoomed out, the handle's reach covers part of the object, which a drag there moves.
fn turn_grab(level: &Level, level_ref: LevelRef, id: Id, point: DVec2) -> Option<Grab> {
    let object = level.objects.iter().find(|object| object.id == id)?;
    let local =
        DVec2::from_angle(-object.rotation.in_radians()).rotate(point - object.position.truncate());
    let half = object.size.truncate() / 2.0;
    if local.x.abs() <= half.x && local.y.abs() <= half.y {
        return None;
    }
    Some(Grab::Turn {
        level: level_ref,
        object: object.clone(),
    })
}

/// The room or slab opening `id` of `level`, whose corners a drag moves.
fn outlined(level: &Level, id: Id) -> Option<Movable> {
    level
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
        })
}

/// The element a grab holds, to select it.
fn grab_element(grab: &Grab) -> Option<Id> {
    match grab {
        Grab::WallEnd { wall, .. } | Grab::Wall { wall, .. } => Some(*wall),
        Grab::Opening { id, .. } => Some(*id),
        Grab::Element { object, .. } | Grab::Turn { object, .. } => Some(object.id),
        Grab::Corner { polygon, .. } if !matches!(polygon, Movable::Floor(..)) => {
            Some(polygon.id())
        }
        // A floor's corner selects nothing: its storey is no element of the plan.
        Grab::Corner { .. } | Grab::Rectangle { .. } | Grab::Pan => None,
    }
}
