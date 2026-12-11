//! Doors, windows and empty openings edited (lots 4h, 9o): placed on a wall by a tap at the tool's sizes, fitted to
//! the stretch of the wall free of walls and openings and to the wall's height, saying so; their width, height and sill
//! typed, duplicated beside themselves; selected by a tap in their gap; dragged along their wall onto their
//! neighbours, or onto another wall, in `editing/select.rs`. Each is kept within its wall's free stretches
//! (`h3d_core::snap`): an opening there cuts into no other wall.

use crate::app::typing::TypedFields as _;
use std::borrow::Cow;

use eframe::egui;
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::{FillingKind, Level, Opening, OpeningExtent, Wall, WallMaterials};
use h3d_core::plan::Family;
use h3d_core::snap::{Snapped, along_wall, fitted_to_free_span, free_spans, within_free_span};
use h3d_core::units::Length;
use h3d_l10n::t;

use super::{App, length_fields};

/// The narrowest a tool makes an opening to fit the stretch of wall tapped (journal/D-009, R26): a stretch
/// narrower takes none, and the opening goes to the nearest one this wide, or its own width if less.
const NARROWEST: Length = Length::metres(0.4);

/// The openings' tools' state (journal/D-009, R26): the sizes the Door, Window and Opening tools give the
/// next opening of their kind, as their fields set them, at first those such an opening usually has
/// ([`Opening::new`]); and what a drag changed to fit an opening to another wall, said when it ends.
#[derive(Debug, Clone)]
pub(super) struct Openings {
    sizes: Sizes,
    fitted: Option<String>,
    /// The size of the roof windows the Window tool places on a slope, metres: along the side's edge, up the slope.
    roof_window: DVec2,
}

impl Default for Openings {
    fn default() -> Self {
        Self {
            sizes: Sizes::default(),
            fitted: None,
            // The roof window kit's modelled size (journal/D-011, R2).
            roof_window: DVec2::new(0.78, 1.18),
        }
    }
}

/// The next opening's size, by kind.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    door: Size,
    window: Size,
    empty: Size,
}

/// An opening dragged, as it was when the drag started (`editing/select.rs`).
#[derive(Debug, Clone)]
pub(super) struct Dragged {
    /// Its level.
    level: LevelRef,
    /// The opening as it was: its wall, its place and its size.
    pub(super) opening: Opening,
    /// Where the drag started.
    start: DVec2,
    /// Its first side, metres along its wall from the wall's start, when the drag started.
    first: f64,
    /// Its wall's direction, a unit vector.
    direction: DVec2,
    /// Whether the pointer has been over its own wall since the drag started, or started in its gap: only then does a
    /// wall it goes over take it (a door's leaf lies along the wall beside it, at a corner).
    pub(super) armed: bool,
}

/// An opening's size before it is placed: its width along its wall, its height and its sill above the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Size {
    width: Length,
    height: Length,
    sill: Length,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            door: Size::usual(FillingKind::Door),
            window: Size::usual(FillingKind::Window),
            empty: Size::usual(FillingKind::None),
        }
    }
}

impl Openings {
    /// What the last drag changed to fit an opening to another wall, taken to be said once.
    pub(super) fn take_fitted(&mut self) -> Option<String> {
        self.fitted.take()
    }

    /// The size of the next roof window on a slope, metres: along the side's edge, up the slope.
    pub(super) fn roof_window(&self) -> DVec2 {
        self.roof_window
    }
}

impl Sizes {
    /// The next opening's of `kind`, to change.
    fn of(&mut self, kind: FillingKind) -> &mut Size {
        match kind {
            FillingKind::Door => &mut self.door,
            FillingKind::Window => &mut self.window,
            FillingKind::None => &mut self.empty,
        }
    }
}

impl Size {
    /// The size [`Opening::new`] gives an opening of `kind`: the core's, read back rather than repeated.
    fn usual(kind: FillingKind) -> Self {
        let wall = Wall {
            id: Id::from_u128(0),
            start: DVec2::ZERO,
            end: DVec2::new(10.0, 0.0),
            thickness: Length::metres(0.2),
            height_start: Length::metres(3.0),
            height_end: Length::metres(3.0),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
        };
        let extent = Opening::new(Id::from_u128(1), &wall, kind, Length::metres(5.0))
            .extent()
            .expect("a new opening's outline is a rectangle");
        Self {
            width: extent.width,
            height: extent.head - extent.sill,
            sill: extent.sill,
        }
    }

