//! A sheet as PDF (journal/D-new-drawings), written with `krilla`: a page of the paper's size, in points with `y`
//! down as `krilla`'s page has it, each family in the ink and the fill of the print style (`h3d_core::sheet::pen`),
//! the frame in black. The texts are in Ubuntu Light, the font egui draws with (`epaint_default_fonts`), subset and
//! embedded, so that the paper looks as the preview and needs no font of the reader's.
//!
//! Pictures (the underlays) are not written: the sheet prints none.

use glam::DVec2;
use h3d_core::plan::{Primitive, Size};
use h3d_core::sheet::{Sheet, pen};
use krilla::Document;
use krilla::color::luma;
use krilla::geom::{PathBuilder, Point, Transform};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use skrifa::MetadataProvider as _;
use skrifa::instance::LocationRef;

use crate::paper::{POINT_MM, baselines, millimetres};

/// A metre on paper, points.
const POINTS_A_METRE: f64 = 1000.0 / POINT_MM;
/// A dashed line's dash and gap, millimetres, as the SVG's.
const DASH: (f64, f64) = (2.0, 1.0);
/// The stroke round a fill, in its colour, millimetres, as the SVG's.
const SEAM: f64 = 0.1;
/// The font the texts are written in.
const FONT: &[u8] = epaint_default_fonts::UBUNTU_LIGHT;

/// Why a sheet cannot be written as PDF.
#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    /// The sheet's size is no page's: not above zero. A page larger than a PDF allows is `krilla`'s refusal
    /// ([`PdfError::Krilla`]).
    #[error("a sheet of {width} × {height} m is no page")]
    Page {
        /// Its width, metres.
        width: f64,
        /// Its height, metres.
        height: f64,
    },
    /// The embedded font could not be read: a bug of the build. Its cause when `skrifa` gives one (`krilla` gives
    /// none).
    #[error("the embedded font cannot be read")]
    Font(#[source] Option<skrifa::raw::ReadError>),
    /// `krilla` refused the document.
    #[error("cannot write the PDF")]
    Krilla(#[from] krilla::error::KrillaError),
}

/// `sheet` as a PDF document of one page.
///
/// # Errors
///
/// [`PdfError::Page`] for a sheet of no size, [`PdfError::Font`] if the embedded font cannot be read (a bug of the
/// build), [`PdfError::Krilla`] when the document cannot be written.
pub fn write(sheet: &Sheet) -> Result<Vec<u8>, PdfError> {
    let page_size = sheet.size * POINTS_A_METRE;
    let settings =
        PageSettings::from_wh(to_f32(page_size.x), to_f32(page_size.y)).ok_or(PdfError::Page {
            width: sheet.size.x,
            height: sheet.size.y,
        })?;
    let face = Face::new()?;
    let paper = Paper {
        height: sheet.size.y,
        face: &face,
    };
    let mut document = Document::new();
    let mut page = document.start_page_with(settings);
    let mut surface = page.surface();
    for item in &sheet.view.items {
        let pen = pen(item.family);
        paper.primitive(&mut surface, &item.primitive, pen.ink, pen.fill);
    }
    for primitive in &sheet.frame {
        paper.primitive(&mut surface, primitive, 0.0, Some(0.0));
    }
    surface.finish();
    page.finish();
    Ok(document.finish()?)
}

/// The font, for `krilla` to embed and for us to find its glyphs and their advances.
struct Face {
    font: Font,
    skrifa: skrifa::FontRef<'static>,
    units_per_em: f32,
}

impl Face {
    fn new() -> Result<Self, PdfError> {
        let font = Font::new(krilla::Data::from(FONT), 0).ok_or(PdfError::Font(None))?;
        let skrifa = skrifa::FontRef::new(FONT).map_err(|error| PdfError::Font(Some(error)))?;
        let units_per_em = f32::from(
            skrifa
                .metrics(skrifa::instance::Size::unscaled(), LocationRef::default())
                .units_per_em,
        );
        Ok(Face {
            font,
            skrifa,
            units_per_em,
        })
    }

    /// The glyphs of `line`, one a character (no shaping: a plan's labels are Latin), and its width in ems.
    fn glyphs(&self, line: &str) -> (Vec<KrillaGlyph>, f32) {
        let charmap = self.skrifa.charmap();
        let metrics = self
            .skrifa
            .glyph_metrics(skrifa::instance::Size::unscaled(), LocationRef::default());
        let mut width = 0.0;
        let glyphs = line
            .char_indices()
            .map(|(index, c)| {
                let glyph = charmap.map(c).unwrap_or(skrifa::GlyphId::NOTDEF);
                let advance = metrics.advance_width(glyph).unwrap_or(0.0) / self.units_per_em;
                width += advance;
                KrillaGlyph {
                    glyph_id: GlyphId::new(glyph.to_u32()),
                    text_range: index..index + c.len_utf8(),
                    x_advance: advance,
                    x_offset: 0.0,
                    y_offset: 0.0,
                    y_advance: 0.0,
                    location: None,
                }
            })
            .collect();
        (glyphs, width)
    }
}

/// Paper space (metres, `y` up) to the page's (points, `y` down).
struct Paper<'a> {
    height: f64,
    face: &'a Face,
}

