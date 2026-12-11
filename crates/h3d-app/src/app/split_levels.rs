//! Split levels (lot 9x, journal/D-009): a room's floor offset typed in its panel, one edit; what stands in the
//! room follows its floor when the core derives it, unedited (journal/D-005).

use crate::app::typing::TypedFields as _;
use eframe::egui;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::{Project, Room};
use h3d_core::units::Length;
use h3d_l10n::t;

use super::{App, Touched};

/// The lowest a field takes, metres: a storey's slab refuses a room lowered through it anyway.
const LOWEST: f64 = -1.0;

/// The highest a room's floor is raised on the site, which has no storey's height: a few risers.
const HIGHEST_ON_THE_SITE: f64 = 1.0;

/// The room `id` of `project`, its level, and the highest its floor may be raised there, metres.
fn holding(project: &Project, id: Id) -> Option<(LevelRef, Room, f64)> {
    let level = LevelRef::holding(project, id)?;
    let room = project
        .levels()
        .find_map(|level| level.rooms.iter().find(|room| room.id == id))?
        .clone();
    let highest = match level {
        LevelRef::Site => HIGHEST_ON_THE_SITE,
        LevelRef::Storey(storey) => project
            .storeys
            .iter()
            .find(|s| s.id == storey)
            .map_or(HIGHEST_ON_THE_SITE, |s| s.highest_floor().in_metres()),
    };
    Some((level, room, highest))
}

impl App {
    /// The selected room's floor offset, metres above its storey's floor (below where negative), typed or dragged
    /// between [`LOWEST`] and the highest its storey allows (`Storey::highest_floor`): an edit of the room alone, a
    /// drag one edit.
    pub(super) fn room_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let Some((level, room, highest)) = holding(&opened.bundle.project, id) else {
            return;
        };
        let shown = room.floor_offset.in_metres();
        let mut touched = None;
        egui::Grid::new(("room floor offset", id)).show(ui, |ui| {
            // Short, its field within the side panel's field column (lot 9f).
            let label = ui.label(t!("room-floor-offset"));
            let mut value = shown;
            let response = ui
                .push_id(("room floor offset", id), |ui| {
                    ui.add_typed(
                        crate::app::typing::number(&mut value)
                            .speed(0.005)
                            .range(LOWEST..=highest.max(LOWEST))
                            // Shown, a room is never edited: only what the user types or drags.
                            .clamp_existing_to_range(false)
                            // Typed, the value applies once, on Enter or when the field is left.
                            .update_while_editing(false)
                            .max_decimals(3),
                    )
                })
                .inner
                .labelled_by(label.id);
            if (value - shown).abs() > 1e-9 || response.drag_stopped() {
                touched = Some(Touched {
                    index: 0,
                    value,
                    dragging: response.dragged(),
                    stopped: response.drag_stopped(),
                });
            }
            ui.end_row();
        });
        if let Some(touched) = touched {
            let edit = Edit::Put {
                level,
                element: Element::Room(Room {
                    floor_offset: Length::metres(touched.value),
                    ..room
                }),
            };
            self.field_edit(ui.ctx(), &edit, touched);
        }
    }
}
