//! Roofs: put over a storey's walls by the Roof tool, their sides set, windows placed on a slope and removed alone.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use glam::DVec2;
use h3d_app::App;
use h3d_core::model::{Level, RoofSideKind};

use h3d_app::platform::{Capabilities, PickedFile};

use crate::{editing_the_sample, harness_picking, open_menu, show_level, tap_model, type_into};

/// The sample's first floor, its walls 2.3 m high, the storey 2.5 m.
fn first_floor(harness: &Harness<'static, App>) -> Level {
    harness.state().project().unwrap().storeys[1].level.clone()
}

/// The sample in the edit mode, on its first floor, the Roof tool chosen, a tall window so that the side panel
/// holds its fields.
fn roofing() -> Harness<'static, App> {
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    show_level(&mut harness, "First floor");
    harness.get_by_label("Roof").click();
    harness.run();
    harness
}

#[test]
fn the_roof_tool_draws_a_gable_roof_on_a_storey() {
    let mut harness = roofing();
    harness.get_by_label("Gable").click();
    harness.run();
    // A tap inside the walls: a roof over their outer faces, on the storey's top.
    tap_model(&mut harness, [3.0, 2.0]);
    let level = first_floor(&harness);
    assert_eq!(level.roofs.len(), 2, "the sample's and the new one");
    let roof = level.roofs.last().unwrap().clone();
    let (low, high) = roof.outline.bounds().unwrap();
    assert!(low.abs_diff_eq(DVec2::splat(-0.125), 1e-9), "{low}");
    assert!(high.abs_diff_eq(DVec2::new(9.125, 7.125), 1e-9), "{high}");
    assert_eq!(roof.base, h3d_core::Length::metres(2.5));
    assert!(roof.imported_faces.is_empty(), "generated");
    let points = roof.outline.points();
    for (k, side) in roof.sides.iter().enumerate() {
        let long = points[k].distance(points[(k + 1) % points.len()]) > 9.0;
        assert_eq!(
            matches!(side.kind, RoofSideKind::Slope { .. }),
            long,
            "side {k}: the long sides slope, the short ones are gables"
        );
    }
    assert_eq!(h3d_core::solid::generates(&roof), Ok(()));
    assert_eq!(harness.state().selected(), Some(roof.id));
    // A pitch typed past the generator's 75° is held at it.
    type_into(&mut harness, "Pitch (°)", "80");
    tap_model(&mut harness, [3.0, 2.0]);
    let level = first_floor(&harness);
    assert_eq!(level.roofs.len(), 3);
    assert_eq!(
        level.roofs[2]
            .sides
            .iter()
            .find_map(|side| match side.kind {
                RoofSideKind::Slope { pitch } => Some(pitch.in_degrees().round()),
                _ => None,
            }),
        Some(75.0)
    );
    // Outside the walls: nothing, and why.
    tap_model(&mut harness, [10.0, 3.5]);
    harness.get_by_label_contains("tap inside or on the walls");
}

#[test]
fn a_window_placed_on_a_slope_is_removed_alone() {
    let mut harness = roofing();
    tap_model(&mut harness, [3.0, 2.0]);
    let roof = first_floor(&harness).roofs.last().unwrap().id;
    harness.get_by_label("A window on a slope").click();
    harness.run();
    // On the slope rising from y = -0.125, its middle where tapped.
    tap_model(&mut harness, [3.0, 1.5]);
    let level = first_floor(&harness);
    let placed = level.roofs.iter().find(|r| r.id == roof).unwrap();
    let windows: Vec<_> = placed.slope_windows().collect();
    assert_eq!(windows.len(), 1, "placed");
    let window = windows[0].clone();
    assert_eq!(harness.state().selected(), Some(window.id));
    harness.get_by_label_contains("On its slope: 0.78 by 1.18 m");
    // Over a gable's end, or off the roof: nothing.
    tap_model(&mut harness, [10.0, 3.5]);
    harness.get_by_label_contains("no roof's slope under the tap");
    // Too wide for its slope: refused, the reason said with it.
    type_into(&mut harness, "Width (m)", "9");
    harness.get_by_label_contains("must lie within its side's slope");
    // Its width typed, then removed alone, its roof staying.
    type_into(&mut harness, "Width (m)", "1");
    let level = first_floor(&harness);
    let placed = level.roofs.iter().find(|r| r.id == roof).unwrap();
    assert_eq!(placed.slope_windows().next().unwrap().size.x, 1.0);
    harness.get_by_label("Delete").click();
    harness.run();
    let level = first_floor(&harness);
    let kept = level
        .roofs
        .iter()
        .find(|r| r.id == roof)
        .expect("the roof stays");
    assert_eq!(kept.slope_windows().count(), 0);
}

