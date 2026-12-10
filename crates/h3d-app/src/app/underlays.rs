//! Underlays (lot 9j, journal/D-009, R23): a picture picked through the platform's file picker, made an
//! underlay of the level shown and stored in the bundle's `images/`; its turn, opacity, width and level in the side
//! panel; placed in the edit mode by two of its points and the distance between them, or by two of its points matched
//! to two points of the plan, tap by tap, the status bar saying each step and the storey below's underlays seen
//! through meanwhile.

use crate::app::typing::TypedFields as _;
use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::model::Underlay;
use h3d_core::snap::Snapped;
use h3d_core::underlay::PicturePoint;
use h3d_core::units::{Angle, Length};

use std::collections::BTreeSet;

use h3d_core::plan::Family;

use super::editing::Tool;
use super::{App, Asked, Plans, STOREY_BELOW_UNDERLAYS, Touched};
use crate::painting::{Painting, Textures};
use crate::platform::{PickedFile, is_picture};

/// How much of the plan view an imported picture covers, its longer side across (a fraction): seen whole, its points
/// within reach of a tap.
const FIT: f32 = 0.8;

/// How wide an imported picture is when no plan view is shown to fit it in (metres).
const WIDTH_UNSEEN: f64 = 20.0;

/// How opaque an imported picture is: the walls drawn and the storey below seen through it.
const OPACITY: f64 = 0.5;

/// How placing an underlay goes (journal/D-009, R23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    /// Two points of its picture, then the distance between them typed: its scale, its first point staying.
    Scale,
    /// A point of its picture then where it goes in the plan, twice: its scale, turn and place at once.
    Match,
}

/// An underlay being placed, and the points tapped so far.
#[derive(Debug, Default)]
pub(super) struct Placing {
    /// The underlay placed, and its level; `None` once the gesture is forgotten.
    underlay: Option<(LevelRef, Id)>,
    /// The points of its picture tapped, in order.
    picture: Vec<PicturePoint>,
    /// The points of the plan tapped, each matched to the picture's of its rank, snapped.
    plan: Vec<DVec2>,
    /// The distance between the picture's two points, as typed.
    distance: String,
    /// Where a point of the plan would go, snapped, as the pointer hovers or a finger aims.
    preview: Option<Snapped>,
    /// Whether the plan painted the underlays of the level under the one shown at its last frame.
    pub(super) beneath_painted: bool,
}

impl Placing {
    /// Forgets the points tapped and the underlay: another tool, level or project, the edit mode left.
    pub(super) fn end(&mut self) {
        self.underlay = None;
        self.picture.clear();
        self.plan.clear();
        self.distance.clear();
        self.preview = None;
    }

    /// The next point to tap: of the picture, or of the plan.
    fn next_on_picture(&self, method: Method) -> bool {
        match method {
            Method::Scale => true,
            Method::Match => self.picture.len() == self.plan.len(),
        }
    }

    /// Takes back the last point tapped.
    fn back(&mut self) {
        if self.plan.len() == self.picture.len() {
            self.plan.pop();
        } else {
            self.picture.pop();
        }
    }
}

/// The longest side a picture keeps once imported (pixels): a plan's lines still read at a scan's usual resolution,
/// and the picture decodes on the iPad, and in a browser's memory, quickly enough at each opening.
const LONGEST_SIDE: u32 = 4096;

/// The most pixels a picture may have to be imported at all: a 48 Mpx photo, not a scan far larger, which decoded
/// whole would take more than a browser's tab may hold.
const MOST_PIXELS: u64 = 64_000_000;

/// A picture as an underlay stores it: decoded once at import, turned as its camera said (EXIF), reduced to
/// [`LONGEST_SIDE`].
#[derive(Debug)]
struct Prepared {
    /// What the bundle stores: the file as picked when neither turned nor reduced, else encoded again in its format.
    bytes: Vec<u8>,
    /// Its width and height, pixels, as stored.
    pixels: [u32; 2],
    /// Its width and height as picked, when reduced.
    reduced_from: Option<[u32; 2]>,
}

