//! Furniture (lot 4j, journal/D-009): an object's angle and height typed, its copy beside it; the edit mode
//! drags it, standing it against a wall's face, and turns it by its handle (`app/editing/select.rs`).

use eframe::egui;
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::Object;
use h3d_core::units::Angle;

use super::{App, Touched, length_fields};

/// How far past an object's front edge its turning handle stands (metres).
pub(super) const TURN_HANDLE: f64 = 0.4;

/// The gap between an object and its copy, along its width (metres).
const COPY_GAP: f64 = 0.1;

/// Where the turning handle of `object` stands: ahead of it, along its own `y` axis, [`TURN_HANDLE`] past its front.
pub(super) fn turn_handle(object: &Object) -> DVec2 {
    let ahead = DVec2::from_angle(object.rotation.in_radians()).perp();
    object.position.truncate() + ahead * (object.size.y / 2.0 + TURN_HANDLE)
}

/// The object `id` of `project` and its level.
fn holding(project: &h3d_core::model::Project, id: Id) -> Option<(LevelRef, Object)> {
    let level = LevelRef::holding(project, id)?;
    let object = project
        .levels()
        .find_map(|level| level.objects.iter().find(|object| object.id == id))?
        .clone();
    Some((level, object))
}

/// The edit that turns `object` (as it was) about its middle towards `point`, where its handle is dragged: the
/// pointer's direction less a quarter turn (the handle stands along the object's own `y`), by 15° steps.
pub(super) fn turned(level: LevelRef, object: &Object, point: DVec2) -> Edit {
    let towards = point - object.position.truncate();
    let step = h3d_core::snap::ANGLE_STEP.in_radians();
    // On the object's middle, no direction: as it was.
    let rotation = if towards.length() < 1e-6 {
        object.rotation
    } else {
        let turned = towards.y.atan2(towards.x) - std::f64::consts::FRAC_PI_2;
        // From -180° to 180°, as the field shows it.
        let snapped = (turned / step).round() * step;
        Angle::radians(
            (snapped + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI,
        )
    };
    Edit::Put {
        level,
        element: Element::Object(Object {
            rotation,
            ..object.clone()
        }),
    }
}

impl App {
    /// The edit that moves `object` (as it was) `by` in plan, a side of it within `reach` of a wall's face standing on
    /// it.
    pub(super) fn object_moved(
        &self,
        level: LevelRef,
        object: &Object,
        by: DVec2,
        reach: f64,
    ) -> Edit {
        let shift = self.opened.as_ref().map_or(DVec2::ZERO, |opened| {
            h3d_core::snap::against_walls(
                opened.shown(),
                object.position.truncate() + by,
                object.size.truncate() / 2.0,
                object.rotation,
                reach,
                &self.hidden_out(),
            )
        });
        Edit::Move {
            level,
            id: object.id,
            by: by + shift,
        }
    }

    /// The selected object's angle (degrees, counter-clockwise from the plan's `x` axis) and height above its level's
    /// floor (metres), typed or dragged, each an edit, a drag one edit; and Duplicate.
    pub(super) fn object_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let Some((level, object)) = holding(&opened.bundle.project, id) else {
            return;
        };
        // Another asset in its place and turn (lot 5f).
        if ui.button("Replace with…").clicked() {
            self.replace_with(id);
        }
        let degrees = object.rotation.in_degrees();
        let mut turned = None;
        egui::Grid::new(("object angle", id)).show(ui, |ui| {
            let label = ui.label("Angle (°)");
            let mut value = degrees;
            // One field per object, whatever the lines above it.
            let response = ui
                .push_id(("object angle", id), |ui| {
                    ui.add(
                        egui::DragValue::new(&mut value)
                            .speed(1.0)
                            .range(-360.0..=360.0)
                            .clamp_existing_to_range(false)
                            .update_while_editing(false)
                            .max_decimals(1),
                    )
                })
                .inner
                .labelled_by(label.id);
            if (value - degrees).abs() > 1e-9 || response.drag_stopped() {
                turned = Some(Touched {
                    index: 0,
                    value,
                    dragging: response.dragged(),
                    stopped: response.drag_stopped(),
                });
            }
            ui.end_row();
        });
        if let Some(touched) = turned {
            let edit = Edit::Put {
                level,
                element: Element::Object(Object {
                    rotation: Angle::degrees(touched.value),
                    ..object.clone()
                }),
            };
            self.field_edit(ui.ctx(), &edit, touched);
        }
        // Short, its field within the side panel's field column (lot 9f).
        let names = ["Above floor (m)"];
        if let Some(touched) =
            length_fields(ui, ("object height", id), &names, &[object.position.z], 0.0)
        {
            let mut raised = object.clone();
            raised.position.z = touched.value;
            let edit = Edit::Put {
                level,
                element: Element::Object(raised),
            };
            self.field_edit(ui.ctx(), &edit, touched);
        }
        if ui.button("Duplicate").clicked() {
            self.duplicate(id, ui.ctx());
        }
    }

    /// A copy of the object `id` beside it, along its width, with its mesh, its size, its angle and its height,
    /// selected once placed. Whether `id` was an object.
    pub(super) fn duplicate_object(&mut self, id: Id, ctx: &egui::Context) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        let Some((level, object)) = holding(&opened.bundle.project, id) else {
            return false;
        };
        let along = DVec2::from_angle(object.rotation.in_radians());
        let copy = Object {
            id: opened.bundle.project.fresh_id(),
            position: object.position + (along * (object.size.x + COPY_GAP)).extend(0.0),
            ..object
        };
        let new = copy.id;
        match opened.apply(&Edit::Put {
            level,
            element: Element::Object(copy),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(new));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};
    use h3d_core::Id;
    use h3d_core::edit::{Edit, Element, LevelRef};
    use h3d_core::model::Object;
    use h3d_core::units::Angle;

    use super::turned;

    fn rotation(edit: &Edit) -> f64 {
        match edit {
            Edit::Put {
                element: Element::Object(object),
                ..
            } => object.rotation.in_degrees(),
            other => panic!("not an object put: {other:?}"),
        }
    }

    #[test]
    fn a_turn_by_the_handle_stays_within_a_half_turn_either_way() {
        let object = Object {
            id: Id::from_u128(1),
            name: String::new(),
            asset: None,
            position: DVec3::ZERO,
            rotation: Angle::degrees(30.0),
            size: DVec3::ONE,
        };
        // The handle dragged west-south-west: 105° counter-clockwise from facing north... as -255° unwrapped.
        let towards = Angle::degrees(195.0).in_radians();
        let point = DVec2::from_angle(towards) * 2.0;
        let degrees = rotation(&turned(LevelRef::Site, &object, point));
        assert!((degrees - 105.0).abs() < 1e-9, "{degrees}");
        // On the object's middle: no direction, as it was.
        assert!((rotation(&turned(LevelRef::Site, &object, DVec2::ZERO)) - 30.0).abs() < 1e-9);
    }
}
