//! File > Export drawing… (journal/D-014, lot 6f): a sheet of the level shown, of a section placed in the
//! plan, of an elevation or of the roof plan (lot 11k), laid out on a paper at a scale, previewed as printed, written as SVG everywhere and as PDF
//! where the platform writes one. Nothing of it is kept in the project: its section lines last the session.

use std::collections::BTreeSet;

use eframe::egui::{self, Color32, Stroke};
use glam::{DVec2, Vec2};
use h3d_core::Id;
use h3d_core::model::Project;
use h3d_core::plan::{Drawing, Family, Item};
use h3d_core::section::{CutPlane, Wind, compass, nearest_axis, wind};
use h3d_core::sheet::{self, Layout, Orientation, Paper, Scale, Sheet, Title};
use h3d_l10n::t;

use super::App;
use crate::camera::PlanView;
use crate::painting::Painting;
use crate::platform::Format;

/// The scales offered: a house's usual ones.
const SCALES: [u32; 4] = [20, 50, 100, 200];
/// The preview's width, points.
const PREVIEW_WIDTH: f32 = 340.0;

/// What a sheet shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    /// The level shown, its plan.
    Plan,
    /// The tops of every level's roofs from above (lot 11k).
    RoofPlan,
    /// A section line's section, by its index among the session's.
    Section(usize),
    /// The façade facing a point of the compass, square to the plan's nearest axis.
    Elevation(Wind),
    /// The façade the wall selected stands in, seen square to it from its right (an outer wall's outside).
    SquareToWall,
}

/// A section line placed in the plan for the session: its name, its two points, looking to the left of the first to
/// the second.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SectionLine {
    name: String,
    from: DVec2,
    to: DVec2,
}

/// The export window's choices and what it made of them.
#[derive(Debug)]
pub(super) struct Exporting {
    view: View,
    scale: u32,
    paper: Paper,
    landscape: bool,
    site: bool,
    format: Format,
    /// The section lines placed this session, named A, B…
    lines: Vec<SectionLine>,
    /// The points of a section line being placed, tap by tap; `None` when none is.
    placing: Option<Vec<DVec2>>,
    /// The sheet last made, and what it was made of.
    preview: Option<(Key, Result<Made, String>)>,
}

/// A sheet made, and what its file is named after: its view's title, its level's name.
#[derive(Debug)]
struct Made {
    sheet: Sheet,
    name: String,
}

impl Exporting {
    /// Forgets the sheet previewed: made again, its words and numbers in the language now in force.
    pub(super) fn forget_preview(&mut self) {
        self.preview = None;
    }

    /// Another project open: the section lines placed in this one's frame mean nothing there.
    pub(super) fn forget_project(&mut self) {
        self.lines.clear();
        self.placing = None;
        self.preview = None;
        if matches!(self.view, View::Section(_)) {
            self.view = View::Plan;
        }
    }

    /// The window closed: a section line being placed is not, the plan's taps its own again.
    pub(super) fn closed(&mut self) {
        self.placing = None;
    }
}

impl Default for Exporting {
    fn default() -> Self {
        Self {
            view: View::Plan,
            scale: 100,
            paper: Paper::A3,
            landscape: true,
            site: false,
            format: Format::Svg,
            lines: Vec::new(),
            placing: None,
            preview: None,
        }
    }
}

/// What a sheet is made of: made again when any of it changes. The project by the session's count of projects
/// opened and its count of changes, not by a copy compared each frame.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    view: View,
    scale: u32,
    paper: Paper,
    landscape: bool,
    site: bool,
    level: usize,
    wall: Option<Id>,
    line: Option<SectionLine>,
    opened_at: u64,
    revision: u64,
    library: u64,
    symbols: h3d_core::plan::Symbols,
}