/// The picture of `bytes` as an underlay stores it; why not, for the user.
fn prepared(bytes: &[u8]) -> Result<Prepared, String> {
    use image::ImageDecoder as _;

    const NOT_ONE: &str = "not a picture this app reads (a PNG or a JPEG)";
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| NOT_ONE.to_owned())?;
    let format = reader.format().ok_or_else(|| NOT_ONE.to_owned())?;
    let mut decoder = reader.into_decoder().map_err(|_| NOT_ONE.to_owned())?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(format!(
            "too large to read here ({width} × {height} px): reduce it to {LONGEST_SIDE} px or so first"
        ));
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = image::DynamicImage::from_decoder(decoder)
        .map_err(|error| format!("cannot be read: {error}"))?;
    picture.apply_orientation(orientation);
    let turned = orientation != image::metadata::Orientation::NoTransforms;
    let original = [picture.width(), picture.height()];
    let reduced = picture.width().max(picture.height()) > LONGEST_SIDE;
    if reduced {
        picture = picture.resize(
            LONGEST_SIDE,
            LONGEST_SIDE,
            image::imageops::FilterType::Triangle,
        );
    }
    let pixels = [picture.width(), picture.height()];
    if !(turned || reduced) {
        return Ok(Prepared {
            bytes: bytes.to_vec(),
            pixels,
            reduced_from: None,
        });
    }
    let mut encoded = Vec::new();
    let written = if format == image::ImageFormat::Jpeg {
        // A photo or a scan: JPEG again, no alpha.
        image::DynamicImage::ImageRgb8(picture.to_rgb8()).write_with_encoder(
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, JPEG_QUALITY),
        )
    } else {
        picture.write_to(
            &mut std::io::Cursor::new(&mut encoded),
            image::ImageFormat::Png,
        )
    };
    written.map_err(|error| format!("cannot be stored: {error}"))?;
    Ok(Prepared {
        bytes: encoded,
        pixels,
        reduced_from: reduced.then_some(original),
    })
}

/// The quality a JPEG turned or reduced at import is encoded again at: a plan's lines kept sharp.
const JPEG_QUALITY: u8 = 90;

/// A path for a picture named `name` in the bundle's `images/`, none of `taken`: its stem kept to letters, digits,
/// What the status bar adds of a picture reduced at import, from `reduced_from` to `pixels` (" (reduced from 6000 ×
/// 3000 px to 4096 × 2048)"); nothing for one kept as it was.
fn prepared_note(reduced_from: Option<[u32; 2]>, [width, height]: [u32; 2]) -> String {
    reduced_from.map_or_else(String::new, |[w, h]| {
        format!(" (reduced from {w} × {h} px to {width} × {height})")
    })
}

/// `-` and `_`, a number added when taken.
fn image_path(name: &str, taken: &std::collections::BTreeMap<String, Vec<u8>>) -> String {
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, "png"));
    let plain: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let plain = if plain.is_empty() { "underlay" } else { &plain };
    let extension = extension.to_ascii_lowercase();
    (1..=taken.len() + 1)
        .map(|n| match n {
            1 => format!("images/{plain}.{extension}"),
            _ => format!("images/{plain}-{n}.{extension}"),
        })
        .find(|path| !taken.contains_key(path))
        .expect("one of as many names as files, plus one, is free")
}

impl App {
    /// Level > Import underlay…: the platform's picker asked for a picture, which becomes an underlay of the level
    /// shown when it arrives.
    pub(super) fn import_underlay(&mut self, ctx: &egui::Context) {
        self.asked = Some(Asked::Underlay(None));
        self.platform.pick_picture(&self.inbox, ctx);
    }

    /// Replace picture…: the platform's picker asked for a picture, which becomes the underlay `id`'s when it arrives
    /// (lot 9z).
    fn replace_picture(&mut self, id: Id, ctx: &egui::Context) {
        self.asked = Some(Asked::Underlay(Some(id)));
        self.platform.pick_picture(&self.inbox, ctx);
    }

