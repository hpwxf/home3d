//! Rooms, slab openings and storeys' floor slabs made in the plan (lot 4i, journal/D-009): the Room and Slab
//! tools fill from the walls (a room along their inner faces, a floor along their outer ones) or draw corner by
//! corner, as the Slab opening tool does; a floor's corners are dragged with the Slab tool.

use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::geometry::Polygon;
use h3d_core::model::{FloorSlab, Level, Room, SlabMaterials, SlabOpening};
use h3d_core::plan::regions::{Gap, around, gaps, gaps_around, on_walls, room_at};
use h3d_core::snap::Snapped;
use h3d_core::units::Length;

use super::App;

/// What a region tool makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Region {
    /// A room.
    Room,
    /// A hole in the storey's floor slab.
    SlabOpening,
    /// The storey's floor slab.
    Floor,
}

/// The region tools' state.
#[derive(Debug, Default)]
pub(super) struct Regions {
    /// Whether the Room tool draws corner by corner rather than fill from the walls.
    room_by_corners: bool,
    /// Whether the Slab tool does.
    floor_by_corners: bool,
    /// The corners drawn so far.
    outline: Option<Outline>,
    /// Where the next corner would go, snapped, as the pointer hovers or a finger aims.
    pub(super) preview: Option<Snapped>,
    /// Where the walls leak, after a fill from them found no region at the tap.
    leak: Option<Leak>,
}

/// Where the walls leak and the news saying so, kept together so that they go together: marked in the plan and said
/// in the status bar until the gesture is forgotten (another tool, level or project, leaving the edit mode, hiding
/// the plan, an undo or a redo), a level changes (an edit, a drag's step), the tool's choice between filling and
/// drawing corners changes, or the next fill.
#[derive(Debug)]
struct Leak {
    gaps: Vec<Gap>,
    news: String,
}

/// On which storey's walls a gap lies, as the Slab tool's news says it: its fill follows the storey below's walls
/// too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lies {
    /// On the walls of the storey shown.
    Here,
    /// From the storey shown's walls to the storey below's.
    Across,
    /// On the storey below's walls alone.
    Below,
}

/// A region being drawn corner by corner.
#[derive(Debug, Clone)]
struct Outline {
    level: LevelRef,
    region: Region,
    points: Vec<DVec2>,
}

/// A floor slab's thickness when a storey has none yet.
const FLOOR_THICKNESS: Length = Length::metres(0.2);

impl Regions {
    /// Whether a region is being drawn.
    pub(super) fn drawing(&self) -> bool {
        self.outline.is_some()
    }

    /// The last corner drawn, from which the next is snapped by steps.
    pub(super) fn last(&self) -> Option<DVec2> {
        self.outline.as_ref()?.points.last().copied()
    }

    /// Ends the region being drawn, keeping nothing; the leak marked goes with it.
    pub(super) fn end(&mut self) {
        self.outline = None;
        self.preview = None;
        self.leak = None;
    }

    /// Forgets the leak marked: the walls it was found among have changed.
    pub(super) fn forget_leak(&mut self) {
        self.leak = None;
    }

    /// The news of the leak marked, if any: an error of the status bar's, going with the marker.
    pub(super) fn leak_news(&self) -> Option<&str> {
        self.leak.as_ref().map(|leak| leak.news.as_str())
    }

    /// Whether `region`'s tool draws corner by corner: the Slab opening tool always, the others as chosen.
    pub(super) fn by_corners(&self, region: Region) -> bool {
        match region {
            Region::Room => self.room_by_corners,
            Region::Floor => self.floor_by_corners,
            Region::SlabOpening => true,
        }
    }
}

impl App {
    /// Where the walls leak, as the plan marks it after a fill from them found no region at the tap; empty
    /// otherwise.
    #[must_use]
    pub fn gaps_shown(&self) -> &[Gap] {
        self.editing
            .regions
            .leak
            .as_ref()
            .map_or(&[], |leak| leak.gaps.as_slice())
    }

