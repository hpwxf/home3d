//! The materials' picker (lot 9k, journal/D-009, R25): a window listing the project's materials, which
//! sets the one of a surface of the selection (a wall's face or top, a room's floor, a generated roof's side) or of the
//! storey's floor slab, each an edit undone alone; a picture imported as a new material's texture.
//!
//! Which surface: one the window lists, the one tapped last (in 3D the face the ray met, in the plan the wall's face
//! on the tap's side of its axis, the roof's slope under the tap), else the first it lists; chosen in it otherwise.

use std::io::Cursor;

use eframe::egui;
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, LevelRef};
use h3d_core::model::{
    Colour, Material, MaterialSlot, MaterialTexture, Project, Roof, RoofSideKind, SheetFace,
    StairFace, WallFace,
};
use h3d_core::solid::{SideSurfaces, roof_side_at, roof_sides};
use h3d_l10n::t;

use super::{App, Asked};
use crate::platform::{PickedFile, is_picture};

/// The colour offered for a new plain material while the surface has the palette's, linear.
const LIGHT_GREY: [f32; 4] = [0.6, 0.6, 0.6, 1.0];

/// The size one copy of an imported picture covers on a surface, metres: a square metre, as LH3D's default tile.
const TILE: f64 = 1.0;

/// The longest side, pixels, of a picture kept for a material: four times the texture array's layer (256 pixels,
/// journal/D-008, R9), so that a later, finer layer still has detail; a photo of 12 megapixels would otherwise be
/// kept whole in the bundle and decoded whole, about 48 MB, each time the scene's textures are built.
const KEPT_SIDE: u32 = 1024;

/// The picker's state: the surface it sets; whether a picture was asked for is the app's ([`Asked`]).
#[derive(Debug, Default)]
pub(super) struct Picker {
    /// The surface chosen, and the selection it was chosen for: kept while the window lists it.
    chosen: Option<(Option<Id>, LevelRef, MaterialSlot)>,
    /// The colour a new plain material would take, linear, as last picked; `None` until picked, the surface's then.
    colour: Option<egui::Rgba>,
}

/// What the window lists: the selection's element's surfaces, then the floor slab's.
#[derive(Debug, Default)]
struct Offer {
    /// The element's surfaces, with its level: a wall's faces and top, a room's floor, a roof's sides' faces.
    element: Vec<(LevelRef, MaterialSlot)>,
    /// The roof selected and what its generated roof draws over each side, when a roof is selected.
    roof: Option<(Id, Vec<SideSurfaces>)>,
    /// The floor slab's surfaces: the storey the selection stands on, or the one shown with no selection.
    slab: Vec<(LevelRef, MaterialSlot)>,
}

impl Offer {
    fn all(&self) -> impl Iterator<Item = &(LevelRef, MaterialSlot)> {
        self.element.iter().chain(&self.slab)
    }
}

impl App {
    /// Whether the picker waits for a picture, and `name` is one: it becomes a material.
    pub(super) fn picture_awaited(&self, name: &str) -> bool {
        self.asked == Some(Asked::Material) && is_picture(name)
    }

    /// The file picker cancelled: no picture is awaited any more, for a material or an underlay, so that one opened
    /// or dropped later is not taken for one.
    pub(super) fn picture_not_awaited(&mut self) {
        self.asked = None;
    }

    /// The Materials window closed: a picture it asked for is no longer awaited; one for an underlay still is.
    pub(super) fn material_not_awaited(&mut self) {
        if self.asked == Some(Asked::Material) {
            self.asked = None;
        }
    }

    /// What the window lists, for the selection and the level shown.
    fn offer(&self) -> Offer {
        let Some(opened) = &self.opened else {
            return Offer::default();
        };
        let project = &opened.bundle.project;
        let held = self
            .selected
            .and_then(|id| Some((id, LevelRef::holding(project, id)?)));
        let mut offer = Offer::default();
        if let Some((id, level)) = held {
            let roof = project
                .levels()
                .flat_map(|l| &l.roofs)
                .find(|roof| roof.id == id);
            if let Some(roof) = roof {
                let sides = roof_sides(roof).unwrap_or_default();
                offer.element = sides
                    .iter()
                    .enumerate()
                    .flat_map(|(side, surfaces)| {
                        surfaces.faces.iter().map(move |&face| {
                            (
                                level,
                                MaterialSlot::RoofSide {
                                    roof: id,
                                    side,
                                    face,
                                },
                            )
                        })
                    })
                    .collect();
                offer.roof = Some((id, sides));
            } else {
                offer.element = slots(project, level, id)
                    .into_iter()
                    .map(|slot| (level, slot))
                    .collect();
            }
        }
        // A storey's identifier selects its floor slab (lot 9u): the slab's surfaces, that storey's.
        let slab_selected = self
            .selected
            .filter(|&id| project.storeys.iter().any(|storey| storey.id == id))
            .map(LevelRef::Storey);
        let slab_level = match held {
            Some((_, level)) => Some(level),
            None => slab_selected.or_else(|| LevelRef::at(project, opened.level)),
        };
        if let Some(level) = slab_level.filter(|&level| slab(project, level)) {
            offer.slab = SheetFace::ALL
                .into_iter()
                .map(|face| (level, MaterialSlot::Slab(face)))
                .collect();
        }
        offer
    }