    /// Whether an underlay waits for a picture: whatever file arrives next is the picker's answer to it, a picture or
    /// refused as one, never a project opened.
    pub(super) fn underlay_awaited(&self) -> bool {
        matches!(self.asked, Some(Asked::Underlay(_)))
    }

    /// Nothing waits for a picture any more: the picker's answer to Import underlay… could not be read, or another
    /// file is asked for or dropped, a cancelled picker telling nothing.
    pub(super) fn underlay_unread(&mut self) {
        self.asked = None;
    }

    /// The file `file` Import underlay… asked for (for Replace picture…, the underlay's new picture,
    /// [`App::picture_replaced`], lot 9z): a PNG or a JPEG made an underlay of the level shown, turned as
    /// its camera said and reduced to [`LONGEST_SIDE`] once (the status bar saying so), its picture stored in the
    /// bundle's `images/`, named after its file, half see-through, unturned, its longer side across most of the plan
    /// view and its middle there; selected. Any other file refused, a picture's message. The file joins the bundle
    /// outside the history: an undo takes the underlay back, the file stays unused, and a save leaves it out (the
    /// browser's keeping holds it, an undo there naming it again).
    pub(super) fn underlay_arrived(&mut self, file: &PickedFile, ctx: &egui::Context) {
        let replacing = match self.asked.take() {
            Some(Asked::Underlay(replacing)) => replacing,
            _ => None,
        };
        if !is_picture(&file.name) {
            self.error = Some(format!(
                "{}: PNG or JPEG only for an underlay; convert a PDF or a HEIC photo to one first",
                file.name
            ));
            return;
        }
        let prepared = match prepared(&file.bytes) {
            Ok(prepared) => prepared,
            Err(why) => {
                self.error = Some(format!("{}: {why}", file.name));
                return;
            }
        };
        let pixels = DVec2::new(f64::from(prepared.pixels[0]), f64::from(prepared.pixels[1]));
        if let Some(id) = replacing {
            self.picture_replaced(id, file, prepared, pixels, ctx);
            return;
        }
        let seen = self.plan.as_ref().zip(self.plan_rect).map(|(plan, rect)| {
            let extent = glam::Vec2::new(rect.width(), rect.height()) * FIT / plan.scale;
            (plan.centre.as_dvec2(), extent.as_dvec2())
        });
        let size = match seen {
            Some((_, extent)) => pixels * (extent / pixels).min_element(),
            None => pixels * (WIDTH_UNSEEN / pixels.x),
        };
        let Some(opened) = &mut self.opened else {
            return;
        };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let image = image_path(&file.name, &opened.bundle.files);
        let name = file
            .name
            .rsplit_once('.')
            .map_or(file.name.as_str(), |(stem, _)| stem);
        let underlay = Underlay {
            id: opened.bundle.project.fresh_id(),
            name: name.to_owned(),
            image: image.clone(),
            centre: seen.map_or(DVec2::ZERO, |(centre, _)| centre),
            size,
            rotation: Angle::ZERO,
            opacity: OPACITY,
        };
        let id = underlay.id;
        opened.bundle.files.insert(image.clone(), prepared.bytes);
        let level_name = opened.level_names().swap_remove(opened.level);
        match opened.apply(&Edit::Put {
            level,
            element: Element::Underlay(underlay),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(id));
                let reduced = prepared_note(prepared.reduced_from, prepared.pixels);
                self.saving.notice = Some(format!(
                    "{}: an underlay of {level_name}{reduced}; place it from the side panel, find it again in \
                     View > Storeys… or View > Elements",
                    file.name
                ));
            }
            Err(error) => {
                opened.bundle.files.remove(&image);
                self.error = Some(error.to_string());
            }
        }
    }

    /// The selected underlay's angle (degrees, counter-clockwise from the plan's `x` axis), opacity and width (its
    /// height following), typed or dragged, each an edit, a drag one edit; its level, chosen; and its placing by two
    /// points, which needs its level shown.
    pub(super) fn underlay_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(level) = LevelRef::holding(project, id) else {
            return;
        };
        let Some(underlay) = project
            .levels()
            .find_map(|level| level.underlays.iter().find(|underlay| underlay.id == id))
            .cloned()
        else {
            return;
        };
        let names = opened.level_names();
        let at = opened.index_of(level);
        let shown = at == Some(opened.level);
        let rows = [
            (
                "Underlay angle (°)",
                underlay.rotation.in_degrees(),
                1.0,
                -360.0..=360.0,
                1,
            ),
            ("Underlay opacity", underlay.opacity, 0.01, 0.0..=1.0, 2),
            (
                "Underlay width (m)",
                underlay.size.x,
                0.05,
                0.01..=10_000.0,
                3,
            ),
        ];
        if let Some(touched) = value_fields(ui, ("underlay", id), &rows) {
            let mut changed = underlay.clone();
            match touched.index {
                0 => changed.rotation = Angle::degrees(touched.value),
                1 => changed.opacity = touched.value,
                _ => changed.size *= touched.value / underlay.size.x,
            }
            let edit = Edit::Put {
                level,
                element: Element::Underlay(changed),
            };
            self.field_edit(ui.ctx(), &edit, touched);
        }
        let mut chosen = at;
        egui::Grid::new(("underlay level", id)).show(ui, |ui| {
            let label = ui.label("Underlay level");
            egui::ComboBox::from_id_salt(("underlay level", id))
                .selected_text(at.and_then(|at| names.get(at)).map_or("", String::as_str))
                .show_ui(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut chosen, Some(index), name);
                    }
                })
                .response
                .labelled_by(label.id);
            ui.end_row();
        });
        if let Some(to) = chosen.filter(|&index| Some(index) != at) {
            self.underlay_to_level(id, level, to, ui.ctx());
        }
        for (method, name) in [
            (Method::Scale, "Scale by two points"),
            (Method::Match, "Place on two points"),
        ] {
            let button = ui
                .add_enabled(shown, egui::Button::new(name))
                .on_disabled_hover_text("Show its level to place it");
            if button.clicked() {
                self.begin_placing(method, level, id);
            }
        }
        // Not while it is placed: the points tapped on its picture would then lie on another one.
        if ui
            .add_enabled(
                !self.placing_underlay(),
                egui::Button::new("Replace picture…"),
            )
            .on_hover_text(
                "A new picture in its place: its middle, width and turn kept, its height following",
            )
            .on_disabled_hover_text("Finish placing it first")
            .clicked()
        {
            self.replace_picture(id, ui.ctx());
        }
    }

    /// The picture `file`, `prepared` as at import and `pixels` wide and high, made the underlay `id`'s, one edit: its
    /// middle, width, turn, opacity and name kept, its height following the picture's proportions; still selected.
    /// The file joins the bundle outside the history, as at import.
    fn picture_replaced(
        &mut self,
        id: Id,
        file: &PickedFile,
        prepared: Prepared,
        pixels: DVec2,
        ctx: &egui::Context,
    ) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let project = &opened.bundle.project;
        let (Some(level), Some(mut underlay)) = (
            LevelRef::holding(project, id),
            project
                .levels()
                .find_map(|level| level.underlays.iter().find(|u| u.id == id))
                .cloned(),
        ) else {
            self.error = Some(format!("{}: the underlay to replace is gone", file.name));
            return;
        };
        let reduced = prepared_note(prepared.reduced_from, prepared.pixels);
        let image = image_path(&file.name, &opened.bundle.files);
        underlay.image.clone_from(&image);
        underlay.size.y = underlay.size.x * pixels.y / pixels.x;
        opened.bundle.files.insert(image.clone(), prepared.bytes);
        match opened.apply(&Edit::Put {
            level,
            element: Element::Underlay(underlay),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                // Selected again on its level shown only: the picker may answer after another was shown.
                let on_shown = self
                    .opened
                    .as_ref()
                    .is_some_and(|opened| opened.index_of(level) == Some(opened.level));
                if on_shown {
                    self.select(Some(id));
                }
                self.saving.notice = Some(format!(
                    "{}: the underlay's new picture{reduced}",
                    file.name
                ));
            }
            Err(error) => {
                opened.bundle.files.remove(&image);
                self.error = Some(error.to_string());
            }
        }
    }

    /// The underlay `id` given from `from` to the level at `to` (0 the site), shown there, still selected.
    fn underlay_to_level(&mut self, id: Id, from: LevelRef, to: usize, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let Some(to_level) = LevelRef::at(&opened.bundle.project, to) else {
            return;
        };
        match opened.apply(&Edit::UnderlayToLevel {
            underlay: id,
            from,
            to: to_level,
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.show_level(to);
                self.select(Some(id));
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Placing the underlay `id` of `level` by `method`: the edit mode on, the placing its tool.
    fn begin_placing(&mut self, method: Method, level: LevelRef, id: Id) {
        self.editing.on = true;
        self.editing.choose(Tool::Underlay(method));
        self.editing.underlays.underlay = Some((level, id));
        self.error = None;
    }

    /// The underlay being placed, as it is now, and its level; `None` when it is gone or no longer on the level
    /// shown.
    fn placed(&self) -> Option<(LevelRef, Underlay)> {
        let (level, id) = self.editing.underlays.underlay?;
        let opened = self.opened.as_ref()?;
        (LevelRef::at(&opened.bundle.project, opened.level) == Some(level)).then_some(())?;
        let underlay = opened.shown().underlays.iter().find(|u| u.id == id)?;
        Some((level, underlay.clone()))
    }

    /// Whether an underlay is being placed: the plan then draws the storey below's underlays too.
    pub(super) fn placing_underlay(&self) -> bool {
        self.editing.on && matches!(self.editing.tool(), Tool::Underlay(_))
    }

    /// Whether the plan draws the underlays of the level under the one shown: while an underlay is being placed
    /// (journal/D-009, R23), unless the underlays' family is left out.
    pub(super) fn underlays_beneath_shown(&self) -> bool {
        self.placing_underlay() && self.families.contains(&h3d_core::plan::Family::Underlays)
    }

    /// Whether the plan drew, at its last frame, the underlays of the level under the one shown beside the storey
    /// below's walls: the storey below's, or the site's under the lowest storey, while an underlay is being placed.
    #[must_use]
    pub fn storey_below_underlays_drawn(&self) -> bool {
        self.editing.underlays.beneath_painted
    }

    /// A tap at `point` while placing an underlay by `method`: a point of its picture (on it, and away from the one
    /// tapped before; with both held, waiting for the distance, the second moved there), or a point of the plan,
    /// snapped as a wall's end is; the last one places it, as one edit.
    pub(super) fn underlay_tap(
        &mut self,
        method: Method,
        point: DVec2,
        reach: f64,
        ctx: &egui::Context,
    ) {
        let Some((level, underlay)) = self.placed() else {
            self.editing.choose(Tool::Select);
            return;
        };
        let placing = &self.editing.underlays;
        if placing.next_on_picture(method) {
            if !underlay.holds(point) {
                self.error =
                    Some("tap a point of the picture: this one lies outside it".to_owned());
                return;
            }
            if placing
                .picture
                .first()
                .is_some_and(|&first| underlay.plan_point(first).distance(point) < reach)
            {
                self.error =
                    Some("too near the first point: tap another, farther from it".to_owned());
                return;
            }
            self.error = None;
            let picture = underlay.picture_point(point);
            let points = &mut self.editing.underlays.picture;
            // Both points held (Scale, waiting for the distance): a tap moves the second, as a finger corrects it.
            if points.len() == 2 {
                points[1] = picture;
                self.saving.notice = Some("The second point moved there".to_owned());
            } else {
                points.push(picture);
            }
            return;
        }
        let snapped = self.snap_from(point, reach, None).point;
        if placing
            .plan
            .last()
            .is_some_and(|&first| first.distance(snapped) < reach)
        {
            self.error = Some("too near the first point: tap another, farther from it".to_owned());
            return;
        }
        self.error = None;
        self.editing.underlays.plan.push(snapped);
        let placing = &self.editing.underlays;
        if let ([a, b], [p, q]) = (&placing.picture[..], &placing.plan[..]) {
            let placed = underlay.matched([(*a, *p), (*b, *q)]);
            self.place_underlay(level, placed, ctx);
        }
    }

    /// The underlay placed as `placed`, one edit, the Select tool back and the underlay still selected; or why not,
    /// the last point taken back to be tapped again.
    fn place_underlay(
        &mut self,
        level: LevelRef,
        placed: Result<Underlay, h3d_core::underlay::PlacingError>,
        ctx: &egui::Context,
    ) {
        let underlay = match placed {
            Ok(underlay) => underlay,
            Err(error) => {
                self.editing.underlays.back();
                self.error = Some(error.to_string());
                return;
            }
        };
        let Some(opened) = &mut self.opened else {
            return;
        };
        let id = underlay.id;
        match opened.apply(&Edit::Put {
            level,
            element: Element::Underlay(underlay),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.editing.choose(Tool::Select);
                self.select(Some(id));
            }
            Err(error) => {
                self.editing.underlays.back();
                self.error = Some(error.to_string());
            }
        }
    }

    /// While placing an underlay: where a point of the plan would go, snapped, as the pointer hovers or a finger aims
    /// at `point`; Backspace takes back the last point, Escape stops. The underlay gone, or the edit mode left, the
    /// Select tool comes back. The keys a text field, a menu or the settings have are theirs.
    pub(super) fn underlay_hover(
        &mut self,
        ui: &egui::Ui,
        method: Method,
        point: Option<DVec2>,
        reach: f64,
    ) {
        if !self.editing.on || self.placed().is_none() {
            self.editing.choose(Tool::Select);
            return;
        }
        self.editing.underlays.preview = point
            .filter(|_| !self.editing.underlays.next_on_picture(method))
            .map(|point| self.snap_from(point, reach, None));
        if ui.ctx().text_edit_focused() || self.taken.keys {
            return;
        }
        let (escape, backspace) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::Escape),
                input.key_pressed(egui::Key::Backspace),
            )
        });
        if escape {
            self.editing.choose(Tool::Select);
        } else if backspace {
            self.editing.underlays.back();
        }
    }

    /// The placing's settings in the side panel: the distance between the picture's two points (metres), greyed until
    /// both are tapped, applied on Enter; a point taken back, for a finger that has no Backspace.
    pub(super) fn placing_panel(&mut self, ui: &mut egui::Ui, method: Method) {
        ui.separator();
        ui.heading("Placing the underlay");
        let placing = &mut self.editing.underlays;
        let mut entered = None;
        if method == Method::Scale {
            let ready = placing.picture.len() == 2;
            egui::Grid::new("underlay distance").show(ui, |ui| {
                let label = ui.label("Distance (m)");
                let response = ui
                    .add_enabled_typed(
                        ready,
                        egui::TextEdit::singleline(&mut placing.distance).desired_width(80.0),
                    )
                    .labelled_by(label.id);
                let enter =
                    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if enter {
                    entered = Some(placing.distance.trim().replace(',', ".").parse::<f64>());
                }
                ui.end_row();
            });
            if ui
                .add_enabled(ready, egui::Button::new("Apply the distance"))
                .clicked()
            {
                entered = Some(placing.distance.trim().replace(',', ".").parse::<f64>());
            }
        }
        let tapped = !placing.picture.is_empty();
        if ui
            .add_enabled(tapped, egui::Button::new("Take back a point"))
            .clicked()
        {
            placing.back();
        }
        let Some(typed) = entered else { return };
        let Some((level, underlay)) = self.placed() else {
            return;
        };
        let [a, b] = self.editing.underlays.picture[..] else {
            return;
        };
        let Ok(metres) = typed else {
            self.error = Some("type the distance in metres: a number".to_owned());
            return;
        };
        match underlay.scaled([a, b], Length::metres(metres)) {
            Ok(scaled) => self.place_underlay(level, Ok(scaled), ui.ctx()),
            // A distance refused: the points stay, another distance may be typed.
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// What to tap next while placing an underlay by `method`, for the status bar.
    pub(super) fn underlay_status(&self, method: Method) -> String {
        let placing = &self.editing.underlays;
        let stop = "; Select or Escape to stop";
        match method {
            Method::Scale => match placing.picture.len() {
                0 => format!(
                    "Scale: tap a first point of the picture, whose distance to another you know{stop}"
                ),
                1 => format!("Scale: tap a second point of the picture{stop}"),
                _ => format!(
                    "Scale: type the distance between the two points in the side panel, then Enter; a tap \
                     on the picture moves the second point{stop}"
                ),
            },
            Method::Match if placing.next_on_picture(method) => {
                let rank = if placing.picture.is_empty() {
                    "first"
                } else {
                    "second"
                };
                format!("Place: tap a {rank} point of the picture{stop}")
            }
            Method::Match => format!(
                "Place: tap where that point goes in the plan: a wall's corner, a point of the storey below's \
                 underlay{stop}"
            ),
        }
    }

    /// The points tapped while placing an underlay: the picture's numbered, as it lies now; the plan's crossed, each
    /// joined to its picture's point; where the next point of the plan would go.
    pub(super) fn paint_placing(&self, painter: &egui::Painter, to_pos: &dyn Fn(DVec2) -> Pos2) {
        if !self.placing_underlay() {
            return;
        }
        let Some((_, underlay)) = self.placed() else {
            return;
        };
        let placing = &self.editing.underlays;
        let orange = Color32::from_rgb(230, 120, 20);
        let blue = Color32::from_rgb(40, 150, 220);
        for (index, &point) in placing.picture.iter().enumerate() {
            let at = to_pos(underlay.plan_point(point));
            if let Some(&target) = placing.plan.get(index) {
                painter.line_segment([at, to_pos(target)], Stroke::new(1.5, orange));
            }
            painter.circle(at, 7.0, Color32::WHITE, Stroke::new(2.0, orange));
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                (index + 1).to_string(),
                egui::FontId::proportional(10.0),
                orange,
            );
        }
        for &point in &placing.plan {
            let at = to_pos(point);
            let stroke = Stroke::new(2.0, blue);
            painter.line_segment(
                [at - egui::vec2(6.0, 6.0), at + egui::vec2(6.0, 6.0)],
                stroke,
            );
            painter.line_segment(
                [at - egui::vec2(6.0, -6.0), at + egui::vec2(6.0, -6.0)],
                stroke,
            );
        }
        if let Some(preview) = placing.preview {
            painter.circle_stroke(to_pos(preview.point), 7.0, Stroke::new(1.0, blue));
        }
    }
}

