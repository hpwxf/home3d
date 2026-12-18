//! A sheet for print (journal/D-014): a view placed to scale on a paper, with its frame and its title
//! block, as primitives in paper space that every writer paints (the preview, SVG, PDF). Made at export from its
//! layout, never stored (journal/D-003).
//!
//! Paper space is the plan's drawing moved onto the paper: metres on paper, `y` up, the origin at the paper's
//! bottom-left corner; a [`Size::Points`] there is a point on paper (1/72 inch), as it is on screen (journal/D-007).

use std::fmt;

use glam::DVec2;

use crate::model::Level;
use crate::plan::{Anchor, Drawing, Family, Item, Primitive, Shape, Size, Symbols, Triangles};
use crate::units::Angle;

/// A millimetre, metres.
const MM: f64 = 0.001;
/// An output point (1/72 inch), millimetres.
const POINT_MM: f64 = 25.4 / 72.0;
/// The frame's margin on the left, where a sheet is bound or filed (ISO 5457).
const MARGIN_LEFT: f64 = 20.0 * MM;
/// The frame's margin on the other sides.
const MARGIN: f64 = 10.0 * MM;
/// The least space between the view and the frame or the title block.
const PADDING: f64 = 5.0 * MM;
/// The title block's width, at most the frame's.
const TITLE_WIDTH: f64 = 120.0 * MM;
/// The title block's rows, top first: their heights, metres, and their text's height, points.
const TITLE_ROWS: [(f64, f64); 4] = [
    (10.0 * MM, 12.0),
    (7.0 * MM, 10.0),
    (7.0 * MM, 9.0),
    (6.0 * MM, 8.0),
];
/// The space a cell keeps on each side of its text.
const CELL_PADDING: f64 = 1.5 * MM;
/// The north arrow's half length.
const NORTH_ARROW: f64 = 6.0 * MM;
/// How far the façades' chained dimensions stand from the walls, and their rows from each other, on paper.
const DIMENSION_ROWS: f64 = 8.0 * MM;
/// The frame's pen, millimetres.
const FRAME_PEN: f64 = 0.5;
/// The title block's inner lines' pen, millimetres.
const CELL_PEN: f64 = 0.25;

/// A paper size of the ISO 216 A series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paper {
    /// 210 × 297 mm.
    A4,
    /// 297 × 420 mm.
    A3,
    /// 420 × 594 mm.
    A2,
    /// 594 × 841 mm.
    A1,
}

impl Paper {
    /// Every paper, smallest first.
    pub const ALL: [Paper; 4] = [Paper::A4, Paper::A3, Paper::A2, Paper::A1];

    /// Its width and height upright (portrait), metres.
    #[must_use]
    pub fn size(self) -> DVec2 {
        let (width, height) = match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A2 => (420.0, 594.0),
            Paper::A1 => (594.0, 841.0),
        };
        DVec2::new(width, height) * MM
    }

    /// Its name, as printed on its box: `A4`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
            Paper::A1 => "A1",
        }
    }
}

/// Which way a paper is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// Upright: its short side at the bottom.
    Portrait,
    /// On its side: its long side at the bottom.
    Landscape,
}

/// A scale, 1:`n`: a length on paper is the length it draws divided by `n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scale(u32);

impl Scale {
    /// The scales a house is drawn at: details, plans of rooms, plans of storeys, the site.
    pub const USUAL: [Scale; 4] = [Scale(20), Scale(50), Scale(100), Scale(200)];

    /// 1:`denominator`; `None` for 0.
    #[must_use]
    pub fn new(denominator: u32) -> Option<Self> {
        (denominator > 0).then_some(Scale(denominator))
    }

    /// The `n` of 1:`n`.
    #[must_use]
    pub fn denominator(self) -> u32 {
        self.0
    }

    /// How many metres on paper a metre of the model takes.
    fn ratio(self) -> f64 {
        1.0 / f64::from(self.0)
    }
}

impl fmt::Display for Scale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "1:{}", self.0)
    }
}