    /// A tap at `point` with a region tool: the Room tool fills the region the walls enclose (a room there made again,
    /// keeping its name), the Slab tool the walls' outline (a tap on one of the floor's corners, which a drag moves,
    /// does nothing); else, and always for a slab opening, a corner: the first starts the outline, a tap on its first
    /// corner closes it from three corners on, on its last ends it. The site has no floor slab: the Slab tool says so
    /// at once.
    pub(super) fn region_tap(
        &mut self,
        region: Region,
        point: DVec2,
        reach: f64,
        ctx: &egui::Context,
    ) {
        if region == Region::Floor && self.opened.as_ref().is_some_and(|opened| opened.level == 0) {
            self.error = Some("the site has no floor slab: show a storey".to_owned());
            return;
        }
        if !self.editing.regions.by_corners(region) {
            let on_a_corner = region == Region::Floor
                && self.storey_floor().is_some_and(|floor| {
                    floor
                        .outline
                        .points()
                        .iter()
                        .any(|corner| corner.distance(point) <= reach)
                });
            if !on_a_corner {
                self.fill(region, point, ctx);
            }
            return;
        }
        let snapped = self
            .snap_from(point, reach, self.editing.regions.last())
            .point;
        let Some(opened) = &self.opened else { return };
        let Some(level) = LevelRef::at(&opened.bundle.project, opened.level) else {
            return;
        };
        let regions = &mut self.editing.regions;
        match &mut regions.outline {
            None => {
                regions.outline = Some(Outline {
                    level,
                    region,
                    points: vec![snapped],
                });
            }
            Some(outline)
                if outline
                    .points
                    .last()
                    .is_some_and(|last| last.distance(snapped) <= reach) =>
            {
                regions.end();
            }
            Some(outline) if outline.points[0].distance(snapped) <= reach => {
                if outline.points.len() < 3 {
                    regions.end();
                    return;
                }
                let outline = outline.clone();
                // Refused (its sides cross), it stays to be corrected: Backspace takes back a corner.
                if self.make(&outline, ctx) {
                    self.editing.regions.end();
                }
            }
            Some(outline) => outline.points.push(snapped),
        }
    }