    /// The surface the picker sets, among those `offer` lists: the one chosen for the selection, else the first.
    fn target(&self, offer: &Offer) -> Option<(LevelRef, MaterialSlot)> {
        if let Some((selected, level, slot)) = self.picker.chosen
            && selected == self.selected
            && offer.all().any(|&listed| listed == (level, slot))
        {
            return Some((level, slot));
        }
        offer.all().next().copied()
    }

    /// The surface the picker sets, chosen.
    fn choose(&mut self, level: LevelRef, slot: MaterialSlot) {
        self.picker.chosen = Some((self.selected, level, slot));
    }

    /// A tap in the plan at `point` met the element `id`: when it is the selection's last, the picker's surface the
    /// one on the tap's side, a wall's face on that side of its axis, a roof's slope under the tap; a room's floor.
    pub(super) fn material_tapped_in_plan(&mut self, id: Id, point: DVec2) {
        let Some(opened) = &self.opened else { return };
        if self.selected != Some(id) {
            return;
        }
        let project = &opened.bundle.project;
        let Some(level) = LevelRef::holding(project, id) else {
            return;
        };
        let Some(held) = project.levels().find(|l| l.ids().any(|e| e == id)) else {
            return;
        };
        let slot = if let Some(wall) = held.wall(id) {
            let left = (point - wall.start).perp_dot(wall.end - wall.start) < 0.0;
            Some(MaterialSlot::WallFace {
                wall: id,
                face: if left {
                    WallFace::Left
                } else {
                    WallFace::Right
                },
            })
        } else if let Some(roof) = held.roofs.iter().find(|roof| roof.id == id) {
            roof_side_at(roof, point).map(|side| MaterialSlot::RoofSide {
                roof: id,
                side,
                face: SheetFace::Top,
            })
        } else {
            slots(project, level, id).into_iter().next()
        };
        if let Some(slot) = slot {
            self.choose(level, slot);
        }
    }

    /// A tap in 3D met the surface `slot` of `element` (`None`, a floor slab) in the level at `index` (0 the site):
    /// the picker's surface, when that element is the selection's last.
    pub(super) fn material_tapped_in_3d(
        &mut self,
        index: usize,
        element: Option<Id>,
        slot: Option<MaterialSlot>,
    ) {
        let Some(opened) = &self.opened else { return };
        if self.selected != element {
            return;
        }
        if let (Some(level), Some(slot)) = (LevelRef::at(&opened.bundle.project, index), slot) {
            self.choose(level, slot);
        }
    }

