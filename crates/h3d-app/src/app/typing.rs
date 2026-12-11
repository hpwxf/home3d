//! The fields the user types into, told apart for the iPad's keyboard (the user's check of step 9 on the iPad, 9w):
//! Safari shows its keyboard only when a text input takes the focus within the touch itself, while egui gives a
//! field the focus a frame after the touch ends, outside it. Each field marks the frame a finger presses on it; the
//! page, told so, focuses eframe's hidden input when that finger lifts (`Platform::text_field_pressed`).

use eframe::egui;
use eframe::egui::emath;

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

/// A number field, as the app's every one is (journal/D-new-localisation): it reads a point or a comma as the decimal
/// separator in every language (`h3d_l10n::parse_number`), and shows the language's (`install_number_format`).
pub(in crate::app) fn number<Num: emath::Numeric>(value: &mut Num) -> egui::DragValue<'_> {
    egui::DragValue::new(value).custom_parser(h3d_l10n::parse_number)
}

/// Makes every number field of `ctx` show the thread's language's decimal separator, as egui's own formatting does
/// otherwise (as few decimals as show the value, within the field's range).
pub(in crate::app) fn install_number_format(ctx: &egui::Context) {
    let separator = h3d_l10n::decimal_separator();
    ctx.all_styles_mut(|style| {
        let separator = separator.clone();
        style.number_formatter = egui::style::NumberFormatter::new(move |value, decimals| {
            let written = emath::format_with_decimals_in_range(value, decimals);
            if separator == "." {
                written
            } else {
                written.replace('.', &separator)
            }
        });
    });
}
