//! The sample house's sheets as SVG, reviewed as diffs (`cargo insta review`).

use h3d_core::plan::Symbols;
use h3d_core::sheet::{self, Layout, Orientation, Paper, Scale, Title};

#[test]
fn sample_ground_floor_a3_1_100() {
    let project = h3d_core::sample::house();
    let storey = &project.storeys[0];
    let layout = Layout {
        paper: Paper::A3,
        orientation: Orientation::Landscape,
        scale: Scale::new(100).expect("a scale above 0"),
    };
    let drawing = sheet::plan_drawing(&storey.level, Symbols::French, layout.scale);
    let title = Title {
        project: project.name.clone(),
        view: "Plan".to_owned(),
        level: storey.name.clone(),
        date: "2026-12-10".to_owned(),
        build: "test".to_owned(),
    };
    let sheet = sheet::plan(&drawing, layout, project.north, &title)
        .expect("the sample's ground floor fits on A3 at 1:100");
    insta::assert_snapshot!(h3d_print::svg::write(&sheet));
}

#[test]
fn sample_section_a3_1_50() {
    let bundle = h3d_core::sample::bundle();
    let project = &bundle.project;
    // West to east through the house, half a metre short of its ridge, looking north.
    let plane = h3d_core::section::CutPlane {
        from: glam::DVec2::new(-1.0, 3.0),
        to: glam::DVec2::new(10.0, 3.0),
        depth: None,
    };
    let drawing = sheet::section_drawing(
        project,
        &bundle.files,
        &h3d_core::library::Library::default(),
        &plane,
        false,
    );
    let layout = Layout {
        paper: Paper::A3,
        orientation: Orientation::Landscape,
        scale: Scale::new(50).expect("a scale above 0"),
    };
    let title = Title {
        project: project.name.clone(),
        view: "Section A".to_owned(),
        level: String::new(),
        date: "2026-12-10".to_owned(),
        build: "test".to_owned(),
    };
    let sheet = sheet::view(&drawing, layout, None, &title)
        .expect("the sample's section fits on A3 at 1:50");
    insta::assert_snapshot!(h3d_print::svg::write(&sheet));
}

#[test]
fn sample_elevation_south_a3_1_100() {
    let bundle = h3d_core::sample::bundle();
    let project = &bundle.project;
    // The south façade, looking north; the site (its fence before the house, its car) left out.
    let drawing = sheet::elevation_drawing(
        project,
        &bundle.files,
        &h3d_core::library::Library::default(),
        glam::DVec2::new(0.0, 1.0),
        false,
    );
    let layout = Layout {
        paper: Paper::A3,
        orientation: Orientation::Landscape,
        scale: Scale::new(100).expect("a scale above 0"),
    };
    let title = Title {
        project: project.name.clone(),
        view: "South elevation".to_owned(),
        level: String::new(),
        date: "2026-12-10".to_owned(),
        build: "test".to_owned(),
    };
    let sheet = sheet::view(&drawing, layout, None, &title)
        .expect("the sample's elevation fits on A3 at 1:100");
    insta::assert_snapshot!(h3d_print::svg::write(&sheet));
}

/// The sample's ground floor in French (journal/D-new-localisation): the title block's words, the rooms' areas and the
/// dimensions with a decimal comma.
#[test]
fn sample_ground_floor_a3_1_100_in_french() {
    let catalogue = h3d_l10n::Catalogue::built_in();
    h3d_l10n::install(catalogue.localizer(&["fr".parse().expect("a language tag")]));
    let project = h3d_core::sample::house();
    let storey = &project.storeys[0];
    let layout = Layout {
        paper: Paper::A3,
        orientation: Orientation::Landscape,
        scale: Scale::new(100).expect("a scale above 0"),
    };
    let drawing = sheet::plan_drawing(&storey.level, Symbols::French, layout.scale);
    let title = Title {
        project: project.name.clone(),
        view: "Plan".to_owned(),
        level: storey.name.clone(),
        date: "2026-12-10".to_owned(),
        build: "test".to_owned(),
    };
    let sheet = sheet::plan(&drawing, layout, project.north, &title)
        .expect("the sample's ground floor fits on A3 at 1:100");
    let svg = h3d_print::svg::write(&sheet);
    h3d_l10n::install(catalogue.localizer(&[]));
    assert!(
        svg.contains(">Niveau\u{a0}: Ground floor<"),
        "the title block in French"
    );
    assert!(svg.contains(">Échelle 1/100<"));
    insta::assert_snapshot!(svg);
}
