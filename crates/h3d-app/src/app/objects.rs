//! Furniture (lot 4j, journal/D-009): an object's angle, tilt and height typed, its copy beside it; the edit mode
//! drags it, standing it against a wall's face, and turns it by its handle (`app/editing/select.rs`). An object
//! laid on a slope (a solar panel, lot 9t) is laid again on the slope it is dragged over.

use crate::app::typing::TypedFields as _;
use eframe::egui;
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::Object;
use h3d_core::units::Angle;
use h3d_l10n::t;

use super::{App, Touched, length_fields};

/// How far past an object's front edge its turning handle stands (metres).
pub(super) const TURN_HANDLE: f64 = 0.4;

/// The gap between an object and its copy, along its width (metres).
const COPY_GAP: f64 = 0.1;

/// How far over a roof's top an object laid on it stands (metres): its bottom (a panel's rails) never in the top's
/// plane, which the depth buffer could not order against it.
const OVER_SLOPE: f64 = 0.01;

/// `object` laid on `slope` at `point`, its bottom's middle there, just over the top, its front (its own `-y`) down
/// the slope, tilted at its pitch (lot 9t); on a flat roof, its angle and tilt kept, as the user set them (a panel on
/// a frame). Its height is above the storey's floor: [`App::laid_on`] takes the raise of a split level's floor off it.
fn laid(object: &Object, point: DVec2, slope: h3d_core::solid::Slope) -> Object {
    let position = point.extend(slope.height.in_metres() + OVER_SLOPE);
    if slope.pitch.in_radians().abs() < FLAT {
        return Object {
            position,
            ..object.clone()
        };
    }
    let down = DVec2::from_angle(slope.down.in_radians());
    Object {
        position,
        // The turn that takes its own `-y` onto `down`.
        rotation: Angle::radians(down.x.atan2(-down.y)),
        tilt: slope.pitch,
        ..object.clone()
    }
}

/// Which roofs an object is laid on (lot 9t).
#[derive(Debug, Clone, Copy)]
pub(super) enum Roofs {
    /// Its own level's: a drag, a replacement, the object staying on its level.
    Own,
    /// The highest of its level's and the levels' above (a tap in the plan: the roof of the top storey, an imported
    /// attic's, over the storey shown).
    Above,
    /// The one of its level's or the levels' above nearest this height from the site's ground, metres: where a tap
    /// in the 3D view met the model.
    Met(f64),
}

/// Under this pitch, radians, a roof is flat: an object laid on it keeps its angle and tilt.
const FLAT: f64 = 1e-6;