impl Paper<'_> {
    fn point(&self, p: DVec2) -> (f32, f32) {
        (
            to_f32(p.x * POINTS_A_METRE),
            to_f32((self.height - p.y) * POINTS_A_METRE),
        )
    }

    fn primitive(
        &self,
        surface: &mut Surface<'_>,
        primitive: &Primitive,
        ink: f64,
        fill: Option<f64>,
    ) {
        match primitive {
            Primitive::Fill { shape, .. } => {
                // A fill with no fill of its family's (a room's floor) prints nothing: its outline is a line of its own.
                let Some(fill) = fill else {
                    return;
                };
                let mut path = PathBuilder::new();
                for contour in shape.contours() {
                    self.polyline(&mut path, contour, true);
                }
                surface.set_fill(Some(Fill {
                    paint: grey(fill).into(),
                    opacity: NormalizedF32::ONE,
                    rule: FillRule::EvenOdd,
                }));
                // Stroked in its own colour, a hair wide: neighbours' fills meet without a seam.
                surface.set_stroke(Some(stroke(fill, SEAM, false)));
                if let Some(path) = path.finish() {
                    surface.draw_path(&path);
                }
            }
            Primitive::Line {
                points,
                closed,
                width,
                dashed,
            } => {
                let mut path = PathBuilder::new();
                self.polyline(&mut path, points, *closed);
                stroke_path(surface, path, ink, *width, *dashed);
            }
            Primitive::Arc {
                centre,
                radius,
                start,
                sweep,
                width,
            } => {
                let mut path = PathBuilder::new();
                self.arc(
                    &mut path,
                    *centre,
                    *radius,
                    start.in_radians(),
                    sweep.in_radians(),
                );
                stroke_path(surface, path, ink, *width, false);
            }
            Primitive::Text { .. } => self.text(surface, primitive, ink),
            Primitive::Image { .. } => {}
        }
    }

    fn polyline(&self, path: &mut PathBuilder, points: &[DVec2], closed: bool) {
        for (i, &p) in points.iter().enumerate() {
            let (x, y) = self.point(p);
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        if closed {
            path.close();
        }
    }

    fn arc(&self, path: &mut PathBuilder, centre: DVec2, radius: f64, start: f64, sweep: f64) {
        let pieces = arc_pieces(centre, radius, start, sweep);
        if let Some([first, ..]) = pieces.first() {
            let (x, y) = self.point(*first);
            path.move_to(x, y);
        }
        for [_, control_from, control_to, to] in pieces {
            let ((x1, y1), (x2, y2), (x, y)) = (
                self.point(control_from),
                self.point(control_to),
                self.point(to),
            );
            path.cubic_to(x1, y1, x2, y2, x, y);
        }
    }

    /// Lines of text, centred on their anchor and sitting on it as the plan's texts do, turned as they are.
    fn text(&self, surface: &mut Surface<'_>, primitive: &Primitive, ink: f64) {
        let Primitive::Text {
            at,
            text,
            height,
            rotation,
            anchor,
        } = primitive
        else {
            return;
        };
        let size = millimetres(*height) / POINT_MM;
        let lines: Vec<&str> = text.split('\n').collect();
        let (x, y) = self.point(*at);
        let [sx, ky, kx, sy] = turned(rotation.in_radians());
        surface.set_fill(Some(Fill {
            paint: grey(ink).into(),
            opacity: NormalizedF32::ONE,
            rule: FillRule::NonZero,
        }));
        surface.set_stroke(None);
        surface.push_transform(&Transform::from_row(sx, ky, kx, sy, x, y));
        for (line, baseline) in lines.iter().zip(baselines(lines.len(), size, *anchor, 1.0)) {
            let (glyphs, width) = self.face.glyphs(line);
            let size = to_f32(size);
            surface.draw_glyphs(
                Point::from_xy(-width * size / 2.0, to_f32(baseline)),
                &glyphs,
                self.face.font.clone(),
                line,
                size,
                false,
            );
        }
        surface.pop();
    }
}

/// An arc as cubic Bézier curves of at most a quarter turn each (a PDF has no arc), counter-clockwise from `start`
/// by `sweep` when positive, both radians: each piece its start, its two control points and its end, in the frame of
/// `centre`.
fn arc_pieces(centre: DVec2, radius: f64, start: f64, sweep: f64) -> Vec<[DVec2; 4]> {
    let pieces = (sweep.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0);
    let step = sweep / pieces;
    // How far a piece's control points stand from its ends, along the tangents; signed with the sweep.
    let reach = 4.0 / 3.0 * (step / 4.0).tan() * radius;
    let at = |angle: f64| centre + DVec2::from_angle(angle) * radius;
    let tangent = |angle: f64| DVec2::from_angle(angle).perp();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a few quarter turns, counted from a whole number"
    )]
    let count = pieces as u32;
    (0..count)
        .map(|k| {
            let from = start + step * f64::from(k);
            let to = from + step;
            [
                at(from),
                at(from) + tangent(from) * reach,
                at(to) - tangent(to) * reach,
                at(to),
            ]
        })
        .collect()
}