    /// The Materials window: the surfaces the picker sets, one chosen; the project's materials, a tap on one setting
    /// it; the palette's colour; a new material from a picture.
    pub(super) fn materials_ui(&mut self, ui: &mut egui::Ui) {
        let offer = self.offer();
        let target = self.target(&offer);
        let Some(opened) = &self.opened else {
            ui.label(t!("no-project-open"));
            return;
        };
        let project = &opened.bundle.project;
        let chosen = surfaces_ui(ui, project, &offer, target);
        let Some((level, slot)) = chosen.or(target) else {
            ui.label(t!("materials-select"));
            return;
        };
        let now = h3d_core::edit::material_of(project, level, slot)
            .ok()
            .flatten();
        ui.separator();
        let mut set = None;
        let palette = ui.radio(now.is_none(), t!("materials-palette"));
        if palette.clicked() && now.is_some() {
            set = Some(None);
        }
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                for material in &project.materials {
                    ui.horizontal(|ui| {
                        swatch(ui, material);
                        if ui
                            .selectable_label(now == Some(material.id), &material.name)
                            .clicked()
                            && now != Some(material.id)
                        {
                            set = Some(Some(material.id));
                        }
                    });
                }
            });
        ui.separator();
        // A plain colour (the user's check of 2b): picked, then made a material of the project.
        let shown = now
            .and_then(|id| project.material(id))
            .map(|material| material.colour.to_array());
        let mut colour = self.picker.colour.unwrap_or_else(|| {
            let [r, g, b, _] = shown.unwrap_or(LIGHT_GREY);
            egui::Rgba::from_rgb(r, g, b)
        });
        let mut coloured = None;
        ui.horizontal(|ui| {
            if egui::color_picker::color_edit_button_rgba(
                ui,
                &mut colour,
                egui::color_picker::Alpha::Opaque,
            )
            .changed()
            {
                self.picker.colour = Some(colour);
            }
            if ui
                .button(t!("materials-from-colour"))
                .on_hover_text(t!("materials-from-colour-hint"))
                .clicked()
            {
                coloured = Some(colour);
            }
        });
        let new = ui
            .button(t!("materials-from-picture"))
            .on_hover_text(t!("materials-from-picture-hint"));
        if let Some((level, slot)) = chosen {
            self.choose(level, slot);
        }
        if new.clicked() {
            self.asked = Some(Asked::Material);
            self.platform.pick_picture(&self.inbox, ui.ctx());
        }
        if let Some(colour) = coloured {
            let id = self.plain_material(colour);
            self.set_material(level, slot, id, ui.ctx());
        } else if let Some(material) = set {
            self.set_material(level, slot, material, ui.ctx());
        }
    }

    /// The project's plain material of `colour` (linear): one already there without a texture, else a new one,
    /// named after its sRGB hex code. As a picture's (journal/D-009, R25), the table grows outside the history.
    fn plain_material(&mut self, colour: egui::Rgba) -> Option<Id> {
        let opened = self.opened.as_mut()?;
        let project = &mut opened.bundle.project;
        let wanted = [colour.r(), colour.g(), colour.b(), 1.0];
        let again = project.materials.iter().find(|material| {
            material.texture.is_none()
                && material
                    .colour
                    .to_array()
                    .iter()
                    .zip(wanted)
                    .all(|(a, b)| (a - b).abs() < 1e-4)
        });
        if let Some(material) = again {
            return Some(material.id);
        }
        let id = project.fresh_id();
        project.materials.push(Material {
            id,
            name: colour_name(colour),
            colour: Colour::linear(wanted),
            texture: None,
        });
        opened.unsaved = true;
        opened.revision += 1;
        Some(id)
    }

    /// Sets the material of the surface `slot` of `level`, as an edit.
    fn set_material(
        &mut self,
        level: LevelRef,
        slot: MaterialSlot,
        material: Option<Id>,
        ctx: &egui::Context,
    ) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        match opened.apply(&Edit::SetMaterial {
            level,
            slot,
            material,
        }) {
            Ok(levels) => self.changed(ctx, &levels),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The picture `file` the picker asked for: a material of the project, set on the picker's surface. A picture
    /// the project holds already, byte for byte, gives its material again; another is kept, at most
    /// [`KEPT_SIDE`] pixels long, in the bundle's `textures/`, a new material's texture, its colour the picture's
    /// mean. The table grows outside the history (journal/D-009, R25): an undo takes the surface's material
    /// back, and leaves the new one in the table, unused.
    pub(super) fn picture_arrived(&mut self, file: &PickedFile, ctx: &egui::Context) {
        self.asked = None;
        let offer = self.offer();
        let target = self.target(&offer);
        let Some(opened) = &mut self.opened else {
            return;
        };
        let (stored, colour) = match kept_picture(&file.bytes) {
            Ok(kept) => kept,
            Err(why) => {
                self.error = Some(t!("file-why", file = file.name.as_str(), why = why));
                return;
            }
        };
        let bundle = &mut opened.bundle;
        let (stem, extension) = file
            .name
            .rsplit_once('.')
            .unwrap_or((file.name.as_str(), "png"));
        // Kept whole, the picture keeps its kind; made smaller, it is a PNG.
        let extension = if stored == file.bytes {
            extension.to_ascii_lowercase()
        } else {
            "png".to_owned()
        };
        let again = bundle.project.materials.iter().find(|material| {
            material.texture.as_ref().is_some_and(|texture| {
                texture.size == DVec2::splat(TILE)
                    && texture.transform == MaterialTexture::IDENTITY
                    && texture.tint == Colour::linear([1.0; 4])
                    && !texture.cut_out
                    && bundle.files.get(&texture.image) == Some(&stored)
            })
        });
        let (id, name) = if let Some(material) = again {
            (material.id, material.name.clone())
        } else {
            let name = material_name(&bundle.project, stem);
            let path = texture_path(&bundle.files, stem, &extension);
            let id = bundle.project.fresh_id();
            bundle.files.insert(path.clone(), stored);
            bundle.project.materials.push(Material {
                id,
                name: name.clone(),
                colour,
                texture: Some(MaterialTexture {
                    image: path,
                    tint: Colour::linear([1.0; 4]),
                    size: DVec2::splat(TILE),
                    transform: MaterialTexture::IDENTITY,
                    cut_out: false,
                }),
            });
            opened.unsaved = true;
            opened.revision += 1;
            (id, name)
        };
        if let Some((level, slot)) = target {
            self.set_material(level, slot, Some(id), ctx);
        } else {
            self.saving.notice = Some(t!("materials-added", name = name.as_str()));
            if self.settings.autosave {
                self.keep(ctx);
            }
        }
    }
}

