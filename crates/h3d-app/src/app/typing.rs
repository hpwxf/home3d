//! The fields the user types into, told apart for the iPad's keyboard (the user's check of step 9 on the iPad, 9w):
//! Safari shows its keyboard only when a text input takes the focus within the touch itself, while egui gives a
//! field the focus a frame after the touch ends, outside it. Each field marks the frame a finger presses on it; the
//! page, told so, focuses eframe's hidden input when that finger lifts (`Platform::text_field_pressed`).

use eframe::egui;

/// The memory's key of whether a finger presses a field this frame.
fn key() -> egui::Id {
    egui::Id::unique("h3d text field pressed")
}

/// Starts a frame: no field pressed yet.
pub(super) fn begin(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(key(), false));
}

/// Whether a field marked this frame ([`TypedFields`]) is pressed by the pointer.
pub(super) fn pressed(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(key()).unwrap_or(false))
}

/// `response`, a field the user types into, marked when the pointer presses it; clicked, it says it takes the
/// keyboard in that very frame. A number field (`DragValue`) is a button until the frame after its click, where its
/// text edit says so: in between, eframe would see the focus without text input and blur its hidden input, which the
/// page had focused within the touch, the text edit focusing it again outside the touch, where Safari refuses the
/// keyboard (the user's check on the iPad, 9w).
fn marked(response: egui::Response) -> egui::Response {
    if response.is_pointer_button_down_on() {
        response.ctx.data_mut(|data| data.insert_temp(key(), true));
    }
    if response.clicked() {
        let rect = response.rect;
        response.ctx.output_mut(|output| {
            output.ime.get_or_insert(egui::output::IMEOutput {
                purpose: egui::IMEPurpose::Normal,
                rect,
                cursor_rect: rect,
                should_interrupt_composition: false,
            });
        });
    }
    response
}

/// `Ui::add` and `Ui::add_enabled` for a field the user types into (a `DragValue`, a `TextEdit`), marking it.
pub(crate) trait TypedFields {
    /// As `Ui::add`.
    fn add_typed(&mut self, widget: impl egui::Widget) -> egui::Response;
    /// As `Ui::add_enabled`.
    fn add_enabled_typed(&mut self, enabled: bool, widget: impl egui::Widget) -> egui::Response;
}

impl TypedFields for egui::Ui {
    fn add_typed(&mut self, widget: impl egui::Widget) -> egui::Response {
        marked(self.add(widget))
    }

    fn add_enabled_typed(&mut self, enabled: bool, widget: impl egui::Widget) -> egui::Response {
        marked(self.add_enabled(enabled, widget))
    }
}
