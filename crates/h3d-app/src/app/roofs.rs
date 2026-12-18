//! Roofs made in the plan (lot 9l, journal/D-009, R29): the Roof tool puts a roof over a storey's walls (their
//! outer faces; on a storey without walls, those of the storey below) or over one of its rooms, tapped inside, or
//! over an outline drawn, a rectangle by two corners or a polygon corner by corner (lot 10a); its sides set from a
//! shape, a pitch, an overhang and a thickness, standing on the storey's top, or on its floor where no wall of the
//! storey stands under it. Windows on a slope are placed by the Window tool (journal/D-009, R34), through
//! [`App::place_roof_window`] here. A roof selected shows its elevation and its sides one at a time, each set in the
//! side panel; a window on a slope, its size. The generator's refusal is said in the status bar, the edit refused
//! (journal/D-008, R12).

use crate::app::typing::TypedFields as _;
use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::Id;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::geometry::Polygon;
use h3d_core::model::{Roof, RoofSide, RoofSideKind};
use h3d_core::roofing::{self, RoofSettings, RoofShape};
use h3d_core::snap::Snapped;
use h3d_core::solid::{generates, roof_segment, roof_segment_met, roof_sides};
use h3d_core::units::{Angle, Length};
use h3d_l10n::t;

use super::App;
use crate::scene::{SEGMENT, SegmentDrawn};

/// What a tap with the Roof tool makes: one choice of five, a radio for a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Making {
    /// A roof over the walls' outer faces around the tap.
    OverWalls,
    /// A roof over the room the tap is in.
    OverRoom,
    /// A roof over the regions the walls enclose, tapped one by one, then Done (lot 10e): out to the walls' outer
    /// faces, stopping at the face of a wall shared with a region left out.
    OverRegions,
    /// A roof over a rectangle along the plan's axes, by two opposite corners tapped (lot 10a).
    Rectangle,
    /// A roof over a polygon tapped corner by corner, closed by a tap on its first corner or by Done (lot 10a).
    Corners,
}

/// The Roof tool's settings, and the side of the roof selected that the side panel shows.
#[derive(Debug)]
pub(super) struct Roofs {
    /// What a tap makes.
    making: Making,
    /// The shape of the roofs it makes.
    shape: RoofShape,
    /// Whether their wings' ridges stand at one height (the user's check of 11h).
    level_ridges: bool,
    /// Their sloped sides' pitch, degrees as typed.
    pitch: f64,
    /// Their overhang, metres.
    overhang: f64,
    /// Their thickness, metres.
    thickness: f64,
    /// The side of the roof selected shown in the side panel, by its index among the roof's sides.
    side: usize,
    /// The segment of that side shown, from the eaves up (lot 11g): the first when another side is shown.
    segment: usize,
    /// The roof whose side that is: another roof selected, or this one selected anew, shows its first sloped side.
    side_of: Option<Id>,
    /// The corners of the outline being drawn; with Over regions, a point in each region chosen.
    corners: Vec<DVec2>,
    /// With Over regions, the outline of each region chosen, as `corners` holds a point of it, for the plan to draw.
    regions: Vec<Polygon>,
    /// Where the next corner would go, snapped, as the pointer hovers or a finger aims.
    pub(super) preview: Option<Snapped>,
    /// The corner of a roof's outline chosen, by the roof and the corner's index, for **Remove the corner** (lot 11d):
    /// the corner last tapped or dragged.
    pub(super) corner: Option<(Id, usize)>,
    /// Why the generator refused the drag of a roof's corner under way at its last step, said once the drag ends: the
    /// roof stays as its last step built it.
    pub(super) refused: Option<String>,
    /// The segment shown, drawn in both views, kept until what it was made for changes (lot 11g).
    drawn: Option<SegmentDrawn>,
}

impl Roofs {
    /// Whether an outline is being drawn.
    pub(super) fn drawing(&self) -> bool {
        !self.corners.is_empty()
    }

    /// Ends the outline being drawn, keeping nothing.
    pub(super) fn end(&mut self) {
        self.corners.clear();
        self.regions.clear();
        self.preview = None;
    }

    /// Whether a drag aims the next corner of an outline being drawn, rather than panning: not while regions are
    /// chosen, which a finger must pan between.
    pub(super) fn aiming(&self) -> bool {
        self.drawing() && self.by_corners()
    }

    /// Forgets the side shown: the roof selected next, the same again too, shows its first sloped side (lot 11e).
    pub(super) fn forget_side(&mut self) {
        self.side_of = None;
    }

    /// `roof`'s side `side` the one the side panel shows (lot 11e).
    pub(super) fn show_side(&mut self, roof: Id, side: usize) {
        if self.side_of != Some(roof) || self.side != side {
            self.segment = 0;
        }
        self.side_of = Some(roof);
        self.side = side;
    }

    /// The side of `roof` the side panel shows: the one chosen, or, for a roof selected anew, its first sloped side,
    /// else its first (10c's reserve). `roof` has a side.
    fn side_shown(&mut self, roof: &Roof) -> usize {
        if self.side_of != Some(roof.id) {
            let sloped = roof
                .sides
                .iter()
                .position(|side| matches!(side.kind, RoofSideKind::Slope { .. }));
            self.show_side(roof.id, sloped.unwrap_or(0));
        }
        self.side.min(roof.sides.len() - 1)
    }

    /// Whether a tap draws a corner rather than roofing what it falls in.
    fn by_corners(&self) -> bool {
        matches!(self.making, Making::Rectangle | Making::Corners)
    }
}

impl Default for Roofs {
    fn default() -> Self {
        Self {
            making: Making::OverWalls,
            shape: RoofShape::Gable,
            level_ridges: true,
            pitch: 35.0,
            overhang: 0.4,
            thickness: 0.25,
            side: 0,
            segment: 0,
            side_of: None,
            corners: Vec::new(),
            regions: Vec::new(),
            preview: None,
            corner: None,
            refused: None,
            drawn: None,
        }
    }
}

/// The steepest pitch typed or dragged, degrees: the generator's (journal/D-008, R12).
const STEEPEST: f64 = 75.0;