    /// Its sill and head on a wall whose top is `top` above the floor: the head no higher than the top; the sill kept,
    /// unless that leaves less than half its height, then lowered to keep that half, never under the floor.
    fn within(self, top: Length) -> (Length, Length) {
        let head = (self.sill + self.height).min(top);
        let sill = self.sill.min(head - self.height / 2.0).max(Length::ZERO);
        (sill, head)
    }
}

impl App {
    /// The Door, Window or Opening tool's settings in the side panel: the next opening's width, height and sill
    /// (metres), the same rows for every kind while the tool is chosen, named apart from a selected opening's; and the
    /// size of a window placed on a roof's slope, greyed but for the Window tool (the user's check of 9t).
    pub(super) fn opening_panel(&mut self, ui: &mut egui::Ui, kind: FillingKind) {
        let name = kind_key(kind);
        ui.separator();
        ui.heading(t!("opening-tool", kind = name));
        let size = self.editing.openings.sizes.of(kind);
        egui::Grid::new(("opening tool", name)).show(ui, |ui| {
            for (field, value, least) in [
                ("width", &mut size.width, 0.05),
                ("height", &mut size.height, 0.05),
                ("sill", &mut size.sill, 0.0),
            ] {
                let label = ui.label(t!("opening-tool-size", kind = name, size = field));
                let mut metres = value.in_metres();
                // A field per kind and size: text being typed for a door never lands in a window's.
                ui.push_id((name, field), |ui| {
                    ui.add_typed(
                        crate::app::typing::number(&mut metres)
                            .speed(0.005)
                            .range(least..=10.0)
                            .clamp_existing_to_range(false)
                            // Typed, the size applies once, on Enter or when the field is left.
                            .update_while_editing(false)
                            .max_decimals(3),
                    )
                })
                .inner
                .labelled_by(label.id);
                *value = Length::metres(metres);
                ui.end_row();
            }
        });
        let roof_window = &mut self.editing.openings.roof_window;
        ui.add_enabled_ui(kind == FillingKind::Window, |ui| {
            egui::Grid::new("roof window tool").show(ui, |ui| {
                for (field, name, value) in [
                    (
                        "roof window width",
                        t!("opening-roof-window-width"),
                        &mut roof_window.x,
                    ),
                    (
                        "roof window length",
                        t!("opening-roof-window-length"),
                        &mut roof_window.y,
                    ),
                ] {
                    let label = ui.label(name);
                    ui.push_id(field, |ui| {
                        ui.add_typed(
                            crate::app::typing::number(value)
                                .speed(0.005)
                                .range(0.2..=5.0)
                                .update_while_editing(false)
                                .max_decimals(2),
                        )
                    })
                    .inner
                    .labelled_by(label.id);
                    ui.end_row();
                }
            });
        });
    }

