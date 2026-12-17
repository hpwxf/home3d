//! The Select tool (journal/D-009): a drag moves what it starts on (a handle of the selection, else a wall, an
//! opening, an object or a free text; a measurement's line, lot 9q), as one edit of the history.

use eframe::egui::{self, Pos2, Rect};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{AxisEnd, Edit, Element, LevelRef, carried};
use h3d_core::model::{Level, Measurement, Object};
use h3d_core::units::Length;
use h3d_l10n::t;

use super::snap::floor_polygons;
use super::{App, Grab, Movable, Picking, Tool};
use crate::app::regions::Region;
use crate::camera::PlanView;

/// The handles of an element of `level`, as the edit mode draws them: a wall's ends, a polygon's corners, an object's
/// turning handle; a roof's corners, then its sides' middles in its sides' order (lot 11d).
pub(super) fn handles(level: &Level, id: Id) -> Vec<DVec2> {
    if let Some(wall) = level.wall(id) {
        return vec![wall.start, wall.end];
    }
    if let Some(roof) = level.roofs.iter().find(|roof| roof.id == id) {
        let points = roof.outline.points();
        let n = points.len();
        let middles = (0..n).map(|k| (points[k] + points[(k + 1) % n]) / 2.0);
        return points.iter().copied().chain(middles).collect();
    }
    if let Some(object) = level.objects.iter().find(|object| object.id == id) {
        return vec![crate::app::objects::turn_handle(object)];
    }
    // A measurement's ends, which a drag moves (the user's check of 2b).
    if let Some(measurement) = level.measurements.iter().find(|m| m.id == id) {
        return vec![measurement.start.truncate(), measurement.end.truncate()];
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
    /// The Select tool's drag (and the Slab tool's, on the floor's corners), as [`App::edit_drag`] says.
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
            // The Slab tool grabs the floor's corners alone; with shift, command or Select several, a drag draws a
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
                self.grab_at(model(origin), reach, f64::from(plan.scale))
            };
            if let Some(id) = grab_element(&grab) {
                self.select(Some(id));
            }
            if let Grab::RoofCorner { roof, index, .. } = &grab {
                self.editing.roofs.corner = Some((roof.id, *index));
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
    /// (journal/D-009, R18): the level shown's elements on a visible family, then the site's objects drawn
    /// under the storey; not underlays, which no tap selects.
    fn select_held(&mut self, from: DVec2, to: DVec2) {
        let Some(plans) = &self.plans else {
            return;
        };
        let (low, high) = (from.min(to), from.max(to));
        let families = &self.families;
        let mut held = plans.level.held(low, high, |family| {
            family != h3d_core::plan::Family::Underlays && families.contains(&family)
        });
        if let (Some(site), Some(drawing)) = (self.site_under_storey(), &plans.site) {
            held.extend(
                drawing
                    .held(low, high, |family| {
                        family == h3d_core::plan::Family::Objects && families.contains(&family)
                    })
                    .into_iter()
                    .filter(|&id| site.objects.iter().any(|object| object.id == id)),
            );
        }
        // Narrowed to a kind, the rest passed by (lot 9y).
        if let Some(ids) = self.narrowed_to() {
            held.retain(|id| ids.contains(id));
        }
        self.add_to_selection(&held);
    }

    /// The selection, if the plan shows it on a visible family: only then has it handles. A site's object drawn under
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
                .any(|item| item.element == Some(id) && self.families.contains(&item.family))
        };
        let under = self.site_under_storey().is_some_and(|site| {
            site.objects.iter().any(|object| object.id == id)
                && plans.site.as_ref().is_some_and(drawn)
        });
        (drawn(&plans.level) || under).then_some(id)
    }

    /// The elements Select takes while narrowed to a kind (lot 9y): those of that kind on every level, floor slabs
    /// by their storey's identifier; `None` while it takes every kind.
    pub(in crate::app) fn narrowed_to(&self) -> Option<std::collections::HashSet<Id>> {
        let (_, kinds) = super::panel::narrowed_kinds(self.editing.narrowed()?)?;
        let opened = self.opened.as_ref()?;
        Some(
            opened
                .all_elements()
                .into_iter()
                .filter(|element| kinds.contains(&element.kind))
                .map(|element| element.id)
                .collect(),
        )
    }

    /// The kind Select is narrowed to, with its article, for the status bar ("a door"); empty while it is not.
    pub(in crate::app) fn narrowed_name(&self) -> String {
        self.editing
            .narrowed()
            .and_then(super::panel::narrowed_kinds)
            .map_or_else(String::new, |(key, _)| t!("kind-indefinite", kind = key))
    }

    /// The site, when the plan shows a storey with the site drawn under it: its objects are the storey's plan's to
    /// select, move and delete too, a tree or the car going on the site whatever the storey shown.
    fn site_under_storey(&self) -> Option<&Level> {
        let opened = self.opened.as_ref()?;
        self.site_in_plan().then_some(&opened.bundle.project.site)
    }

    /// The site's object under `point`, within `reach`, where the plan draws the site under the storey shown, its
    /// objects' family visible.
    pub(in crate::app) fn site_object_at(&self, point: DVec2, reach: f64) -> Option<&Object> {
        let site = self.site_under_storey()?;
        let families = &self.families;
        let narrowed = self.narrowed_to();
        let id = self
            .plans
            .as_ref()?
            .site
            .as_ref()?
            .hit(point, reach, |family| {
                family == h3d_core::plan::Family::Objects && families.contains(&family)
            })
            .filter(|id| narrowed.as_ref().is_none_or(|ids| ids.contains(id)))?;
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

    /// The grab of the selection's handle nearest `point` within `reach`, if any: a wall's end, an object's turning
    /// handle, a measurement's end, a roof's corner or side's middle, a polygon's corner.
    fn handle_grab(
        &self,
        point: DVec2,
        reach: f64,
        targets: &dyn Fn(Vec<Id>) -> super::Targets,
    ) -> Option<Grab> {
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
                    return Some(Grab::WallEnd {
                        level: level_ref,
                        wall: id,
                        end,
                        other,
                        targets: targets(moving),
                    });
                }
                if let Some(grab) = turn_grab(level, level_ref, id, point) {
                    return Some(grab);
                }
                if let Some(measurement) = level.measurements.iter().find(|m| m.id == id) {
                    return Some(Grab::MeasureEnd {
                        level: level_ref,
                        measurement: measurement.clone(),
                        end: index,
                        targets: targets(vec![id]),
                    });
                }
                let targets = targets(vec![id]);
                if let Some(roof) = level.roofs.iter().find(|roof| roof.id == id) {
                    return Some(roof_corner_grab(
                        level_ref,
                        roof,
                        (index, level.openings.len()),
                        targets,
                    ));
                }
                if let Some(polygon) = outlined(level, id) {
                    return Some(Grab::Corner {
                        level: level_ref,
                        polygon,
                        index,
                        targets,
                    });
                }
            }
        }
        None
    }

    /// What a drag starting at `point` grabs: a handle of the selection, else a wall, an opening or an object under
    /// it (on a visible family); a room's or a slab opening's inside is no handle, and pans.
    fn grab_at(&self, point: DVec2, reach: f64, scale: f64) -> Grab {
        let (Some(opened), Some(_)) = (&self.opened, &self.plans) else {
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
        if let Some(grab) = self.handle_grab(point, reach, &targets) {
            return grab;
        }
        // An opening's gap first: what the plan draws over it (a slab opening) would take it (lot 9o). A roof window
        // over what the drag would only pan (a room's inside, a slab, its roof) takes it (the user's check of 9t); an
        // object, a wall or a stair under it keeps it.
        let found = self.element_at(point, reach, scale);
        let narrowed = self.narrowed_to();
        let Some(id) = self
            .roof_window_taking(level, point, found, &hidden)
            .filter(|id| narrowed.as_ref().is_none_or(|ids| ids.contains(id)))
            .or(found)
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
            && let Some(dragged) = self.opening_grab(level_ref, opening, point, reach)
        {
            return Grab::Opening(dragged);
        }
        if let Some(object) = level.objects.iter().find(|o| o.id == id) {
            return Grab::Element {
                level: level_ref,
                object: object.clone(),
                start: point,
            };
        }
        if let Some(grab) = stair_grab(level, level_ref, id, point, || targets(vec![id]))
            .or_else(|| roof_window_grab(level, level_ref, id, point))
            .or_else(|| annotation_grab(level, level_ref, id, point, reach))
        {
            return grab;
        }
        // A storey's element no drag moves (a room's inside, a roof): a site's object under it, else a pan.
        self.site_grab(point, reach)
    }

    /// The roof window of `level` a drag starting at `point` takes over `found`, what lies under it in plan: none
    /// when the roofs' family is hidden, the window or its roof hidden (`hidden`), or `found` is no element a drag only
    /// pans (the user's check of 9t).
    fn roof_window_taking(
        &self,
        level: &Level,
        point: DVec2,
        found: Option<Id>,
        hidden: &[Id],
    ) -> Option<Id> {
        let opened = self.opened.as_ref()?;
        if !self.families.contains(&h3d_core::plan::Family::Roofs)
            || found.is_some_and(|under| !yields_to_a_roof_window(opened, level, under))
        {
            return None;
        }
        let roofs = level.roofs.iter().filter(|roof| !hidden.contains(&roof.id));
        crate::app::roofs::roof_window_under(roofs, point).filter(|id| !hidden.contains(id))
    }

    /// With the Slab tool, what a drag starting at `point` grabs: the storey's floor slab's corner within `reach`,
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
            Grab::Stair { .. } | Grab::MeasureEnd { .. } | Grab::RoofWindow { .. } => {
                let Some(followed) = stair_or_measure_followed(grab, point, reach) else {
                    return;
                };
                followed
            }
            Grab::Opening(dragged) => {
                let Some((edit, snapped, armed)) = self.opening_dragged(dragged, point, reach)
                else {
                    return;
                };
                if let Some(Grab::Opening(held)) = &mut self.editing.grab {
                    held.armed = armed;
                }
                (edit, snapped)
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
            Grab::Text { .. } | Grab::Offset { .. } => {
                let Some(edit) = annotation_followed(grab, point) else {
                    return;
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
                let edit = polygon.with_corner(*level, *index, snapped.point);
                (edit, Some(snapped))
            }
            Grab::RoofCorner {
                level,
                roof,
                index,
                targets,
                ..
            } => {
                let Some((edit, snapped)) =
                    roof_corner_followed(*level, roof, *index, (targets, point, reach))
                else {
                    return;
                };
                (edit, Some(snapped))
            }
            Grab::Rectangle { .. } | Grab::Pan => return,
        };
        self.drag_step(&edit, snapped, matches!(grab, Grab::RoofCorner { .. }));
    }

    /// Shows `edit` as the drag's current step, snapped at `snapped`; refused, the last step stays shown. A roof's
    /// corner (`roof`) where the generator refuses it: why kept, said once the drag ends (lot 11d).
    fn drag_step(&mut self, edit: &Edit, snapped: Option<h3d_core::snap::Snapped>, roof: bool) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        match opened.history.drag(&mut opened.bundle.project, edit) {
            Ok(levels) => {
                self.editing.roofs.refused = None;
                self.editing.snapped = snapped;
                self.redraw(&levels);
            }
            Err(error) if roof => {
                self.editing.roofs.refused = Some(crate::said::edit_error(&error, &[]));
            }
            Err(_) => {}
        }
    }

    /// Records the drag under way, if any, as one edit.
    pub(in crate::app) fn end_gesture(&mut self, ctx: &egui::Context) {
        // An imported roof's handle made it ours: the sides it made gables said once recorded (lot 11d).
        let made = match &self.editing.grab {
            Some(Grab::RoofCorner {
                level,
                roof,
                made,
                openings,
                ..
            }) => Some((roof.id, *made, (*level, *openings))),
            _ => None,
        };
        self.editing.grab = None;
        self.editing.snapped = None;
        let refused = self.editing.roofs.refused.take();
        // An opening fitted to the wall it was dragged onto: said once recorded (lot 9o).
        let fitted = self.editing.openings.take_fitted();
        let Some(opened) = &mut self.opened else {
            return;
        };
        if let Some(levels) = opened.history.end_drag(&opened.bundle.project) {
            self.changed(ctx, &levels);
            if fitted.is_some() {
                self.saving.notice = fitted;
            }
            if let Some((roof, made, (level, openings))) = made {
                self.say_made_gables(roof, made);
                self.say_openings_gone(level, openings);
            }
        } else if made.is_some() {
            // Every step refused, or none: no corner was added.
            self.editing.roofs.corner = None;
        }
        if refused.is_some() {
            self.error = refused;
        }
    }

    /// Drops the drag under way, if any, the project put back as it was before it.
    fn cancel_gesture(&mut self) {
        self.editing.grab = None;
        self.editing.snapped = None;
        self.editing.openings.take_fitted();
        self.editing.roofs.refused = None;
        // A side's middle grabbed chose the corner its drag would have added.
        self.editing.roofs.corner = None;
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
    // Its box seen from above, a tilted one's (lot 9t).
    let (centre, half) = object.footprint();
    let local = DVec2::from_angle(-object.rotation.in_radians()).rotate(point - centre);
    if local.x.abs() <= half.x && local.y.abs() <= half.y {
        return None;
    }
    Some(Grab::Turn {
        level: level_ref,
        object: object.clone(),
    })
}