/// The page's matrix (`sx`, `ky`, `kx`, `sy`, as `Transform::from_row` takes them) turning a text by `rotation`
/// radians counter-clockwise on paper (`y` up): along the text `(cos, -sin)` and down it `(sin, cos)` on the page,
/// whose `y` runs down.
fn turned(rotation: f64) -> [f32; 4] {
    let (sin, cos) = rotation.sin_cos();
    let (sin, cos) = (to_f32(sin), to_f32(cos));
    [cos, -sin, sin, cos]
}

fn stroke_path(surface: &mut Surface<'_>, path: PathBuilder, ink: f64, width: Size, dashed: bool) {
    surface.set_fill(None);
    surface.set_stroke(Some(stroke(ink, millimetres(width), dashed)));
    if let Some(path) = path.finish() {
        surface.draw_path(&path);
    }
}

/// A stroke `millimetres` wide in the grey `level`, its ends and joins round, dashed or not.
fn stroke(level: f64, millimetres: f64, dashed: bool) -> Stroke {
    let points = |millimetres: f64| to_f32(millimetres / POINT_MM);
    Stroke {
        paint: grey(level).into(),
        width: points(millimetres),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        dash: dashed.then(|| StrokeDash {
            array: vec![points(DASH.0), points(DASH.1)],
            offset: 0.0,
        }),
        ..Stroke::default()
    }
}

/// A grey from 0 (black) to 1 (white).
fn grey(level: f64) -> luma::Color {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 first"
    )]
    let value = (level.clamp(0.0, 1.0) * 255.0).round() as u8;
    luma::Color::new(value)
}

/// Points on a page, as `krilla` takes them.
#[expect(
    clippy::cast_possible_truncation,
    reason = "points on a page of a metre or so: f32 keeps them to a micrometre"
)]
fn to_f32(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    use glam::DVec2;

    use super::{Face, Paper, arc_pieces, turned};

    #[test]
    fn the_page_s_y_runs_down_from_its_top_in_points() {
        let face = Face::new().expect("the embedded font reads");
        let paper = Paper {
            height: 0.297,
            face: &face,
        };
        let close = |(x, y): (f32, f32), (ex, ey): (f32, f32)| {
            (x - ex).abs() < 0.01 && (y - ey).abs() < 0.01
        };
        // The paper's bottom-left corner is the page's bottom; a centimetre right at the paper's top, 28.35 points.
        assert!(close(paper.point(DVec2::ZERO), (0.0, 841.89)));
        assert!(close(paper.point(DVec2::new(0.01, 0.297)), (28.35, 0.0)));
    }

    /// The point a piece passes halfway: its Bézier curve at `t = ½`.
    fn halfway([p0, p1, p2, p3]: [DVec2; 4]) -> DVec2 {
        (p0 + p1 * 3.0 + p2 * 3.0 + p3) / 8.0
    }

    #[test]
    fn an_arc_turns_its_way_and_keeps_to_its_circle() {
        let centre = DVec2::new(0.1, 0.2);
        let radius = 0.01;
        for (start, sweep, count) in [
            (0.0, FRAC_PI_2, 1),
            (0.3, -FRAC_PI_2, 1),
            (1.0, PI, 2),
            (0.0, TAU, 4),
            (0.5, -TAU, 4),
        ] {
            let pieces = arc_pieces(centre, radius, start, sweep);
            assert_eq!(pieces.len(), count, "{sweep}");
            let on = |angle: f64| centre + DVec2::from_angle(angle) * radius;
            assert!(pieces[0][0].distance(on(start)) < 1e-12);
            assert!(pieces[count - 1][3].distance(on(start + sweep)) < 1e-12);
            for (k, piece) in pieces.iter().enumerate() {
                // Halfway along each piece, the circle at the angle halfway: the way it turns, and on the circle.
                let step = sweep / f64::from(u32::try_from(count).expect("a few"));
                let middle = start + step * (f64::from(u32::try_from(k).expect("a few")) + 0.5);
                assert!(
                    halfway(*piece).distance(on(middle)) < radius * 1e-3,
                    "{sweep}, piece {k}"
                );
            }
        }
    }

    #[test]
    fn a_text_turned_a_quarter_counter_clockwise_runs_up_the_page() {
        let close = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
        // Level: along the text right, down the text down the page.
        assert!(close(turned(0.0), [1.0, 0.0, 0.0, 1.0]));
        // A quarter turn counter-clockwise: along the text up the page (`y` down: negative), down the text right.
        assert!(close(turned(FRAC_PI_2), [0.0, -1.0, 1.0, 0.0]));
    }
}