/// The underlays of the level under the one `opened` shows, while one is placed (journal/D-009, R23): the
/// storey below's, when the plans draw it, else the site's under the lowest storey, more strongly than the storey
/// below's walls, their hidden ones faint, to pick a point on them through the one placed. Whether there were any.
pub(super) fn paint_beneath(
    painting: &Painting<'_>,
    plans: &Plans,
    opened: &crate::project::Opened,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
    textures: &mut Textures,
) -> bool {
    let project = &opened.bundle.project;
    let below = opened
        .level
        .checked_sub(1)
        .and_then(|index| plans.storey(index));
    let beneath = match (below, &plans.site) {
        (Some(below), _) => opened
            .level
            .checked_sub(2)
            .and_then(|index| project.storeys.get(index))
            .map(|storey| (below, storey.level.hidden_ids())),
        (None, Some(site)) if opened.level == 1 => Some((site, project.site.hidden_ids())),
        _ => None,
    };
    let Some((drawing, hidden)) = beneath else {
        return false;
    };
    Painting {
        families: &BTreeSet::from([Family::Underlays]),
        selected: &[],
        opacity: STOREY_BELOW_UNDERLAYS,
        hidden: &hidden,
        ..*painting
    }
    .paint(drawing, files, textures);
    drawing
        .items
        .iter()
        .any(|item| item.family == Family::Underlays)
}