    /// With a region being drawn, where its next corner would go as the pointer hovers or a finger aims at `point`;
    /// Backspace takes back the last corner, Escape ends it, keeping nothing. The keys a text field has are its own.
    pub(super) fn region_hover(&mut self, ui: &egui::Ui, point: Option<DVec2>, reach: f64) {
        if !self.editing.regions.drawing() {
            return;
        }
        if let Some(point) = point {
            self.editing.regions.preview =
                Some(self.snap_from(point, reach, self.editing.regions.last()));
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
        let regions = &mut self.editing.regions;
        if escape {
            regions.end();
        } else if backspace && let Some(outline) = &mut regions.outline {
            outline.points.pop();
            if outline.points.is_empty() {
                regions.end();
            }
        }
    }

    /// The Room and Slab tools' choice in the side panel: filling from the walls, or drawing corner by corner.
    pub(super) fn region_panel(&mut self, ui: &mut egui::Ui, region: Region) {
        if region == Region::SlabOpening {
            return;
        }
        ui.separator();
        // The Slab tool lays the storey's slab, the structure; the floor seen in a room is the Room tool's.
        ui.heading(if region == Region::Room {
            "Room tool"
        } else {
            "Floor slab tool"
        });
        let regions = &mut self.editing.regions;
        let by_corners = if region == Region::Room {
            &mut regions.room_by_corners
        } else {
            &mut regions.floor_by_corners
        };
        let before = *by_corners;
        ui.radio_value(by_corners, false, "Fill from the walls");
        ui.radio_value(by_corners, true, "Draw corners");
        if *by_corners != before {
            regions.end();
        }
        // What the Slab tool follows, said beside its choice as the status bar says it (the bar cut short on a narrow
        // screen): one row, always there while the tool is chosen, cut short and read whole on a tap or hover, so
        // that the rows under it stay put (journal/D-010).
        if region == Region::Floor {
            let follows = match self.storey_under() {
                _ if self.editing.regions.floor_by_corners => "Drawn corner by corner",
                Some(_) => "Rests on the walls below too",
                None => "Rests on these walls",
            };
            super::side::cut_short(ui, follows);
            // The slab is no element a tap selects (a storey's, with no identifier): removed from its tool. Always
            // there, greyed with no slab or on the site, so that the rows under it stay put (journal/D-010).
            let removable = self.storey_floor().is_some();
            if ui
                .add_enabled(removable, egui::Button::new("Remove the slab"))
                .on_disabled_hover_text("No floor slab on this level")
                .clicked()
            {
                self.remove_floor(ui.ctx());
            }
        }
    }

    /// The region being drawn, its corners joined and the next one shown; with the Slab tool, the storey's floor
    /// slab with its corners, which a drag moves; where the walls leak, after a fill that found no region.
    pub(super) fn paint_regions(
        &self,
        painter: &egui::Painter,
        to_pos: &dyn Fn(DVec2) -> Pos2,
        floor_tool: bool,
    ) {
        let orange = Color32::from_rgb(230, 120, 20);
        if floor_tool && let Some(floor) = self.storey_floor() {
            let points: Vec<Pos2> = floor.outline.points().iter().map(|p| to_pos(*p)).collect();
            painter.add(egui::Shape::closed_line(
                points.clone(),
                Stroke::new(1.5, orange),
            ));
            for point in points {
                let square = egui::Rect::from_center_size(point, egui::vec2(9.0, 9.0));
                painter.rect_filled(square, 1.0, Color32::WHITE);
                painter.rect_stroke(
                    square,
                    1.0,
                    Stroke::new(1.5, orange),
                    egui::StrokeKind::Inside,
                );
            }
        }
        paint_gaps(painter, to_pos, self.gaps_shown());
        let Some(outline) = &self.editing.regions.outline else {
            return;
        };
        let mut points: Vec<Pos2> = outline.points.iter().map(|p| to_pos(*p)).collect();
        if let Some(preview) = self.editing.regions.preview {
            points.push(to_pos(preview.point));
        }
        painter.add(egui::Shape::line(points.clone(), Stroke::new(2.0, orange)));
        for point in points {
            painter.circle_filled(point, 3.0, orange);
        }
    }

    /// The selected floor slab's thickness, typed or dragged (metres), its top staying at the storey's floor and its
    /// underside going down (the user's check of 2b: the side panel's fields set what is selected).
    pub(super) fn slab_values(&mut self, ui: &mut egui::Ui, id: h3d_core::Id) {
        let Some(opened) = &self.opened else { return };
        let Some(storey) = opened.floor_slab(id) else {
            return;
        };
        let Some(floor) = storey.floor.clone() else {
            return;
        };
        let storey = storey.id;
        if let Some(touched) = super::length_fields(
            ui,
            ("slab values", id),
            &["Thickness (m)"],
            &[floor.thickness.in_metres()],
            0.01,
        ) {
            let edit = Edit::SetFloor {
                storey,
                floor: Some(FloorSlab {
                    thickness: Length::metres(touched.value),
                    ..floor
                }),
            };
            self.field_edit(ui.ctx(), &edit, touched);
        }
    }

    /// The floor slab of the storey shown, if it has one.
    pub(super) fn storey_floor(&self) -> Option<&FloorSlab> {
        let opened = self.opened.as_ref()?;
        let storey = opened
            .bundle
            .project
            .storeys
            .get(opened.level.checked_sub(1)?)?;
        storey.floor.as_ref()
    }

    /// Fills `region` from the walls at `point`: a room, made again if one overlaps it ([`room_at`]); the storey's
    /// floor slab, along the outer faces of its walls and of those of the storey below, on which it rests, keeping
    /// its thickness and materials.
    fn fill(&mut self, region: Region, point: DVec2, ctx: &egui::Context) {
        let Some(opened) = &self.opened else { return };
        let project = &opened.bundle.project;
        let Some(level) = LevelRef::at(project, opened.level) else {
            return;
        };
        let shown = opened.shown();
        self.editing.regions.forget_leak();
        let (gaps, otherwise) = match region {
            Region::Room => {
                if let Some(room) = room_at(shown, point, project.fresh_id()) {
                    self.put_region(level, Element::Room(room), ctx);
                    return;
                }
                let here = gaps(shown, point).into_iter().map(|gap| (gap, Lies::Here));
                (here.collect(), "tap inside walls that close all round")
            }
            Region::Floor => {
                let below = self.storey_under();
                let levels: Vec<&Level> = std::iter::once(shown)
                    .chain(below.map(|storey| &storey.level))
                    .collect();
                if let Some(outline) = around(&levels, point) {
                    if self
                        .storey_floor()
                        .is_some_and(|floor| same_outline(&floor.outline, &outline))
                    {
                        // Nothing to do, and nothing in the plan says so: said in colour, as a refusal is, so that
                        // the news is not missed (the user's check), with the way to the floor seen.
                        self.error = Some(match below {
                            Some(below) => format!(
                                "Slab already there under these walls and {}'s: for a room's floor, tap inside the \
                                 walls with the Room tool",
                                below.name
                            ),
                            None => "Slab already there under these walls: for a room's floor, tap inside the walls \
                                with the Room tool"
                                .to_owned(),
                        });
                        self.saving.notice = None;
                        return;
                    }
                    let news = match below {
                        Some(below) => format!(
                            "Floor slab set under the outer faces of these walls and of {}'s, on which it rests; \
                             the floor seen in a room is the Room tool's",
                            below.name
                        ),
                        None => "Floor slab set under the outer faces of these walls; the floor seen in a room is \
                            the Room tool's"
                            .to_owned(),
                    };
                    if self.set_floor(outline, ctx) {
                        // Said: the slab was there already more often than not, and the plan shows no change.
                        self.saving.notice = Some(news);
                    }
                    return;
                }
                (
                    floor_gaps(shown, &levels, point),
                    "tap inside or on the walls",
                )
            }
            Region::SlabOpening => return,
        };
        let below = self.storey_under().map(|storey| storey.name.clone());
        let news = leak_news(
            &gaps,
            below.as_deref().unwrap_or("the storey below"),
            otherwise,
        );
        if gaps.is_empty() {
            self.error = Some(news);
        } else {
            // The news goes with the marker, not with the next edit's.
            self.error = None;
            self.editing.regions.leak = Some(Leak {
                gaps: gaps.into_iter().map(|(gap, _)| gap).collect(),
                news,
            });
        }
    }

    /// Makes what `outline`'s corners close, once a simple polygon: a room, a slab opening, the storey's floor slab.
    /// Whether it was made.
    fn make(&mut self, outline: &Outline, ctx: &egui::Context) -> bool {
        let polygon = Polygon::new(outline.points.clone()).counter_clockwise();
        if !polygon.is_simple() {
            self.error =
                Some("its sides cross: take back a corner (Backspace) or start again".to_owned());
            return false;
        }
        let Some(opened) = &self.opened else {
            return false;
        };
        let fresh = opened.bundle.project.fresh_id();
        match outline.region {
            Region::Room => self.put_region(
                outline.level,
                Element::Room(Room {
                    id: fresh,
                    name: String::new(),
                    outline: polygon,
                    floor: None,
                    floor_offset: h3d_core::Length::ZERO,
                }),
                ctx,
            ),
            Region::SlabOpening => self.put_region(
                outline.level,
                Element::SlabOpening(SlabOpening {
                    id: fresh,
                    outline: polygon,
                }),
                ctx,
            ),
            Region::Floor => self.set_floor(polygon, ctx),
        }
    }

    /// Puts the room or slab opening `element` in `level`, then selects it; or says why the edit was refused.
    /// Whether it was put.
    fn put_region(&mut self, level: LevelRef, element: Element, ctx: &egui::Context) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        let id = element.id();
        match opened.apply(&Edit::Put { level, element }) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.select(Some(id));
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }

