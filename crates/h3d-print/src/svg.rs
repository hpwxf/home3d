//! A sheet as SVG (journal/D-new-drawings): in millimetres on paper, `y` down as SVG has it, each family in the ink
//! and the fill the print style gives it (`h3d_core::sheet::pen`), the frame in black.
//!
//! Pictures (the underlays) are not written: the sheet prints none.

use std::fmt::Write as _;

use glam::DVec2;
use h3d_core::plan::{Anchor, Primitive, Size};
use h3d_core::sheet::{Sheet, pen};

/// An output point (1/72 inch), millimetres.
const POINT_MM: f64 = 25.4 / 72.0;
/// A dashed line's dash and gap, millimetres.
const DASH: (f64, f64) = (2.0, 1.0);
/// The stroke round a fill, in its colour, millimetres.
const SEAM: f64 = 0.05;

/// `sheet` as an SVG document, its size the paper's.
#[must_use]
pub fn write(sheet: &Sheet) -> String {
    let paper = Paper {
        height: sheet.size.y,
    };
    let (width, height) = (mm(sheet.size.x), mm(sheet.size.y));
    let mut svg = String::new();
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}mm\" height=\"{height}mm\" \
         viewBox=\"0 0 {width} {height}\">\n\
         <rect width=\"{width}\" height=\"{height}\" fill=\"#ffffff\"/>\n\
         <g font-family=\"sans-serif\" stroke-linejoin=\"round\" stroke-linecap=\"round\">\n"
    );
    for item in &sheet.view.items {
        let pen = pen(item.family);
        let ink = grey(pen.ink);
        let fill = pen.fill.map(grey);
        paper.primitive(&mut svg, &item.primitive, &ink, fill.as_deref());
    }
    let black = grey(0.0);
    for primitive in &sheet.frame {
        paper.primitive(&mut svg, primitive, &black, Some(&black));
    }
    svg.push_str("</g>\n</svg>\n");
    svg
}

/// Paper space (metres, `y` up) to SVG's (millimetres, `y` down).
struct Paper {
    height: f64,
}

impl Paper {
    fn point(&self, p: DVec2) -> (String, String) {
        (mm(p.x), mm(self.height - p.y))
    }

    fn primitive(&self, svg: &mut String, primitive: &Primitive, ink: &str, fill: Option<&str>) {
        match primitive {
            Primitive::Fill { shape, .. } => {
                // A fill with no fill of its family's (a room's floor) prints nothing: its outline is a line of its own.
                let Some(fill) = fill else {
                    return;
                };
                let mut path = String::new();
                for contour in shape.contours() {
                    self.path(&mut path, contour, true);
                }
                // Stroked in its own colour, a hair wide: neighbours' fills (two walls at a mitre) meet without the
                // light seam a viewer's anti-aliasing leaves between them.
                let _ = writeln!(
                    svg,
                    "<path d=\"{}\" fill=\"{fill}\" fill-rule=\"evenodd\" stroke=\"{fill}\" stroke-width=\"{}\"/>",
                    path.trim_end(),
                    mm_of(SEAM)
                );
            }
            Primitive::Line {
                points,
                closed,
                width,
                dashed,
            } => {
                let mut path = String::new();
                self.path(&mut path, points, *closed);
                let dash = if *dashed {
                    format!(" stroke-dasharray=\"{} {}\"", mm_of(DASH.0), mm_of(DASH.1))
                } else {
                    String::new()
                };
                let _ = writeln!(
                    svg,
                    "<path d=\"{}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"{}\"{dash}/>",
                    path.trim_end(),
                    width_of(*width)
                );
            }
            Primitive::Arc {
                centre,
                radius,
                start,
                sweep,
                width,
            } => {
                let turn = sweep.in_radians();
                let at = |angle: f64| self.point(*centre + DVec2::from_angle(angle) * *radius);
                // Counter-clockwise with `y` up is SVG's negative sweep, `y` being down there.
                let positive = u8::from(turn < 0.0);
                let r = mm(*radius);
                let (x0, y0) = at(start.in_radians());
                let mut path = format!("M{x0} {y0}");
                // A whole turn in two halves: SVG draws no arc between a point and itself (a stair's foot).
                let whole = turn.abs() >= std::f64::consts::TAU - 1e-9;
                let ends: Vec<f64> = if whole {
                    vec![turn / 2.0, turn]
                } else {
                    vec![turn]
                };
                let large = u8::from(!whole && turn.abs() > std::f64::consts::PI);
                for end in ends {
                    let (x, y) = at(start.in_radians() + end);
                    let _ = write!(path, " A{r} {r} 0 {large} {positive} {x} {y}");
                }
                let _ = writeln!(
                    svg,
                    "<path d=\"{path}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"{}\"/>",
                    width_of(*width)
                );
            }
            Primitive::Text { .. } => self.text(svg, primitive, ink),
            Primitive::Image { .. } => {}
        }
    }

