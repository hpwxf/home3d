//! A debug drawing of one level as SVG, to check an import by eye against LH3D (lot 1h): the underlay under walls,
//! openings, rooms with their areas, slab openings, roof outlines, measurements and objects. Not a drawing for print
//! (that is step 6): walls joined (journal/D-007) but not merged, no conventions, plain colours.

use std::fmt::Write as _;

use glam::DVec2;
use h3d_core::Bundle;
use h3d_core::model::{Level, Wall};
use h3d_core::plan::footprints;

/// Space around the drawing, metres.
const MARGIN: f64 = 1.0;

/// The level as an SVG document, `title` written in its corner. Underlay pictures are embedded from the bundle.
#[must_use]
pub fn level(bundle: &Bundle, level: &Level, title: &str) -> String {
    let Some((min, max)) = bounds(level) else {
        return format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"60\"><text x=\"10\" y=\"30\">{}: empty</text></svg>",
            escape(title)
        );
    };
    let (min, max) = (min - DVec2::splat(MARGIN), max + DVec2::splat(MARGIN));
    let size = max - min;
    let mut svg = String::new();
    // Metres, y up: the group flips y around the drawing; text is flipped back where it is written.
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{:.0}mm\" height=\"{:.0}mm\">\
         <g transform=\"scale(1,-1)\" font-family=\"sans-serif\">",
        min.x,
        -max.y,
        size.x,
        size.y,
        size.x * 10.0,
        size.y * 10.0
    );
    underlays(&mut svg, bundle, level);
    structure(&mut svg, level);
    annotations(&mut svg, level);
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

/// The underlays, under everything else.
fn underlays(svg: &mut String, bundle: &Bundle, level: &Level) {
    for underlay in &level.underlays {
        if let Some(bytes) = bundle.files.get(&underlay.image) {
            let corner = underlay.centre - underlay.size / 2.0;
            let _ = write!(
                svg,
                "<image href=\"data:image/png;base64,{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" opacity=\"{}\" \
                 preserveAspectRatio=\"none\" transform=\"rotate({} {} {}) translate(0 {}) scale(1,-1) translate(0 {})\"/>",
                base64(bytes),
                corner.x,
                corner.y,
                underlay.size.x,
                underlay.size.y,
                underlay.opacity.clamp(0.0, 1.0),
                underlay.rotation.in_degrees(),
                underlay.centre.x,
                underlay.centre.y,
                corner.y + underlay.size.y / 2.0,
                -(corner.y + underlay.size.y / 2.0)
            );
        }
    }
}

/// Rooms, slab openings, walls and their openings.
fn structure(svg: &mut String, level: &Level) {
    for room in &level.rooms {
        polygon(
            svg,
            room.outline.points(),
            "#9fc5e8",
            0.35,
            "#3d85c6",
            0.02,
            false,
        );
        if let Some((low, high)) = room.outline.bounds() {
            let centre = (low + high) / 2.0;
            let label = if room.name.is_empty() {
                format!("{:.1} m²", room.area())
            } else {
                format!("{} {:.1} m²", room.name, room.area())
            };
            text(svg, centre, &label, 0.25, "#0b5394");
        }
    }
    for hole in &level.slab_openings {
        polygon(
            svg,
            hole.outline.points(),
            "none",
            0.0,
            "#e69138",
            0.03,
            true,
        );
    }
    for footprint in footprints(&level.walls) {
        polygon(
            svg,
            footprint.outline().points(),
            "#666666",
            0.85,
            "#000000",
            0.01,
            false,
        );
    }
    for opening in &level.openings {
        let (Some(wall), Some(extent)) = (level.wall(opening.wall), opening.extent()) else {
            continue;
        };
        let along = wall.direction();
        let a = wall.start + along * extent.start.in_metres();
        let b = a + along * extent.width.in_metres();
        let colour = match opening.filling.kind {
            h3d_core::model::FillingKind::Door => "#cc0000",
            h3d_core::model::FillingKind::Window => "#00a0c0",
            h3d_core::model::FillingKind::None => "#999999",
        };
        let _ = write!(
            svg,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{colour}\" stroke-width=\"{}\"/>",
            a.x,
            a.y,
            b.x,
            b.y,
            wall.thickness.in_metres() * 1.2
        );
    }
}