    /// Removes the floor slab of the storey shown, one edit: the storey stands on nothing in 3D, and the one below
    /// is open to the sky, as under a storey added until a slab is laid.
    fn remove_floor(&mut self, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        let Some(storey) = opened
            .level
            .checked_sub(1)
            .and_then(|index| opened.bundle.project.storeys.get(index))
        else {
            return;
        };
        let edit = Edit::SetFloor {
            storey: storey.id,
            floor: None,
        };
        match opened.apply(&edit) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                self.saving.notice =
                    Some("Floor slab removed: lay it again with this tool".to_owned());
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The storey shown's floor slab given `outline`, keeping its thickness and materials, or a new one. Whether it
    /// was set.
    fn set_floor(&mut self, outline: Polygon, ctx: &egui::Context) -> bool {
        let Some(opened) = &mut self.opened else {
            return false;
        };
        let Some(storey) = opened
            .level
            .checked_sub(1)
            .and_then(|index| opened.bundle.project.storeys.get(index))
        else {
            self.error = Some("the site has no floor slab: show a storey".to_owned());
            return false;
        };
        let floor = match storey.floor.clone() {
            Some(floor) => FloorSlab { outline, ..floor },
            None => FloorSlab {
                outline,
                thickness: FLOOR_THICKNESS,
                materials: SlabMaterials::default(),
            },
        };
        let edit = Edit::SetFloor {
            storey: storey.id,
            floor: Some(floor),
        };
        match opened.apply(&edit) {
            Ok(levels) => {
                self.changed(ctx, &levels);
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                false
            }
        }
    }
}

/// Where the Slab tool's fill leaks around `point`: the storey shown's own gaps first, which closed make its fill
/// succeed whatever lies below; else those of its walls and the storey below's together, each said to lie on one or
/// the other. `levels` are the storey shown's then the storey below's.
fn floor_gaps(shown: &Level, levels: &[&Level], point: DVec2) -> Vec<(Gap, Lies)> {
    let own = gaps(shown, point);
    if !own.is_empty() {
        return own.into_iter().map(|gap| (gap, Lies::Here)).collect();
    }
    gaps_around(levels, point)
        .into_iter()
        .map(|gap| {
            let lies = match (on_walls(shown, gap.from), on_walls(shown, gap.to)) {
                (true, true) => Lies::Here,
                (false, false) => Lies::Below,
                _ => Lies::Across,
            };
            (gap, lies)
        })
        .collect()
}

/// The news of a fill that found no region: where the walls leak, each gap's width and middle (in the plan's
/// metres; the pointer's position is not shown yet), the storey `below` named where a gap lies on its walls, and the
/// way out where one does: drawing the floor's corners. Else `otherwise`.
fn leak_news(gaps: &[(Gap, Lies)], below: &str, otherwise: &str) -> String {
    let each = |(gap, lies): &(Gap, Lies)| {
        let middle = (gap.from + gap.to) / 2.0;
        let place = match lies {
            Lies::Here => String::new(),
            Lies::Across => format!(" between these walls and {below}'s"),
            Lies::Below => format!(" on {below}'s walls"),
        };
        format!(
            "{} at ({:.2}, {:.2}) m{place}",
            width_text(gap.width()),
            middle.x,
            middle.y
        )
    };
    let (them, they_lie, what) = match gaps {
        [] => return otherwise.to_owned(),
        [gap] => ("it", "it lies", format!("a gap of {}", each(gap))),
        _ => (
            "them",
            "they lie",
            format!(
                "{} gaps: {}",
                gaps.len(),
                gaps.iter().map(each).collect::<Vec<_>>().join(", ")
            ),
        ),
    };
    if gaps.iter().any(|(_, lies)| *lies != Lies::Here) {
        format!(
            "the walls leak through {what}, marked in red: close {them} where {they_lie}, then tap again, or draw \
             the floor's corners (Draw corners)"
        )
    } else {
        format!("the walls leak through {what}, marked in red: close {them}, then tap again")
    }
}

/// A gap's width as a person reads it: centimetres, millimetres for less than one, micrometres for a slit.
fn width_text(width: Length) -> String {
    let metres = width.in_metres();
    if metres >= 0.01 {
        format!("{:.1} cm", metres * 100.0)
    } else if metres >= 1e-4 {
        format!("{:.1} mm", metres * 1000.0)
    } else {
        format!("{:.0} µm", metres * 1e6)
    }
}

/// Whether two outlines are the same to the eye: the same corners, each within a centimetre (the tolerance by which a
/// slab follows its walls, `edit::follow`), from any first corner and either way round. A slab followed or imported
/// is a few ulps or millimetres off the one a fill lays on the same walls: laid again, nothing would show.
fn same_outline(a: &Polygon, b: &Polygon) -> bool {
    /// A centimetre, metres.
    const NEAR: f64 = 0.01;
    let (a, b) = (a.points(), b.points());
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    let reversed: Vec<DVec2> = b.iter().rev().copied().collect();
    [b, reversed.as_slice()].into_iter().any(|b| {
        (0..b.len()).any(|shift| {
            a.iter()
                .enumerate()
                .all(|(index, point)| point.distance(b[(index + shift) % b.len()]) < NEAR)
        })
    })
}

/// Each gap a red bar between its ends on the walls' faces, ringed so that a slit of micrometres shows at any
/// scale, its width beside the ring.
fn paint_gaps(painter: &egui::Painter, to_pos: &dyn Fn(DVec2) -> Pos2, gaps: &[Gap]) {
    let red = Color32::from_rgb(220, 30, 30);
    for gap in gaps {
        let (from, to) = (to_pos(gap.from), to_pos(gap.to));
        let middle = from + (to - from) / 2.0;
        painter.line_segment([from, to], Stroke::new(3.0, red));
        let radius = 12.0_f32.max(from.distance(to) / 2.0 + 6.0);
        painter.circle_stroke(middle, radius, Stroke::new(2.0, red));
        painter.text(
            middle + egui::vec2(radius + 4.0, -radius),
            egui::Align2::LEFT_BOTTOM,
            width_text(gap.width()),
            egui::FontId::proportional(12.0),
            red,
        );
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use h3d_core::plan::regions::Gap;
    use h3d_core::units::Length;

    use h3d_core::geometry::Polygon;

    use super::{Lies, leak_news, same_outline, width_text};

    #[test]
    fn outlines_a_few_millimetres_apart_from_any_corner_are_the_same() {
        let square = Polygon::new(vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 3.0),
            DVec2::new(0.0, 3.0),
        ]);
        let mut points = square.points().to_vec();
        points.rotate_left(2);
        points[0].x += 0.004;
        assert!(same_outline(&square, &Polygon::new(points.clone())));
        points.reverse();
        assert!(same_outline(&square, &Polygon::new(points)));
        // Two centimetres off a corner, or a corner more: another slab.
        let mut moved = square.points().to_vec();
        moved[1].x += 0.02;
        assert!(!same_outline(&square, &Polygon::new(moved)));
        let mut more = square.points().to_vec();
        more.push(DVec2::new(0.0, 1.5));
        assert!(!same_outline(&square, &Polygon::new(more)));
    }

