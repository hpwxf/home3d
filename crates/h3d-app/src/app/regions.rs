//! Rooms, slab openings and storeys' floor slabs made in the plan (lot 4i, journal/D-009): the Room and Floor
//! tools fill from the walls (a room along their inner faces, a floor along their outer ones) or draw corner by
//! corner, as the Slab opening tool does; a floor's corners are dragged with the Floor tool.

use eframe::egui::{self, Color32, Pos2, Stroke};
use glam::DVec2;
use h3d_core::edit::{Edit, Element, LevelRef};
use h3d_core::geometry::Polygon;
use h3d_core::model::{FloorSlab, Room, SlabMaterials, SlabOpening};
use h3d_core::plan::regions::{around, room_at};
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
    /// Whether the Floor tool does.
    floor_by_corners: bool,
    /// The corners drawn so far.
    outline: Option<Outline>,
    /// Where the next corner would go, snapped, as the pointer hovers or a finger aims.
    pub(super) preview: Option<Snapped>,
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

    /// Ends the region being drawn, keeping nothing.
    pub(super) fn end(&mut self) {
        self.outline = None;
        self.preview = None;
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
    /// A tap at `point` with a region tool: the Room tool fills the region the walls enclose (a room there made again,
    /// keeping its name), the Floor tool the walls' outline (a tap on one of the floor's corners, which a drag moves,
    /// does nothing); else, and always for a slab opening, a corner: the first starts the outline, a tap on its first
    /// corner closes it from three corners on, on its last ends it. The site has no floor slab: the Floor tool says so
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

    /// The Room and Floor tools' choice in the side panel: filling from the walls, or drawing corner by corner.
    pub(super) fn region_panel(&mut self, ui: &mut egui::Ui, region: Region) {
        if region == Region::SlabOpening {
            return;
        }
        ui.separator();
        ui.heading(if region == Region::Room {
            "Room tool"
        } else {
            "Floor tool"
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
    }

    /// The region being drawn, its corners joined and the next one shown; with the Floor tool, the storey's floor
    /// slab with its corners, which a drag moves.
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
        match region {
            Region::Room => match room_at(shown, point, project.fresh_id()) {
                Some(room) => {
                    self.put_region(level, Element::Room(room), ctx);
                }
                None => self.error = Some("tap inside walls that close all round".to_owned()),
            },
            Region::Floor => {
                let below = opened
                    .level
                    .checked_sub(2)
                    .and_then(|index| project.storeys.get(index))
                    .map(|storey| &storey.level);
                let levels: Vec<&h3d_core::model::Level> =
                    std::iter::once(shown).chain(below).collect();
                match around(&levels, point) {
                    Some(outline) => {
                        self.set_floor(outline, ctx);
                    }
                    None => self.error = Some("tap inside or on the walls".to_owned()),
                }
            }
            Region::SlabOpening => {}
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