/// How a sheet is laid out: what the export chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// The paper.
    pub paper: Paper,
    /// Which way it is turned.
    pub orientation: Orientation,
    /// The view's scale.
    pub scale: Scale,
}

impl Layout {
    /// The paper's width and height as turned, metres.
    #[must_use]
    pub fn size(&self) -> DVec2 {
        let upright = self.paper.size();
        match self.orientation {
            Orientation::Portrait => upright,
            Orientation::Landscape => DVec2::new(upright.y, upright.x),
        }
    }
}

/// What the title block says, besides the scale, which the sheet writes itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Title {
    /// The project's name.
    pub project: String,
    /// What the view is: `Plan`, `Section A`…
    pub view: String,
    /// The level the view shows, empty for none.
    pub level: String,
    /// The date the sheet is made, as the caller writes it (the core knows no clock).
    pub date: String,
    /// The build that made it (journal/D-012), empty for none.
    pub build: String,
}

/// A sheet: its paper's size, its view in paper space and its frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// The paper's width and height as turned, metres.
    pub size: DVec2,
    /// The view's scale.
    pub scale: Scale,
    /// The view moved onto the paper, its widths given by the print style ([`pen`]), its families kept so that a
    /// writer takes each item's ink and fill from them; only the families printed ([`printed`]).
    pub view: Drawing,
    /// The frame, the title block and the north arrow, in black.
    pub frame: Vec<Primitive>,
}

/// Why a view cannot be put on a sheet.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SheetError {
    /// The view, at its scale, is larger than the room the paper leaves it.
    #[error(
        "at {scale} the view needs {:.0} × {:.0} mm, the paper leaves it {:.0} × {:.0} mm",
        .needed.x / MM, .needed.y / MM, .room.x / MM, .room.y / MM
    )]
    TooLarge {
        /// The scale asked for.
        scale: Scale,
        /// The view's width and height on paper, metres.
        needed: DVec2,
        /// The room the paper leaves it, metres.
        room: DVec2,
    },
}

/// How a family prints (journal/D-014): the pens of ISO 128, apart from the screen's colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pen {
    /// The width of a line the screen draws a point wide (a hairline), millimetres; a line twice as wide on screen
    /// prints twice as wide.
    pub width: f64,
    /// The grey a fill prints in, from 0 (black) to 1 (white); `None` for no fill.
    pub fill: Option<f64>,
    /// The grey of its lines and texts.
    pub ink: f64,
}

/// Whether a family prints: not the underlays (pictures of the old plans) nor the identifiers (for pointing at an
/// element on screen).
#[must_use]
pub fn printed(family: Family) -> bool {
    !matches!(family, Family::Underlays | Family::Identifiers)
}

/// How `family` prints: what a plan cuts (the walls) heavy and filled black (poché), what lies under the cut thinner,
/// what is written thinnest; everything in black.
#[must_use]
pub fn pen(family: Family) -> Pen {
    let (width, fill) = match family {
        Family::Walls | Family::Cut => (0.5, Some(0.0)),
        Family::CutSlab => (0.35, Some(0.6)),
        Family::Beyond => (0.18, Some(1.0)),
        Family::Openings | Family::Stairs | Family::SlabOpenings | Family::Roofs => (0.18, None),
        Family::Rooms
        | Family::Objects
        | Family::Dimensions
        | Family::Texts
        | Family::Underlays
        | Family::Identifiers => (0.13, None),
    };
    Pen {
        width,
        fill,
        ink: 0.0,
    }
}

/// The solids a section or an elevation of `project` draws: every storey's, and the site's (its fences, its trees,
/// its cars, which may stand far before or beyond the house) when `site` says so.
fn solids(
    project: &crate::model::Project,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
    library: &crate::library::Library,
    site: bool,
) -> Vec<crate::solid::Solids> {
    // The site is the first level (`Project::levels`), the storeys after it.
    let first = usize::from(!site);
    (first..project.levels().count())
        .filter_map(|index| crate::solid::level_at(project, index, files, library))
        .collect()
}

