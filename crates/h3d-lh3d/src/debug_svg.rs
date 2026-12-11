//! A debug drawing of one level as SVG, to check an import by eye against LH3D: the level's plan drawing
//! (`h3d_core::plan`, journal/D-007) written as SVG at 1:100, the underlays embedded from the bundle. Not a drawing
//! for print (that is step 6): plain colours, no conventions beyond the plan's.

use std::fmt::Write as _;

use glam::DVec2;
use h3d_core::Bundle;
use h3d_core::model::Level;
use h3d_core::plan::{self, Anchor, Family, Primitive, Size};

/// Space around the drawing, metres.
const MARGIN: f64 = 1.0;

/// A point in metres of the plan, at 1:100 (a point is 0.3528 mm on paper).
const POINT: f64 = 0.035_28;

/// The level as an SVG document, `title` written in its corner. Underlay pictures are embedded from the bundle.
#[must_use]
pub fn level(bundle: &Bundle, level: &Level, title: &str) -> String {
    // LH3D's look: this drawing is compared with LH3D's plan.
    let drawing = plan::drawing(level, plan::Symbols::Lh3d);
    let Some((min, max)) = drawing.bounds() else {
        return format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"60\"><text x=\"10\" y=\"30\">{}: empty</text></svg>",
            escape(title)
        );
    };
    let (min, max) = (min - DVec2::splat(MARGIN), max + DVec2::splat(MARGIN));
    let size = max - min;
    let mut svg = String::new();
    // Metres, y up: the group flips y around the drawing; text and pictures are flipped back where they are written.
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{:.0}mm\" height=\"{:.0}mm\">\
         <g transform=\"scale(1,-1)\" font-family=\"sans-serif\" stroke-linejoin=\"round\">",
        min.x,
        -max.y,
        size.x,
        size.y,
        size.x * 10.0,
        size.y * 10.0
    );
    for item in &drawing.items {
        primitive(&mut svg, bundle, item.family, &item.primitive);
    }
    svg.push_str("</g>");
    let _ = write!(
        svg,
        "<text x=\"{}\" y=\"{}\" font-size=\"0.4\" font-family=\"sans-serif\">{}</text></svg>",
        min.x + 0.2,
        -max.y + 0.6,
        escape(title)
    );
    svg
}

/// The colours of a family: fill, its opacity, stroke.
fn style(family: Family) -> (&'static str, f64, &'static str) {
    match family {
        Family::Underlays => ("none", 0.0, "none"),
        Family::Rooms => ("#9fc5e8", 0.35, "#3d85c6"),
        Family::SlabOpenings => ("none", 0.0, "#e69138"),
        Family::Walls => ("#555555", 0.9, "#000000"),
        Family::Openings => ("none", 0.0, "#cc0000"),
        Family::Objects => ("#b4a7d6", 0.4, "#674ea7"),
        Family::Roofs => ("none", 0.0, "#6aa84f"),
        Family::Dimensions => ("none", 0.0, "#cc0099"),
        Family::Stairs => ("#d9c3a5", 0.35, "#6e5032"),
        Family::Texts => ("none", 0.0, "#1e1e1e"),
        Family::Identifiers => ("none", 0.0, "#0b8043"),
        // A section's families: a level's plan draws none.
        Family::Beyond => ("#ffffff", 1.0, "#000000"),
        Family::Cut => ("#000000", 1.0, "#000000"),
        Family::CutSlab => ("#999999", 1.0, "#000000"),
    }
}

fn metres(size: Size) -> f64 {
    match size {
        Size::Metres(metres) => metres,
        Size::Points(points) => points * POINT,
    }
}

