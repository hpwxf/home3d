//! The debug drawings (lot 1h), on the invented fixture; the command line that writes them is tested in `h3d-cli`.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use h3d_lh3d::{Lh3dFile, debug_svg, import};

#[test]
fn a_level_draws_what_it_holds() {
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd()).unwrap()).unwrap();
    let level = &imported.bundle.project.storeys[0].level;
    let svg = debug_svg::level(&imported.bundle, level, "Ground floor");
    assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
    // The underlay embedded, the walls cut by the door and the window, the room's name and area, the
    // measurement's value.
    assert!(svg.contains("data:image/png;base64,"));
    let walls = svg.matches("fill=\"#555555\"").count();
    // Four walls, three of them cut in two by an opening.
    assert_eq!(walls, 7);
    assert!(svg.contains(">Living room</tspan>") && svg.contains(">45.2 m²</tspan>"));
    assert!(svg.contains(">8.00</tspan>"));
}

#[test]
fn an_empty_level_still_draws() {
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd()).unwrap()).unwrap();
    let svg = debug_svg::level(
        &imported.bundle,
        &h3d_core::model::Level::default(),
        "nothing",
    );
    assert!(svg.contains("nothing: empty"));
}

/// The whole drawing, reviewed as a diff when it changes (journal/D-006). The underlay's bytes are left out (their
/// presence is checked above), and numbers are rounded to the micrometre: `sin` and `cos` may differ in the last
/// bit between the macOS and Linux maths libraries, and CI runs on Linux.
#[test]
fn the_ground_floor_drawing() {
    let imported = import(&Lh3dFile::read(&common::fixture_lhzd()).unwrap()).unwrap();
    let level = &imported.bundle.project.storeys[0].level;
    let svg = debug_svg::level(&imported.bundle, level, "Ground floor");
    insta::assert_snapshot!(rounded(&without_embedded_data(&svg)));
}

/// `svg` with each `data:…;base64,…` payload replaced by `…`.
fn without_embedded_data(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find(";base64,") {
        let payload = start + ";base64,".len();
        out.push_str(&rest[..payload]);
        out.push('…');
        let end = rest[payload..]
            .find('"')
            .map_or(rest.len(), |end| payload + end);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// `text` with every number of more than six decimals rounded to six, trailing zeros dropped; labels such as
/// `8.00 m` keep their own format.
fn rounded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit() || c == '-') {
        out.push_str(&rest[..start]);
        let token = &rest[start..];
        let end = token
            .char_indices()
            .skip(1)
            .find(|&(_, c)| !(c.is_ascii_digit() || c == '.'))
            .map_or(token.len(), |(end, _)| end);
        let number = &token[..end];
        match number.parse::<f64>() {
            Ok(value)
                if number
                    .split_once('.')
                    .is_some_and(|(_, decimals)| decimals.len() > 6) =>
            {
                let fixed = format!("{value:.6}");
                let fixed = fixed.trim_end_matches('0').trim_end_matches('.');
                out.push_str(if fixed == "-0" { "0" } else { fixed });
            }
            _ => out.push_str(number),
        }
        rest = &token[end..];
    }
    out.push_str(rest);
    out
}