impl App {
    /// File > Export drawing…'s window's content.
    pub(super) fn export_ui(&mut self, ui: &mut egui::Ui) {
        if self.opened.is_none() {
            ui.label(t!("no-project-open"));
            return;
        }
        let wall = self.single_wall();
        let pdf = self.platform.capabilities().pdf;
        let export = &mut self.exporting;
        ui.label(t!("export-view"));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut export.view, View::Plan, t!("export-plan"));
            ui.selectable_value(&mut export.view, View::RoofPlan, t!("export-roof-plan"));
            for (index, line) in export.lines.iter().enumerate() {
                ui.selectable_value(&mut export.view, View::Section(index), &line.name);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for point in [Wind::North, Wind::South, Wind::East, Wind::West] {
                ui.selectable_value(
                    &mut export.view,
                    View::Elevation(point),
                    elevation_name(point),
                );
            }
            ui.add_enabled_ui(wall.is_some(), |ui| {
                ui.selectable_value(
                    &mut export.view,
                    View::SquareToWall,
                    t!("export-square-to-wall"),
                );
            });
        });
        if export.placing.is_some() {
            ui.label(t!("export-placing"));
            if ui.button(t!("cancel")).clicked() {
                export.placing = None;
            }
        } else if ui.button(t!("export-place-line")).clicked() {
            export.placing = Some(Vec::new());
        }
        ui.separator();
        ui.horizontal(|ui| {
            for scale in SCALES {
                ui.selectable_value(
                    &mut export.scale,
                    scale,
                    t!("export-scale", denominator = scale),
                );
            }
        });
        ui.horizontal(|ui| {
            for paper in Paper::ALL {
                ui.selectable_value(&mut export.paper, paper, paper.name());
            }
            ui.checkbox(&mut export.landscape, t!("export-landscape"));
        });
        if !matches!(export.view, View::Plan | View::RoofPlan) {
            ui.checkbox(&mut export.site, t!("export-with-site"));
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut export.format, Format::Svg, Format::Svg.label());
            // PDF where the platform writes one: natively (journal/D-014); a browser prints the SVG.
            if pdf {
                ui.selectable_value(&mut export.format, Format::Pdf, Format::Pdf.label());
            }
        });
        if !pdf {
            export.format = Format::Svg;
        }
        if export.view == View::SquareToWall && wall.is_none() {
            export.view = View::Plan;
        }
        ui.separator();
        self.refresh_sheet();
        let mut export = false;
        match self.exporting.preview.as_ref().map(|(_, made)| made) {
            Some(Ok(made)) => {
                // The button before the preview: in reach whatever the window's height.
                export = ui.button(t!("export-button")).clicked();
                let files = self.opened.as_ref().map(|opened| &opened.bundle.files);
                preview(ui, &made.sheet, files, &mut self.textures);
            }
            Some(Err(why)) => {
                ui.label(why.as_str());
            }
            None => {}
        }
        if export {
            self.export(ui.ctx());
        }
    }

    /// The single wall selected on the level shown, if it is one.
    fn single_wall(&self) -> Option<h3d_core::model::Wall> {
        let opened = self.opened.as_ref()?;
        let [id] = self.selection()[..] else {
            return None;
        };
        opened.shown().wall(id).cloned()
    }

    /// The sheet the choices make, made again only when they, the project, the library or the symbols' convention
    /// change.
    fn refresh_sheet(&mut self) {
        let wall = self.single_wall();
        let Some(opened) = self.opened.as_ref() else {
            return;
        };
        let export = &self.exporting;
        let line = match export.view {
            View::Section(index) => export.lines.get(index).cloned(),
            _ => None,
        };
        let key = Key {
            view: export.view,
            scale: export.scale,
            paper: export.paper,
            landscape: export.landscape,
            site: export.site,
            level: opened.level,
            wall: wall.as_ref().map(|wall| wall.id),
            line,
            opened_at: self.opened_at,
            revision: opened.revision,
            library: self.library_version,
            symbols: self.settings.symbols,
        };
        if self
            .exporting
            .preview
            .as_ref()
            .is_some_and(|(made, _)| *made == key)
        {
            return;
        }
        let made = self.make_sheet(&key, wall.as_ref());
        self.exporting.preview = Some((key, made));
    }

    fn make_sheet(&self, key: &Key, wall: Option<&h3d_core::model::Wall>) -> Result<Made, String> {
        let opened = self.opened.as_ref().ok_or_else(|| t!("no-project-open"))?;
        let project = &opened.bundle.project;
        let files = &opened.bundle.files;
        let scale = Scale::new(key.scale).ok_or_else(|| t!("export-no-scale"))?;
        let layout = Layout {
            paper: key.paper,
            orientation: if key.landscape {
                Orientation::Landscape
            } else {
                Orientation::Portrait
            },
            scale,
        };
        let elevation = |faces: DVec2| {
            (
                sheet::elevation_drawing(project, files, &self.library, -faces, key.site),
                elevation_name(wind(project.north, faces)),
            )
        };
        let (drawing, view, level, north) = match key.view {
            View::Plan => {
                let drawing = sheet::plan_drawing(opened.shown(), self.settings.symbols, scale);
                (
                    drawing,
                    t!("export-plan"),
                    level_name(project, opened.level),
                    Some(project.north),
                )
            }
            View::RoofPlan => (
                sheet::roof_plan_drawing(project),
                t!("export-roof-plan"),
                String::new(),
                Some(project.north),
            ),
            View::Section(_) => {
                let line = key.line.as_ref().ok_or_else(|| t!("export-no-line"))?;
                let plane = CutPlane {
                    from: line.from,
                    to: line.to,
                    depth: None,
                };
                let drawing =
                    sheet::section_drawing(project, files, &self.library, &plane, key.site);
                (drawing, line.name.clone(), String::new(), None)
            }
            View::Elevation(point) => {
                let (drawing, view) = elevation(nearest_axis(compass(project.north, point)));
                (drawing, view, String::new(), None)
            }
            View::SquareToWall => {
                let wall = wall.ok_or_else(|| t!("export-no-wall"))?;
                // Its right: an outer wall's outside, its walls running counter-clockwise (journal/D-005).
                let (drawing, view) = elevation(-wall.direction().perp());
                (drawing, view, String::new(), None)
            }
        };
        let name = if level.is_empty() {
            view.clone()
        } else {
            format!("{view} {level}")
        };
        let title = Title {
            project: project.name.clone(),
            view,
            level,
            date: self
                .platform
                .now()
                .map_or_else(String::new, |now| now.local().chars().take(10).collect()),
            build: crate::VERSION.to_owned(),
        };
        let sheet = sheet::view(&drawing, layout, north, &title)
            .map_err(|error| crate::said::sheet(&error))?;
        Ok(Made { sheet, name })
    }

    /// Writes the sheet made in the format chosen, through the platform: a file chosen natively, a download in a
    /// browser, named after the project and the view.
    fn export(&mut self, ctx: &egui::Context) {
        let Some((_, Ok(made))) = &self.exporting.preview else {
            return;
        };
        let format = self.exporting.format;
        let bytes = match format {
            Format::Svg => Ok(h3d_print::svg::write(&made.sheet).into_bytes()),
            Format::Pdf => match self.platform.write_pdf(&made.sheet) {
                Some(Ok(bytes)) => Ok(bytes),
                Some(Err(why)) => Err(t!("export-pdf-failed", why = why)),
                None => Err(t!("export-no-pdf")),
            },
        };
        let project = self
            .opened
            .as_ref()
            .map_or("", |opened| opened.bundle.project.name.trim());
        let fallback = t!("project-file-stem");
        let stem = if project.is_empty() {
            fallback.as_str()
        } else {
            project
        };
        let name = format!("{stem} - {}.{}", made.name, format.extension());
        match bytes {
            Ok(bytes) => self
                .platform
                .export_file(&name, bytes, format, &self.inbox, ctx),
            Err(why) => self.error = Some(why),
        }
    }

    /// A tap at `point` in the plan while a section line is being placed: its first point, then its second, which
    /// names it and chooses it. Whether the tap was taken.
    pub(super) fn export_tap(&mut self, point: DVec2) -> bool {
        // Only while the window is open: closed, it placed nothing.
        if !self.windows_export_open() {
            self.exporting.placing = None;
            return false;
        }
        let export = &mut self.exporting;
        let Some(points) = &mut export.placing else {
            return false;
        };
        points.push(point);
        if let [from, to] = points[..] {
            export.placing = None;
            if from.distance(to) > 1e-3 {
                let name = t!("export-section", letter = letter(export.lines.len()));
                export.lines.push(SectionLine { name, from, to });
                export.view = View::Section(export.lines.len() - 1);
            }
        }
        true
    }

    /// The section lines in the plan, while the export window is open: each with its name, and arrows to the side it
    /// looks at; the line being placed from its first point.
    pub(super) fn paint_section_lines(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        plan: &PlanView,
    ) {
        if !self.export_open() {
            return;
        }
        let to_pos = |point: DVec2| {
            let offset = plan.to_screen(point.as_vec2());
            rect.center() + egui::vec2(offset.x, offset.y)
        };
        let colour = Color32::from_rgb(200, 40, 40);
        let stroke = Stroke::new(1.5, colour);
        for line in &self.exporting.lines {
            let (a, b) = (to_pos(line.from), to_pos(line.to));
            painter.line_segment([a, b], stroke);
            // The way it looks: to the left of from → to in plan, up the screen's `y` turned.
            let look = (line.to - line.from).normalize_or_zero().perp();
            #[expect(clippy::cast_possible_truncation, reason = "a unit vector")]
            let arrow = egui::vec2(look.x as f32, -look.y as f32) * 14.0;
            for end in [a, b] {
                painter.arrow(end, arrow, stroke);
            }
            painter.text(
                a - arrow * 0.6,
                egui::Align2::CENTER_CENTER,
                &line.name,
                egui::FontId::proportional(13.0),
                colour,
            );
        }
        if let Some([first]) = self.exporting.placing.as_deref() {
            painter.circle_filled(to_pos(*first), 4.0, colour);
        }
    }

    fn export_open(&self) -> bool {
        self.windows_export_open()
    }
}