fn primitive(svg: &mut String, bundle: &Bundle, family: Family, primitive: &Primitive) {
    let (fill, opacity, stroke) = style(family);
    match primitive {
        Primitive::Fill { shape, .. } => {
            let mut path = String::new();
            for contour in shape.contours() {
                path_of(&mut path, contour, true);
            }
            let _ = write!(
                svg,
                "<path d=\"{path}\" fill=\"{fill}\" fill-opacity=\"{opacity}\" fill-rule=\"evenodd\" stroke=\"none\"/>"
            );
        }
        Primitive::Line {
            points,
            closed,
            width,
            dashed,
        } => {
            let mut path = String::new();
            path_of(&mut path, points, *closed);
            let dash = if *dashed {
                " stroke-dasharray=\"0.15 0.1\""
            } else {
                ""
            };
            let _ = write!(
                svg,
                "<path d=\"{path}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\"{dash}/>",
                metres(*width)
            );
        }
        Primitive::Arc {
            centre,
            radius,
            start,
            sweep,
            width,
        } => {
            let from = *centre + DVec2::from_angle(start.in_radians()) * *radius;
            let to = *centre + DVec2::from_angle(start.in_radians() + sweep.in_radians()) * *radius;
            let large = u8::from(sweep.in_radians().abs() > std::f64::consts::PI);
            let positive = u8::from(sweep.in_radians() > 0.0);
            let _ = write!(
                svg,
                "<path d=\"M{} {} A{radius} {radius} 0 {large} {positive} {} {}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{}\"/>",
                from.x,
                from.y,
                to.x,
                to.y,
                metres(*width)
            );
        }
        Primitive::Text {
            at,
            text,
            height,
            rotation,
            anchor,
        } => {
            let colour = if family == Family::Rooms {
                "#0b5394"
            } else {
                stroke
            };
            text_of(
                svg,
                *at,
                text,
                metres(*height),
                rotation.in_degrees(),
                *anchor,
                colour,
            );
        }
        Primitive::Image { file, .. } => {
            if let Some(bytes) = bundle.files.get(file) {
                image_of(svg, primitive, bytes);
            }
        }
    }
}

/// An underlay's picture, embedded, flipped upright.
fn image_of(svg: &mut String, image: &Primitive, bytes: &[u8]) {
    let Primitive::Image {
        file,
        centre,
        size,
        rotation,
        opacity,
    } = image
    else {
        return;
    };
    let mime = if file.to_ascii_lowercase().ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    let _ = write!(
        svg,
        "<image href=\"data:{mime};base64,{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" opacity=\"{opacity}\" \
         preserveAspectRatio=\"none\" transform=\"translate({} {}) rotate({}) scale(1,-1)\"/>",
        base64(bytes),
        -size.x / 2.0,
        -size.y / 2.0,
        size.x,
        size.y,
        centre.x,
        centre.y,
        rotation.in_degrees()
    );
}

/// Lines of text, flipped upright, one `tspan` per line.
fn text_of(
    svg: &mut String,
    at: DVec2,
    text: &str,
    size: f64,
    degrees: f64,
    anchor: Anchor,
    colour: &str,
) {
    let lines: Vec<&str> = text.split('\n').collect();
    let below = size * f64::from(u32::try_from(lines.len().saturating_sub(1)).unwrap_or(u32::MAX));
    // The first line's baseline, from the anchor, in the text's own frame (y down).
    let first = match anchor {
        Anchor::Centre => -below / 2.0 + size * 0.35,
        Anchor::Bottom => -below - size * 0.2,
        Anchor::Under(points) => f64::from(points) * POINT + size * 0.8,
    };
    let _ = write!(
        svg,
        "<text transform=\"translate({} {}) scale(1,-1) rotate({})\" font-size=\"{size}\" fill=\"{colour}\" text-anchor=\"middle\">",
        at.x,
        at.y,
        // Plus zero: no `-0` for a level text.
        -degrees + 0.0
    );
    for (i, line) in lines.iter().enumerate() {
        let dy = if i == 0 { first } else { size };
        let _ = write!(svg, "<tspan x=\"0\" dy=\"{dy}\">{}</tspan>", escape(line));
    }
    svg.push_str("</text>");
}

fn path_of(path: &mut String, points: &[DVec2], closed: bool) {
    for (i, p) in points.iter().enumerate() {
        let _ = write!(path, "{}{} {} ", if i == 0 { 'M' } else { 'L' }, p.x, p.y);
    }
    if closed {
        path.push('Z');
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Standard base64, for embedding pictures.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> shift & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
