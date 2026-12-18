//! The views shown (lot 4v, journal/D-010): the 3D view alone, the plan alone, or both side by side, a divider
//! between them dragged to share the room; chosen by three icons on the menu bar.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use h3d_l10n::t;

use super::App;

/// Which views the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Shown {
    /// The 3D view alone.
    ThreeD,
    /// The plan alone.
    Plan,
    /// Both, the 3D view first (left, or above in a window higher than wide).
    #[default]
    Both,
}

/// The views' layout.
#[derive(Debug)]
pub(super) struct Views {
    shown: Shown,
    /// The 3D view's share of the room when both are shown, from [`LEAST`] to one less it.
    split: f32,
    /// Where the 3D view and the plan were drawn last, if they were.
    rects: [Option<Rect>; 2],
    /// Whether the plan's pane shows the roof plan rather than the level's plan (lot 11k).
    roof_plan: bool,
}

impl Default for Views {
    fn default() -> Self {
        Self {
            shown: Shown::Both,
            split: 0.5,
            rects: [None; 2],
            roof_plan: false,
        }
    }
}

/// The least share of the room either view keeps when both are shown.
const LEAST: f32 = 0.15;

/// The least width, or height, either view keeps when both are shown and the room allows: the plan's edit mode's
/// tools on their narrowest lines (points).
const LEAST_POINTS: f32 = 200.0;

/// The divider's width, which a finger can take (points).
const DIVIDER: f32 = 10.0;

impl App {
    /// Whether the plan's pane shows the roof plan (lot 11k, journal/D-014, R-new-roofplan) rather than the level's
    /// plan.
    pub(super) fn roof_plan_shown(&self) -> bool {
        self.views.roof_plan
    }

    /// Shows the roof plan in the plan's pane, or the level's plan again, the plan fitted to it. The roof plan is for
    /// reading: the edit mode closes and the selection is forgotten as it shows, and nothing in it is tapped.
    pub(super) fn show_roof_plan(&mut self, on: bool, ctx: &egui::Context) {
        if !on {
            self.leave_roof_plan();
            return;
        }
        if self.views.roof_plan {
            return;
        }
        self.views.roof_plan = true;
        if self.editing.on {
            self.set_edit_mode(false, ctx);
        }
        self.select(None);
        self.refit();
    }

    /// The level's plan again in the plan's pane, fitted, if the roof plan showed: for what needs the level's plan and
    /// its taps (an underlay placed, lot 11k's review).
    pub(super) fn leave_roof_plan(&mut self) {
        if std::mem::take(&mut self.views.roof_plan) {
            self.refit();
        }
    }

    /// The roof plan of the project open, drawn again when the project changed.
    pub(super) fn roof_plan(&mut self) -> Option<&h3d_core::plan::Drawing> {
        let opened = self.opened.as_ref()?;
        if self
            .roof_plan_drawn
            .as_ref()
            .is_none_or(|(generation, _)| *generation != self.generation)
        {
            let drawing = h3d_core::roof_plan::drawing(&opened.bundle.project);
            self.roof_plan_drawn = Some((self.generation, drawing));
        }
        self.roof_plan_drawn.as_ref().map(|(_, drawing)| drawing)
    }

    /// The views shown, as the diagnostics name them.
    pub(super) fn views_named(&self) -> String {
        let key = match self.views.shown {
            Shown::ThreeD => "three-d",
            Shown::Plan => "plan",
            Shown::Both => "both",
        };
        t!("diagnostics-views", views = key)
    }

    /// Whether the 3D view is shown.
    pub(super) fn three_d_shown(&self) -> bool {
        self.views.shown != Shown::Plan
    }

    /// Whether the plan is shown.
    pub(super) fn plan_shown(&self) -> bool {
        self.views.shown != Shown::ThreeD
    }

    /// Where the 3D view and the plan were drawn last, if they were shown: for the tests, as the user sees them.
    #[must_use]
    pub fn view_rects(&self) -> [Option<Rect>; 2] {
        self.views.rects
    }

    /// The three icons on the menu bar: the 3D view, the plan, both.
    pub(super) fn view_buttons(&mut self, ui: &mut egui::Ui) {
        for (shown, label) in [
            (Shown::ThreeD, t!("views-3d")),
            (Shown::Plan, t!("views-plan")),
            (Shown::Both, t!("views-both")),
        ] {
            if view_button(ui, shown, self.views.shown == shown, &label).clicked() {
                self.views.shown = shown;
            }
        }
    }

