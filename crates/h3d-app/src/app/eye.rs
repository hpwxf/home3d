//! An eye: the switch of what is shown, in the Storeys and Elements windows (lot 9y, journal/D-010): open, the
//! thing shown; shut, a line through it, hidden. Drawn by hand, egui's fonts holding no glyph for it; read by
//! accessibility as a checkbox, named after what it shows.

use eframe::egui::{self, Color32, Stroke};

/// An eye's place: wider than the eye drawn, for a finger (points).
pub(super) const EYE: egui::Vec2 = egui::vec2(24.0, 20.0);

/// An eye, open when `shown`, greyed and inert unless `enabled`, named `name` for accessibility. Its response: a tap
/// asks for the other state.
pub(super) fn eye(ui: &mut egui::Ui, shown: bool, enabled: bool, name: &str) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (place, response) = ui.allocate_exact_size(EYE, sense);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, shown, name));
    if ui.is_rect_visible(place) {
        let colour = if !enabled {
            ui.visuals().weak_text_color()
        } else if response.hovered() {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        paint(ui.painter(), place.center(), shown, colour);
    }
    response
}

/// An eye with `text` written after it, strong when `strong`, one widget read by accessibility as a checkbox named
/// `name`: the whole row takes the tap. Its response: a tap asks for the other state.
pub(super) fn named_eye(
    ui: &mut egui::Ui,
    shown: bool,
    (text, strong): (&str, bool),
    name: &str,
) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::TextStyle::Body.resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    let gap = ui.spacing().item_spacing.x;
    let size = egui::vec2(EYE.x + gap + galley.size().x, EYE.y.max(galley.size().y));
    let (place, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, shown, name));
    if ui.is_rect_visible(place) {
        let colour = if response.hovered() || strong {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let centre = place.left_center() + egui::vec2(EYE.x / 2.0, 0.0);
        paint(ui.painter(), centre, shown, colour);
        let text = place.left_center() + egui::vec2(EYE.x + gap, -galley.size().y / 2.0);
        ui.painter().galley(text, galley, colour);
    }
    response
}

/// The eye drawn about `centre`: its lids, its iris when open, a slash when shut.
fn paint(painter: &egui::Painter, centre: egui::Pos2, open: bool, colour: Color32) {
    let stroke = Stroke::new(1.3, colour);
    let (half, lid) = (8.0, 5.0);
    // Each lid a curve from corner to corner, through a point `lid` above or below the centre.
    for sign in [-1.0_f32, 1.0] {
        let points: Vec<egui::Pos2> = (0..=12)
            .map(|step| {
                #[expect(clippy::cast_precision_loss, reason = "a dozen steps")]
                let t = step as f32 / 12.0 * 2.0 - 1.0;
                centre + egui::vec2(t * half, sign * lid * (1.0 - t * t))
            })
            .collect();
        painter.add(egui::Shape::line(points, stroke));
    }
    if open {
        painter.circle_stroke(centre, 2.6, stroke);
        painter.circle_filled(centre, 1.1, colour);
    } else {
        painter.line_segment(
            [
                centre + egui::vec2(-half, half - 1.0),
                centre + egui::vec2(half, -(half - 1.0)),
            ],
            stroke,
        );
    }
}