#[test]
fn a_side_of_an_imported_roof_set_drops_its_faces() {
    let mut harness = roofing();
    let roof = first_floor(&harness).roofs[0].clone();
    assert!(
        !roof.imported_faces.is_empty(),
        "the sample's roof keeps its faces"
    );
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label("Next side").click();
    harness.run();
    harness.get_by_label("Side 2 of 4");
    type_into(&mut harness, "Side overhang (m)", "0.6");
    let edited = first_floor(&harness).roofs[0].clone();
    assert!(
        edited.imported_faces.is_empty(),
        "ours to build once edited"
    );
    assert_eq!(edited.sides[1].overhang, h3d_core::Length::metres(0.6));
    assert_eq!(edited.sides[0], roof.sides[0]);
    // Its first side made a gable, then its third: no side slopes, refused, the reason said, the roof as it was.
    harness.get_by_label("Previous side").click();
    harness.run();
    harness.get_by_label("Gable side").click();
    harness.run();
    let shed = first_floor(&harness).roofs[0].clone();
    assert_eq!(shed.sides[0].kind, RoofSideKind::Gable);
    for _ in 0..2 {
        harness.get_by_label("Next side").click();
        harness.run();
    }
    harness.get_by_label("Gable side").click();
    harness.run();
    assert_eq!(first_floor(&harness).roofs[0], shed);
    harness.get_by_label_contains("no side slopes");
}

/// `bundle` open, in the edit mode, on its first floor, the Roof tool chosen, a tall window.
fn roofing_bundle(bundle: &h3d_core::Bundle) -> Harness<'static, App> {
    let picked = PickedFile {
        name: "roofed.h3d".to_owned(),
        bytes: bundle.write().unwrap(),
    };
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label("Edit mode").click();
    harness.run();
    show_level(&mut harness, "First floor");
    harness.get_by_label("Roof").click();
    harness.run();
    harness
}

/// The sample, its first floor's walls along `corners`, closed: 25 cm thick, 2.3 m high.
fn first_floor_walls(corners: &[[f64; 2]]) -> h3d_core::Bundle {
    let mut bundle = h3d_core::sample::bundle();
    let level = &mut bundle.project.storeys[1].level;
    let model = level.walls[0].clone();
    let n = corners.len();
    level.walls = (0..n)
        .map(|k| h3d_core::model::Wall {
            id: h3d_core::Id::from_u128(0x9_1000 + u128::try_from(k).unwrap()),
            start: DVec2::from(corners[k]),
            end: DVec2::from(corners[(k + 1) % n]),
            ..model.clone()
        })
        .collect();
    level.openings.clear();
    bundle
}

#[test]
fn walls_that_leak_are_not_roofed_and_say_where() {
    // The west wall stopping 0.8 m short of the corner.
    let mut bundle = h3d_core::sample::bundle();
    let walls = &mut bundle.project.storeys[1].level.walls;
    let west = walls
        .iter_mut()
        .find(|wall| wall.start.x.abs() < 1e-9 && wall.end.x.abs() < 1e-9)
        .unwrap();
    if west.start.y < west.end.y {
        west.start.y = 0.8;
    } else {
        west.end.y = 0.8;
    }
    let mut harness = roofing_bundle(&bundle);
    for tap in [[3.0, 2.0], [4.0, 0.0]] {
        tap_model(&mut harness, tap);
        assert_eq!(
            first_floor(&harness).roofs.len(),
            1,
            "{tap:?}: no roof over a band of walls"
        );
        harness.get_by_label_contains("the walls leak through a gap of");
    }
}