/// Grabbing the free text or the measurement `id` of `level`, if it is one, a drag starting at `point` (lot 9q): a
/// text moves; a measurement's line, taken within `reach` of it (not by an extension line, which runs over what it
/// measures), moves by as much as the pointer across it, its ends staying.
fn annotation_grab(
    level: &Level,
    level_ref: LevelRef,
    id: Id,
    point: DVec2,
    reach: f64,
) -> Option<Grab> {
    if let Some(text) = level.texts.iter().find(|t| t.id == id) {
        return Some(Grab::Text {
            level: level_ref,
            text: text.clone(),
            start: point,
        });
    }
    let measurement = level.measurements.iter().find(|m| m.id == id)?;
    let (a, b) = (measurement.start.truncate(), measurement.end.truncate());
    let normal = (b - a).normalize_or_zero().perp();
    let offset = normal * measurement.offset.in_metres();
    let (line_a, line_b) = (a + offset, b + offset);
    let along = line_b - line_a;
    let t = ((point - line_a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
    (point.distance(line_a + along * t) <= reach).then(|| Grab::Offset {
        level: level_ref,
        measurement: measurement.clone(),
        start: point,
    })
}

/// The edit that follows a stair's or a measurement's end's grab to `point`, snapped within `reach`, and what it
/// snapped to (the user's check of 2b), or a roof window's along its slope (of 9t); `None` for any other grab, or a
/// roof window off its slope.
fn stair_or_measure_followed(
    grab: &Grab,
    point: DVec2,
    reach: f64,
) -> Option<(Edit, Option<h3d_core::snap::Snapped>)> {
    match grab {
        Grab::Stair {
            level,
            stair,
            at,
            start,
            targets,
        } => {
            // Its start snapped, as the Stair tool's first tap.
            let snapped = targets.snap(*at + (point - *start), reach, None);
            let by = snapped.point - *at;
            let (level, id) = (*level, *stair);
            Some((Edit::Move { level, id, by }, Some(snapped)))
        }
        Grab::MeasureEnd {
            level,
            measurement,
            end,
            targets,
        } => {
            let other = [measurement.start, measurement.end][1 - end].truncate();
            let snapped = targets.snap(point, reach, Some(other));
            let edit = measure_end_moved(*level, measurement, *end, snapped.point);
            Some((edit, Some(snapped)))
        }
        // Along its slope, by as much as the pointer (the user's check of 9t).
        Grab::RoofWindow {
            level,
            roof,
            window,
            middle,
            start,
        } => {
            let moved =
                crate::app::roofs::roof_window_moved(roof, *window, *middle + (point - *start))?;
            let edit = Edit::Put {
                level: *level,
                element: Element::Roof(moved),
            };
            Some((edit, None))
        }
        _ => None,
    }
}

/// Whether `id`, under a roof window in plan, lets a drag starting there take the window: what a drag would only
/// pan, a room's inside, a slab opening, a roof, the storey's floor slab (its storey's identifier).
fn yields_to_a_roof_window(opened: &crate::project::Opened, level: &Level, id: Id) -> bool {
    level.rooms.iter().any(|room| room.id == id)
        || level.slab_openings.iter().any(|hole| hole.id == id)
        || level.roofs.iter().any(|roof| roof.id == id)
        || opened
            .bundle
            .project
            .storeys
            .iter()
            .any(|storey| storey.id == id)
}

/// Grabbing the stair `id` of `level`, if it is one, from where the drag starts at `point`, its start snapped to
/// `targets` (the user's check of 2b).
fn stair_grab(
    level: &Level,
    level_ref: LevelRef,
    id: Id,
    point: DVec2,
    targets: impl FnOnce() -> h3d_core::snap::Targets,
) -> Option<Grab> {
    let stair = level.stairs.iter().find(|s| s.id == id)?;
    Some(Grab::Stair {
        level: level_ref,
        stair: id,
        at: stair.start,
        start: point,
        targets: targets(),
    })
}

/// Grabbing the window on a roof's slope `id` of `level`, if it is one a drag moves (on a generated roof's slope, or
/// ours on a roof keeping LH3D's faces), from where the drag starts at `point` (the user's check of 9t).
fn roof_window_grab(level: &Level, level_ref: LevelRef, id: Id, point: DVec2) -> Option<Grab> {
    let (roof, middle) = level
        .roofs
        .iter()
        .find_map(|roof| Some((roof, crate::app::roofs::roof_window_middle(roof, id)?)))?;
    Some(Grab::RoofWindow {
        level: level_ref,
        roof: roof.clone(),
        window: id,
        middle,
        start: point,
    })
}

/// The edit that puts the end `end` (0 its start, 1 its end) of `measurement` at `to`, at its height, freed of what it
/// was bound to: no longer that element's point, as the Measure tool makes it (the user's check of 2b).
fn measure_end_moved(level: LevelRef, measurement: &Measurement, end: usize, to: DVec2) -> Edit {
    let mut moved = measurement.clone();
    let point = if end == 0 {
        &mut moved.start
    } else {
        &mut moved.end
    };
    *point = to.extend(point.z);
    moved.bindings[end] = None;
    Edit::Put {
        level,
        element: Element::Measurement(moved),
    }
}

/// The edit that follows a text's or a measurement's grab to `point`; `None` for any other grab.
fn annotation_followed(grab: &Grab, point: DVec2) -> Option<Edit> {
    match grab {
        Grab::Text { level, text, start } => Some(Edit::Move {
            level: *level,
            id: text.id,
            by: point - *start,
        }),
        Grab::Offset {
            level,
            measurement,
            start,
        } => {
            let normal = (measurement.end - measurement.start)
                .truncate()
                .normalize_or_zero()
                .perp();
            let offset = measurement.offset + Length::metres((point - *start).dot(normal));
            Some(Edit::Put {
                level: *level,
                element: Element::Measurement(Measurement {
                    offset,
                    ..measurement.clone()
                }),
            })
        }
        _ => None,
    }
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

/// The grab of `roof`'s handle `index`, in `level`, as [`handles`] orders them: a corner, or a side's middle, the side
/// split there into two that keep its settings ([`h3d_core::roofing::split_side`]), the corner added the one dragged.
/// An imported roof is ours from then on, its faces dropped as by any edit of its outline.
fn roof_corner_grab(
    level: LevelRef,
    roof: &h3d_core::model::Roof,
    (index, openings): (usize, usize),
    targets: super::Targets,
) -> Grab {
    let mut roof = roof.clone();
    let made = crate::app::roofs::ours(&mut roof);
    let points = roof.outline.points();
    let n = points.len();
    if index < n {
        return Grab::RoofCorner {
            level,
            roof,
            index,
            made,
            openings,
            targets,
        };
    }
    let side = index - n;
    let half = points[side].distance(points[(side + 1) % n]) / 2.0;
    match h3d_core::roofing::split_side(&roof, side, Length::metres(half)) {
        Some(split) => Grab::RoofCorner {
            level,
            roof: split,
            index: side + 1,
            made,
            openings,
            targets,
        },
        None => Grab::Pan,
    }
}

/// The edit putting `roof`'s corner `index`, in `level`, at `point` snapped to `targets` within `reach`, from the corner
/// before it, with where it snapped; `None` for a corner it lacks.
fn roof_corner_followed(
    level: LevelRef,
    roof: &h3d_core::model::Roof,
    index: usize,
    (targets, point, reach): (&super::Targets, DVec2, f64),
) -> Option<(Edit, h3d_core::snap::Snapped)> {
    let points = roof.outline.points();
    let before = points[(index + points.len() - 1) % points.len()];
    let snapped = targets.snap(point, reach, Some(before));
    let moved = h3d_core::roofing::corner_moved(roof, index, snapped.point)?;
    let edit = Edit::Put {
        level,
        element: Element::Roof(moved),
    };
    Some((edit, snapped))
}

/// The element a grab holds, to select it.
fn grab_element(grab: &Grab) -> Option<Id> {
    match grab {
        Grab::WallEnd { wall, .. } | Grab::Wall { wall, .. } => Some(*wall),
        Grab::Stair { stair, .. } => Some(*stair),
        Grab::RoofCorner { roof, .. } => Some(roof.id),
        Grab::RoofWindow { window, .. } => Some(*window),
        Grab::Opening(dragged) => Some(dragged.opening.id),
        Grab::Element { object, .. } | Grab::Turn { object, .. } => Some(object.id),
        Grab::Text { text, .. } => Some(text.id),
        Grab::Offset { measurement, .. } | Grab::MeasureEnd { measurement, .. } => {
            Some(measurement.id)
        }
        Grab::Corner { polygon, .. } if !matches!(polygon, Movable::Floor(..)) => {
            Some(polygon.id())
        }
        // A floor's corner selects nothing: its storey is no element of the plan.
        Grab::Corner { .. } | Grab::Rectangle { .. } | Grab::Pan => None,
    }
}