/// Where the turning handle of `object` stands: ahead of it, along its own `y` axis, [`TURN_HANDLE`] past its front,
/// a tilted one's front as the plan draws it (lot 9t).
pub(super) fn turn_handle(object: &Object) -> DVec2 {
    let ahead = DVec2::from_angle(object.rotation.in_radians()).perp();
    let (centre, half) = object.footprint();
    centre + ahead * (half.y + TURN_HANDLE)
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
    /// it; one laid on slopes (a solar panel) laid on the slope it goes over, if any, else moved as any.
    pub(super) fn object_moved(
        &self,
        level: LevelRef,
        object: &Object,
        by: DVec2,
        reach: f64,
    ) -> Edit {
        let to = object.position.truncate() + by;
        if self.lays_on_slopes(object)
            && let Some((_, laid)) = self.laid_on(level, object, to, Roofs::Own)
        {
            return Edit::Put {
                level,
                element: Element::Object(laid),
            };
        }
        // Its box seen from above, a tilted one's (lot 9t), stands against the walls.
        let (centre, half) = object.footprint();
        let shift = self.opened.as_ref().map_or(DVec2::ZERO, |opened| {
            h3d_core::snap::against_walls(
                opened.shown(),
                centre + by,
                half,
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

    /// Whether `object` is of an asset laid on slopes ([`h3d_core::library::Placement::Slope`]).
    fn lays_on_slopes(&self, object: &Object) -> bool {
        matches!(&object.asset, Some(h3d_core::model::AssetRef::Library(name))
        if self.library.get(name).is_some_and(|asset| {
            asset.metadata.placement == h3d_core::library::Placement::Slope
        }))
    }

    /// `object`, of `level`, laid on a roof's top at `point` among `roofs`, the roofs the user hid left out: with the
    /// level whose roof it lies on, which it belongs to, its height from that level's floor; on a split level, less
    /// the raise of the floor under it, which the core adds back (`floors::from_the_storey_floor`). `None` where no
    /// roof's top lies there (lot 9t).
    pub(super) fn laid_on(
        &self,
        level: LevelRef,
        object: &Object,
        point: DVec2,
        roofs: Roofs,
    ) -> Option<(LevelRef, Object)> {
        let opened = self.opened.as_ref()?;
        let project = &opened.bundle.project;
        let own = opened.index_of(level)?;
        // A level's floor above the site: the site's at zero, a storey's its elevation.
        let floor = |index: usize| {
            index
                .checked_sub(1)
                .and_then(|storey| project.storeys.get(storey))
                .map_or(0.0, |storey| storey.elevation.in_metres())
        };
        let levels = match roofs {
            Roofs::Own => own..=own,
            Roofs::Above => own..=project.storeys.len(),
            // Any the 3D view's tap met, a lower storey's roof shown under the storey shown.
            Roofs::Met(_) => 0..=project.storeys.len(),
        };
        // Each roof's top there, its height from the site's ground.
        let tops = project
            .levels()
            .enumerate()
            .filter(|(index, _)| levels.contains(index))
            .flat_map(|(index, roofed)| {
                let hidden = roofed.hidden_ids();
                roofed
                    .roofs
                    .iter()
                    .filter(move |roof| !hidden.contains(&roof.id))
                    .filter_map(move |roof| h3d_core::solid::slope_at(roof, point))
                    .map(move |slope| (index, slope.height.in_metres() + floor(index), slope))
            });
        let (index, _, slope) = match roofs {
            // The one the 3D view's tap met.
            Roofs::Met(height) => tops
                .filter(|top| (top.1 - height).abs() < super::ON_THE_ROOF)
                .min_by(|a, b| (a.1 - height).abs().total_cmp(&(b.1 - height).abs()))?,
            Roofs::Own | Roofs::Above => tops.max_by(|a, b| a.1.total_cmp(&b.1))?,
        };
        let held = project.levels().nth(index)?;
        let on = LevelRef::at(project, index)?;
        let mut laid = laid(object, point, slope);
        if h3d_core::floors::is_split(held) {
            let raise = h3d_core::floors::Floors::of(held).under(&laid);
            laid.position.z -= raise.in_metres();
        }
        Some((on, laid))
    }

    /// What the status bar says of an object `label`led laid on a roof of `level`, when that is not the level shown,
    /// whose plan no longer draws it (lot 9t); `None` on the level shown.
    pub(super) fn laid_elsewhere(&self, level: LevelRef, label: &str) -> Option<String> {
        let opened = self.opened.as_ref()?;
        let project = &opened.bundle.project;
        if LevelRef::at(project, opened.level) == Some(level) {
            return None;
        }
        let name = project
            .storeys
            .iter()
            .find(|storey| LevelRef::Storey(storey.id) == level)
            .map_or_else(
                || t!("level-site"),
                |storey| crate::project::storey_name(project, storey),
            );
        Some(t!("laid-elsewhere", what = label, level = name))
    }

    /// The selected object's angle (degrees, counter-clockwise from the plan's `x` axis), tilt (degrees, its back
    /// rising, lot 9t) and height above its level's floor (metres), typed or dragged, each an edit, a drag one edit;
    /// and Duplicate.
    pub(super) fn object_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let Some((level, object)) = holding(&opened.bundle.project, id) else {
            return;
        };
        // Another asset in its place and turn (lot 5f).
        if ui.button(t!("object-replace")).clicked() {
            self.replace_with(id);
        }
        let degrees = object.rotation.in_degrees();
        let mut turned = None;
        egui::Grid::new(("object angle", id)).show(ui, |ui| {
            let label = ui.label(t!("object-angle"));
            let mut value = degrees;
            // One field per object, whatever the lines above it.
            let response = ui
                .push_id(("object angle", id), |ui| {
                    ui.add_typed(
                        crate::app::typing::number(&mut value)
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
        if let Some(touched) = tilt_field(ui, id, object.tilt) {
            let edit = Edit::Put {
                level,
                element: Element::Object(Object {
                    tilt: Angle::degrees(touched.value),
                    ..object.clone()
                }),
            };
            self.field_edit(ui.ctx(), &edit, touched);
        }
        // Short, its field within the side panel's field column (lot 9f).
        let names = [t!("object-above-floor")];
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
        if ui.button(t!("duplicate")).clicked() {
            self.duplicate(id, ui.ctx());
        }
    }

    /// A copy of the object `id` beside it, along its width, with its mesh, its size, its angle, its tilt and its height,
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
        // On its source's layer (journal/D-013).
        let edit = opened.copy_of(
            level,
            id,
            Edit::Put {
                level,
                element: Element::Object(copy),
            },
        );
        match opened.apply(&edit) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(new));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        true
    }
}

/// The object `id`'s tilt, `now`, in degrees, typed or dragged, short of upright on its back or its front: the field
/// the user touched, if any (lot 9t).
fn tilt_field(ui: &mut egui::Ui, id: Id, now: Angle) -> Option<Touched> {
    let degrees = now.in_degrees();
    let mut touched = None;
    egui::Grid::new(("object tilt", id)).show(ui, |ui| {
        let label = ui.label(t!("object-tilt"));
        let mut value = degrees;
        let response = ui
            .push_id(("object tilt", id), |ui| {
                ui.add_typed(
                    crate::app::typing::number(&mut value)
                        .speed(1.0)
                        .range(-89.0..=89.0)
                        .clamp_existing_to_range(false)
                        .update_while_editing(false)
                        .max_decimals(1),
                )
            })
            .inner
            .labelled_by(label.id);
        if (value - degrees).abs() > 1e-9 || response.drag_stopped() {
            touched = Some(Touched {
                index: 0,
                value,
                dragging: response.dragged(),
                stopped: response.drag_stopped(),
            });
        }
        ui.end_row();
    });
    touched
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
            tilt: h3d_core::units::Angle::ZERO,
        };
        // The handle dragged west-south-west: 105° counter-clockwise from facing north... as -255° unwrapped.
        let towards = Angle::degrees(195.0).in_radians();
        let point = DVec2::from_angle(towards) * 2.0;
        let degrees = rotation(&turned(LevelRef::Site, &object, point));
        assert!((degrees - 105.0).abs() < 1e-9, "{degrees}");
        // On the object's middle: no direction, as it was.
        assert!((rotation(&turned(LevelRef::Site, &object, DVec2::ZERO)) - 30.0).abs() < 1e-9);
    }

    #[test]
    fn an_object_laid_on_a_flat_roof_keeps_its_angle_and_tilt() {
        // The review of lot 9t: a flat roof has no way down; a panel on a frame keeps what the user set.
        let object = Object {
            id: Id::from_u128(1),
            name: String::new(),
            asset: None,
            position: DVec3::ZERO,
            rotation: Angle::degrees(30.0),
            size: DVec3::new(1.0, 1.7, 0.1),
            tilt: Angle::degrees(25.0),
        };
        let flat = h3d_core::solid::Slope {
            height: h3d_core::Length::metres(3.0),
            pitch: Angle::ZERO,
            down: Angle::ZERO,
        };
        let laid = super::laid(&object, DVec2::new(2.0, 1.0), flat);
        assert_eq!((laid.rotation, laid.tilt), (object.rotation, object.tilt));
        assert!((laid.position - DVec3::new(2.0, 1.0, 3.0 + super::OVER_SLOPE)).length() < 1e-12);
        // On a slope falling towards `+x`: its own `-y` turned onto `+x`, tilted at the pitch.
        let slope = h3d_core::solid::Slope {
            pitch: Angle::degrees(35.0),
            ..flat
        };
        let laid = super::laid(&object, DVec2::new(2.0, 1.0), slope);
        assert!((laid.rotation.in_degrees() - 90.0).abs() < 1e-9, "{laid:?}");
        assert_eq!(laid.tilt, Angle::degrees(35.0));
    }
}