/// The section of `project` by `plane` as printed: [`crate::section::drawing`] of the solids `solid::project` derives,
/// with `files` (the bundle's) and `library` for the meshes, the site's with them when `site` says so.
#[must_use]
pub fn section_drawing(
    project: &crate::model::Project,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
    library: &crate::library::Library,
    plane: &crate::section::CutPlane,
    site: bool,
) -> Drawing {
    crate::section::drawing(project, &solids(project, files, library, site), plane)
}

/// The elevation of `project` looking along `look` as printed: [`crate::section::elevation`], as
/// [`section_drawing`] takes its solids.
#[must_use]
pub fn elevation_drawing(
    project: &crate::model::Project,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
    library: &crate::library::Library,
    look: DVec2,
    site: bool,
) -> Drawing {
    crate::section::elevation(project, &solids(project, files, library, site), look)
}

/// The roof plan of `project` as printed: [`crate::roof_plan::drawing`], the tops of its roofs seen from above (journal/
/// D-014, R-new-roofplan); its north is the project's, as a plan's.
#[must_use]
pub fn roof_plan_drawing(project: &crate::model::Project) -> Drawing {
    crate::roof_plan::drawing(project)
}

/// A level's plan as printed at `scale`: its drawing, its doors and windows in the convention `symbols`, and the
/// façades' chained dimensions, their rows the same distance apart on paper at every scale. Its words and numbers (the areas, the dimensions) are in the thread's language (`h3d_l10n::install`), English
/// where none is installed: a caller keeping the drawing draws it again when the language changes.
#[must_use]
pub fn plan_drawing(level: &Level, symbols: Symbols, scale: Scale) -> Drawing {
    let mut drawing = crate::plan::drawing(level, symbols);
    crate::plan::facade_dimensions(&mut drawing, level, DIMENSION_ROWS / scale.ratio());
    drawing
}

/// A level's plan, `drawing`, on a sheet laid out as `layout`, north (counter-clockwise from the plan's `+y`) shown
/// by an arrow beside the title block: [`view`] with its north. The title block's words (Level, Scale) are in the
/// thread's language (`h3d_l10n::install`), English where none is installed.
///
/// # Errors
///
/// [`SheetError::TooLarge`] when the view does not fit.
pub fn plan(
    drawing: &Drawing,
    layout: Layout,
    north: Angle,
    title: &Title,
) -> Result<Sheet, SheetError> {
    view(drawing, layout, Some(north), title)
}

/// A view, `drawing` (a plan, a section), on a sheet laid out as `layout`, its north shown by an arrow beside the
/// title block when it has one (a plan; a section has none). The view is centred in the room the frame and the title
/// block leave it; a view too large for it at its scale is refused, saying by how much. Only the families [`printed`]
/// are put on it.
///
/// # Errors
///
/// [`SheetError::TooLarge`] when the view does not fit.
pub fn view(
    drawing: &Drawing,
    layout: Layout,
    north: Option<Angle>,
    title: &Title,
) -> Result<Sheet, SheetError> {
    let size = layout.size();
    let frame_low = DVec2::new(MARGIN_LEFT, MARGIN);
    let frame_high = size - DVec2::splat(MARGIN);
    let title_height: f64 = TITLE_ROWS.iter().map(|(height, _)| height).sum();
    let room_low = frame_low + DVec2::new(PADDING, title_height + PADDING);
    let room_high = frame_high - DVec2::splat(PADDING);
    let room = room_high - room_low;

    let items: Vec<&Item> = drawing
        .items
        .iter()
        .filter(|item| printed(item.family))
        .collect();
    let bounds = items
        .iter()
        .flat_map(|item| extent(&item.primitive))
        .fold(None, |bounds, p| match bounds {
            None => Some((p, p)),
            Some((low, high)) => Some((DVec2::min(low, p), DVec2::max(high, p))),
        });
    let (low, high) = bounds.unwrap_or((DVec2::ZERO, DVec2::ZERO));
    let ratio = layout.scale.ratio();
    let needed = (high - low) * ratio;
    if needed.x > room.x || needed.y > room.y {
        return Err(SheetError::TooLarge {
            scale: layout.scale,
            needed,
            room,
        });
    }
    let place = Place {
        from: (low + high) / 2.0,
        to: (room_low + room_high) / 2.0,
        ratio,
    };
    let view = Drawing {
        items: items
            .into_iter()
            .map(|item| Item {
                primitive: place.primitive(&item.primitive, pen(item.family).width),
                ..item.clone()
            })
            .collect(),
    };

    let mut frame = vec![rectangle(frame_low, frame_high, FRAME_PEN)];
    title_block(
        &mut frame,
        frame_low,
        frame_high,
        title_height,
        title,
        layout.scale,
    );
    if let Some(north) = north {
        let block_left = (frame_high.x - TITLE_WIDTH).max(frame_low.x);
        north_arrow(
            &mut frame,
            DVec2::new(
                block_left - NORTH_ARROW * 2.0,
                frame_low.y + title_height / 2.0,
            ),
            north,
        );
    }
    Ok(Sheet {
        size,
        scale: layout.scale,
        view,
        frame,
    })
}