#[test]
fn an_l_drawn_a_hair_off_square_is_squared_and_roofed() {
    // An L whose stem's inner wall runs 1.4° askew: squared, roofed, and said so.
    let bundle = first_floor_walls(&[
        [0.0, 0.0],
        [10.0, 0.0],
        [10.0, 4.0],
        [4.0, 4.0],
        [4.1, 8.0],
        [0.0, 8.0],
    ]);
    let mut harness = roofing_bundle(&bundle);
    harness.get_by_label("Hip").click();
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    let level = first_floor(&harness);
    assert_eq!(level.roofs.len(), 2, "roofed");
    assert_eq!(
        h3d_core::solid::generates(level.roofs.last().unwrap()),
        Ok(())
    );
    harness.get_by_label_contains("squared");
    // 5° off: refused, the corner named.
    let bundle = first_floor_walls(&[
        [0.0, 0.0],
        [10.0, 0.0],
        [10.0, 4.0],
        [4.0, 4.0],
        [4.35, 8.0],
        [0.0, 8.0],
    ]);
    let mut harness = roofing_bundle(&bundle);
    harness.get_by_label("Hip").click();
    harness.run();
    tap_model(&mut harness, [2.0, 2.0]);
    assert_eq!(first_floor(&harness).roofs.len(), 1);
    harness.get_by_label_contains("the corner at");
}

/// Drags the field named `label` `by` points sideways, through a few steps, as a mouse does.
fn drag_field(harness: &mut Harness<'static, App>, label: &str, by: f32) {
    let start = harness.get_by_label(label).rect().center();
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    for step in 1..=8 {
        #[expect(clippy::cast_precision_loss, reason = "a few steps")]
        let along = by * step as f32 / 8.0;
        harness.hover_at(start + egui::vec2(along, 0.0));
        harness.run();
    }
    harness.drop_at(start + egui::vec2(by, 0.0));
    harness.run();
}

#[test]
fn a_side_s_pitch_dragged_is_one_edit() {
    let mut harness = roofing();
    tap_model(&mut harness, [3.0, 2.0]);
    let roof = first_floor(&harness).roofs.last().unwrap().clone();
    drag_field(&mut harness, "Side pitch (°)", 60.0);
    let dragged = first_floor(&harness).roofs.last().unwrap().clone();
    assert_ne!(dragged.sides[0], roof.sides[0], "dragged");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(
        first_floor(&harness).roofs.last().unwrap(),
        &roof,
        "one undo takes the drag back"
    );
}

#[test]
fn an_imported_side_of_another_kind_becomes_a_gable() {
    // LH3D's sides of a kind the generator does not build: shown as neither, made gables by the first edit.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[1].level.roofs[0].sides[1].kind = RoofSideKind::Other { code: 7 };
    let mut harness = roofing_bundle(&bundle);
    let roof = first_floor(&harness).roofs[0].clone();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label("Next side").click();
    harness.run();
    harness.get_by_label_contains("of a kind Live Home 3D");
    for kind in ["Sloped side", "Gable side"] {
        assert_ne!(
            harness.get_by_label(kind).accesskit_node().toggled(),
            Some(egui::accesskit::Toggled::True),
            "{kind}"
        );
    }
    harness.get_by_label("Previous side").click();
    harness.run();
    type_into(&mut harness, "Side overhang (m)", "0.5");
    let edited = first_floor(&harness).roofs[0].clone();
    assert_eq!(edited.imported_faces.len(), 0);
    assert_eq!(edited.sides[1].kind, RoofSideKind::Gable, "made a gable");
    assert_eq!(h3d_core::solid::generates(&edited), Ok(()));
    harness.get_by_label_contains("made gables");
}

#[test]
fn another_roof_selected_shows_its_first_side() {
    let mut harness = roofing();
    tap_model(&mut harness, [3.0, 2.0]);
    for _ in 0..2 {
        harness.get_by_label("Next side").click();
        harness.run();
    }
    harness.get_by_label("Side 3 of 4");
    let other = first_floor(&harness).roofs[0].id;
    harness.state_mut().select(Some(other));
    harness.run();
    harness.get_by_label("Side 1 of 4");
}