    /// The views chosen, in `area`; with both, the divider between them, dragged to share the room.
    pub(super) fn show_views(&mut self, ui: &mut egui::Ui, area: Rect) {
        let across = area.width() >= area.height();
        let length = if across { area.width() } else { area.height() };
        let split = clamp_share(self.views.split, length);
        let (three_d, plan) = match self.views.shown {
            Shown::ThreeD => (Some(area), None),
            Shown::Plan => (None, Some(area)),
            Shown::Both if across => {
                let (first, second) = area.split_left_right_at_fraction(split);
                (Some(first), Some(second))
            }
            Shown::Both => {
                let (first, second) = area.split_top_bottom_at_fraction(split);
                (Some(first), Some(second))
            }
        };
        // The plan hidden, a gesture in it ends: its keys (Escape, Backspace) are read there alone.
        if plan.is_none() && self.views.rects[1].is_some() {
            self.end_gesture(ui.ctx());
            self.editing.forget_gesture();
        }
        self.views.rects = [three_d, plan];
        if let Some(rect) = three_d {
            self.view_3d(ui, rect);
        }
        match plan {
            Some(rect) => self.view_plan(ui, rect),
            // No plan on screen: no point of the model is found there.
            None => self.plan_rect = None,
        }
        if let (Some(first), Some(_)) = (three_d, plan) {
            self.divider(ui, area, first, across);
        }
    }

    /// The divider at `first`'s far side, over both views' borders: dragged, it moves to the pointer, each view
    /// keeping [`LEAST`] of `area` at least.
    fn divider(&mut self, ui: &egui::Ui, area: Rect, first: Rect, across: bool) {
        let rect = if across {
            Rect::from_center_size(
                Pos2::new(first.right(), area.center().y),
                egui::vec2(DIVIDER, area.height()),
            )
        } else {
            Rect::from_center_size(
                Pos2::new(area.center().x, first.bottom()),
                egui::vec2(area.width(), DIVIDER),
            )
        };
        let response = ui.interact(rect, egui::Id::unique("views divider"), egui::Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(if across {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::ResizeVertical
            });
        }
        // A press that closed a menu moves nothing; nor does a tap, which only a drag's motion tells from a drag.
        if response.dragged()
            && !self.taken.press
            && response.drag_delta() != egui::Vec2::ZERO
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let (share, length) = if across {
                ((pointer.x - area.left()) / area.width(), area.width())
            } else {
                ((pointer.y - area.top()) / area.height(), area.height())
            };
            self.views.split = clamp_share(share, length);
        }
        let visuals = ui.style().interact(&response);
        let line = if across {
            [rect.center_top(), rect.center_bottom()]
        } else {
            [rect.left_center(), rect.right_center()]
        };
        let width = if response.hovered() || response.dragged() {
            3.0
        } else {
            1.0
        };
        ui.painter()
            .line_segment(line, Stroke::new(width, visuals.fg_stroke.color));
    }
}

/// `share` of a room `length` points long, each view keeping [`LEAST`] of it, and [`LEAST_POINTS`] where the room
/// allows.
fn clamp_share(share: f32, length: f32) -> f32 {
    let least = LEAST.max(LEAST_POINTS / length.max(1.0)).min(0.5);
    share.clamp(least, 1.0 - least)
}

/// An icon button of the menu bar, chosen when `selected`, named `label` for accessibility and on hover.
fn view_button(ui: &mut egui::Ui, shown: Shown, selected: bool, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 18.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::accesskit::Role::Button,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact_selectable(&response, selected);
        ui.painter()
            .rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
        paint_icon(
            ui.painter(),
            rect.shrink(3.0),
            shown,
            visuals.fg_stroke.color,
        );
    }
    response.on_hover_text(label)
}

/// The icon of `shown` in `rect`: a cube for the 3D view, a floor plan for the plan, both halves for both.
fn paint_icon(painter: &egui::Painter, rect: Rect, shown: Shown, colour: Color32) {
    let stroke = Stroke::new(1.2, colour);
    match shown {
        Shown::ThreeD => cube(painter, rect.center(), rect.height() / 2.0, stroke),
        Shown::Plan => floor_plan(painter, rect, stroke),
        Shown::Both => {
            let (left, right) = rect.split_left_right_at_fraction(0.5);
            cube(painter, left.center(), left.height() / 2.0 - 1.0, stroke);
            floor_plan(painter, right.shrink2(egui::vec2(1.0, 0.0)), stroke);
        }
    }
}

/// A cube seen from a corner: a hexagon of radius `radius` and its three near edges.
fn cube(painter: &egui::Painter, centre: Pos2, radius: f32, stroke: Stroke) {
    let corner = |k: f32| {
        let angle = (30.0 + 60.0 * k).to_radians();
        centre + radius * egui::vec2(angle.cos(), angle.sin())
    };
    let mut hexagon: Vec<Pos2> = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0].map(corner).to_vec();
    hexagon.push(hexagon[0]);
    painter.add(egui::Shape::line(hexagon, stroke));
    for k in [1.0, 3.0, 5.0] {
        painter.line_segment([centre, corner(k)], stroke);
    }
}

/// A floor plan: an outline and a wall partway across it.
fn floor_plan(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
    let x = rect.left() + rect.width() * 0.55;
    painter.line_segment(
        [
            Pos2::new(x, rect.top()),
            Pos2::new(x, rect.top() + rect.height() * 0.6),
        ],
        stroke,
    );
}
