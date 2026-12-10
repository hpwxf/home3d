//! The sample house's sheet as PDF: a page of the paper's size, the font embedded.

#![cfg(feature = "pdf")]

use h3d_core::plan::Symbols;
use h3d_core::sheet::{self, Layout, Orientation, Paper, Scale, Title};

fn sample(layout: Layout) -> Vec<u8> {
    let project = h3d_core::sample::house();
    let storey = &project.storeys[0];
    let drawing = sheet::plan_drawing(&storey.level, Symbols::French, layout.scale);
    let title = Title {
        project: project.name.clone(),
        view: "Plan".to_owned(),
        level: storey.name.clone(),
        date: "2026-12-10".to_owned(),
        build: "test".to_owned(),
    };
    let sheet = sheet::plan(&drawing, layout, project.north, &title).expect("the sample fits");
    h3d_print::pdf::write(&sheet).expect("a sheet writes as PDF")
}

/// The numbers of the first `/MediaBox[x0 y0 x1 y1]`, the page's box in points.
fn media_box(pdf: &[u8]) -> Vec<f64> {
    let text = String::from_utf8_lossy(pdf);
    let key = text.find("/MediaBox").expect("a page box");
    let start = key + text[key..].find('[').expect("its numbers") + 1;
    let end = start + text[start..].find(']').expect("its end");
    text[start..end]
        .split_whitespace()
        .map(|number| number.parse().expect("a number"))
        .collect()
}

#[test]
fn the_pdf_page_is_a3_in_points() {
    let layout = Layout {
        paper: Paper::A3,
        orientation: Orientation::Landscape,
        scale: Scale::new(100).expect("a scale above 0"),
    };
    let pdf = sample(layout);
    assert!(pdf.starts_with(b"%PDF-"));
    // A3 on its side: 420 × 297 mm, 1190.55 × 841.89 points.
    let corners = media_box(&pdf);
    assert_eq!(corners.len(), 4, "{corners:?}");
    let (width, height) = (corners[2] - corners[0], corners[3] - corners[1]);
    assert!((width - 420.0 / 25.4 * 72.0).abs() < 0.01, "{width}");
    assert!((height - 297.0 / 25.4 * 72.0).abs() < 0.01, "{height}");
    // The font egui draws with, subset and embedded: the paper needs no font of the reader's.
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("Ubuntu-Light"), "the font named");
    assert!(text.contains("/FontFile"), "the font embedded");
}

#[test]
fn a4_upright_is_a_page_of_a4() {
    let layout = Layout {
        paper: Paper::A4,
        orientation: Orientation::Portrait,
        scale: Scale::new(200).expect("a scale above 0"),
    };
    let corners = media_box(&sample(layout));
    let (width, height) = (corners[2] - corners[0], corners[3] - corners[1]);
    assert!(
        (width - 595.28).abs() < 0.01 && (height - 841.89).abs() < 0.01,
        "{corners:?}"
    );
}
