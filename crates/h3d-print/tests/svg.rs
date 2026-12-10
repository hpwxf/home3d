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