/// The surfaces `offer` lists, radio buttons with `target` chosen: the element's, a roof's side chosen in a box first;
/// the floor slab's. The surface the user chose now, if any.
fn surfaces_ui(
    ui: &mut egui::Ui,
    project: &Project,
    offer: &Offer,
    target: Option<(LevelRef, MaterialSlot)>,
) -> Option<(LevelRef, MaterialSlot)> {
    let mut chosen = None;
    let mut radio = |ui: &mut egui::Ui, (level, slot): (LevelRef, MaterialSlot)| {
        if ui
            .radio(target == Some((level, slot)), slot_name(slot))
            .clicked()
        {
            chosen = Some((level, slot));
        }
    };
    let mut side_chosen = None;
    let mut element = offer.element.clone();
    if let Some((id, sides)) = &offer.roof
        && let Some(roof) = project
            .levels()
            .flat_map(|l| &l.roofs)
            .find(|roof| roof.id == *id)
    {
        side_chosen = roof_side_ui(ui, roof, sides, offer, target);
        // The faces of the side shown in the box alone.
        let shown = match side_chosen.or(target) {
            Some((_, MaterialSlot::RoofSide { side, .. })) => Some(side),
            _ => element.first().and_then(|(_, slot)| match slot {
                MaterialSlot::RoofSide { side, .. } => Some(*side),
                _ => None,
            }),
        };
        element.retain(
            |(_, slot)| matches!(slot, MaterialSlot::RoofSide { side, .. } if Some(*side) == shown),
        );
    }
    ui.horizontal_wrapped(|ui| {
        for &listed in &element {
            radio(ui, listed);
        }
    });
    ui.horizontal_wrapped(|ui| {
        for &listed in &offer.slab {
            radio(ui, listed);
        }
    });
    side_chosen.or(chosen)
}

/// A word on an imported roof's faces, and a box choosing the side of `roof` whose faces the window lists: each side
/// that draws a face, a gable or a slope another side carries said so. The side chosen now, with the face `target`
/// names if that side draws it, else its first.
fn roof_side_ui(
    ui: &mut egui::Ui,
    roof: &Roof,
    sides: &[SideSurfaces],
    offer: &Offer,
    target: Option<(LevelRef, MaterialSlot)>,
) -> Option<(LevelRef, MaterialSlot)> {
    if !roof.imported_faces.is_empty() {
        ui.label(t!("materials-roof-imported"));
    }
    if sides.is_empty() {
        ui.label(t!("materials-roof-none"));
        return None;
    }
    let (side, face) = match target {
        Some((_, MaterialSlot::RoofSide { side, face, .. })) => (side, face),
        _ => (0, SheetFace::Top),
    };
    let name = |k: usize| {
        let gable = matches!(
            roof.sides.get(k).map(|side| side.kind),
            Some(RoofSideKind::Gable)
        );
        match sides[k].slope_of {
            _ if gable => t!("materials-side-gable", side = k + 1),
            Some(carrier) => t!(
                "materials-side-slope-of",
                side = k + 1,
                carrier = carrier + 1
            ),
            None => t!("materials-side", side = k + 1),
        }
    };
    let mut picked = side;
    egui::ComboBox::from_label(t!("materials-roof-side"))
        .selected_text(name(side))
        .show_ui(ui, |ui| {
            for k in (0..sides.len()).filter(|&k| !sides[k].faces.is_empty()) {
                ui.selectable_value(&mut picked, k, name(k));
            }
        });
    if picked == side {
        return None;
    }
    let faces = &sides[picked].faces;
    let face = if faces.contains(&face) {
        face
    } else {
        *faces.first()?
    };
    offer
        .element
        .iter()
        .find(|(_, slot)| matches!(slot, MaterialSlot::RoofSide { side: s, face: f, .. } if (*s, *f) == (picked, face)))
        .copied()
}