/// A roof side's segment's pitch (degrees, greyed unless `sloped`), the side's overhang, the segment's thickness and
/// its height (metres, greyed unless `high`: the top one rises as far as the roof does), shown as `values` are, in a
/// grid of its own for the roof, side and segment `grid` names: the one the user typed or dragged, as
/// [`super::length_fields`] tells it, so that a drag is one edit.
fn side_fields(
    ui: &mut egui::Ui,
    grid: (Id, usize, usize),
    values: [f64; 4],
    (sloped, high): (bool, bool),
) -> Option<super::Touched> {
    let mut touched = None;
    egui::Grid::new(("roof side", grid)).show(ui, |ui| {
        for (index, (name, range, speed)) in [
            (t!("roof-side-pitch"), 0.0..=STEEPEST, 0.25),
            (t!("roof-side-overhang"), 0.0..=5.0, 0.005),
            (t!("roof-side-thickness"), 0.01..=2.0, 0.005),
            (t!("roof-segment-height"), 0.01..=50.0, 0.005),
        ]
        .into_iter()
        .enumerate()
        {
            let label = ui.label(name);
            let mut value = values[index];
            let enabled = match index {
                0 => sloped,
                3 => high,
                _ => true,
            };
            let response = ui
                .add_enabled_typed(
                    enabled,
                    crate::app::typing::number(&mut value)
                        .speed(speed)
                        .range(range)
                        // Shown, a roof is never edited: only what the user types or drags.
                        .clamp_existing_to_range(false)
                        .update_while_editing(false)
                        .max_decimals(2),
                )
                .on_disabled_hover_text(if index == 0 {
                    t!("roof-no-pitch")
                } else {
                    t!("roof-top-segment-no-height")
                })
                .labelled_by(label.id);
            if (value - values[index]).abs() > 1e-9 || response.drag_stopped() {
                touched = Some(super::Touched {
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

/// `roof` made ours to build, as its first edit does (journal/D-005, R14): LH3D's faces dropped, and its sides' segments
/// of a kind the generator does not build (LH3D's other kinds) made gables, those over another vertical sides, as the
/// importer reads LH3D's gable there (R-new-segments). How many were.
pub(super) fn ours(roof: &mut Roof) -> usize {
    if roof.imported_faces.is_empty() {
        return 0;
    }
    roof.imported_faces.clear();
    let mut made = 0;
    for side in &mut roof.sides {
        if matches!(side.kind, RoofSideKind::Other { .. }) {
            side.kind = RoofSideKind::Gable;
            made += 1;
        }
        for segment in &mut side.above {
            if matches!(segment.kind, RoofSideKind::Other { .. }) {
                segment.kind = RoofSideKind::Slope {
                    pitch: RoofSideKind::UPRIGHT,
                };
                made += 1;
            }
        }
    }
    made
}

/// The segment of a side the side panel shows, among `count` from the eaves up, `segment` the one shown: the buttons
/// choosing the one under or over it, always there, greyed at either end (journal/D-010), and which it is. The one
/// chosen.
fn segment_chooser(ui: &mut egui::Ui, segment: usize, count: usize) -> usize {
    let mut chosen = segment;
    super::side::in_column(ui, |ui| {
        if ui
            .add_enabled(segment > 0, egui::Button::new(t!("roof-lower-segment")))
            .clicked()
        {
            chosen = segment - 1;
        }
        if ui
            .add_enabled(
                segment + 1 < count,
                egui::Button::new(t!("roof-higher-segment")),
            )
            .clicked()
        {
            chosen = segment + 1;
        }
    });
    ui.label(t!("roof-segment-of", segment = chosen + 1, count = count));
    chosen
}

/// The kinds a side's segment `segment` may take, `kind` the one it has: sloped (at `pitch` degrees when made so), a
/// gable (its first only: closed by walls standing on the floor), vertical (the roof's own) or open; and what an
/// imported kind shows. The kind chosen, if another.
fn segment_kind(
    ui: &mut egui::Ui,
    kind: RoofSideKind,
    segment: usize,
    pitch: f64,
) -> Option<RoofSideKind> {
    let upright = RoofSideKind::Slope {
        pitch: RoofSideKind::UPRIGHT,
    };
    let sloped = matches!(kind, RoofSideKind::Slope { .. }) && kind != upright;
    let mut chosen = None;
    super::side::in_column(ui, |ui| {
        if ui.radio(sloped, t!("roof-sloped-side")).clicked() && !sloped {
            chosen = Some(RoofSideKind::Slope {
                pitch: Angle::degrees(pitch),
            });
        }
        let gable = kind == RoofSideKind::Gable;
        if ui
            .add_enabled(
                segment == 0,
                egui::RadioButton::new(gable, t!("roof-gable-side")),
            )
            .on_disabled_hover_text(t!("roof-gable-first-only"))
            .clicked()
        {
            chosen = Some(RoofSideKind::Gable);
        }
        if ui
            .add_enabled(
                segment > 0,
                egui::RadioButton::new(kind == upright, t!("roof-upright-side")),
            )
            .on_disabled_hover_text(t!("roof-upright-over-another"))
            .clicked()
        {
            chosen = Some(upright);
        }
        if ui
            .radio(kind == RoofSideKind::Hole, t!("roof-open-side"))
            .clicked()
        {
            chosen = Some(RoofSideKind::Hole);
        }
    });
    match kind {
        RoofSideKind::Hole => {
            ui.label(t!("roof-side-hole"));
        }
        RoofSideKind::Other { code } => {
            ui.label(t!("roof-side-other", code = code.to_string()));
        }
        _ => {}
    }
    chosen.filter(|chosen| *chosen != kind)
}

/// `side`, whose segments are `list`, with the value `touched` of [`side_fields`] set: its segment `segment`'s pitch,
/// thickness or height, or the side's overhang.
fn typed(
    side: &RoofSide,
    mut list: Vec<roofing::Segment>,
    segment: usize,
    touched: &super::Touched,
) -> RoofSide {
    let value = touched.value;
    match touched.index {
        0 => {
            list[segment].kind = RoofSideKind::Slope {
                pitch: Angle::degrees(value),
            };
        }
        1 => {}
        2 => list[segment].thickness = Length::metres(value),
        _ => list[segment].height = Some(Length::metres(value)),
    }
    let mut typed = roofing::with_segments(side, &list);
    if touched.index == 1 {
        typed.overhang = Length::metres(value);
    }
    typed
}

/// The buttons adding a segment to `side` over or under its segment `segment`, sloped at `pitch` degrees, or removing
/// it (greyed for a side's only one): the side so changed, and the segment then shown, the one added or the one under
/// the one removed.
fn segment_buttons(
    ui: &mut egui::Ui,
    side: &RoofSide,
    segment: usize,
    pitch: f64,
) -> Option<(RoofSide, usize)> {
    let sloped = RoofSideKind::Slope {
        pitch: Angle::degrees(pitch),
    };
    let mut edited = None;
    super::side::in_column(ui, |ui| {
        if ui.button(t!("roof-add-segment-above")).clicked() {
            edited =
                roofing::segment_added(side, segment, true, sloped).map(|side| (side, segment + 1));
        }
        if ui.button(t!("roof-add-segment-below")).clicked() {
            edited =
                roofing::segment_added(side, segment, false, sloped).map(|side| (side, segment));
        }
        if ui
            .add_enabled(
                !side.above.is_empty(),
                egui::Button::new(t!("roof-remove-segment")),
            )
            .clicked()
        {
            edited = roofing::segment_removed(side, segment)
                .map(|side| (side, segment.saturating_sub(1)));
        }
    });
    edited
}

/// `roof`'s side `side`'s overhang and thickness given to every side, its pitch to every sloped one.
fn alike(roof: &mut Roof, side: usize) {
    let model = roof.sides[side].clone();
    for other in &mut roof.sides {
        other.overhang = model.overhang;
        other.thickness = model.thickness;
        if let (RoofSideKind::Slope { .. }, RoofSideKind::Slope { pitch }) =
            (other.kind, model.kind)
        {
            other.kind = RoofSideKind::Slope { pitch };
        }
    }
}

/// The outline in plan of `roof`'s window `id` that a drag moves (the user's check of 9t): one on a generated roof's
/// slope, or one of ours on a roof keeping LH3D's faces; `None` for LH3D's, which belong to its imported shape.
pub(super) fn roof_window_outline(roof: &Roof, id: Id) -> Option<Vec<DVec2>> {
    for (side, slope) in roof.sides.iter().enumerate() {
        if let Some(window) = slope.windows.iter().find(|window| window.id == id) {
            let corners = roofing::window_outline(roof, side, window)?;
            return Some(corners.iter().map(|p| p.truncate()).collect());
        }
    }
    let window = roof.windows.iter().find(|window| window.id == id)?;
    (roofing::is_ours(window) && window.outline.len() == 4)
        .then(|| window.outline.iter().map(|p| p.truncate()).collect())
}

/// The middle in plan of `roof`'s window `id` that a drag moves ([`roof_window_outline`]'s).
pub(super) fn roof_window_middle(roof: &Roof, id: Id) -> Option<DVec2> {
    let outline = roof_window_outline(roof, id)?;
    Some(outline.iter().sum::<DVec2>() / 4.0)
}

/// The window of one of `roofs` a drag moves whose outline in plan holds `point`, if any: over the room it lies
/// over, which would take the drag otherwise.
pub(super) fn roof_window_under<'a>(
    roofs: impl IntoIterator<Item = &'a Roof>,
    point: DVec2,
) -> Option<Id> {
    roofs.into_iter().find_map(|roof| {
        let ids = roof
            .sides
            .iter()
            .flat_map(|side| side.windows.iter().map(|window| window.id))
            .chain(roof.windows.iter().map(|window| window.id));
        ids.into_iter().find(|&id| {
            roof_window_outline(roof, id)
                .is_some_and(|outline| h3d_core::geometry::Polygon::new(outline).contains(point))
        })
    })
}

/// `roof` with its window `id` ([`roof_window_middle`]'s) moved for its middle to lie at `centre` in plan, its size,
/// name and side kept: on a generated roof's side, where `validate` refuses it off its slope; one of ours, in the
/// face's plane there, `None` off it.
pub(super) fn roof_window_moved(roof: &Roof, id: Id, centre: DVec2) -> Option<Roof> {
    let mut moved = roof.clone();
    for (side, slope) in roof.sides.iter().enumerate() {
        if let Some(index) = slope.windows.iter().position(|window| window.id == id) {
            let window = &slope.windows[index];
            let placed = roofing::window_at(roof, side, centre, window.size, id)?;
            moved.sides[side].windows[index] = h3d_core::model::SlopeWindow {
                offset: placed.offset,
                ..window.clone()
            };
            return Some(moved);
        }
    }
    let index = roof.windows.iter().position(|window| window.id == id)?;
    let window = &roof.windows[index];
    let [first, second, _, fourth] = window.outline[..] else {
        return None;
    };
    let size = DVec2::new(first.distance(second), first.distance(fourth));
    let mut without = roof.clone();
    without.windows.remove(index);
    let placed = roofing::imported_window_at(&without, centre, size, id)?;
    moved.windows[index] = h3d_core::model::RoofWindow {
        name: window.name.clone(),
        ..placed
    };
    Some(moved)
}

impl App {
    /// A tap at `point` with the Roof tool: a roof over the walls' outer faces around it (on a storey without walls,
    /// the storey below's, the roof on its floor), or over the room it is in, put on the storey shown at its height;
    /// or a corner of the outline drawn ([`App::roof_corner`]); or why not.
    pub(super) fn roof_tap(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(index) = opened.level.checked_sub(1) else {
            self.error = Some(t!("roof-on-a-storey"));
            return;
        };
        if self.editing.roofs.by_corners() {
            self.roof_corner(point, reach, ctx);
            return;
        }
        if self.editing.roofs.making == Making::OverRegions {
            self.roof_region(point);
            return;
        }
        let Some(storey) = project.storeys.get(index) else {
            return;
        };
        let below = index
            .checked_sub(1)
            .and_then(|below| project.storeys.get(below));
        let made = if self.editing.roofs.making == Making::OverRoom {
            roofing::over_room(&storey.level, point)
                .map(|outline| {
                    let base = roofing::base_over(storey, &outline);
                    (outline, base)
                })
                .ok_or_else(|| t!("roof-tap-inside-room"))
        } else {
            roofing::over_walls_of(storey, below, point).map_err(
                |roofing::NotRoofed::Leaks(gaps)| {
                    gaps.first().map_or_else(
                        || t!("roof-tap-inside-walls"),
                        |gap| {
                            let middle = (gap.from + gap.to) / 2.0;
                            t!(
                                "roof-walls-leak",
                                width = h3d_l10n::number(gap.width().in_metres(), 2),
                                x = h3d_l10n::number(middle.x, 2),
                                y = h3d_l10n::number(middle.y, 2)
                            )
                        },
                    )
                },
            )
        };
        match made {
            Ok((outline, base)) => {
                self.roof_over(index, &outline, base, ctx);
            }
            Err(why) => self.error = Some(why),
        }
    }

    /// A tap at `point` drawing a roof's outline (lot 10a): a rectangle's first corner, then its opposite one, which
    /// makes the roof; or a polygon's next corner, a tap on its first closing it from three corners on, on its last
    /// ending it, keeping nothing. Each corner snapped as the Wall tool's points; a rectangle's second on what is there
    /// only, not by steps from the first, which would turn its diagonal.
    fn roof_corner(&mut self, point: DVec2, reach: f64, ctx: &egui::Context) {
        let roofs = &self.editing.roofs;
        let rectangle = roofs.making == Making::Rectangle;
        let from = if rectangle {
            None
        } else {
            roofs.corners.last().copied()
        };
        let snapped = self.snap_from(point, reach, from).point;
        let roofs = &mut self.editing.roofs;
        let corners = roofs.corners.clone();
        // No corner yet falls through to the last arm: the first is pushed.
        match corners[..] {
            // A tap on the first corner drops it, as one on a polygon's last ends it.
            [first] if rectangle && first.distance(snapped) <= reach => roofs.end(),
            [first] if rectangle => {
                let (low, high) = (first.min(snapped), first.max(snapped));
                if (high - low).min_element() <= reach {
                    // In line with the first, along an axis: no rectangle, the first corner kept.
                    self.error = Some(t!("roof-rectangle-flat"));
                    return;
                }
                roofs.end();
                self.roof_drawn(&Polygon::rectangle(low, high - low), ctx);
            }
            [.., last] if last.distance(snapped) <= reach => roofs.end(),
            [first, ..] if first.distance(snapped) <= reach => {
                if corners.len() < 3 {
                    roofs.end();
                    return;
                }
                self.close_roof_outline(ctx);
            }
            _ => roofs.corners.push(snapped),
        }
    }

    /// The polygon being drawn closed into a roof, from three corners on; refused (its sides cross, the generator
    /// refuses it), it stays to be corrected: Backspace takes back a corner.
    fn close_roof_outline(&mut self, ctx: &egui::Context) {
        let corners = self.editing.roofs.corners.clone();
        if corners.len() < 3 {
            return;
        }
        let outline = Polygon::new(corners);
        if !outline.is_simple() {
            self.error = Some(t!("roof-outline-crosses"));
            return;
        }
        if self.roof_drawn(&outline, ctx) {
            self.editing.roofs.end();
        }
    }

    /// A roof over `outline` drawn on the storey shown, standing on its top where one of its walls stands under the
    /// outline, else on its floor (lot 10a). Whether it was put.
    fn roof_drawn(&mut self, outline: &Polygon, ctx: &egui::Context) -> bool {
        let Some(opened) = &self.opened else {
            return false;
        };
        let Some(index) = opened.level.checked_sub(1) else {
            return false;
        };
        let Some(storey) = opened.bundle.project.storeys.get(index) else {
            return false;
        };
        let base = roofing::base_over(storey, outline);
        self.roof_over(index, outline, base, ctx)
    }

    /// A roof over `outline`, its base `base` above the floor of the storey `index`, from the tool's settings, put on
    /// that storey and selected, over the outline as drawn (the generator takes any, lot 11a); the generator's refusal
    /// said. Whether it was put.
    fn roof_over(
        &mut self,
        index: usize,
        outline: &Polygon,
        base: Length,
        ctx: &egui::Context,
    ) -> bool {
        let Some(opened) = &self.opened else {
            return false;
        };
        let project = &opened.bundle.project;
        let Some(storey) = project.storeys.get(index) else {
            return false;
        };
        let roofs = &self.editing.roofs;
        let settings = RoofSettings {
            shape: roofs.shape,
            pitch: Angle::degrees(roofs.pitch.min(STEEPEST)),
            overhang: Length::metres(roofs.overhang),
            thickness: Length::metres(roofs.thickness),
            // Along the longest side; turned afterwards on the roof selected (lot 10d).
            turned: false,
            level_ridges: roofs.level_ridges,
        };
        let (id, level) = (project.fresh_id(), LevelRef::Storey(storey.id));
        let roof = roofing::over(id, outline.clone(), base, &settings);
        if let (Err(refused), RoofShape::Gable) = (generates(&roof), settings.shape) {
            self.error = Some(t!("roof-no-gable", refused = crate::said::refused(refused)));
            return false;
        }
        let unlevelled = roofing::levelling_refused(outline, base, &settings);
        // The edit's own news alone.
        let earlier = self.saving.notice.take();
        let put = self.put_roof(level, roof, Some(id), ctx);
        if !put {
            self.saving.notice = earlier;
        } else if unlevelled {
            self.add_notice(t!("roof-ridges-not-levelled"));
        }
        put
    }

    /// Adds `news` to the notice the edit already gave (the openings a gable's walls gave back).
    fn add_notice(&mut self, news: String) {
        self.saving.notice = Some(match self.saving.notice.take() {
            Some(earlier) => [earlier, news].join(&t!("list-separator")),
            None => news,
        });
    }

    /// The level whose walls enclose the regions a roof goes over, on the storey shown `index`: its own, or on a storey
    /// without walls the storey below's; and whether they are the storey below's.
    fn regions_level(&self, index: usize) -> Option<(&h3d_core::model::Level, bool)> {
        let storeys = &self.opened.as_ref()?.bundle.project.storeys;
        let storey = storeys.get(index)?;
        if storey.level.walls.is_empty() {
            let below = storeys.get(index.checked_sub(1)?)?;
            Some((&below.level, true))
        } else {
            Some((&storey.level, false))
        }
    }

    /// A tap at `point` with Over regions (lot 10e): the region the walls enclose there chosen, or let go when chosen
    /// already; why not where it is in no closed region.
    fn roof_region(&mut self, point: DVec2) {
        let Some(index) = self
            .opened
            .as_ref()
            .and_then(|opened| opened.level.checked_sub(1))
        else {
            return;
        };
        let Some((level, _)) = self.regions_level(index) else {
            self.error = Some(t!("roof-no-walls"));
            return;
        };
        let Some(region) = h3d_core::plan::regions::enclosed(level, point) else {
            self.error = Some(t!("region-tap-inside-closed"));
            return;
        };
        let roofs = &mut self.editing.roofs;
        if let Some(at) = roofs
            .corners
            .iter()
            .position(|chosen| region.contains(*chosen))
        {
            roofs.corners.remove(at);
            roofs.regions.remove(at);
        } else {
            roofs.corners.push(point);
            roofs.regions.push(region);
        }
    }

    /// The regions chosen with Over regions roofed: their union out to the walls' faces
    /// ([`h3d_core::plan::regions::over_regions`]), on the storey's top where its walls stand under it, on its floor
    /// over the walls of the storey below.
    fn roof_over_regions(&mut self, ctx: &egui::Context) {
        let Some(index) = self
            .opened
            .as_ref()
            .and_then(|opened| opened.level.checked_sub(1))
        else {
            return;
        };
        let Some((level, below)) = self.regions_level(index) else {
            return;
        };
        let taps = self.editing.roofs.corners.clone();
        let Some(outline) = h3d_core::plan::regions::over_regions(level, &taps) else {
            self.error = Some(t!("roof-regions-apart"));
            return;
        };
        let Some(storey) = self
            .opened
            .as_ref()
            .and_then(|opened| opened.bundle.project.storeys.get(index))
        else {
            return;
        };
        let base = if below {
            Length::ZERO
        } else {
            roofing::base_over(storey, &outline)
        };
        if self.roof_over(index, &outline, base, ctx) {
            self.editing.roofs.end();
        }
    }

    /// With an outline being drawn, where its next corner would go as the pointer hovers or a finger aims at `point`;
    /// Backspace takes back the last corner, Escape ends it, keeping nothing. The keys a text field has are its own.
    pub(super) fn roof_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        let roofs = &self.editing.roofs;
        if !roofs.drawing() {
            return;
        }
        // A rectangle's second corner snaps on what is there only; regions are chosen, not drawn.
        let from = if matches!(roofs.making, Making::OverRegions | Making::Rectangle) {
            None
        } else {
            roofs.corners.last().copied()
        };
        if let Some(point) = point
            && self.editing.roofs.making != Making::OverRegions
        {
            self.editing.roofs.preview = Some(self.snap_from(point, reach, from));
        }
        if ui.ctx().text_edit_focused() || self.taken.keys {
            return;
        }
        let (escape, backspace) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::Escape),
                input.key_pressed(egui::Key::Backspace),
            )
        });
        let roofs = &mut self.editing.roofs;
        if escape {
            roofs.end();
        } else if backspace {
            roofs.corners.pop();
            if roofs.making == Making::OverRegions {
                roofs.regions.pop();
            }
            if roofs.corners.is_empty() {
                roofs.end();
            }
        }
    }

    /// The outline being drawn: its corners joined and the next one shown; a rectangle from its first corner to where
    /// the next would go.
    pub(super) fn paint_roof_outline(
        &self,
        painter: &egui::Painter,
        to_pos: &dyn Fn(DVec2) -> Pos2,
    ) {
        let roofs = &self.editing.roofs;
        if !roofs.drawing() {
            return;
        }
        let orange = Color32::from_rgb(230, 120, 20);
        if roofs.making == Making::OverRegions {
            for region in &roofs.regions {
                let points: Vec<Pos2> = region.points().iter().map(|p| to_pos(*p)).collect();
                painter.add(egui::Shape::closed_line(points, Stroke::new(3.0, orange)));
            }
            return;
        }
        let next = roofs.preview.map(|preview| preview.point);
        let points: Vec<DVec2> = match (roofs.making, &roofs.corners[..], next) {
            (Making::Rectangle, [first], Some(next)) => vec![
                *first,
                DVec2::new(next.x, first.y),
                next,
                DVec2::new(first.x, next.y),
                *first,
            ],
            (_, corners, next) => corners.iter().copied().chain(next).collect(),
        };
        let points: Vec<Pos2> = points.into_iter().map(to_pos).collect();
        painter.add(egui::Shape::line(points.clone(), Stroke::new(2.0, orange)));
        for point in points {
            painter.circle_filled(point, 3.0, orange);
        }
    }

    /// A tap at `point` with the Window tool off any wall: a window of the tool's roof size centred there, on the roof
    /// of the level shown or of a level above, the highest over the point (or, `met`, the one of any level nearest
    /// that height from the site's ground, where a tap in the 3D view met it): on a generated roof's side, or, on a
    /// roof keeping LH3D's faces, in space in the face's plane, as LH3D's own (`roofing::imported_window_at`); put
    /// with its roof on that roof's level and selected. Whether a roof lay under the point; `false` leaves the tap to
    /// say there was neither wall nor roof.
    pub(super) fn place_roof_window(
        &mut self,
        point: DVec2,
        met: Option<f64>,
        ctx: &egui::Context,
    ) -> bool {
        let Some(opened) = &self.opened else {
            return false;
        };
        let project = &opened.bundle.project;
        // A level's floor above the site: the site's at zero, a storey's its elevation.
        let floor = |index: usize| {
            index
                .checked_sub(1)
                .and_then(|storey| project.storeys.get(storey))
                .map_or(0.0, |storey| storey.elevation.in_metres())
        };
        let roofed: Vec<(usize, &Roof)> = project
            .levels()
            .enumerate()
            // From the plan, the storey shown's roofs and those above; from the 3D view, any the tap met.
            .skip(if met.is_some() { 0 } else { opened.level })
            .flat_map(|(index, level)| {
                let hidden = level.hidden_ids();
                level
                    .roofs
                    .iter()
                    .filter(move |roof| !hidden.contains(&roof.id))
                    .map(move |roof| (index, roof))
            })
            .collect();
        // A generated roof's top a window of ours cuts by its side; one keeping LH3D's faces, by its place in space,
        // as LH3D's own roof windows (the user's check of 9t).
        let tops = roofed.iter().filter_map(|&(index, roof)| {
            let side = if roof.imported_faces.is_empty() {
                Some(h3d_core::solid::roof_side_at(roof, point)?)
            } else {
                None
            };
            let top = h3d_core::solid::slope_at(roof, point)?.height.in_metres() + floor(index);
            Some((index, roof, side, top))
        });
        let found = match met {
            // The roof the tap met, not one far above a wall it met.
            Some(height) => tops
                .filter(|top| (top.3 - height).abs() < super::ON_THE_ROOF)
                .min_by(|a, b| (a.3 - height).abs().total_cmp(&(b.3 - height).abs())),
            None => tops.max_by(|a, b| a.3.total_cmp(&b.3)),
        };
        let Some((index, roof, side, _)) = found else {
            return false;
        };
        let Some(level) = LevelRef::at(project, index) else {
            return false;
        };
        let id = project.fresh_id();
        let window_size = self.editing.openings.roof_window();
        let mut roof = roof.clone();
        if let Some(side) = side {
            let Some(window) = roofing::window_at(&roof, side, point, window_size, id) else {
                // Off its slope: past a ridge, a hip or an eave, over a window, whatever the roof.
                self.error = Some(t!("roof-window-off-slope"));
                return true;
            };
            roof.sides[side].windows.push(window);
        } else {
            let Some(window) = roofing::imported_window_at(&roof, point, window_size, id) else {
                // Off its slope: past a ridge, a hip or an eave, over a window, whatever the roof.
                self.error = Some(t!("roof-window-off-slope"));
                return true;
            };
            roof.windows.push(window);
        }
        let elsewhere = self.laid_elsewhere(level, &t!("roof-window"));
        if self.put_roof(level, roof, Some(id), ctx) && elsewhere.is_some() {
            self.saving.notice = elsewhere;
        }
        true
    }

    /// The roof selected alone, and its level's reference: of any level, as its side panel edits it (a roof of the
    /// storey below drawn with the one shown).
    fn selected_roof(&self) -> Option<(Roof, LevelRef)> {
        if self.several_selected() {
            return None;
        }
        let id = self.selected?;
        let project = &self.opened.as_ref()?.bundle.project;
        let level = LevelRef::holding(project, id)?;
        let roof = project
            .levels()
            .find_map(|level| level.roofs.iter().find(|roof| roof.id == id))?;
        Some((roof.clone(), level))
    }

    /// The roof selected made again from the tool's template at its pitch (lot 11h, [`roofing::templated`]), one edit;
    /// the windows and panels it could not keep said.
    fn apply_template(&mut self, ctx: &egui::Context) {
        let Some((roof, level)) = self.selected_roof() else {
            return;
        };
        let roofs = &self.editing.roofs;
        let settings = RoofSettings {
            shape: roofs.shape,
            pitch: Angle::degrees(roofs.pitch.min(STEEPEST)),
            overhang: Length::metres(roofs.overhang),
            thickness: Length::metres(roofs.thickness),
            turned: false,
            level_ridges: roofs.level_ridges,
        };
        let made = roofing::templated(&roof, &settings);
        let unlevelled = roofing::levelling_refused(&roof.outline, roof.base, &settings);
        let (windows, panels) = (made.windows_removed, made.panels_removed);
        // The edit's own news alone: the openings a gable's walls gave back, then the windows and panels removed.
        let earlier = self.saving.notice.take();
        if self.put_roof(level, made.roof, None, ctx) {
            // The side shown keeps its place; its segments are the template's, the first shown.
            self.editing.roofs.segment = 0;
            if windows + panels > 0 {
                self.add_notice(t!(
                    "roof-template-removed",
                    windows = windows,
                    panels = panels
                ));
            }
            if unlevelled {
                self.add_notice(t!("roof-ridges-not-levelled"));
            }
        } else {
            self.saving.notice = earlier;
        }
    }

    /// Puts `roof` in `level`, then selects `selected` if any; or says why the edit was refused. Whether it was put.
    fn put_roof(
        &mut self,
        level: LevelRef,
        roof: Roof,
        selected: Option<Id>,
        ctx: &egui::Context,
    ) -> bool {
        let openings = self.openings_in(level);
        let Some(opened) = &mut self.opened else {
            return false;
        };
        match opened.apply(&Edit::Put {
            level,
            element: Element::Roof(roof),
        }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.say_openings_gone(level, openings);
                if selected.is_some() {
                    self.select(selected);
                }
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }

    /// The Roof tool's settings in the side panel, in their places whatever is chosen (journal/D-010, R6):
    /// a roof over the walls or a room; the shape, the pitch, overhang and thickness of the roofs it makes. Windows
    /// on a slope are the Window tool's.
    pub(super) fn roof_panel(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading(t!("roof-tool"));
        let roofs = &mut self.editing.roofs;
        let before = roofs.making;
        ui.radio_value(&mut roofs.making, Making::OverWalls, t!("roof-over-walls"));
        ui.radio_value(&mut roofs.making, Making::OverRoom, t!("roof-over-room"));
        ui.radio_value(
            &mut roofs.making,
            Making::OverRegions,
            t!("roof-over-regions"),
        );
        ui.radio_value(&mut roofs.making, Making::Rectangle, t!("roof-rectangle"));
        ui.radio_value(&mut roofs.making, Making::Corners, t!("roof-by-corners"));
        if roofs.making != before {
            roofs.end();
        }
        // Always there, greyed but while a polygon of three corners or more is drawn, so that the rows under it stay
        // put (journal/D-010): a finger's way to close it.
        let closable = roofs.making == Making::Corners && roofs.corners.len() >= 3
            || roofs.making == Making::OverRegions && !roofs.corners.is_empty();
        let regions = roofs.making == Making::OverRegions;
        if ui
            .add_enabled(closable, egui::Button::new(t!("roof-done")))
            .on_hover_text(t!("roof-done-hint"))
            .on_disabled_hover_text(t!("roof-done-disabled"))
            .clicked()
        {
            if regions {
                self.roof_over_regions(ui.ctx());
            } else {
                self.close_roof_outline(ui.ctx());
            }
        }
        // The templates (lot 11h): the roofs the tool makes, and the roof selected made again from one.
        let roofs = &mut self.editing.roofs;
        egui::Grid::new("roof template").show(ui, |ui| {
            let label = ui.label(t!("roof-template"));
            egui::ComboBox::from_id_salt("roof template list")
                .selected_text(template_name(roofs.shape))
                .show_ui(ui, |ui| {
                    for shape in RoofShape::ALL {
                        ui.selectable_value(&mut roofs.shape, shape, template_name(shape));
                    }
                })
                .response
                .labelled_by(label.id);
            ui.end_row();
        });
        ui.checkbox(&mut roofs.level_ridges, t!("roof-level-ridges"))
            .on_hover_text(t!("roof-level-ridges-hint"));
        let selected = self.selected_roof().is_some();
        if ui
            .add_enabled(selected, egui::Button::new(t!("roof-apply-template")))
            .on_hover_text(t!("roof-apply-template-hint"))
            .on_disabled_hover_text(t!("roof-apply-template-disabled"))
            .clicked()
        {
            self.apply_template(ui.ctx());
        }
        let roofs = &mut self.editing.roofs;
        egui::Grid::new("roof tool").show(ui, |ui| {
            for (name, value, range, speed) in [
                (t!("roof-pitch"), &mut roofs.pitch, 0.0..=STEEPEST, 0.25),
                (t!("roof-overhang"), &mut roofs.overhang, 0.0..=5.0, 0.005),
                (
                    t!("roof-thickness"),
                    &mut roofs.thickness,
                    0.01..=2.0,
                    0.005,
                ),
            ] {
                let label = ui.label(name);
                ui.add_typed(
                    crate::app::typing::number(value)
                        .speed(speed)
                        .range(range)
                        .max_decimals(2),
                )
                .labelled_by(label.id);
                ui.end_row();
            }
        });
    }

    /// The roof `id` selected: one of its sides at a time, chosen by Previous side and Next side, sloped or a gable,
    /// its pitch, overhang and thickness; Same for every side copying them to the others. A window on a slope: its
    /// size. Each change an edit, refused with the generator's reason where it would build no roof; an imported
    /// roof's faces are dropped by the first (journal/D-005, R14).
    pub(super) fn roof_values(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(level) = LevelRef::holding(project, id) else {
            return;
        };
        let roof = project
            .levels()
            .flat_map(|level| &level.roofs)
            .find(|roof| roof.id == id)
            .cloned();
        let found = project
            .levels()
            .flat_map(|level| &level.roofs)
            .find_map(|roof| {
                roof.sides.iter().enumerate().find_map(|(side, s)| {
                    let index = s.windows.iter().position(|window| window.id == id)?;
                    Some((roof.clone(), side, index))
                })
            });
        // One of ours on a roof keeping LH3D's faces (the user's check of 9t).
        let ours = project
            .levels()
            .flat_map(|level| &level.roofs)
            .find_map(|roof| {
                let index = roof
                    .windows
                    .iter()
                    .position(|window| window.id == id && roofing::is_ours(window))?;
                Some((roof.clone(), index))
            });
        if let Some(roof) = roof {
            self.roof_sides(ui, level, &roof);
        } else if let Some((roof, side, index)) = found {
            self.slope_window_values(ui, level, &roof, (side, index));
        } else if let Some((roof, index)) = ours {
            self.spatial_window_values(ui, level, &roof, index);
        }
    }

    /// The size of our window `index` among `roof`'s in space, in `level` (a roof keeping LH3D's faces, the user's
    /// check of 9t): the same fields as a window on a generated roof's slope; the window put again at its middle in
    /// plan, in its face's plane, refused, said, when it would leave its slope.
    fn spatial_window_values(
        &mut self,
        ui: &mut egui::Ui,
        level: LevelRef,
        roof: &Roof,
        index: usize,
    ) {
        let window = &roof.windows[index];
        let [first, second, _, fourth] = window.outline[..] else {
            return;
        };
        let size = DVec2::new(first.distance(second), first.distance(fourth));
        let Some(touched) = super::length_fields(
            ui,
            ("slope window", window.id),
            &[t!("roof-window-width"), t!("roof-window-length")],
            &[size.x, size.y],
            0.05,
        ) else {
            return;
        };
        let mut extent = size;
        if touched.index == 0 {
            extent.x = touched.value;
        } else {
            extent.y = touched.value;
        }
        let middle = window.outline.iter().map(|p| p.truncate()).sum::<DVec2>() / 4.0;
        // Put again where it is, its own hole left out of the faces it would otherwise lie over.
        let mut without = roof.clone();
        without.windows.remove(index);
        let Some(resized) = roofing::imported_window_at(&without, middle, extent, window.id) else {
            // Off its slope: past a ridge, a hip or an eave, over a window, whatever the roof.
            self.error = Some(t!("roof-window-off-slope"));
            // A drag released on a refused step ends all the same, the last step that held recorded, as
            // `field_edit` ends one the core refuses.
            if touched.stopped
                && let Some(opened) = &mut self.opened
                && let Some(levels) = opened.history.end_drag(&opened.bundle.project)
            {
                self.changed(ui.ctx(), &levels);
            }
            return;
        };
        let mut changed = roof.clone();
        changed.windows[index] = h3d_core::model::RoofWindow {
            name: window.name.clone(),
            ..resized
        };
        let edit = Edit::Put {
            level,
            element: Element::Roof(changed),
        };
        self.field_edit(ui.ctx(), &edit, touched);
    }

    /// The corner of `roof`'s outline chosen, in `level`, and **Remove the corner** (lot 11d), greyed with no corner
    /// chosen or three left (journal/D-010): the two sides meeting there joined, the first's settings kept
    /// ([`roofing::corner_removed`]), the generator's refusal said. Not while `elevated` changes the roof this frame.
    fn outline_corner(&mut self, ui: &mut egui::Ui, level: LevelRef, roof: &Roof, elevated: bool) {
        let count = roof.outline.points().len();
        let chosen = self
            .editing
            .roofs
            .corner
            .filter(|&(id, corner)| id == roof.id && corner < count)
            .map(|(_, corner)| corner);
        match chosen {
            Some(corner) => ui.label(t!("roof-corner-of", corner = corner + 1, count = count)),
            None => ui.label(t!("roof-no-corner")),
        };
        let removable = chosen.is_some() && count > 3;
        let clicked = ui
            .add_enabled(removable, egui::Button::new(t!("roof-remove-corner")))
            .on_hover_text(t!("roof-remove-corner-hint"))
            .clicked();
        if clicked
            && !elevated
            && let Some(mut joined) =
                chosen.and_then(|corner| roofing::corner_removed(roof, corner))
        {
            let made = ours(&mut joined);
            if self.put_roof(level, joined, None, ui.ctx()) {
                self.editing.roofs.corner = None;
                self.say_made_gables(roof.id, made);
            }
        }
    }

    /// **Pitch of every slope** (lot 11e, 10c's request): `roof`'s first sloped side's pitch shown, one typed or dragged
    /// given to every sloped side, as one edit; greyed on a roof without a slope. Not while `elevated` changes the roof
    /// this frame.
    fn every_slope(&mut self, ui: &mut egui::Ui, level: LevelRef, roof: &Roof, elevated: bool) {
        let first = roof.sides.iter().find_map(|side| match side.kind {
            RoofSideKind::Slope { pitch } => Some(pitch.in_degrees()),
            _ => None,
        });
        let shown = first.unwrap_or(self.editing.roofs.pitch.min(STEEPEST));
        let mut touched = None;
        egui::Grid::new(("roof every slope", roof.id)).show(ui, |ui| {
            let label = ui.label(t!("roof-every-slope-pitch"));
            let mut value = shown;
            let response = ui
                .add_enabled_typed(
                    first.is_some(),
                    crate::app::typing::number(&mut value)
                        .speed(0.25)
                        .range(0.0..=STEEPEST)
                        // Shown, a roof is never edited: only what the user types or drags.
                        .clamp_existing_to_range(false)
                        .update_while_editing(false)
                        .max_decimals(2),
                )
                .labelled_by(label.id);
            if (value - shown).abs() > 1e-9 || response.drag_stopped() {
                touched = Some(super::Touched {
                    index: 0,
                    value,
                    dragging: response.dragged(),
                    stopped: response.drag_stopped(),
                });
            }
            ui.end_row();
        });
        let Some(touched) = touched.filter(|_| !elevated) else {
            return;
        };
        let mut changed = roof.clone();
        for side in &mut changed.sides {
            if matches!(side.kind, RoofSideKind::Slope { .. }) {
                side.kind = RoofSideKind::Slope {
                    pitch: Angle::degrees(touched.value),
                };
            }
        }
        let made = ours(&mut changed);
        let edit = Edit::Put {
            level,
            element: Element::Roof(changed),
        };
        self.field_edit(ui.ctx(), &edit, touched);
        self.say_made_gables(roof.id, made);
    }

    /// On the roof selected, a tap within `reach` of a side's edge at `point` shows that side in the side panel, the
    /// roof staying selected (lot 11e), before what else lies there (a wall along the edge), unless Select is narrowed
    /// to another kind; whether it did.
    pub(super) fn roof_side_tap(&mut self, point: DVec2, reach: f64) -> bool {
        let Some(id) = self.shown_selection() else {
            return false;
        };
        // Select narrowed to another kind takes the tap for it: a wall along the roof's edge.
        if self.narrowed_to().is_some_and(|ids| !ids.contains(&id)) {
            return false;
        }
        let Some((level, _)) = self.holding_level(id) else {
            return false;
        };
        let Some(roof) = level.roofs.iter().find(|roof| roof.id == id) else {
            return false;
        };
        let points = roof.outline.points();
        let n = points.len();
        let nearest = (0..n)
            .map(|k| {
                let (a, b) = (points[k], points[(k + 1) % n]);
                let t = ((point - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (point.distance(a + (b - a) * t), k)
            })
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, side)) = nearest else {
            return false;
        };
        self.editing.roofs.show_side(id, side);
        true
    }

    /// The roof of the level shown whose outline holds `point`, the last drawn first, on the plan's roofs shown and not
    /// hidden, as Select narrowed to a kind takes them: a tap there where nothing else is selects it (lot 11e).
    pub(super) fn roof_inside(&self, point: DVec2) -> Option<Id> {
        if !self.families.contains(&h3d_core::plan::Family::Roofs) {
            return None;
        }
        let opened = self.opened.as_ref()?;
        let hidden = self.hidden_out();
        let narrowed = self.narrowed_to();
        opened
            .shown()
            .roofs
            .iter()
            .rev()
            .filter(|roof| !hidden.contains(&roof.id))
            .filter(|roof| narrowed.as_ref().is_none_or(|ids| ids.contains(&roof.id)))
            .find(|roof| roof.outline.contains(point))
            .map(|roof| roof.id)
    }

    /// With Select, a tap within reach of a corner of the roof selected, at `point`, chooses that corner (lot 11d), the
    /// roof staying selected; whether it did.
    pub(super) fn roof_corner_tap(&mut self, point: DVec2, reach: f64) -> bool {
        if self.editing.several() {
            return false;
        }
        let Some(id) = self.shown_selection() else {
            return false;
        };
        let Some((level, _)) = self.holding_level(id) else {
            return false;
        };
        let Some(roof) = level.roofs.iter().find(|roof| roof.id == id) else {
            return false;
        };
        let nearest = roof
            .outline
            .points()
            .iter()
            .enumerate()
            .map(|(corner, at)| (at.distance(point), corner))
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, corner)) = nearest else {
            return false;
        };
        self.editing.roofs.corner = Some((id, corner));
        true
    }

    /// The fields of the side chosen of `roof`, in `level`: its first side when the roof was not the one shown. An
    /// imported side of a kind not built here is shown as neither sloped nor a gable.
    fn roof_sides(&mut self, ui: &mut egui::Ui, level: LevelRef, roof: &Roof) {
        let count = roof.sides.len();
        if count == 0 {
            return;
        }
        let side = self.editing.roofs.side_shown(roof);
        // Its rows drawn all the same while the elevation changes, in their places (journal/D-010); their own edits
        // wait for the next frame, which shows the roof the elevation made.
        let elevated = self.roof_elevation(ui, level, roof);
        self.outline_corner(ui, level, roof, elevated);
        self.every_slope(ui, level, roof, elevated);
        let roofs = &mut self.editing.roofs;
        let mut chosen = side;
        super::side::in_column(ui, |ui| {
            if ui.button(t!("roof-previous-side")).clicked() {
                chosen = (side + count - 1) % count;
            }
            if ui.button(t!("roof-next-side")).clicked() {
                chosen = (side + 1) % count;
            }
        });
        if chosen != side {
            roofs.segment = 0;
        }
        roofs.side = chosen;
        let side = chosen;
        ui.label(t!("roof-side-of", side = side + 1, count = count));
        let current = &roof.sides[side];
        // Its segments from the eaves up, the one shown chosen (lot 11g); the fields below are its.
        let mut list = roofing::segments(current);
        let segment = segment_chooser(ui, roofs.segment.min(list.len() - 1), list.len());
        roofs.segment = segment;
        let tool_pitch = roofs.pitch.min(STEEPEST);
        let mut changed = roof.clone();
        let shown = list[segment];
        let sloped =
            matches!(shown.kind, RoofSideKind::Slope { pitch } if pitch != RoofSideKind::UPRIGHT);
        let pitch = match shown.kind {
            RoofSideKind::Slope { pitch } if sloped => pitch.in_degrees(),
            _ => tool_pitch,
        };
        let kind = segment_kind(ui, shown.kind, segment, pitch);
        if let Some(kind) = kind {
            list[segment].kind = kind;
            changed.sides[side] = roofing::with_segments(current, &list);
        }
        if ui
            .button(t!("roof-same-for-every-side"))
            .on_hover_text(t!("roof-same-for-every-side-hint"))
            .clicked()
        {
            alike(&mut changed, side);
        }
        self.turn_quarter_button(ui, level, roof);
        self.close_gables_button(ui, level, roof);
        if let Some((edited, chosen)) = segment_buttons(ui, current, segment, tool_pitch) {
            changed.sides[side] = edited;
            self.editing.roofs.segment = chosen;
        }
        let values = [
            pitch,
            current.overhang.in_metres(),
            shown.thickness.in_metres(),
            shown.height.map_or(0.0, Length::in_metres),
        ];
        let touched = side_fields(
            ui,
            (roof.id, side, segment),
            values,
            (sloped, shown.height.is_some()),
        );
        if elevated {
            return;
        }
        if let Some(touched) = touched {
            changed.sides[side] = typed(current, list, segment, &touched);
            let made = ours(&mut changed);
            let edit = Edit::Put {
                level,
                element: Element::Roof(changed),
            };
            self.field_edit(ui.ctx(), &edit, touched);
            self.say_made_gables(roof.id, made);
            return;
        }
        if changed != *roof {
            let made = ours(&mut changed);
            if self.put_roof(level, changed, None, ui.ctx()) {
                self.say_made_gables(roof.id, made);
            }
        }
    }

    /// `roof`'s elevation, in `level`: its base above its level's floor (LH3D's Elevation, lot 10a), typed or dragged
    /// as an edit; an imported roof's faces dropped by it, as by any edit of its sides. Whether it was changed.
    fn roof_elevation(&mut self, ui: &mut egui::Ui, level: LevelRef, roof: &Roof) -> bool {
        let Some(touched) = super::length_fields(
            ui,
            ("roof elevation", roof.id),
            &[t!("roof-elevation")],
            &[roof.base.in_metres()],
            -20.0,
        ) else {
            return false;
        };
        let mut changed = roof.clone();
        changed.base = Length::metres(touched.value);
        let made = ours(&mut changed);
        let edit = Edit::Put {
            level,
            element: Element::Roof(changed),
        };
        self.field_edit(ui.ctx(), &edit, touched);
        self.say_made_gables(roof.id, made);
        true
    }

    /// The button turning `roof` a quarter (lot 10d, any template's since 11h), always there, greyed but on a roof of
    /// four sides built here (journal/D-010): its windows turned with it ([`roofing::quarter_turned`]), the generator's
    /// refusal said where one no longer fits its slope, the walls closing its gables following (`Edit::TurnQuarter`).
    fn turn_quarter_button(&mut self, ui: &mut egui::Ui, level: LevelRef, roof: &Roof) {
        // An imported roof's windows stay in space when it is edited: turned, they would hang over a gable.
        // A roof whose sides are alike (a hip, a flat roof) turns into itself: nothing to turn.
        let turned = roofing::quarter_turned(roof)
            .filter(|turned| roof.imported_faces.is_empty() && turned != roof);
        if !ui
            .add_enabled(turned.is_some(), egui::Button::new(t!("roof-turn-quarter")))
            .on_hover_text(t!("roof-turn-quarter-hint"))
            .on_disabled_hover_text(t!("roof-turn-quarter-disabled"))
            .clicked()
        {
            return;
        }
        if turned.is_none() {
            return;
        }
        let Some(opened) = &mut self.opened else {
            return;
        };
        // The walls closing its gables follow, in the same edit (the user's check of 10d).
        let edit = Edit::TurnQuarter {
            level,
            roof: roof.id,
            fresh: opened.bundle.project.fresh_id(),
        };
        match opened.apply(&edit) {
            Ok(levels) => {
                let name = opened.history.undo_name().map(str::to_owned);
                self.changed(ui.ctx(), &levels);
                if let Some(name) = name.filter(|name| name.contains("following")) {
                    self.saving.notice = Some(name.replacen("turn", "Turned", 1));
                }
            }
            Err(error) => {
                let why = error.to_string();
                self.error = Some(why);
            }
        }
    }

    /// The button closing `roof`'s gables with walls, in `level` ([`App::close_gables`]).
    fn close_gables_button(&mut self, ui: &mut egui::Ui, level: LevelRef, roof: &Roof) {
        // Always there, greyed but on a generated roof with a gable, so that the rows under it stay put
        // (journal/D-010): its gables closed by walls that take doors and windows (lot 10b).
        let closable = roof.imported_faces.is_empty()
            && roof.sides.iter().any(|s| s.kind == RoofSideKind::Gable)
            && generates(roof).is_ok();
        if ui
            .add_enabled(closable, egui::Button::new(t!("roof-close-gables")))
            .on_hover_text(t!("roof-close-gables-hint"))
            .on_disabled_hover_text(t!("roof-close-gables-disabled"))
            .clicked()
        {
            self.close_gables(level, roof.id, ui.ctx());
        }
    }

    /// The gables of the roof `roof` of `level` closed by walls (lot 10b), said in the status bar, with what the walls
    /// will not do: follow the roof when it changes.
    fn close_gables(&mut self, level: LevelRef, roof: Id, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let edit = Edit::CloseGables {
            level,
            roof,
            fresh: opened.bundle.project.fresh_id(),
        };
        match opened.apply(&edit) {
            Ok(levels) => {
                let name = opened.history.undo_name().map(str::to_owned);
                self.changed(ctx, &levels);
                // The edit's name, the core's, said as done: left in English (docs/plan/roadmap.md).
                self.saving.notice = name.map(|name| {
                    t!(
                        "roof-gables-closed",
                        edit = name.replacen("close", "Closed", 1)
                    )
                });
            }
            Err(error) => {
                let why = error.to_string();
                self.error = Some(why);
            }
        }
    }

    /// How many openings `level` holds.
    fn openings_in(&self, level: LevelRef) -> usize {
        self.opened.as_ref().map_or(0, |opened| {
            opened
                .index_of(level)
                .and_then(|index| opened.bundle.project.levels().nth(index))
                .map_or(0, |level| level.openings.len())
        })
    }

    /// Says how many doors and windows the walls a roof's closing gave back took with them (lot 11e): `level` held
    /// `before` openings before the roof was put.
    pub(super) fn say_openings_gone(&mut self, level: LevelRef, before: usize) {
        let gone = before.saturating_sub(self.openings_in(level));
        if gone > 0 {
            self.saving.notice = Some(t!("roof-closing-openings-gone", count = gone));
        }
    }

    /// Says that `made` sides of LH3D's other kinds became gables, once the roof `id` holds no imported faces.
    pub(super) fn say_made_gables(&mut self, id: Id, made: usize) {
        let edited = self.opened.as_ref().is_some_and(|opened| {
            opened
                .bundle
                .project
                .levels()
                .flat_map(|level| &level.roofs)
                .any(|roof| roof.id == id && roof.imported_faces.is_empty())
        });
        if made > 0 && edited {
            self.saving.notice = Some(t!("roof-made-gables", count = made));
        }
    }

    /// The size of the window `index` on the side `side` of `roof`, in `level`.
    fn slope_window_values(
        &mut self,
        ui: &mut egui::Ui,
        level: LevelRef,
        roof: &Roof,
        (side, index): (usize, usize),
    ) {
        let window = &roof.sides[side].windows[index];
        let Some(touched) = super::length_fields(
            ui,
            ("slope window", window.id),
            &[t!("roof-window-width"), t!("roof-window-length")],
            &[window.size.x, window.size.y],
            0.05,
        ) else {
            return;
        };
        let mut changed = roof.clone();
        let extent = &mut changed.sides[side].windows[index].size;
        if touched.index == 0 {
            extent.x = touched.value;
        } else {
            extent.y = touched.value;
        }
        let edit = Edit::Put {
            level,
            element: Element::Roof(changed),
        };
        self.field_edit(ui.ctx(), &edit, touched);
    }

    /// The side of the roof selected tapped in 3D at `point` shown, `side` the one whose materials dress the part met,
    /// and the segment met there (lot 11g): a vertical one's slab, or the slope's band over the point; a side in line
    /// with `side`, whose first band `side`'s materials dress, itself. Where no segment of `side` or of such a side is
    /// met (the tap on an edge, past the top), `side` shown and its segment shown kept.
    pub(super) fn show_side_met(&mut self, roof: Id, side: usize, point: glam::DVec3) {
        let met = self.holding_level(roof).and_then(|(level, reference)| {
            let held = level.roofs.iter().find(|held| held.id == roof)?;
            let met = roof_segment_met(held, self.elevation_of(reference), point)?;
            let carried = || {
                roof_sides(held)
                    .and_then(|sides| sides.get(met.0)?.slope_of)
                    .is_some_and(|of| of == side && met.1 == 0)
            };
            (met.0 == side || carried()).then_some(met)
        });
        match met {
            Some((side, segment)) => {
                self.editing.roofs.show_side(roof, side);
                self.editing.roofs.segment = segment;
            }
            None => self.editing.roofs.show_side(roof, side),
        }
    }

    /// The elevation of the level `reference` names, its floor's: the site's at zero, as the solids put it.
    fn elevation_of(&self, reference: LevelRef) -> Length {
        match reference {
            LevelRef::Storey(storey) => self
                .opened
                .as_ref()
                .and_then(|opened| {
                    opened
                        .bundle
                        .project
                        .storeys
                        .iter()
                        .find(|held| held.id == storey)
                })
                .map_or(Length::ZERO, |held| held.elevation),
            LevelRef::Site => Length::ZERO,
        }
    }

    /// The segment of the roof selected drawn over it in both views, as its side's index among the roof's sides, its
    /// own among the side's segments from the eaves up, and its triangles (lot 11g): what the UI tests see of it.
    #[must_use]
    pub fn segment_drawn(&self) -> Option<(usize, usize, usize)> {
        let drawn = self
            .editing
            .roofs
            .drawn
            .as_ref()
            .filter(|drawn| !drawn.mesh.is_empty())?;
        let (_, _, side, segment) = drawn.key;
        Some((side, segment, drawn.mesh.triangles()))
    }

    /// The segment of the roof selected that the side panel shows, while the edit mode is on, made again when the
    /// project, the roof, its side or the segment changed (lot 11g); `None` otherwise, for a segment with no top, or a
    /// roof that is not generated or keeps LH3D's faces, which is kept too, empty, not to try again each frame.
    pub(super) fn refresh_segment_shown(&mut self) -> Option<SegmentDrawn> {
        let made = self.segment_shown();
        self.editing.roofs.drawn.clone_from(&made);
        made.filter(|drawn| !drawn.mesh.is_empty())
    }

    /// The segment shown, for the 3D view: its triangles are the project's as it stands, so over a scene of an earlier
    /// generation (a drag under way) it is left out until the scene catches up.
    pub(super) fn segment_in_3d(&mut self) -> Option<SegmentDrawn> {
        let built = self.scene().map(|scene| scene.generation);
        // Not made for a scene behind: it would be thrown away (a segment joins its roof to the others, journal/D-008,
        // R-new-roofsmeeting).
        if built != Some(self.generation) {
            return None;
        }
        self.refresh_segment_shown()
            .filter(|segment| Some(segment.key.0) == built)
    }

    /// What [`App::refresh_segment_shown`] keeps, made again if need be: empty for a roof without a segment of ours, as
    /// for one refused, or not found on its level.
    fn segment_shown(&self) -> Option<SegmentDrawn> {
        if !self.editing.on {
            return None;
        }
        let id = self.selected?;
        let roofs = &self.editing.roofs;
        if roofs.side_of != Some(id) {
            return None;
        }
        let (level, reference) = self.holding_level(id)?;
        let roof = level.roofs.iter().find(|roof| roof.id == id)?;
        let side = roofs.side.min(roof.sides.len().checked_sub(1)?);
        let key = (self.generation, id, side, roofs.segment);
        if let Some(drawn) = roofs.drawn.as_ref().filter(|drawn| drawn.key == key) {
            return Some(drawn.clone());
        }
        // The roof as its solid draws it, joined to those it crosses: the very triangles, never flickering over them.
        let opened = self.opened.as_ref()?;
        let index = opened.index_of(reference)?;
        let mesh = roof_segment(&opened.bundle.project, index, id, side, roofs.segment)
            .unwrap_or_default();
        Some(SegmentDrawn {
            key,
            mesh: std::sync::Arc::new(mesh),
        })
    }

    /// The side of the roof selected that the side panel shows, drawn along its edge in the plan; its segment shown
    /// filled over it, or along its line for a vertical one (lot 11g).
    pub(super) fn paint_roof_side(&self, painter: &egui::Painter, to_pos: &dyn Fn(DVec2) -> Pos2) {
        let (Some(opened), Some(id)) = (&self.opened, self.selected) else {
            return;
        };
        let Some(roof) = opened.shown().roofs.iter().find(|roof| roof.id == id) else {
            return;
        };
        let points = roof.outline.points();
        if points.is_empty() {
            return;
        }
        let side = self.editing.roofs.side.min(points.len() - 1);
        if let Some(drawn) =
            self.editing.roofs.drawn.as_ref().filter(|drawn| {
                drawn.key == (self.generation, id, side, self.editing.roofs.segment)
            })
        {
            paint_segment(painter, to_pos, &drawn.mesh);
        }
        let (first, second) = (points[side], points[(side + 1) % points.len()]);
        let orange = Color32::from_rgb(230, 120, 20);
        painter.line_segment([to_pos(first), to_pos(second)], Stroke::new(3.0, orange));
        // Its first point, from which a window's place along it is measured.
        painter.circle_filled(to_pos(first), 4.0, orange);
    }

    /// What the Roof tool does with a tap, for the status bar.
    pub(super) fn roof_status(&self) -> String {
        let roofs = &self.editing.roofs;
        match roofs.making {
            Making::OverRoom => t!("status-roof-room"),
            Making::OverWalls => t!("status-roof-walls"),
            Making::OverRegions if roofs.drawing() => t!("status-roof-regions-more"),
            Making::OverRegions => t!("status-roof-regions"),
            Making::Rectangle if roofs.drawing() => t!("status-roof-rectangle-second"),
            Making::Rectangle => t!("status-roof-rectangle"),
            Making::Corners if roofs.drawing() => t!("status-roof-corners-more"),
            Making::Corners => t!("status-roof-corners"),
        }
    }
}