/// Values beside their names, typed or dragged: the one the user changed, if any. Each row: its name, the value the
/// element holds (shown as it is), a drag's speed per point, the values it takes, its decimals.
fn value_fields(
    ui: &mut egui::Ui,
    grid: impl std::hash::Hash + std::fmt::Debug + Copy,
    rows: &[(&str, f64, f64, std::ops::RangeInclusive<f64>, usize)],
) -> Option<Touched> {
    let mut touched = None;
    egui::Grid::new(grid).show(ui, |ui| {
        for (index, (name, shown, speed, range, decimals)) in rows.iter().enumerate() {
            let label = ui.label(*name);
            let mut value = *shown;
            let response = ui
                .push_id((grid, index), |ui| {
                    ui.add_typed(
                        egui::DragValue::new(&mut value)
                            .speed(*speed)
                            .range(range.clone())
                            // Shown, an element is never edited: only what the user types or drags.
                            .clamp_existing_to_range(false)
                            .update_while_editing(false)
                            .max_decimals(*decimals),
                    )
                })
                .inner
                .labelled_by(label.id);
            if (value - shown).abs() > 1e-9 || response.drag_stopped() {
                touched = Some(Touched {
                    index,
                    value,
                    dragging: response.dragged(),
                    stopped: response.drag_stopped(),
                });
            }
            ui.end_row();
        }
    });
    touched
}