    /// A tap at `point` with the Door, Window or Opening tool: an opening of `kind` on the wall under it, shown, at the
    /// tool's size, selected once placed (journal/D-009, R26); off any wall, a window on the roof's slope there
    /// ([`App::place_roof_window`], `met` the height a tap in the 3D view met the model at). Its middle where tapped, in the stretch of the
    /// wall free of walls and openings that holds it, narrowed to that stretch; tapped where it cannot be, or on a
    /// stretch narrower than [`NARROWEST`], in the nearest stretch that wide; its head no higher than the wall. The
    /// status bar says what was changed to fit; a message why where it cannot go.
    pub(super) fn place_opening(
        &mut self,
        kind: FillingKind,
        point: DVec2,
        reach: f64,
        met: Option<f64>,
        ctx: &egui::Context,
    ) {
        let Some(opened) = &self.opened else {
            return;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let shown = opened.shown();
        let wall = self
            .families
            .contains(&Family::Walls)
            .then(|| wall_under(shown, point, reach))
            .flatten();
        let Some((wall, along)) = wall else {
            // Off any wall, a window goes on the roof's slope under the tap (the user's check of 9t).
            if kind == FillingKind::Window && self.place_roof_window(point, met, ctx) {
                return;
            }
            self.error = Some(if kind == FillingKind::Window {
                t!("opening-off-wall-window")
            } else {
                t!("opening-off-wall")
            });
            return;
        };
        if shown.hidden_ids().contains(&wall.id) {
            self.error = Some(t!("opening-wall-hidden"));
            return;
        }
        let size = *self.editing.openings.sizes.of(kind);
        let middle = Length::metres(along);
        let Some(fitted) = fitted_to_free_span(
            shown,
            wall.id,
            size.width,
            middle,
            size.width.min(NARROWEST),
            &[],
        ) else {
            self.error = Some(t!("opening-no-room", kind = kind_key(kind)));
            return;
        };
        let (sill, head) = size.within(wall_top(&wall, fitted.start, fitted.start + fitted.width));
        if head - sill < Length::metres(0.01) {
            self.error = Some(t!("opening-wall-too-low", kind = kind_key(kind)));
            return;
        }
        let opening = Opening::new(opened.bundle.project.fresh_id(), &wall, kind, middle);
        let Some(opening) = opening.reshaped(OpeningExtent {
            start: fitted.start,
            width: fitted.width,
            sill,
            head,
        }) else {
            return;
        };
        // What was changed to fit, said once placed.
        let slack = Length::metres(1e-6);
        let mut fitting = Vec::new();
        if middle < fitted.start - slack || middle > fitted.start + fitted.width + slack {
            fitting.push(t!("opening-fit-moved"));
        }
        if fitted.width < size.width - slack {
            fitting.push(t!(
                "opening-fit-narrowed",
                width = h3d_l10n::number(fitted.width.in_metres(), 2)
            ));
        }
        if head < sill + size.height - slack {
            fitting.push(t!(
                "opening-fit-lowered",
                height = h3d_l10n::number(head.in_metres(), 2)
            ));
        }
        if self.put_new(level, (opening, None), ctx) && !fitting.is_empty() {
            self.saving.notice = Some(t!(
                "opening-fitted",
                kind = kind_key(kind),
                changes = fitting.join(&t!("list-comma"))
            ));
        }
    }

    /// The opening of the level shown whose gap holds `point`: between its sides along its wall, across the wall's
    /// thickness widened by `beyond` (metres) on each face; drawn, its family shown. A tap or a drag within the wall's
    /// thickness takes it before what the plan draws over it, a slab opening say, and whatever its symbol (an empty
    /// opening has none in its gap); beyond the faces, within reach, after it: an object against the wall under a
    /// window stays the object's ([`App::element_at`]).
    pub(super) fn opening_in_gap(&self, point: DVec2, beyond: f64) -> Option<Id> {
        let opened = self.opened.as_ref()?;
        if !self.families.contains(&Family::Openings) {
            return None;
        }
        let hidden = self.hidden_out();
        let shown = opened.shown();
        shown
            .openings
            .iter()
            .filter(|opening| !hidden.contains(&opening.id) && !hidden.contains(&opening.wall))
            .find(|opening| {
                let (Some(wall), Some(extent)) = (shown.wall(opening.wall), opening.extent())
                else {
                    return false;
                };
                let along = (point - wall.start).dot(wall.direction());
                let off = (point - wall.start).perp_dot(wall.direction()).abs();
                (extent.start.in_metres()..=(extent.start + extent.width).in_metres())
                    .contains(&along)
                    && off <= wall.thickness.in_metres() / 2.0 + beyond
            })
            .map(|opening| opening.id)
    }

    /// The element of the level shown a tap or a drag at `point` takes, within `reach` (metres): an opening by its gap
    /// within its wall's thickness, else what the plan, shown at `scale` points a metre, draws there on a family shown
    /// (a text too small to be drawn there not taken, lot 9q), else an opening whose gap is within reach; narrowed to a
    /// kind, only elements of that kind.
    pub(super) fn element_at(&self, point: DVec2, reach: f64, scale: f64) -> Option<Id> {
        // Select narrowed to a kind takes it alone, what lies over it passed by (lot 9y).
        let narrowed = self.narrowed_to();
        let takes = |id: &Id| narrowed.as_ref().is_none_or(|ids| ids.contains(id));
        let gap = self.opening_in_gap(point, 0.0);
        gap.filter(takes)
            // Narrowed to walls, a tap in a gap takes its wall, which the plan does not draw there.
            .or_else(|| {
                let opened = self.opened.as_ref()?;
                let wall = opened
                    .shown()
                    .openings
                    .iter()
                    .find(|o| Some(o.id) == gap)?
                    .wall;
                narrowed.is_some().then_some(wall).filter(takes)
            })
            .or_else(|| {
                let families = &self.families;
                self.plans
                    .as_ref()?
                    .level
                    .hit_by(point, reach, scale, |family, id| {
                        families.contains(&family) && takes(&id)
                    })
            })
            .or_else(|| self.opening_in_gap(point, reach).filter(takes))
    }

    /// A drag starting at `point` on the opening `opening` of `level`: what it keeps; armed where it starts in the
    /// opening's gap or over its own wall.
    pub(super) fn opening_grab(
        &self,
        level: LevelRef,
        opening: &Opening,
        point: DVec2,
        reach: f64,
    ) -> Option<Dragged> {
        let shown = self.opened.as_ref()?.shown();
        let (extent, wall) = (opening.extent()?, shown.wall(opening.wall)?);
        let armed = self.opening_in_gap(point, reach) == Some(opening.id)
            || wall_under(shown, point, reach).is_some_and(|(under, _)| under.id == wall.id);
        Some(Dragged {
            level,
            opening: opening.clone(),
            start: point,
            first: extent.start.in_metres(),
            direction: wall.direction(),
            armed,
        })
    }

    /// The opening `dragged` brought to `point`: the edit showing it, its snap's guide, whether the drag is armed now.
    /// Along its own wall, snapped to its neighbours, as since 4h; once armed (the pointer over its own wall, or the
    /// drag started in its gap), over another wall, put on it ([`App::onto_wall`]); back over its own wall or over
    /// none, along its own again. What was changed to fit is kept, to be said when the drag ends.
    pub(super) fn opening_dragged(
        &mut self,
        dragged: &Dragged,
        point: DVec2,
        reach: f64,
    ) -> Option<(Edit, Option<Snapped>, bool)> {
        let shown = self.opened.as_ref()?.shown();
        let (id, own) = (dragged.opening.id, dragged.opening.wall);
        let hidden = self.hidden_out();
        let under = self
            .families
            .contains(&Family::Walls)
            .then(|| wall_under(shown, point, reach))
            .flatten()
            .filter(|(under, _)| !hidden.contains(&under.id));
        let armed = dragged.armed || under.as_ref().is_some_and(|(under, _)| under.id == own);
        let onto = under
            .filter(|(under, _)| armed && under.id != own)
            .and_then(|(onto, along)| self.onto_wall(dragged, &onto, along, reach));
        let (edit, snapped, fitted) = onto.unwrap_or_else(|| {
            let wanted =
                Length::metres(dragged.first + dragged.direction.dot(point - dragged.start));
            // Along its own wall, though the drag took it onto another a frame before.
            let slide = along_wall(&on_wall(shown, id, own), id, wanted, reach);
            let at = slide.map_or(wanted, |slide| slide.start);
            let edit = Edit::Move {
                level: dragged.level,
                id,
                by: dragged.direction * (at.in_metres() - dragged.first),
            };
            (edit, slide.map(|slide| slide.snapped), None)
        });
        self.editing.openings.fitted = fitted;
        Some((edit, snapped, armed))
    }

    /// The opening `dragged` put on the wall `onto`, its middle `along` it: in the stretch free of walls and openings
    /// that holds that point, else the nearest wide enough, never narrowed; snapped to that wall's stretches and
    /// openings as along its own; its head no higher than the wall, as the tools place it (journal/D-009,
    /// R26). The edit, its guide, and what was changed to fit, if anything; `None` where it cannot go.
    /// The level is copied, the opening on that wall, at each step of the drag over it: a few microseconds for the
    /// user's largest level (D-009's context).
    fn onto_wall(
        &self,
        dragged: &Dragged,
        onto: &Wall,
        along: f64,
        reach: f64,
    ) -> Option<(Edit, Option<Snapped>, Option<String>)> {
        let shown = self.opened.as_ref()?.shown();
        let original = &dragged.opening;
        let extent = original.extent()?;
        let fitted = fitted_to_free_span(
            shown,
            onto.id,
            extent.width,
            Length::metres(along),
            extent.width,
            &[original.id],
        )?;
        let slide = along_wall(
            &on_wall(shown, original.id, onto.id),
            original.id,
            fitted.start,
            reach,
        )?;
        let height = extent.head - extent.sill;
        let size = Size {
            width: extent.width,
            height,
            sill: extent.sill,
        };
        let (sill, head) = size.within(wall_top(onto, slide.start, slide.start + extent.width));
        if head - sill < Length::metres(0.01) {
            return None;
        }
        let moved = Opening {
            wall: onto.id,
            position: original.position + (slide.start - extent.start),
            ..original.clone()
        };
        let lowered = head < extent.head - Length::metres(1e-6);
        let (moved, fitted) = if lowered {
            let lowered = moved.reshaped(OpeningExtent {
                start: slide.start,
                width: extent.width,
                sill,
                head,
            })?;
            let said = t!(
                "opening-fitted",
                kind = kind_key(original.filling.kind),
                changes = t!(
                    "opening-fit-lowered",
                    height = h3d_l10n::number(head.in_metres(), 2)
                )
            );
            (lowered, Some(said))
        } else {
            (moved, None)
        };
        let edit = Edit::Put {
            level: dragged.level,
            element: Element::Opening(moved),
        };
        Some((edit, Some(slide.snapped), fitted))
    }

    /// The selected opening's width, height and sill, typed or dragged (metres): a width keeps its middle where its
    /// wall's free stretch allows, a height its sill, a sill its height; each an edit, a drag one edit. A door's or
    /// window's mesh follows (journal/D-005, R10). And Duplicate.
    pub(super) fn opening_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some((level, holding, opening)) = holding(project, id) else {
            return;
        };
        let Some(extent) = opening.extent() else {
            return;
        };
        let height = extent.head - extent.sill;
        let names = [
            t!("opening-width"),
            t!("opening-height"),
            t!("opening-sill"),
        ];
        let values = [extent.width, height, extent.sill].map(Length::in_metres);
        if let Some(touched) = length_fields(ui, ("opening values", id), &names, &values, 0.0) {
            let value = Length::metres(touched.value);
            let changed = match touched.index {
                0 => {
                    let middle = Length::metres(
                        extent.start.in_metres() + (extent.width - value).in_metres() / 2.0,
                    );
                    OpeningExtent {
                        start: within_free_span(holding, opening.wall, value, middle)
                            .unwrap_or(middle),
                        width: value,
                        ..extent
                    }
                }
                1 => OpeningExtent {
                    head: extent.sill + value,
                    ..extent
                },
                _ => OpeningExtent {
                    sill: value,
                    head: value + height,
                    ..extent
                },
            };
            match opening.reshaped(changed) {
                Some(reshaped) => {
                    let edit = Edit::Put {
                        level,
                        element: Element::Opening(reshaped),
                    };
                    self.field_edit(ui.ctx(), &edit, touched);
                }
                None => self.error = Some(t!("opening-needs-size")),
            }
        }
        if ui.button(t!("duplicate")).clicked() {
            self.duplicate(id, ui.ctx());
        }
    }