#[test]
fn the_roof_tool_s_fields_stay_within_the_field_column() {
    // Within the side panel's field column (`FIELD_COLUMN`, 172 points), which the edit mode's panel never covers.
    let mut harness = roofing();
    tap_model(&mut harness, [3.0, 2.0]);
    let labels = [
        "Over the walls",
        "Over a room",
        "A window on a slope",
        "Gable",
        "Flat",
        "Turn the ridge",
        "Pitch (°)",
        "Overhang (m)",
        "Thickness (m)",
        "Window width (m)",
        "Window length (m)",
        "Previous side",
        "Next side",
        "Sloped side",
        "Gable side",
        "Side pitch (°)",
        "Side overhang (m)",
        "Side thickness (m)",
        "Same for every side",
    ];
    for label in labels {
        for node in harness.get_all_by_label(label) {
            assert!(node.rect().right() <= 172.0, "{label}: {:?}", node.rect());
        }
    }
    // The fields beside their names too: the widest row's value.
    for label in ["Pitch (°)", "Window length (m)", "Side thickness (m)"] {
        let row = harness.get_by_label(label).rect();
        let fields: Vec<egui::Rect> = harness
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .map(|node| node.rect())
            .filter(|rect| (rect.center().y - row.center().y).abs() < 4.0)
            .collect();
        assert_eq!(fields.len(), 1, "{label}: its field beside it");
        assert!(
            fields[0].right() <= 172.0,
            "{label}'s field: {:?}",
            fields[0]
        );
    }
}

#[test]
fn a_solar_panel_placed_on_a_slope_lies_on_it() {
    // Lot 9t, at the user's check of 2b: a solar panel is an object of the catalogue, laid on the roof's slope it is
    // placed over, at its pitch, its front down the slope; dragged over another slope, laid on that one.
    let mut harness = roofing();
    harness.get_by_label("Gable").click();
    harness.run();
    tap_model(&mut harness, [3.0, 2.0]);
    let roof = first_floor(&harness).roofs.last().unwrap().clone();
    let south = h3d_core::solid::slope_at(&roof, DVec2::new(3.0, 1.0)).expect("the south slope");
    harness.get_by_label("Object").click();
    harness.run();
    type_into(&mut harness, "Search", "Solar panel");
    harness.get_by_label("Solar panel").click();
    harness.run();
    tap_model(&mut harness, [3.0, 1.0]);
    let panel = |harness: &Harness<'static, App>| {
        first_floor(harness)
            .objects
            .into_iter()
            .find(|object| {
                object.asset == Some(h3d_core::model::AssetRef::Library("solar-panel".to_owned()))
            })
            .expect("a panel placed")
    };
    let placed = panel(&harness);
    assert!(
        (placed.tilt.in_radians() - south.pitch.in_radians()).abs() < 1e-9,
        "{placed:?}"
    );
    assert!(
        placed.rotation.in_degrees().abs() < 1e-9,
        "its front down the slope, -y: {placed:?}"
    );
    let over = placed.position.z - south.height.in_metres();
    assert!(over > 0.0 && over < 0.02, "just over the top: {placed:?}");
    assert_eq!(harness.state().selected(), Some(placed.id));
    // Dragged along the slope, then over the north one: laid on each.
    harness.get_by_label("Select").click();
    harness.run();
    crate::drag_in_plan(&mut harness, [3.0, 1.0], [5.0, 1.0]);
    let along = panel(&harness);
    assert!(
        along.position.truncate().distance(DVec2::new(5.0, 1.0)) < 0.01,
        "{along:?}"
    );
    assert!(
        (along.position.z - placed.position.z).abs() < 0.01,
        "{along:?}"
    );
    crate::drag_in_plan(&mut harness, [5.0, 1.0], [5.0, 6.0]);
    let north = panel(&harness);
    assert!(
        (north.rotation.in_degrees().abs() - 180.0).abs() < 1e-6,
        "its front down the north slope: {north:?}"
    );
    assert!((north.tilt.in_radians() - south.pitch.in_radians()).abs() < 1e-9);
    // Its tilt typed in the side panel, as any object's.
    type_into(&mut harness, "Tilt (°)", "10");
    assert!((panel(&harness).tilt.in_degrees() - 10.0).abs() < 1e-9);
    // Each its edit.
    for _ in 0..3 {
        harness.get_by_label("Undo").click();
        harness.run();
    }
    assert_eq!(panel(&harness), placed);
}