/// The surfaces of the wall or room `id` of `level` the picker sets, in the order it lists them.
fn slots(project: &Project, level: LevelRef, id: Id) -> Vec<MaterialSlot> {
    let index = match level {
        LevelRef::Site => Some(0),
        LevelRef::Storey(storey) => project
            .storeys
            .iter()
            .position(|s| s.id == storey)
            .map(|at| at + 1),
    };
    let Some(held) = index.and_then(|index| project.levels().nth(index)) else {
        return Vec::new();
    };
    if held.wall(id).is_some() {
        vec![
            MaterialSlot::WallFace {
                wall: id,
                face: WallFace::Left,
            },
            MaterialSlot::WallFace {
                wall: id,
                face: WallFace::Right,
            },
            MaterialSlot::WallTop { wall: id },
        ]
    } else if held.rooms.iter().any(|room| room.id == id) {
        vec![MaterialSlot::Floor { room: id }]
    } else if held.stairs.iter().any(|stair| stair.id == id) {
        StairFace::ALL
            .map(|face| MaterialSlot::Stair { stair: id, face })
            .to_vec()
    } else {
        Vec::new()
    }
}

/// Whether `level` is a storey with a floor slab.
fn slab(project: &Project, level: LevelRef) -> bool {
    match level {
        LevelRef::Site => false,
        LevelRef::Storey(id) => project
            .storeys
            .iter()
            .any(|storey| storey.id == id && storey.floor.is_some()),
    }
}

/// A surface's name, as its radio button says it: unique in the window, for accessibility and the UI tests.
fn slot_name(slot: MaterialSlot) -> String {
    let key = match slot {
        MaterialSlot::WallFace {
            face: WallFace::Left,
            ..
        } => "left-face",
        MaterialSlot::WallFace {
            face: WallFace::Right,
            ..
        } => "right-face",
        MaterialSlot::WallTop { .. } => "top",
        MaterialSlot::Floor { .. } => "floor",
        MaterialSlot::Slab(SheetFace::Top) => "slab-top",
        MaterialSlot::Slab(SheetFace::Under) => "slab-under",
        MaterialSlot::Slab(SheetFace::Edge) => "slab-edge",
        MaterialSlot::RoofSide {
            face: SheetFace::Top,
            ..
        } => "roof-top",
        MaterialSlot::RoofSide {
            face: SheetFace::Under,
            ..
        } => "roof-under",
        MaterialSlot::RoofSide {
            face: SheetFace::Edge,
            ..
        } => "roof-edge",
        MaterialSlot::Stair {
            face: StairFace::Treads,
            ..
        } => "treads",
        MaterialSlot::Stair {
            face: StairFace::Risers,
            ..
        } => "risers",
        MaterialSlot::Stair {
            face: StairFace::Sides,
            ..
        } => "stair-sides",
    };
    t!("materials-slot", slot = key)
}

/// A square of the material's colour before its name.
fn swatch(ui: &mut egui::Ui, material: &Material) {
    let size = egui::Vec2::splat(ui.spacing().interact_size.y * 0.7);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let [r, g, b, a] = material.colour.to_array();
    let colour = egui::Rgba::from_rgba_unmultiplied(r, g, b, a.max(0.3));
    ui.painter().rect_filled(rect, 2.0, colour);
}

/// A plain material's name: its colour's sRGB hex code, as colour pickers show it, from `colour`, linear.
fn colour_name(colour: egui::Rgba) -> String {
    let [r, g, b, _] = egui::Color32::from(colour).to_array();
    t!(
        "materials-colour-name",
        code = format!("#{r:02X}{g:02X}{b:02X}")
    )
}