/// Twice the area, square points, over which a triangle of a segment is seen in plan: a vertical segment's lie flat
/// on its line, under a point.
const SEEN: f32 = 1.0;

/// A roof's segment shown (lot 11g) painted in the plan, `to_pos` placing a plan point: its top's triangles filled, or,
/// for a vertical segment, which covers nothing in plan, a line along it.
fn paint_segment(
    painter: &egui::Painter,
    to_pos: &dyn Fn(DVec2) -> Pos2,
    mesh: &h3d_core::solid::Mesh,
) {
    let [red, green, blue, alpha] = SEGMENT;
    let colour = Color32::from_rgba_unmultiplied(red, green, blue, alpha);
    let points: Vec<Pos2> = mesh
        .positions
        .iter()
        .map(|p| to_pos(p.truncate()))
        .collect();
    let mut filled = egui::Mesh::default();
    for &point in &points {
        filled.colored_vertex(point, colour);
    }
    filled.indices.clone_from(&mesh.indices);
    let covers = mesh.indices.as_chunks::<3>().0.iter().any(|triangle| {
        let [first, second, third] = triangle.map(|index| points[index as usize]);
        let (along, across) = (second - first, third - first);
        (along.x * across.y - along.y * across.x).abs() > SEEN
    });
    if covers {
        painter.add(egui::Shape::mesh(filled));
        return;
    }
    // A vertical segment: its points along its line, from the one farthest back to the one farthest on, whatever
    // their order (a slab under two faces is two quads).
    let Some(&start) = points.first() else {
        return;
    };
    let Some(&far) = points
        .iter()
        .max_by(|p, q| p.distance_sq(start).total_cmp(&q.distance_sq(start)))
    else {
        return;
    };
    let direction = (far - start).normalized();
    let reach = |point: &&Pos2| (**point - start).dot(direction);
    let (Some(back), Some(on)) = (
        points.iter().min_by(|p, q| reach(p).total_cmp(&reach(q))),
        points.iter().max_by(|p, q| reach(p).total_cmp(&reach(q))),
    ) else {
        return;
    };
    painter.line_segment([*back, *on], Stroke::new(6.0, colour));
}

/// A template's name, as the Roof tool lists it.
fn template_name(shape: RoofShape) -> String {
    match shape {
        RoofShape::Gable => t!("roof-shape-gable"),
        RoofShape::Hip => t!("roof-shape-hip"),
        RoofShape::Shed => t!("roof-shape-shed"),
        RoofShape::Flat => t!("roof-shape-flat"),
        RoofShape::Gambrel => t!("roof-shape-gambrel"),
        RoofShape::Mansard => t!("roof-shape-mansard"),
        RoofShape::Jerkinhead => t!("roof-shape-jerkinhead"),
        RoofShape::DutchGable => t!("roof-shape-dutch-gable"),
        RoofShape::Saltbox => t!("roof-shape-saltbox"),
    }
}