#[test]
fn a_solar_panel_is_laid_on_an_imported_roof_from_the_storey_below() {
    // The user's check of 9t: a panel placed over their imported roof stood on the floor. The sample's roof keeps
    // LH3D's faces, on the first floor; the panel is placed with the ground floor shown, and goes to the roof's level.
    let mut harness = editing_the_sample();
    harness.set_size(egui::vec2(1280.0, 1400.0));
    harness.run();
    let project = harness.state().project().unwrap().clone();
    let roof = project.storeys[1].level.roofs[0].clone();
    assert!(
        !roof.imported_faces.is_empty(),
        "the sample's roof keeps LH3D's faces"
    );
    let at = DVec2::new(3.0, 1.0);
    let top = h3d_core::solid::slope_at(&roof, at).expect("the sample's roof over that point");
    harness.get_by_label("Object").click();
    harness.run();
    type_into(&mut harness, "Search", "Solar panel");
    harness.get_by_label("Solar panel").click();
    harness.run();
    tap_model(&mut harness, [at.x, at.y]);
    // Of the roof's level, the first floor, which draws and hides it with its roof; said, the ground floor's plan
    // no longer drawing it.
    let project = harness.state().project().unwrap().clone();
    let solar = |level: &h3d_core::model::Level| {
        level
            .objects
            .iter()
            .find(|object| {
                object.asset == Some(h3d_core::model::AssetRef::Library("solar-panel".to_owned()))
            })
            .cloned()
    };
    assert_eq!(solar(&project.storeys[0].level), None);
    let panel = solar(&project.storeys[1].level).expect("on the first floor, its roof's");
    harness.get_by_label_contains("Solar panel laid on a roof of the First floor");
    // Its height from the first floor's: the roof's top there.
    let over = panel.position.z - top.height.in_metres();
    assert!(over > 0.0 && over < 0.02, "{panel:?}");
    assert!(
        (panel.tilt.in_radians() - top.pitch.in_radians()).abs() < 1e-9,
        "{panel:?}"
    );
}

#[test]
fn a_solar_panel_is_placed_by_a_tap_on_the_roof_in_3d() {
    // The user's check of 9t: a tap on a slope in the 3D view selected the roof. With the Object tool, it places
    // there, as a tap in the plan does: on the sample's imported roof, its first floor shown.
    let mut harness = editing_the_sample();
    show_level(&mut harness, "First floor");
    let project = harness.state().project().unwrap().clone();
    let roof = project.storeys[1].level.roofs[0].clone();
    let at = DVec2::new(3.0, 1.5);
    let top = h3d_core::solid::slope_at(&roof, at).expect("the sample's roof over that point");
    harness.get_by_label("Object").click();
    harness.run();
    type_into(&mut harness, "Search", "Solar panel");
    harness.get_by_label("Solar panel").click();
    harness.run();
    let z = top.height.in_metres() + project.storeys[1].elevation.in_metres();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "metres of a house, well within f32"
    )]
    let point = glam::Vec3::new(at.x as f32, at.y as f32, z as f32);
    let pos = crate::select::in_3d_view(&harness, point);
    crate::tap(&mut harness, pos);
    let panel = first_floor(&harness)
        .objects
        .into_iter()
        .find(|object| {
            object.asset == Some(h3d_core::model::AssetRef::Library("solar-panel".to_owned()))
        })
        .expect("placed by the tap in 3D");
    // Where the tap meets the roof, within what a pointer's pixel and the view's fit leave; laid on the roof there.
    assert!(panel.position.truncate().distance(at) < 0.5, "{panel:?}");
    let under = h3d_core::solid::slope_at(&roof, panel.position.truncate()).expect("on the roof");
    let over = panel.position.z - under.height.in_metres();
    assert!(over > 0.0 && over < 0.02, "{panel:?}");
    assert!(
        (panel.tilt.in_radians() - top.pitch.in_radians()).abs() < 1e-6,
        "{panel:?}"
    );
    assert_eq!(
        harness.state().selected(),
        Some(panel.id),
        "the panel, not the roof"
    );
}