#[cfg(test)]
mod tests {
    use super::{image_path, is_picture, prepared};

    #[test]
    fn a_photo_s_orientation_is_applied_at_import() {
        // A JPEG 4 px wide and 2 high whose camera says "turned a quarter clockwise" (EXIF orientation 6), as an
        // iPad's portrait photo of a plan: stored 2 wide and 4 high.
        let mut jpeg = Vec::new();
        image::RgbImage::from_pixel(4, 2, image::Rgb([90, 90, 90]))
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        let tiff: [u8; 26] = [
            b'I', b'I', 0x2a, 0, 8, 0, 0, 0, // little-endian, the first directory at 8
            1, 0, // one entry
            0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, // orientation, a short: 6
            0, 0, 0, 0, // no next directory
        ];
        let mut segment = vec![0xff, 0xe1, 0, 34];
        segment.extend_from_slice(b"Exif\0\0");
        segment.extend_from_slice(&tiff);
        let photo: Vec<u8> = jpeg[..2]
            .iter()
            .chain(&segment)
            .chain(&jpeg[2..])
            .copied()
            .collect();
        let turned = prepared(&photo).unwrap();
        assert_eq!(turned.pixels, [2, 4]);
        assert_eq!(turned.reduced_from, None);
        let stored = image::load_from_memory(&turned.bytes).unwrap();
        assert_eq!((stored.width(), stored.height()), (2, 4));
        // Without the tag: kept as picked, byte for byte.
        let plain = prepared(&jpeg).unwrap();
        assert_eq!((plain.pixels, plain.bytes), ([4, 2], jpeg));
    }

    #[test]
    fn a_picture_s_path_is_plain_and_free() {
        let mut taken = std::collections::BTreeMap::new();
        assert_eq!(
            image_path("Plan RDC (1).JPG", &taken),
            "images/Plan-RDC--1-.jpg"
        );
        taken.insert("images/plan.png".to_owned(), Vec::new());
        assert_eq!(image_path("plan.png", &taken), "images/plan-2.png");
        assert!(is_picture("scan.JPEG") && is_picture("a.png") && !is_picture("house.h3d"));
    }
}