/// Roof outlines, measurements and objects, on top.
fn annotations(svg: &mut String, level: &Level) {
    for roof in &level.roofs {
        polygon(
            svg,
            roof.outline.points(),
            "none",
            0.0,
            "#6aa84f",
            0.03,
            true,
        );
    }
    for measurement in &level.measurements {
        let (a, b) = (measurement.start.truncate(), measurement.end.truncate());
        let normal = (b - a).normalize_or_zero().perp() * measurement.offset.in_metres();
        let (a, b) = (a + normal, b + normal);
        let _ = write!(
            svg,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#cc0099\" stroke-width=\"0.02\"/>",
            a.x, a.y, b.x, b.y
        );
        text(
            svg,
            (a + b) / 2.0,
            &format!("{:.2} m", measurement.length().in_metres()),
            0.22,
            "#cc0099",
        );
    }
    for object in &level.objects {
        let half = object.size.truncate() / 2.0;
        let turn = DVec2::from_angle(object.rotation.in_radians());
        let corners: Vec<DVec2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|&(x, y)| {
                object.position.truncate() + turn.rotate(DVec2::new(x * half.x, y * half.y))
            })
            .collect();
        polygon(svg, &corners, "#b4a7d6", 0.4, "#674ea7", 0.02, false);
        text(
            svg,
            object.position.truncate(),
            &object.name,
            0.2,
            "#351c75",
        );
    }
}

/// A wall's rectangle around its axis, without joins: enough to frame the drawing.
fn rectangle(wall: &Wall) -> [DVec2; 4] {
    let side = wall.direction().perp() * (wall.thickness.in_metres() / 2.0);
    [
        wall.start - side,
        wall.end - side,
        wall.end + side,
        wall.start + side,
    ]
}

/// What the level's drawing must show; `None` when it holds nothing drawable.
fn bounds(level: &Level) -> Option<(DVec2, DVec2)> {
    let points = level
        .walls
        .iter()
        .flat_map(rectangle)
        .chain(
            level
                .rooms
                .iter()
                .flat_map(|room| room.outline.points().iter().copied()),
        )
        .chain(
            level
                .roofs
                .iter()
                .flat_map(|roof| roof.outline.points().iter().copied()),
        )
        .chain(
            level
                .objects
                .iter()
                .map(|object| object.position.truncate()),
        )
        .chain(
            level
                .measurements
                .iter()
                .flat_map(|m| [m.start.truncate(), m.end.truncate()]),
        );
    points.fold(None, |bounds, p| match bounds {
        None => Some((p, p)),
        Some((min, max)) => Some((min.min(p), max.max(p))),
    })
}

fn polygon(
    svg: &mut String,
    points: &[DVec2],
    fill: &str,
    opacity: f64,
    stroke: &str,
    width: f64,
    dashed: bool,
) {
    let list: Vec<String> = points.iter().map(|p| format!("{},{}", p.x, p.y)).collect();
    let dash = if dashed {
        " stroke-dasharray=\"0.15 0.1\""
    } else {
        ""
    };
    let _ = write!(
        svg,
        "<polygon points=\"{}\" fill=\"{fill}\" fill-opacity=\"{opacity}\" stroke=\"{stroke}\" stroke-width=\"{width}\"{dash}/>",
        list.join(" ")
    );
}

/// Text at a plan point, flipped back upright.
fn text(svg: &mut String, at: DVec2, label: &str, size: f64, colour: &str) {
    let _ = write!(
        svg,
        "<text x=\"{}\" y=\"{}\" font-size=\"{size}\" fill=\"{colour}\" text-anchor=\"middle\" transform=\"scale(1,-1)\">{}</text>",
        at.x,
        -at.y,
        escape(label)
    );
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