    /// Lines of text, upright, one `tspan` a line, sitting on their anchor as the plan's texts do.
    fn text(&self, svg: &mut String, primitive: &Primitive, ink: &str) {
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
        let size = millimetres(*height);
        let lines: Vec<&str> = text.split('\n').collect();
        let below = size * f64::from(u32::try_from(lines.len().saturating_sub(1)).unwrap_or(0));
        // The first line's baseline from the anchor, in the text's frame (`y` down).
        let first = match anchor {
            Anchor::Centre => -below / 2.0 + size * 0.35,
            Anchor::Bottom => -below - size * 0.2,
            Anchor::Under(points) => f64::from(*points) * POINT_MM + size * 0.8,
        };
        let (x, y) = self.point(*at);
        // Plus zero: no `-0` for a level text.
        let degrees = -rotation.in_degrees() + 0.0;
        let _ = write!(
            svg,
            "<text transform=\"translate({x} {y}) rotate({})\" font-size=\"{}\" fill=\"{ink}\" \
             text-anchor=\"middle\">",
            round(degrees),
            mm_of(size)
        );
        for (i, line) in lines.iter().enumerate() {
            let dy = if i == 0 { first } else { size };
            let _ = write!(
                svg,
                "<tspan x=\"0\" dy=\"{}\">{}</tspan>",
                mm_of(dy),
                escape(line)
            );
        }
        svg.push_str("</text>\n");
    }

    fn path(&self, path: &mut String, points: &[DVec2], closed: bool) {
        for (i, &p) in points.iter().enumerate() {
            let (x, y) = self.point(p);
            let _ = write!(path, "{}{x} {y} ", if i == 0 { 'M' } else { 'L' });
        }
        if closed {
            path.push_str("Z ");
        }
    }
}

/// A size on paper, millimetres.
fn millimetres(size: Size) -> f64 {
    match size {
        Size::Metres(metres) => metres * 1000.0,
        Size::Points(points) => points * POINT_MM,
    }
}

fn width_of(size: Size) -> String {
    mm_of(millimetres(size))
}

/// Metres on paper as millimetres, written to a hundredth (ten micrometres, below any printer's dot).
fn mm(metres: f64) -> String {
    mm_of(metres * 1000.0)
}

fn mm_of(millimetres: f64) -> String {
    round(millimetres)
}

/// To a hundredth, without trailing zeros, nor `-0`.
fn round(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0 + 0.0;
    let text = format!("{rounded:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// A grey from 0 (black) to 1 (white).
fn grey(level: f64) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 first"
    )]
    let value = (level.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{value:02x}{value:02x}{value:02x}")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use glam::DVec2;
    use h3d_core::plan::{Drawing, Family, Item, Primitive, Size};
    use h3d_core::sheet::{Scale, Sheet};
    use h3d_core::units::Angle;

    use super::{grey, round, write};

    #[test]
    fn a_full_circle_is_written_as_two_halves() {
        // A stair's foot is a dot: an arc turning all the way round, which SVG drops when its ends are one point.
        let circle = Primitive::Arc {
            centre: DVec2::new(0.1, 0.1),
            radius: 0.002,
            start: Angle::ZERO,
            sweep: Angle::degrees(360.0),
            width: Size::Points(1.0),
        };
        let sheet = Sheet {
            size: DVec2::new(0.2, 0.2),
            scale: Scale::new(100).expect("a scale above 0"),
            view: Drawing {
                items: vec![Item {
                    family: Family::Stairs,
                    element: None,
                    primitive: circle,
                    selects: true,
                }],
            },
            frame: Vec::new(),
        };
        let svg = write(&sheet);
        assert!(
            svg.contains("M102 100 A2 2 0 0 0 98 100 A2 2 0 0 0 102 100"),
            "{svg}"
        );
    }

    #[test]
    fn numbers_are_written_to_a_hundredth_without_noise() {
        assert_eq!(round(1.0), "1");
        assert_eq!(round(0.125_000_1), "0.13");
        assert_eq!(round(-0.001), "0");
        assert_eq!(round(12.5), "12.5");
    }

    #[test]
    fn greys_run_from_black_to_white() {
        assert_eq!(grey(0.0), "#000000");
        assert_eq!(grey(1.0), "#ffffff");
        assert_eq!(grey(0.5), "#808080");
    }
}