    /// A copy of the opening `id` beside it on its wall, with its mesh and its leaves, selected once placed; or why
    /// not. An object's copy beside it ([`App::duplicate_object`]); nothing for another element.
    pub(super) fn duplicate(&mut self, id: Id, ctx: &egui::Context) {
        if self.duplicate_object(id, ctx) {
            return;
        }
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some((level, holding, opening)) = holding(project, id) else {
            return;
        };
        let spans = free_spans(holding, opening.wall);
        match opening.beside(project.fresh_id(), &spans, &holding.openings) {
            Some(copy) => {
                self.put_new(level, (copy, Some(id)), ctx);
            }
            None => self.error = Some(t!("opening-no-room-for-copy")),
        }
    }

    /// Puts the new `opening` in `level`, then selects it; or says why the edit was refused. Whether it was put.
    fn put_new(
        &mut self,
        level: LevelRef,
        (opening, copied): (Opening, Option<Id>),
        ctx: &egui::Context,
    ) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        let id = opening.id;
        let put = Edit::Put {
            level,
            element: Element::Opening(opening),
        };
        // A copy on its source's layer, else what is put on the layer chosen (journal/D-013).
        let edit = match copied {
            Some(source) => opened.copy_of(level, source, put),
            None => put,
        };
        match opened.apply(&edit) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(id));
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }
}