/// An elevation's name, by the point of the compass its façade faces, as the window and the title block say it.
fn elevation_name(point: Wind) -> String {
    let key = match point {
        Wind::North => "north",
        Wind::NorthEast => "north-east",
        Wind::East => "east",
        Wind::SouthEast => "south-east",
        Wind::South => "south",
        Wind::SouthWest => "south-west",
        Wind::West => "west",
        Wind::NorthWest => "north-west",
    };
    t!("export-elevation", point = key)
}

/// The name of the level at `index` among `project`'s (0 the site), as a title block writes it.
fn level_name(project: &Project, index: usize) -> String {
    match index.checked_sub(1) {
        None => t!("level-site-name"),
        Some(storey) => project
            .storeys
            .get(storey)
            .map_or_else(String::new, |storey| {
                crate::project::storey_name(project, storey)
            }),
    }
}

/// A, B… Z, then AA, AB…
fn letter(index: usize) -> String {
    let alphabet = |k: usize| char::from(b'A' + u8::try_from(k % 26).unwrap_or(0));
    if index < 26 {
        alphabet(index).to_string()
    } else {
        format!("{}{}", alphabet(index / 26 - 1), alphabet(index))
    }
}

/// The sheet painted as printed, the paper's width [`PREVIEW_WIDTH`] points.
fn preview(
    ui: &mut egui::Ui,
    sheet: &Sheet,
    files: Option<&std::collections::BTreeMap<String, Vec<u8>>>,
    textures: &mut crate::painting::Textures,
) {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a paper's size in metres, far inside f32"
    )]
    let size = Vec2::new(sheet.size.x as f32, sheet.size.y as f32);
    let scale = PREVIEW_WIDTH / size.x;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(PREVIEW_WIDTH, size.y * scale),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, Color32::GRAY),
        egui::StrokeKind::Outside,
    );
    let view = PlanView {
        centre: size / 2.0,
        scale,
    };
    // The frame drawn in black, as printed: in a family whose pen is black.
    let mut drawing: Drawing = sheet.view.clone();
    drawing
        .items
        .extend(sheet.frame.iter().map(|primitive| Item {
            family: Family::Cut,
            element: None,
            primitive: primitive.clone(),
            selects: false,
        }));
    let families: BTreeSet<Family> = Family::ALL.into_iter().chain(Family::SECTION).collect();
    // The bundle's files, borrowed: a sheet prints no picture, but the painter takes them.
    let empty = std::collections::BTreeMap::new();
    let files = files.unwrap_or(&empty);
    Painting {
        painter: &painter,
        rect,
        view: &view,
        families: &families,
        selected: &[],
        opacity: 1.0,
        hidden: &BTreeSet::new(),
        walls_see_through: false,
        print: true,
    }
    .paint(&drawing, files, textures);
}

#[cfg(test)]
mod tests {
    #[test]
    fn section_lines_are_lettered() {
        assert_eq!(super::letter(0), "A");
        assert_eq!(super::letter(25), "Z");
        assert_eq!(super::letter(26), "AA");
        assert_eq!(super::letter(27), "AB");
    }
}