/// A material's name from a picture's `stem`, the file's name less its extension: "Picture" for none, numbered
/// ("Red bricks 2") where the project names a material so already.
fn material_name(project: &Project, stem: &str) -> String {
    let stem = stem.trim();
    let picture = t!("materials-picture");
    let stem = if stem.is_empty() {
        picture.as_str()
    } else {
        stem
    };
    let taken = |name: &str| project.materials.iter().any(|m| m.name == name);
    (1..=project.materials.len() + 1)
        .map(|n| {
            if n == 1 {
                stem.to_owned()
            } else {
                format!("{stem} {n}")
            }
        })
        .find(|name| !taken(name))
        .expect("one of as many names as materials, plus one, is free")
}

/// A free path in the bundle's `textures/` for a picture named `stem`: its letters and digits kept, accents written
/// apart (a macOS name's combining marks) dropped, anything else a dash; numbered where taken.
fn texture_path(
    files: &std::collections::BTreeMap<String, Vec<u8>>,
    stem: &str,
    extension: &str,
) -> String {
    let plain: String = stem
        .chars()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let plain = if plain.is_empty() {
        "picture".to_owned()
    } else {
        plain
    };
    (1..=files.len() + 1)
        .map(|n| {
            if n == 1 {
                format!("textures/{plain}.{extension}")
            } else {
                format!("textures/{plain}-{n}.{extension}")
            }
        })
        .find(|path| !files.contains_key(path))
        .expect("one of as many names as files, plus one, is free")
}

/// The picture `bytes` as a material keeps it: whole when at most [`KEPT_SIDE`] pixels long, else made that long and
/// written as a PNG; and its colour, the mean of the picture's pixels in linear light, opaque. Why not, for the
/// user, when it does not decode.
fn kept_picture(bytes: &[u8]) -> Result<(Vec<u8>, Colour), String> {
    let picture = image::load_from_memory(bytes).map_err(|error| match error {
        image::ImageError::Limits(_) => t!("materials-picture-too-large"),
        _ => t!("materials-not-a-picture"),
    })?;
    // Over the picture as read, before any scaling averages its encoded values.
    let rgb = picture.to_rgb8();
    let mut sum = [0.0_f64; 3];
    for pixel in rgb.pixels() {
        for (total, &channel) in sum.iter_mut().zip(&pixel.0) {
            *total += f64::from(egui::ecolor::linear_f32_from_gamma_u8(channel));
        }
    }
    let count = f64::from(rgb.width()) * f64::from(rgb.height());
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a mean colour channel within [0, 1]"
    )]
    let [r, g, b] = sum.map(|total| (total / count.max(1.0)) as f32);
    let stored = if picture.width().max(picture.height()) > KEPT_SIDE {
        let smaller = picture.resize(KEPT_SIDE, KEPT_SIDE, image::imageops::FilterType::Triangle);
        let mut png = Cursor::new(Vec::new());
        smaller
            .write_to(&mut png, image::ImageFormat::Png)
            .map_err(|_| t!("materials-not-smaller"))?;
        png.into_inner()
    } else {
        bytes.to_vec()
    };
    Ok((stored, Colour::linear([r, g, b, 1.0])))
}

#[cfg(test)]
mod tests {
    use super::{KEPT_SIDE, kept_picture};

    fn png(picture: &image::RgbImage) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("a PNG is written");
        bytes.into_inner()
    }

    #[test]
    fn a_large_picture_is_kept_smaller_and_its_mean_is_in_linear_light() {
        // Black and white columns: half the light, a linear mean of one half (sRGB's 188, not 128).
        let striped = image::RgbImage::from_fn(3000, 20, |x, _| {
            image::Rgb(if x % 2 == 0 { [0; 3] } else { [255; 3] })
        });
        let (kept, colour) = kept_picture(&png(&striped)).expect("a picture");
        let read = image::load_from_memory(&kept).expect("kept as a picture");
        assert_eq!(read.width(), KEPT_SIDE);
        assert!((colour.r - 0.5).abs() < 0.02, "{colour:?}");
        // Small, kept as it is.
        let small = image::RgbImage::from_pixel(8, 8, image::Rgb([255, 0, 0]));
        let bytes = png(&small);
        let (kept, colour) = kept_picture(&bytes).expect("a picture");
        assert_eq!(kept, bytes);
        assert_eq!((colour.r, colour.g), (1.0, 0.0));
        assert!(kept_picture(b"not a picture").is_err());
    }

    #[test]
    fn a_plain_material_is_named_after_its_srgb_code() {
        // Linear one half is sRGB 188: the code a picker shows, not the linear value.
        assert_eq!(
            super::colour_name(eframe::egui::Rgba::from_rgb(0.5, 0.0, 1.0)),
            "Colour #BC00FF"
        );
    }
}