/// `level` with its opening `id` on the wall `wall`, borrowed where it is there already: what sliding it along that
/// wall reads ([`along_wall`]), its wall and its neighbours there, not where it stands along it.
pub(super) fn on_wall(level: &Level, id: Id, wall: Id) -> Cow<'_, Level> {
    let Some(index) = level
        .openings
        .iter()
        .position(|opening| opening.id == id && opening.wall != wall)
    else {
        return Cow::Borrowed(level);
    };
    let mut placed = level.clone();
    placed.openings[index].wall = wall;
    Cow::Owned(placed)
}

/// The top of `wall` over the stretch from `from` to `to` along its axis: the lowest of its heights there (at its ends,
/// or at the wall's apex between them), measured from the floor as an opening's are.
fn wall_top(wall: &Wall, from: Length, to: Length) -> Length {
    let length = wall.length();
    let at = |along: Length| wall.top_at(along.max(Length::ZERO).min(length));
    let apex = wall
        .apex_within()
        .filter(|apex| apex.along > from && apex.along < to)
        .map(|apex| apex.height);
    apex.into_iter().fold(at(from).min(at(to)), Length::min)
}

/// The opening `id` of `project`, with its level, named and held.
fn holding(project: &h3d_core::model::Project, id: Id) -> Option<(LevelRef, &Level, Opening)> {
    let level = LevelRef::holding(project, id)?;
    let held = project
        .levels()
        .find(|level| level.openings.iter().any(|opening| opening.id == id))?;
    let opening = held
        .openings
        .iter()
        .find(|opening| opening.id == id)?
        .clone();
    Some((level, held, opening))
}