/// The points that bound a primitive in the plan: [`Primitive::points`], and for a text sized in metres (a free
/// text), which runs on with the plan, the corners of the box its letters take, estimated. A text in points is
/// counted by its anchor: its size on paper is the same at every scale, a label's within what it names.
fn extent(primitive: &Primitive) -> Vec<DVec2> {
    if let Primitive::Text {
        at,
        text,
        height: Size::Metres(height),
        rotation,
        anchor,
    } = primitive
        && let Some((centre, half, along)) =
            crate::plan::drawing::text_box(*at, text, *height, rotation.in_radians(), *anchor)
    {
        let across = along.perp();
        return [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .map(|(x, y)| centre + along * half.x * x + across * half.y * y)
            .collect();
    }
    primitive.points()
}

/// The move from the plan onto the paper: `from` (plan) lands on `to` (paper), lengths times `ratio`.
struct Place {
    from: DVec2,
    to: DVec2,
    ratio: f64,
}

impl Place {
    fn point(&self, p: DVec2) -> DVec2 {
        (p - self.from) * self.ratio + self.to
    }

    fn points(&self, points: &[DVec2]) -> Vec<DVec2> {
        points.iter().map(|&p| self.point(p)).collect()
    }

    /// A text's height or a dimension: metres of the plan scaled down, points kept.
    fn size(&self, size: Size) -> Size {
        match size {
            Size::Metres(metres) => Size::Metres(metres * self.ratio),
            Size::Points(points) => Size::Points(points),
        }
    }

    /// A line's width: metres of the plan scaled down; a width in points, which the screen gives a hairline (one
    /// point) or a heavier line, printed as that many of the family's pen.
    fn width(&self, width: Size, pen: f64) -> Size {
        match width {
            Size::Metres(metres) => Size::Metres(metres * self.ratio),
            Size::Points(points) => Size::Points(points * pen / POINT_MM),
        }
    }

    fn primitive(&self, primitive: &Primitive, pen: f64) -> Primitive {
        match primitive {
            Primitive::Fill { shape, triangles } => Primitive::Fill {
                shape: Shape {
                    outline: self.points(&shape.outline),
                    holes: shape.holes.iter().map(|hole| self.points(hole)).collect(),
                },
                triangles: Triangles {
                    points: self.points(&triangles.points),
                    indices: triangles.indices.clone(),
                },
            },
            Primitive::Line {
                points,
                closed,
                width,
                dashed,
            } => Primitive::Line {
                points: self.points(points),
                closed: *closed,
                width: self.width(*width, pen),
                dashed: *dashed,
            },
            Primitive::Arc {
                centre,
                radius,
                start,
                sweep,
                width,
            } => Primitive::Arc {
                centre: self.point(*centre),
                radius: radius * self.ratio,
                start: *start,
                sweep: *sweep,
                width: self.width(*width, pen),
            },
            Primitive::Text {
                at,
                text,
                height,
                rotation,
                anchor,
            } => Primitive::Text {
                at: self.point(*at),
                text: text.clone(),
                height: self.size(*height),
                rotation: *rotation,
                anchor: *anchor,
            },
            Primitive::Image {
                file,
                centre,
                size,
                rotation,
                opacity,
            } => Primitive::Image {
                file: file.clone(),
                centre: self.point(*centre),
                size: *size * self.ratio,
                rotation: *rotation,
                opacity: *opacity,
            },
        }
    }
}

/// A pen's width as a line's, in points on paper.
fn pen_width(millimetres: f64) -> Size {
    Size::Points(millimetres / POINT_MM)
}

fn rectangle(low: DVec2, high: DVec2, pen: f64) -> Primitive {
    Primitive::line(
        vec![
            low,
            DVec2::new(high.x, low.y),
            high,
            DVec2::new(low.x, high.y),
        ],
        true,
        pen_width(pen),
    )
}

/// The title block in the frame's bottom right corner, its rows top first: the project; the view; the level and the
/// scale; the date and the build.
fn title_block(
    frame: &mut Vec<Primitive>,
    frame_low: DVec2,
    frame_high: DVec2,
    height: f64,
    title: &Title,
    scale: Scale,
) {
    let left = (frame_high.x - TITLE_WIDTH).max(frame_low.x);
    let right = frame_high.x;
    frame.push(rectangle(
        DVec2::new(left, frame_low.y),
        DVec2::new(right, frame_low.y + height),
        FRAME_PEN,
    ));
    let level = if title.level.is_empty() {
        String::new()
    } else {
        h3d_l10n::t!("drawing-level", level = title.level.as_str())
    };
    let rows: [Vec<String>; 4] = [
        vec![title.project.clone()],
        vec![title.view.clone()],
        vec![
            level,
            h3d_l10n::t!("drawing-scale", denominator = scale.denominator()),
        ],
        vec![title.date.clone(), title.build.clone()],
    ];
    let mut top = frame_low.y + height;
    for (k, ((row_height, text_height), cells)) in TITLE_ROWS.iter().zip(rows).enumerate() {
        let bottom = top - row_height;
        if k + 1 < TITLE_ROWS.len() {
            frame.push(Primitive::line(
                vec![DVec2::new(left, bottom), DVec2::new(right, bottom)],
                false,
                pen_width(CELL_PEN),
            ));
        }
        let count = f64::from(u32::try_from(cells.len()).unwrap_or(1));
        let width = (right - left) / count;
        for (i, text) in cells.into_iter().enumerate() {
            let cell_left = left + width * f64::from(u32::try_from(i).unwrap_or(0));
            if i > 0 {
                frame.push(Primitive::line(
                    vec![DVec2::new(cell_left, bottom), DVec2::new(cell_left, top)],
                    false,
                    pen_width(CELL_PEN),
                ));
            }
            let text = fitted(&text, *text_height, width - 2.0 * CELL_PADDING);
            if !text.is_empty() {
                frame.push(Primitive::Text {
                    at: DVec2::new(cell_left + width / 2.0, f64::midpoint(top, bottom)),
                    text,
                    height: Size::Points(*text_height),
                    rotation: Angle::ZERO,
                    anchor: Anchor::Centre,
                });
            }
        }
        top = bottom;
    }
}

/// `text` as long as fits in `width` metres at `height` points, cut with an ellipsis; the width estimated as the
/// plan's texts are (the core knows no font, journal/D-007).
fn fitted(text: &str, height: f64, width: f64) -> String {
    let fits = |text: &str| crate::plan::drawing::ems(text) * height * POINT_MM * MM <= width;
    if fits(text) {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let cut: String = chars.iter().collect::<String>().trim_end().to_owned() + "…";
        if fits(&cut) {
            return cut;
        }
    }
    String::new()
}

/// An arrow pointing north, `N` at its head, centred on `centre`.
fn north_arrow(frame: &mut Vec<Primitive>, centre: DVec2, north: Angle) {
    let up = DVec2::from_angle(north.in_radians() + std::f64::consts::FRAC_PI_2);
    let across = up.perp();
    let (tail, head) = (centre - up * NORTH_ARROW, centre + up * NORTH_ARROW);
    frame.push(Primitive::line(
        vec![tail, head],
        false,
        pen_width(CELL_PEN),
    ));
    let barb = NORTH_ARROW * 0.4;
    frame.push(Primitive::fill(Shape {
        outline: vec![
            head,
            head - up * barb * 1.5 + across * barb / 2.0,
            head - up * barb * 1.5 - across * barb / 2.0,
        ],
        holes: Vec::new(),
    }));
    frame.push(Primitive::Text {
        at: head + up * 3.0 * MM,
        text: "N".to_owned(),
        height: Size::Points(10.0),
        rotation: Angle::ZERO,
        anchor: Anchor::Centre,
    });
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::{Layout, Orientation, Paper, Scale, SheetError, Title, plan};
    use crate::Id;
    use crate::model::{Level, Wall, WallMaterials};
    use crate::plan::{self, Family, Primitive, Symbols};
    use crate::units::{Angle, Length};

    fn wall(id: u128, start: [f64; 2], end: [f64; 2]) -> Wall {
        Wall {
            id: Id::from_u128(id),
            start: start.into(),
            end: end.into(),
            thickness: Length::metres(0.2),
            height_start: Length::metres(2.5),
            height_end: Length::metres(2.5),
            materials: WallMaterials::default(),
            apex: None,
            closes: None,
            roof: None,
        }
    }

    fn a4(scale: u32) -> Layout {
        Layout {
            paper: Paper::A4,
            orientation: Orientation::Portrait,
            scale: Scale::new(scale).expect("a scale above 0"),
        }
    }

    fn title() -> Title {
        Title {
            project: "Sample house".to_owned(),
            view: "Plan".to_owned(),
            level: "Ground floor".to_owned(),
            date: "2026-12-10".to_owned(),
            build: String::new(),
        }
    }

    fn texts(primitives: &[Primitive]) -> Vec<String> {
        primitives
            .iter()
            .filter_map(|primitive| match primitive {
                Primitive::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_wall_of_4_m_measures_40_mm_on_a_sheet_at_1_100() {
        let level = Level {
            walls: vec![wall(1, [0.0, 0.0], [4.0, 0.0])],
            ..Level::default()
        };
        let drawing = plan::drawing(&level, Symbols::French);
        let sheet = plan(&drawing, a4(100), Angle::ZERO, &title()).expect("a wall fits on A4");
        let fill = sheet
            .view
            .items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Fill { shape, .. } if item.family == Family::Walls => Some(shape),
                _ => None,
            })
            .expect("the wall is filled");
        let (low, high) = fill.outline.iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(low, high), &p| (low.min(p), high.max(p)),
        );
        let size = high - low;
        assert!((size.x - 0.040).abs() < 1e-9, "{} m on paper", size.x);
        assert!((size.y - 0.002).abs() < 1e-9, "{} m on paper", size.y);
        // Within the paper.
        assert!(low.x > 0.0 && low.y > 0.0 && high.x < sheet.size.x && high.y < sheet.size.y);
    }

    #[test]
    fn a_view_too_large_for_its_paper_is_refused() {
        let level = Level {
            walls: vec![wall(1, [0.0, 0.0], [40.0, 0.0])],
            ..Level::default()
        };
        let drawing = plan::drawing(&level, Symbols::French);
        let refused = plan(&drawing, a4(100), Angle::ZERO, &title());
        let Err(error @ SheetError::TooLarge { needed, .. }) = refused else {
            panic!("40 m at 1:100 does not fit on A4: {refused:?}");
        };
        assert!((needed.x - 0.4).abs() < 1e-9, "{needed}");
        let message = error.to_string();
        assert!(message.contains("1:100"), "{message}");
        assert!(message.contains("400 ×"), "{message}");
        // At 1:500, it does.
        assert!(plan(&drawing, a4(500), Angle::ZERO, &title()).is_ok());
    }

    #[test]
    fn the_title_block_names_the_level_and_the_scale() {
        let level = Level {
            walls: vec![wall(1, [0.0, 0.0], [4.0, 0.0])],
            ..Level::default()
        };
        let drawing = plan::drawing(&level, Symbols::French);
        let sheet = plan(&drawing, a4(50), Angle::ZERO, &title()).expect("a wall fits on A4");
        let texts = texts(&sheet.frame);
        for expected in [
            "Sample house",
            "Plan",
            "Level: Ground floor",
            "Scale 1:50",
            "2026-12-10",
            "N",
        ] {
            assert!(
                texts.iter().any(|text| text == expected),
                "{expected} in {texts:?}"
            );
        }
    }

    #[test]
    fn the_facades_rows_stand_8_mm_apart_on_paper() {
        let level = Level {
            walls: vec![wall(1, [0.0, 0.0], [4.0, 0.0])],
            ..Level::default()
        };
        for scale in [50, 100] {
            let drawing =
                super::plan_drawing(&level, Symbols::French, Scale::new(scale).expect("above 0"));
            let sheet =
                plan(&drawing, a4(scale), Angle::ZERO, &title()).expect("a wall fits on A4");
            let wall_top = sheet
                .view
                .items
                .iter()
                .filter(|item| item.family == Family::Walls)
                .flat_map(|item| item.primitive.points())
                .map(|p| p.y)
                .fold(f64::NEG_INFINITY, f64::max);
            // The lone wall's two long sides are façades: the one above it, its value written on its line.
            let above = sheet
                .view
                .items
                .iter()
                .filter(|item| item.family == Family::Dimensions)
                .filter_map(|item| match &item.primitive {
                    Primitive::Text { at, .. } => Some(at.y),
                    _ => None,
                })
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                (above - wall_top - 0.008).abs() < 1e-6,
                "1:{scale}: {} mm",
                (above - wall_top) * 1000.0
            );
        }
    }

    /// Where `drawing` draws `element`: its first and last item.
    fn drawn(drawing: &crate::plan::Drawing, element: crate::Id) -> (usize, usize) {
        let at: Vec<usize> = drawing
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.element == Some(element))
            .map(|(k, _)| k)
            .collect();
        (at[0], at[at.len() - 1])
    }

    #[test]
    fn an_eave_before_a_wall_is_drawn_over_it() {
        let bundle = crate::sample::bundle();
        let project = &bundle.project;
        let library = crate::library::Library::default();
        let drawing = super::elevation_drawing(
            project,
            &bundle.files,
            &library,
            DVec2::new(0.0, 1.0),
            false,
        );
        let upper = &project.storeys[1].level;
        // The first floor's south wall, and its roof, whose eave stands before it and over its top.
        let (wall, roof) = (upper.walls[0].id, upper.roofs[0].id);
        // The roof's last faces drawn, its south slope's (its eave the nearest of all), after the wall's: the north
        // slope's underside, behind, may come before.
        let (_, wall_last) = drawn(&drawing, wall);
        let (_, roof_last) = drawn(&drawing, roof);
        assert!(
            roof_last > wall_last,
            "the roof until {roof_last}, the wall until {wall_last}"
        );
    }

    #[test]
    fn the_site_is_drawn_only_when_asked() {
        let bundle = crate::sample::bundle();
        let project = &bundle.project;
        let library = crate::library::Library::default();
        let car = project.site.objects[0].id;
        for site in [false, true] {
            let drawing = super::elevation_drawing(
                project,
                &bundle.files,
                &library,
                DVec2::new(0.0, 1.0),
                site,
            );
            let drawn = drawing.items.iter().any(|item| item.element == Some(car));
            assert_eq!(drawn, site, "with the site: {site}");
        }
    }

    #[test]
    fn a_long_project_name_is_cut_to_its_cell() {
        let level = Level::default();
        let drawing = plan::drawing(&level, Symbols::French);
        let long = Title {
            project: "A project whose name runs on far longer than any title block could ever hold"
                .to_owned(),
            ..title()
        };
        let sheet = plan(&drawing, a4(100), Angle::ZERO, &long).expect("an empty view fits");
        let name = texts(&sheet.frame)
            .into_iter()
            .find(|text| text.starts_with("A project"))
            .expect("the name, cut");
        assert!(name.ends_with('…'), "{name}");
        assert!(
            name.chars().count() < long.project.chars().count(),
            "{name}"
        );
    }

    #[test]
    fn a_free_text_running_past_the_plan_counts_in_the_view_s_size() {
        let mut drawing = plan::drawing(
            &Level {
                walls: vec![wall(1, [0.0, 0.0], [4.0, 0.0])],
                ..Level::default()
            },
            Symbols::French,
        );
        // Two hundred letters 0.3 m high: about 36 m long, 360 mm at 1:100, past A4's 170 mm.
        drawing.items.push(plan::Item {
            family: Family::Texts,
            element: None,
            primitive: Primitive::Text {
                at: DVec2::new(2.0, 0.0),
                text: "x".repeat(200),
                height: plan::Size::Metres(0.3),
                rotation: Angle::ZERO,
                anchor: plan::Anchor::Centre,
            },
            selects: true,
        });
        let refused = plan(&drawing, a4(100), Angle::ZERO, &title());
        assert!(
            matches!(refused, Err(SheetError::TooLarge { needed, .. }) if needed.x > 0.3),
            "{refused:?}"
        );
    }

    #[test]
    fn the_north_arrow_points_north() {
        let drawing = plan::drawing(&Level::default(), Symbols::French);
        // North a quarter turn counter-clockwise from the plan's `+y`: towards `-x`.
        let sheet =
            plan(&drawing, a4(100), Angle::degrees(90.0), &title()).expect("an empty view fits");
        let head = sheet
            .frame
            .iter()
            .find_map(|primitive| match primitive {
                Primitive::Fill { shape, .. } => Some(shape.outline[0]),
                _ => None,
            })
            .expect("the arrow's head");
        let letter = sheet
            .frame
            .iter()
            .find_map(|primitive| match primitive {
                Primitive::Text { at, text, .. } if text == "N" => Some(*at),
                _ => None,
            })
            .expect("its N");
        let tail = sheet
            .frame
            .iter()
            .find_map(|primitive| match primitive {
                Primitive::Line { points, .. } if points.len() == 2 && points[1] == head => {
                    Some(points[0])
                }
                _ => None,
            })
            .expect("its shaft, ending at the head");
        assert!(
            head.x < tail.x && (head.y - tail.y).abs() < 1e-9,
            "{tail} → {head}"
        );
        assert!(letter.x < head.x, "N at {letter}, past the head {head}");
    }

    #[test]
    fn identifiers_and_underlays_are_not_printed() {
        let mut drawing = plan::drawing(
            &Level {
                walls: vec![wall(1, [0.0, 0.0], [4.0, 0.0])],
                ..Level::default()
            },
            Symbols::French,
        );
        drawing.items.push(plan::Item {
            family: Family::Identifiers,
            element: None,
            primitive: Primitive::line(
                vec![DVec2::ZERO, DVec2::new(100.0, 0.0)],
                false,
                plan::Size::Points(1.0),
            ),
            selects: false,
        });
        drawing.items.push(plan::Item {
            family: Family::Underlays,
            element: None,
            primitive: Primitive::Image {
                file: "plan.png".to_owned(),
                centre: DVec2::new(-500.0, 0.0),
                size: DVec2::new(30.0, 20.0),
                rotation: Angle::ZERO,
                opacity: 1.0,
            },
            selects: false,
        });
        let sheet = plan(&drawing, a4(100), Angle::ZERO, &title())
            .expect("an identifier or an underlay left out does not count in the view's size");
        assert!(
            sheet
                .view
                .items
                .iter()
                .all(|item| super::printed(item.family))
        );
    }
}