    #[test]
    fn a_gap_s_width_reads_in_its_unit() {
        assert_eq!(width_text(Length::metres(0.15)), "15.0 cm");
        assert_eq!(width_text(Length::metres(0.004)), "4.0 mm");
        assert_eq!(width_text(Length::metres(6e-6)), "6 µm");
    }

    #[test]
    fn the_news_names_every_gap_or_says_what_to_do() {
        let gap = |x: f64, width: f64| Gap {
            from: DVec2::new(x, 1.0),
            to: DVec2::new(x, 1.0 + width),
        };
        let news = |gaps: &[(Gap, Lies)]| leak_news(gaps, "Ground floor", "tap inside");
        assert_eq!(news(&[]), "tap inside");
        let one = news(&[(gap(2.0, 0.04), Lies::Here)]);
        assert!(
            one.contains("a gap of 4.0 cm at (2.00, 1.02) m, marked in red: close it,"),
            "{one}"
        );
        assert!(!one.contains("Draw corners"), "{one}");
        let two = news(&[(gap(2.0, 0.04), Lies::Here), (gap(5.0, 0.2), Lies::Below)]);
        assert!(
            two.contains("2 gaps")
                && two.contains("20.0 cm at (5.00, 1.10) m on Ground floor's walls"),
            "{two}"
        );
        assert!(
            two.contains("close them where they lie") && two.contains("(Draw corners)"),
            "{two}"
        );
        let across = news(&[(gap(2.0, 0.04), Lies::Across)]);
        assert!(
            across.contains("between these walls and Ground floor's"),
            "{across}"
        );
        assert!(across.contains("close it where it lies"), "{across}");
    }
}