/// An opening's `kind` as the packs' messages select on it (`opening-tool`, `opening-no-room`…).
fn kind_key(kind: FillingKind) -> &'static str {
    match kind {
        FillingKind::Door => "door",
        FillingKind::Window => "window",
        FillingKind::None => "opening",
    }
}

/// The wall of `level` under `point`, and how far along its axis from its start: the nearest whose body, widened by
/// `reach` (metres), holds the point between its ends.
pub(super) fn wall_under(level: &Level, point: DVec2, reach: f64) -> Option<(Wall, f64)> {
    level
        .walls
        .iter()
        .filter_map(|wall| {
            let along = (point - wall.start).dot(wall.direction());
            let off = (point - wall.start - wall.direction() * along).length();
            let inside = (0.0..=wall.length().in_metres()).contains(&along)
                && off <= wall.thickness.in_metres() / 2.0 + reach;
            inside.then_some((off, wall, along))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, wall, along)| (wall.clone(), along))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_under_a_low_top_keeps_half_its_height() {
        let window = Size::usual(FillingKind::Window);
        let (sill, head) = window.within(Length::metres(1.0));
        assert!((head.in_metres() - 1.0).abs() < 1e-12);
        assert!((sill.in_metres() - (1.0 - window.height.in_metres() / 2.0)).abs() < 1e-12);
        // Under a wall high enough, as it is.
        let (sill, head) = window.within(Length::metres(3.0));
        assert_eq!((sill, head), (window.sill, window.sill + window.height));
    }
}
