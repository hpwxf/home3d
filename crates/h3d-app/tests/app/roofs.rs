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
    crate::choose(&mut harness, "Roof");
    harness.run();
    harness
}

#[test]
fn the_roof_tool_draws_a_gable_roof_on_a_storey() {
    let mut harness = roofing();
    choose_template(&mut harness, "Gable");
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
    // The Window tool, off any wall (the user's check of 9t: the Roof tool no longer places them).
    crate::choose(&mut harness, "Window");
    harness.run();
    harness.get_by_label_contains("tap a wall, or a roof's slope");
    // On the slope rising from y = -0.125, its middle where tapped.
    tap_model(&mut harness, [3.0, 1.5]);
    let level = first_floor(&harness);
    let placed = level.roofs.iter().find(|r| r.id == roof).unwrap();
    let windows: Vec<_> = placed.slope_windows().collect();
    assert_eq!(windows.len(), 1, "placed");
    let window = windows[0].clone();
    assert_eq!(harness.state().selected(), Some(window.id));
    harness.get_by_label_contains("On its slope: 0.78 by 1.18 m");
    // Off any wall and any roof: nothing, and why.
    tap_model(&mut harness, [10.0, 3.5]);
    harness.get_by_label_contains("tap on a wall, or on a roof's slope");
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
    crate::choose(&mut harness, "Roof");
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
fn an_l_drawn_askew_is_roofed_as_drawn() {
    // An L whose stem's inner wall runs 1.4° askew, then 5°: roofed over the walls as they stand, neither squared
    // nor refused (lot 11a: the generator takes any outline).
    for off in [4.1, 4.35] {
        let bundle = first_floor_walls(&[
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [off, 8.0],
            [0.0, 8.0],
        ]);
        let mut harness = roofing_bundle(&bundle);
        choose_template(&mut harness, "Hip");
        harness.run();
        tap_model(&mut harness, [2.0, 2.0]);
        let level = first_floor(&harness);
        assert_eq!(level.roofs.len(), 2, "{off}: roofed");
        let roof = level.roofs.last().unwrap();
        assert_eq!(h3d_core::solid::generates(roof), Ok(()));
        // The stem's inner corner where the walls put it, not squared.
        assert!(
            roof.outline
                .points()
                .iter()
                .any(|p| (p.y - 8.1).abs() < 0.2 && p.x > 4.0 + (off - 4.0) / 2.0),
            "{off}: {:?}",
            roof.outline
        );
        assert!(harness.query_by_label_contains("squared").is_none());
    }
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
fn an_imported_hole_is_said_left_open_and_kept() {
    // LH3D's hole, built since lot 11c as a gable left open (11c's review), an open side of its own since 11g: said
    // so, kept a hole by an edit.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.storeys[1].level.roofs[0].sides[1].kind = RoofSideKind::Hole;
    let mut harness = roofing_bundle(&bundle);
    let roof = first_floor(&harness).roofs[0].clone();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label("Next side").click();
    harness.run();
    harness.get_by_label_contains("left open");
    harness.get_by_label("Previous side").click();
    harness.run();
    type_into(&mut harness, "Side overhang (m)", "0.5");
    let edited = first_floor(&harness).roofs[0].clone();
    assert_eq!(edited.imported_faces.len(), 0);
    assert_eq!(edited.sides[1].kind, RoofSideKind::Hole, "still a hole");
    assert_eq!(h3d_core::solid::generates(&edited), Ok(()));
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
        "Template",
        "Ridges at one height",
        "Apply to the roof",
        "Turn a quarter",
        "Pitch (°)",
        "Overhang (m)",
        "Thickness (m)",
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
    for label in ["Pitch (°)", "Side thickness (m)"] {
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
    choose_template(&mut harness, "Gable");
    harness.run();
    tap_model(&mut harness, [3.0, 2.0]);
    let roof = first_floor(&harness).roofs.last().unwrap().clone();
    let south = h3d_core::solid::slope_at(&roof, DVec2::new(3.0, 1.0)).expect("the south slope");
    crate::choose(&mut harness, "Object");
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
    crate::choose(&mut harness, "Object");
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
    harness.get_by_label_contains("Solar panel placed on a roof of the First floor");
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
    crate::choose(&mut harness, "Object");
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

/// The sample in the edit mode on its first floor, its imported roof removed and a gable roof put over its walls by
/// the Roof tool; that roof.
fn gable_roof_alone() -> (Harness<'static, App>, h3d_core::model::Roof) {
    // The window's first size kept: the 3D view's fit, made at the first frame, is the one `in_3d_view` reckons.
    let mut harness = editing_the_sample();
    show_level(&mut harness, "First floor");
    crate::choose(&mut harness, "Roof");
    harness.run();
    let imported = first_floor(&harness).roofs[0].id;
    harness.state_mut().select(Some(imported));
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    choose_template(&mut harness, "Gable");
    harness.run();
    tap_model(&mut harness, [3.0, 2.0]);
    let roofs = first_floor(&harness).roofs;
    assert_eq!(roofs.len(), 1, "the gable roof alone");
    (harness, roofs[0].clone())
}

#[test]
fn a_roof_window_is_placed_by_the_window_tool_from_the_storey_below() {
    // The user's check of 9t: the Window tool places windows on a slope, as the Object tool lays panels, the roof's
    // level taking it.
    let (mut harness, roof) = gable_roof_alone();
    show_level(&mut harness, "Ground floor");
    crate::choose(&mut harness, "Window");
    harness.run();
    // Inside the house, off any wall of the ground floor.
    tap_model(&mut harness, [3.0, 1.5]);
    let placed = first_floor(&harness).roofs[0].clone();
    assert_eq!(
        placed.slope_windows().count(),
        1,
        "on the first floor's roof"
    );
    harness.get_by_label_contains("Roof window placed on a roof of the First floor");
    assert_eq!(placed.id, roof.id);
}

#[test]
fn a_roof_window_is_placed_by_a_tap_on_the_roof_in_3d() {
    let (mut harness, roof) = gable_roof_alone();
    crate::choose(&mut harness, "Window");
    harness.run();
    let at = DVec2::new(3.0, 1.5);
    let top = h3d_core::solid::slope_at(&roof, at).expect("its south slope");
    let project = harness.state().project().unwrap().clone();
    let z = top.height.in_metres() + project.storeys[1].elevation.in_metres();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "metres of a house, well within f32"
    )]
    let point = glam::Vec3::new(at.x as f32, at.y as f32, z as f32);
    let pos = crate::select::in_3d_view(&harness, point);
    crate::tap(&mut harness, pos);
    let placed = first_floor(&harness).roofs[0].clone();
    let windows: Vec<_> = placed.slope_windows().collect();
    assert_eq!(windows.len(), 1, "placed on the roof the tap met");
    assert_eq!(
        harness.state().selected(),
        Some(windows[0].id),
        "the window, not the roof"
    );
}

#[test]
fn in_3d_the_window_tool_takes_a_wall_under_an_imported_roof_or_the_roof() {
    // The review of the roof windows by the Window tool: in the 3D view, a tap on a wall under the sample's imported
    // roof places a window in the wall. The user's check: a tap on that imported roof places one on it, in space in
    // its face's plane as LH3D's own, dressed by the roof window kit, and removed alone.
    let mut harness = editing_the_sample();
    show_level(&mut harness, "First floor");
    crate::choose(&mut harness, "Window");
    harness.run();
    let project = harness.state().project().unwrap().clone();
    let elevation = project.storeys[1].elevation.in_metres();
    let before = first_floor(&harness).openings.len();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "metres of a house, well within f32"
    )]
    let on_the_wall = glam::Vec3::new(6.0, -0.13, (elevation + 1.3) as f32);
    let pos = crate::select::in_3d_view(&harness, on_the_wall);
    crate::tap(&mut harness, pos);
    assert_eq!(
        first_floor(&harness).openings.len(),
        before + 1,
        "a window in the wall"
    );
    let roof = first_floor(&harness).roofs[0].clone();
    let at = DVec2::new(3.0, 1.5);
    let top = h3d_core::solid::slope_at(&roof, at).expect("the sample's roof");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "metres of a house, well within f32"
    )]
    let on_the_roof = glam::Vec3::new(3.0, 1.5, (top.height.in_metres() + elevation) as f32);
    let pos = crate::select::in_3d_view(&harness, on_the_roof);
    crate::tap(&mut harness, pos);
    let placed = first_floor(&harness).roofs[0].clone();
    assert_eq!(placed.windows.len(), roof.windows.len() + 1, "one more");
    let window = placed.windows.last().unwrap().clone();
    assert!(
        h3d_core::roofing::is_ours(&window),
        "dressed by the kit: {window:?}"
    );
    assert!(
        !placed.imported_faces.is_empty(),
        "the roof keeps LH3D's faces"
    );
    assert_eq!(harness.state().selected(), Some(window.id));
    // Built from the kit in 3D.
    let project = harness.state().project().unwrap().clone();
    let solids = h3d_core::solid::project(
        &project,
        harness.state().files().unwrap(),
        h3d_app::library::embedded(),
    );
    assert!(solids[2].of(window.id).count() > 0, "dressed by the kit");
    // Its size set once selected, as a window on a generated roof's slope: where it is, in its face's plane.
    harness.get_by_label_contains("On its slope: 0.78 by 1.18 m");
    type_into(&mut harness, "Width (m)", "1");
    let resized = first_floor(&harness).roofs[0]
        .windows
        .last()
        .unwrap()
        .clone();
    assert_eq!(resized.id, window.id);
    assert!(
        (resized.outline[0].distance(resized.outline[1]) - 1.0).abs() < 1e-9,
        "{resized:?}"
    );
    let middle = |w: &h3d_core::model::RoofWindow| {
        w.outline.iter().map(|p| p.truncate()).sum::<DVec2>() / 4.0
    };
    assert!(middle(&resized).distance(middle(&window)) < 1e-9);
    // Too wide for its slope: refused, said.
    type_into(&mut harness, "Width (m)", "20");
    harness.get_by_label_contains("a roof window must lie within its slope");
    assert_eq!(
        first_floor(&harness).roofs[0].windows.last().unwrap(),
        &resized
    );
    // Removed alone, the roof keeping LH3D's own window.
    harness.get_by_label("Delete").click();
    harness.run();
    assert_eq!(first_floor(&harness).roofs[0], roof);
}

#[test]
fn a_roof_window_is_dragged_along_its_slope_with_select() {
    // The user's check of 9t: solar panels moved on the roof with Select, roof windows did not. On a generated roof's
    // slope, then one of ours on the sample's imported roof, each by a drag, one edit.
    let middle_on_slope = |roof: &h3d_core::model::Roof| {
        let (side, window) = roof
            .sides
            .iter()
            .enumerate()
            .find_map(|(side, s)| Some((side, s.windows.first()?)))
            .expect("a window on a slope");
        let corners = h3d_core::roofing::window_outline(roof, side, window).unwrap();
        corners.iter().map(|p| p.truncate()).sum::<DVec2>() / 4.0
    };
    let (mut harness, _) = gable_roof_alone();
    crate::choose(&mut harness, "Window");
    harness.run();
    tap_model(&mut harness, [3.0, 1.5]);
    let placed = first_floor(&harness).roofs[0].clone();
    assert!(middle_on_slope(&placed).distance(DVec2::new(3.0, 1.5)) < 1e-6);
    harness.get_by_label("Select").click();
    harness.run();
    crate::drag_in_plan(&mut harness, [3.0, 1.5], [5.0, 1.5]);
    let moved = first_floor(&harness).roofs[0].clone();
    assert!(
        middle_on_slope(&moved).distance(DVec2::new(5.0, 1.5)) < 0.05,
        "{:?}",
        middle_on_slope(&moved)
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(first_floor(&harness).roofs[0], placed, "one edit");
    // An object under the window keeps a drag starting on it: the window takes only what would pan.
    crate::choose(&mut harness, "Object");
    harness.run();
    type_into(&mut harness, "Search", "Ceiling light");
    harness.get_by_label("Ceiling light").click();
    harness.run();
    tap_model(&mut harness, [3.0, 1.5]);
    let light = first_floor(&harness).objects.last().unwrap().clone();
    harness.get_by_label("Select").click();
    harness.run();
    crate::drag_in_plan(&mut harness, [3.0, 1.5], [3.0, 2.5]);
    let after = first_floor(&harness);
    let moved = after.objects.iter().find(|o| o.id == light.id).unwrap();
    assert!(
        moved
            .position
            .truncate()
            .distance(light.position.truncate())
            > 0.5,
        "{moved:?}"
    );
    assert_eq!(after.roofs[0], placed, "the window stays");

    let mut harness = editing_the_sample();
    show_level(&mut harness, "First floor");
    crate::choose(&mut harness, "Window");
    harness.run();
    tap_model(&mut harness, [3.0, 1.5]);
    let ours = |harness: &Harness<'static, App>| {
        first_floor(harness).roofs[0]
            .windows
            .iter()
            .find(|window| h3d_core::roofing::is_ours(window))
            .cloned()
            .expect("ours")
    };
    let middle = |window: &h3d_core::model::RoofWindow| {
        window.outline.iter().map(|p| p.truncate()).sum::<DVec2>() / 4.0
    };
    let placed = ours(&harness);
    harness.get_by_label("Select").click();
    harness.run();
    crate::drag_in_plan(&mut harness, [3.0, 1.5], [5.0, 1.5]);
    let moved = ours(&harness);
    assert_eq!(moved.id, placed.id);
    assert!(
        middle(&moved).distance(DVec2::new(5.0, 1.5)) < 0.05,
        "{moved:?}"
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ours(&harness), placed, "one edit");
}

#[test]
fn an_object_going_to_the_site_is_not_said_placed_on_a_roof() {
    // The reproduction of 9v: the car (here a tree, which the app embeds), placed with a storey shown, goes to the site
    // as it should, and the status bar said it was placed on a roof of the site, a solar panel's notice.
    let mut harness = editing_the_sample();
    crate::choose(&mut harness, "Object");
    harness.run();
    type_into(&mut harness, "Search", "Broadleaf tree");
    harness.get_by_label("Broadleaf tree").click();
    harness.run();
    let before = harness.state().project().unwrap().site.objects.len();
    tap_model(&mut harness, [4.5, 3.5]);
    assert_eq!(
        harness.state().project().unwrap().site.objects.len(),
        before + 1,
        "on the site"
    );
    assert!(
        harness
            .query_by_label_contains("placed on a roof")
            .is_none(),
        "no solar panel's notice"
    );
}

/// The sample with a storey of its own above its first floor, without walls (as LH3D's custom roofs stand on one), in
/// the edit mode, that storey shown, the Roof tool chosen, a tall window.
fn roofing_a_level_without_walls() -> Harness<'static, App> {
    let mut bundle = h3d_core::sample::bundle();
    let first = bundle.project.storeys[1].clone();
    bundle.project.storeys.push(h3d_core::model::Storey {
        id: h3d_core::Id::from_u128(0xA771C),
        name: "Attic".to_owned(),
        elevation: first.elevation + first.height,
        height: h3d_core::Length::metres(2.0),
        floor: None,
        level: Level::default(),
    });
    let mut harness = roofing_bundle(&bundle);
    show_level(&mut harness, "Attic");
    crate::choose(&mut harness, "Roof");
    harness.run();
    harness
}

/// The attic of [`roofing_a_level_without_walls`].
fn attic(harness: &Harness<'static, App>) -> Level {
    harness.state().project().unwrap().storeys[2].level.clone()
}

#[test]
fn a_roof_drawn_by_two_corners_on_a_level_without_walls() {
    let mut harness = roofing_a_level_without_walls();
    harness.get_by_label("A rectangle").click();
    harness.run();
    // Away from the walls below, which the corners would snap to.
    tap_model(&mut harness, [1.5, 1.5]);
    assert!(attic(&harness).roofs.is_empty(), "one corner makes no roof");
    tap_model(&mut harness, [4.5, 5.0]);
    let level = attic(&harness);
    assert_eq!(level.roofs.len(), 1);
    let roof = &level.roofs[0];
    let (low, high) = roof.outline.bounds().unwrap();
    assert!(low.abs_diff_eq(DVec2::new(1.5, 1.5), 1e-6), "{low}");
    assert!(high.abs_diff_eq(DVec2::new(4.5, 5.0), 1e-6), "{high}");
    assert_eq!(roof.outline.points().len(), 4);
    assert_eq!(
        roof.base,
        h3d_core::Length::ZERO,
        "on the floor: no wall under it"
    );
    assert_eq!(h3d_core::solid::generates(roof), Ok(()));
    assert_eq!(harness.state().selected(), Some(roof.id));
}

#[test]
fn a_roof_drawn_corner_by_corner_closes_on_its_first_corner() {
    let mut harness = roofing_a_level_without_walls();
    harness.get_by_label("By its corners").click();
    harness.run();
    for corner in [[1.5, 1.5], [4.5, 1.5], [4.5, 5.0], [1.5, 5.0]] {
        tap_model(&mut harness, corner);
    }
    assert!(attic(&harness).roofs.is_empty(), "not closed yet");
    // A tap on its first corner closes it.
    tap_model(&mut harness, [1.5, 1.5]);
    let level = attic(&harness);
    assert_eq!(level.roofs.len(), 1);
    let (low, high) = level.roofs[0].outline.bounds().unwrap();
    assert!(low.abs_diff_eq(DVec2::new(1.5, 1.5), 1e-6), "{low}");
    assert!(high.abs_diff_eq(DVec2::new(4.5, 5.0), 1e-6), "{high}");
    assert_eq!(level.roofs[0].base, h3d_core::Length::ZERO);
    // Done closes it too, for a finger: a triangle, a shed roof over it.
    choose_template(&mut harness, "Shed");
    harness.run();
    for corner in [[6.5, 1.5], [8.0, 1.5], [8.0, 5.0]] {
        tap_model(&mut harness, corner);
    }
    harness.get_by_label("Done").click();
    harness.run();
    let level = attic(&harness);
    assert_eq!(level.roofs.len(), 2);
    assert_eq!(level.roofs[1].outline.points().len(), 3);
}

#[test]
fn a_roof_s_elevation_typed_raises_it() {
    let mut harness = roofing_a_level_without_walls();
    // Over the walls on a level without walls: those below, the roof on the attic's floor.
    tap_model(&mut harness, [3.0, 2.0]);
    let level = attic(&harness);
    assert_eq!(level.roofs.len(), 1);
    let roof = level.roofs[0].clone();
    assert_eq!(roof.base, h3d_core::Length::ZERO);
    let (low, high) = roof.outline.bounds().unwrap();
    assert!(low.abs_diff_eq(DVec2::splat(-0.125), 1e-9), "{low}");
    assert!(high.abs_diff_eq(DVec2::new(9.125, 7.125), 1e-9), "{high}");
    // Its elevation typed: its base above the attic's floor.
    type_into(&mut harness, "Elevation (m)", "0.5");
    let raised = attic(&harness).roofs[0].clone();
    assert_eq!(raised.base, h3d_core::Length::metres(0.5));
    assert_eq!(raised.outline, roof.outline);
}

#[test]
fn a_roof_s_corners_snap_as_the_wall_tool_s_points() {
    // On the first floor, its walls' outer corners at (-0.125, -0.125) and (9.125, 7.125): taps a few centimetres off
    // them land on them, and the roof over the walls stands on the storey's top.
    let mut harness = roofing();
    harness.get_by_label("A rectangle").click();
    harness.run();
    tap_model(&mut harness, [-0.1, -0.1]);
    tap_model(&mut harness, [9.1, 7.1]);
    let level = first_floor(&harness);
    assert_eq!(level.roofs.len(), 2, "the sample's and the new one");
    let roof = level.roofs.last().unwrap();
    let (low, high) = roof.outline.bounds().unwrap();
    assert!(low.abs_diff_eq(DVec2::splat(-0.125), 1e-9), "{low}");
    assert!(high.abs_diff_eq(DVec2::new(9.125, 7.125), 1e-9), "{high}");
    assert_eq!(
        roof.base,
        h3d_core::Length::metres(2.5),
        "on the walls' top"
    );
    // A second corner in line with the first: no roof, the first corner kept for the next tap.
    tap_model(&mut harness, [1.5, 1.5]);
    tap_model(&mut harness, [4.5, 1.5]);
    harness.get_by_label_contains("a rectangle needs a width and a length");
    tap_model(&mut harness, [4.5, 5.0]);
    let level = first_floor(&harness);
    assert_eq!(level.roofs.len(), 3, "made from the first corner kept");
    let (low, _) = level.roofs[2].outline.bounds().unwrap();
    assert!(low.abs_diff_eq(DVec2::splat(1.5), 1e-6), "{low}");
}

#[test]
fn close_the_gables_puts_walls_under_them() {
    // A gable roof drawn on the attic, over 3 by 3.5 m: its sides along y slope, the two along x are gables.
    let mut harness = roofing_a_level_without_walls();
    harness.get_by_label("A rectangle").click();
    harness.run();
    tap_model(&mut harness, [1.5, 1.5]);
    tap_model(&mut harness, [4.5, 5.0]);
    let roof = attic(&harness).roofs[0].clone();
    assert_eq!(harness.state().selected(), Some(roof.id));
    harness.get_by_label("Close the gables with walls").click();
    harness.run();
    let level = attic(&harness);
    assert_eq!(level.walls.len(), 2, "a wall per gable");
    for wall in &level.walls {
        let apex = wall.apex_within().expect("its top turns under the ridge");
        assert!(apex.height > wall.height_start && apex.height > wall.height_end);
    }
    harness.get_by_label_contains("Closed the gables with 2 walls");
    // Again: closed already, said.
    harness.get_by_label("Close the gables with walls").click();
    harness.run();
    harness.get_by_label_contains("its gables are closed already");
    assert_eq!(attic(&harness).walls.len(), 2);
}

#[test]
fn a_door_goes_under_a_gable_s_apex_and_the_apex_is_set() {
    // The attic's roof over 1.5 to 4.5 by 1.5 to 5.0 m, its gables along x, closed: the south gable's wall on y =
    // 1.625 (25 cm thick), its apex under the ridge at x = 3.
    let mut harness = roofing_a_level_without_walls();
    harness.get_by_label("A rectangle").click();
    harness.run();
    tap_model(&mut harness, [1.5, 1.5]);
    tap_model(&mut harness, [4.5, 5.0]);
    harness.get_by_label("Close the gables with walls").click();
    harness.run();
    let south = attic(&harness)
        .walls
        .iter()
        .find(|w| w.start.y < 2.0)
        .expect("the south gable's wall")
        .clone();
    // A door tapped under the apex: fitted under the wall's top on both its sides, lower than the apex.
    crate::choose(&mut harness, "Door");
    harness.run();
    tap_model(&mut harness, [3.0, 1.625]);
    let level = attic(&harness);
    let door = level.openings.first().expect("a door in the gable's wall");
    assert_eq!(door.wall, south.id);
    let extent = door.extent().unwrap();
    for side in [extent.start, extent.start + extent.width] {
        assert!(
            extent.head <= south.top_at(side) + h3d_core::Length::metres(1e-9),
            "{extent:?} under {:?}",
            south.top_at(side)
        );
    }
    // The wall selected, its apex's height typed.
    harness.state_mut().select(Some(south.id));
    harness.run();
    type_into(&mut harness, "Apex height (m)", "1.2");
    let wall = attic(&harness)
        .walls
        .iter()
        .find(|w| w.id == south.id)
        .unwrap()
        .clone();
    assert_eq!(wall.apex.unwrap().height, h3d_core::Length::metres(1.2));
}

#[test]
fn up_to_the_roof_binds_the_wall_selected() {
    // The attic's roof closed at its gables: their walls rise to it, ticked; let go and risen again from the
    // panel (journal/D-009, R-new-bind). A wall no roof lies over: greyed.
    let mut harness = roofing_a_level_without_walls();
    harness.get_by_label("A rectangle").click();
    harness.run();
    tap_model(&mut harness, [1.5, 1.5]);
    tap_model(&mut harness, [4.5, 5.0]);
    let roof = attic(&harness).roofs[0].id;
    harness.get_by_label("Close the gables with walls").click();
    harness.run();
    let south = attic(&harness)
        .walls
        .iter()
        .find(|w| w.start.y < 2.0)
        .expect("the south gable's wall")
        .id;
    let rises = |harness: &Harness<'static, App>| {
        attic(harness)
            .walls
            .iter()
            .find(|w| w.id == south)
            .unwrap()
            .roof
    };
    assert_eq!(rises(&harness), Some(roof));
    harness.state_mut().select(Some(south));
    harness.run();
    harness.get_by_label("Up to the roof").click();
    harness.run();
    assert_eq!(rises(&harness), None, "let go");
    harness.get_by_label("Up to the roof").click();
    harness.run();
    assert_eq!(rises(&harness), Some(roof), "risen again");
    // A wall no generated roof lies over (the sample's roof keeps LH3D's faces): greyed.
    let bundle = first_floor_walls(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
    let mut harness = roofing_bundle(&bundle);
    harness
        .state_mut()
        .select(Some(h3d_core::Id::from_u128(0x9_1000)));
    harness.run();
    assert!(
        harness
            .get_by_label("Up to the roof")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_roof_s_ridge_is_turned_from_its_panel() {
    // No such row before the roof is made: the tool makes the ridge along the longest side.
    let mut harness = roofing();
    assert!(
        harness.query_by_label("Turn a quarter").is_none(),
        "no longer the tool's"
    );
    tap_model(&mut harness, [3.0, 2.0]);
    let roof = first_floor(&harness).roofs.last().unwrap().clone();
    harness.get_by_label("Turn a quarter").click();
    harness.run();
    let turned = first_floor(&harness).roofs.last().unwrap().clone();
    assert_eq!(turned.id, roof.id);
    for (side, before) in turned.sides.iter().zip(&roof.sides) {
        assert_ne!(
            matches!(side.kind, RoofSideKind::Slope { .. }),
            matches!(before.kind, RoofSideKind::Slope { .. }),
            "slopes and gables swapped"
        );
    }
    // Undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(first_floor(&harness).roofs.last().unwrap(), &roof);
    // A window on a slope turns with the roof, onto a slope still.
    crate::choose(&mut harness, "Window");
    harness.run();
    tap_model(&mut harness, [3.0, 1.5]);
    assert_eq!(
        first_floor(&harness)
            .roofs
            .last()
            .unwrap()
            .slope_windows()
            .count(),
        1
    );
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label("Turn a quarter").click();
    harness.run();
    let turned = first_floor(&harness).roofs.last().unwrap().clone();
    let side = turned
        .sides
        .iter()
        .find(|side| !side.windows.is_empty())
        .expect("its window kept");
    assert!(matches!(side.kind, RoofSideKind::Slope { .. }));
    assert_eq!(h3d_core::solid::generates(&turned), Ok(()));
    // Its gables closed by walls, then the ridge turned: the walls follow, said; undone at once.
    harness.get_by_label("Close the gables with walls").click();
    harness.run();
    let closed = first_floor(&harness);
    harness.get_by_label("Turn a quarter").click();
    harness.run();
    harness.get_by_label_contains("the walls closing its gables following");
    let level = first_floor(&harness);
    let roof = level.roofs.last().unwrap();
    assert_eq!(
        level
            .walls
            .iter()
            .filter(|w| w.closes.is_some_and(|c| c.roof == roof.id) && w.apex_within().is_some())
            .count(),
        2,
        "its new gables closed"
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(first_floor(&harness), closed);
}

#[test]
fn a_roof_over_regions_covers_a_garage_and_its_utility_room() {
    // The sample's first floor walls replaced by a house of 8 by 6 m, a garage of 8 by 4 m north of it and a utility
    // room of 2 by 2 m in the garage's east corner, 20 cm thick, the garage an L round it.
    let mut bundle = h3d_core::sample::bundle();
    let level = &mut bundle.project.storeys[1].level;
    let model = level.walls[0].clone();
    let segments: [([f64; 2], [f64; 2]); 9] = [
        ([0.0, 0.0], [8.0, 0.0]),
        ([8.0, 0.0], [8.0, 6.0]),
        ([8.0, 6.0], [8.0, 10.0]),
        ([8.0, 10.0], [0.0, 10.0]),
        ([0.0, 10.0], [0.0, 6.0]),
        ([0.0, 6.0], [0.0, 0.0]),
        ([0.0, 6.0], [8.0, 6.0]),
        ([6.0, 6.0], [6.0, 8.0]),
        ([6.0, 8.0], [8.0, 8.0]),
    ];
    level.walls = segments
        .iter()
        .enumerate()
        .map(|(k, &(start, end))| h3d_core::model::Wall {
            id: h3d_core::Id::from_u128(0x9_2000 + u128::try_from(k).unwrap()),
            start: start.into(),
            end: end.into(),
            thickness: h3d_core::Length::metres(0.2),
            ..model.clone()
        })
        .collect();
    level.openings.clear();
    level.roofs.clear();
    let mut harness = roofing_bundle(&bundle);
    harness.get_by_label("Over regions").click();
    harness.run();
    // The garage tapped twice: chosen, then let go.
    tap_model(&mut harness, [2.0, 8.0]);
    tap_model(&mut harness, [2.0, 8.0]);
    harness.get_by_label("Done").click();
    harness.run();
    assert!(first_floor(&harness).roofs.is_empty(), "nothing chosen");
    // The garage and the utility room, then Done: one roof stopping at the house's wall. A drag between the taps
    // pans the plan, as a finger reaches the next region.
    tap_model(&mut harness, [2.0, 8.0]);
    let before = harness.state().plan_to_screen([7.0, 7.0]).unwrap();
    crate::drag_in_plan(&mut harness, [4.0, 4.0], [4.5, 4.0]);
    let after = harness.state().plan_to_screen([7.0, 7.0]).unwrap();
    assert!(
        (after.x - before.x).abs() > 1.0,
        "the plan panned: {before:?} then {after:?}"
    );
    tap_model(&mut harness, [7.0, 7.0]);
    harness.get_by_label("Done").click();
    harness.run();
    let level = first_floor(&harness);
    assert_eq!(level.roofs.len(), 1);
    let (low, high) = level.roofs[0].outline.bounds().unwrap();
    assert!(low.abs_diff_eq(DVec2::new(-0.1, 6.1), 1e-6), "{low}");
    assert!(high.abs_diff_eq(DVec2::new(8.1, 10.1), 1e-6), "{high}");
    assert_eq!(
        level.roofs[0].base,
        h3d_core::Length::metres(2.5),
        "on the walls' top"
    );
}

/// The point of `roof`'s outline at `index`, as an array for the plan's helpers.
fn corner_of(roof: &h3d_core::model::Roof, index: usize) -> DVec2 {
    roof.outline.points()[index]
}

#[test]
fn a_roof_s_corner_is_dragged_in_the_plan() {
    // Lot 11d: a roof selected shows a handle on each corner; dragged, its corner moves, one edit.
    let (mut harness, roof) = gable_roof_alone();
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    let from = corner_of(&roof, 2);
    let to = from + DVec2::new(0.5, 0.35);
    crate::drag_in_plan(&mut harness, from.into(), to.into());
    let moved = first_floor(&harness).roofs[0].clone();
    // The pointer's position is an `f32` in points: a few micrometres off where the model's point lies.
    assert!(
        corner_of(&moved, 2).distance(to) < 1e-5,
        "{:?}",
        moved.outline
    );
    assert_eq!(moved.sides, roof.sides);
    assert_eq!(harness.state().selection(), vec![roof.id], "still selected");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(first_floor(&harness).roofs[0], roof, "one edit");
    // Snapped as the Wall tool's points: dropped near the walls' outer corner, it lands on it.
    crate::drag_in_plan(&mut harness, from.into(), to.into());
    crate::drag_in_plan(
        &mut harness,
        to.into(),
        (from + DVec2::new(0.03, -0.02)).into(),
    );
    let back = first_floor(&harness).roofs[0].clone();
    assert!(
        corner_of(&back, 2).distance(from) < 1e-9,
        "{:?}",
        back.outline
    );
}

#[test]
fn an_imported_roof_s_corner_dragged_makes_it_ours() {
    let mut harness = roofing();
    harness.get_by_label("Select").click();
    harness.run();
    let roof = first_floor(&harness).roofs[0].clone();
    assert!(
        !roof.imported_faces.is_empty(),
        "the sample's roof keeps LH3D's faces"
    );
    harness.state_mut().select(Some(roof.id));
    harness.run();
    let from = corner_of(&roof, 2);
    let to = from + DVec2::new(0.6, 0.4);
    crate::drag_in_plan(&mut harness, from.into(), to.into());
    let moved = first_floor(&harness).roofs[0].clone();
    assert!(moved.imported_faces.is_empty(), "generated since");
    assert!(
        corner_of(&moved, 2).distance(to) < 1e-6,
        "{:?}",
        moved.outline
    );
    assert_eq!(h3d_core::solid::generates(&moved), Ok(()));
}

#[test]
fn a_corner_is_added_by_dragging_a_side_s_middle() {
    let (mut harness, roof) = gable_roof_alone();
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    let (a, b) = (corner_of(&roof, 0), corner_of(&roof, 1));
    let middle = (a + b) / 2.0;
    let out = (b - a).normalize().perp() * -1.0;
    let to = middle + out;
    crate::drag_in_plan(&mut harness, middle.into(), to.into());
    let added = first_floor(&harness).roofs[0].clone();
    assert_eq!(added.outline.points().len(), 5, "{:?}", added.outline);
    assert!(
        corner_of(&added, 1).distance(to) < 1e-6,
        "{:?}",
        added.outline
    );
    assert_eq!(added.sides[0].kind, roof.sides[0].kind);
    assert_eq!(added.sides[1].kind, roof.sides[0].kind);
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(first_floor(&harness).roofs[0], roof, "one edit");
    // The corner the drag added is no longer chosen once taken back.
    harness.get_by_label("No corner chosen");
}

#[test]
fn a_roof_s_corner_is_removed_from_the_panel() {
    let (mut harness, roof) = gable_roof_alone();
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    let (a, b) = (corner_of(&roof, 0), corner_of(&roof, 1));
    let middle = (a + b) / 2.0;
    let to = middle + (b - a).normalize().perp() * -1.0;
    crate::drag_in_plan(&mut harness, middle.into(), to.into());
    assert_eq!(first_floor(&harness).roofs[0].outline.points().len(), 5);
    // Another corner tapped is the one chosen, then the one added again.
    tap_model(&mut harness, corner_of(&roof, 2).into());
    harness.get_by_label("Corner 4 of 5");
    tap_model(&mut harness, to.into());
    harness.get_by_label("Corner 2 of 5");
    assert_eq!(
        harness.state().selection(),
        vec![roof.id],
        "the roof still selected"
    );
    harness.get_by_label("Remove the corner").click();
    harness.run();
    let removed = first_floor(&harness).roofs[0].clone();
    assert_eq!(removed.outline, roof.outline);
    assert_eq!(removed.sides, roof.sides);
}

#[test]
fn a_roof_s_corner_dragged_where_the_generator_refuses_is_said() {
    // An outline crossing itself: the roof stays where it last was built, the refusal said once the drag ends.
    let (mut harness, roof) = gable_roof_alone();
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    // The north-west corner taken east past the east side: its two edges cross that side.
    let from = corner_of(&roof, 3);
    let across = DVec2::new(
        corner_of(&roof, 1).x + 1.4,
        f64::midpoint(corner_of(&roof, 1).y, corner_of(&roof, 2).y),
    );
    crate::drag_in_plan(&mut harness, from.into(), across.into());
    let after = first_floor(&harness).roofs[0].clone();
    assert_eq!(h3d_core::solid::generates(&after), Ok(()));
    harness.get_by_label_contains("cannot be built");
}

/// The gable roof alone, Select chosen, nothing selected.
fn selecting_the_gable_roof() -> (Harness<'static, App>, h3d_core::model::Roof) {
    let (mut harness, roof) = gable_roof_alone();
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(None);
    harness.run();
    (harness, roof)
}

#[test]
fn a_roof_is_selected_by_a_tap_in_the_plan() {
    // Lot 11e, step 9's reserve: inside its outline, where nothing else is, or Select narrowed to roofs, as the Roof
    // tool chosen before leaves it.
    let (mut harness, roof) = selecting_the_gable_roof();
    tap_model(&mut harness, [4.5, 3.5]);
    assert_eq!(harness.state().selected(), Some(roof.id));
    // Not narrowed, a room there keeps the tap.
    crate::select::kind(&harness, "Roof").click();
    harness.run();
    harness.state_mut().select(None);
    harness.run();
    tap_model(&mut harness, [4.5, 3.5]);
    assert_ne!(harness.state().selected(), Some(roof.id));
    // The room deleted, nothing else there: the tap takes the roof, Select not narrowed.
    let deleted = harness.state().selected().expect("the room under the roof");
    harness.get_by_label("Delete").click();
    harness.run();
    assert!(first_floor(&harness).rooms.iter().all(|r| r.id != deleted));
    tap_model(&mut harness, [4.5, 3.5]);
    assert_eq!(harness.state().selected(), Some(roof.id));
}

#[test]
fn a_side_tapped_in_the_plan_is_shown_and_made_a_gable() {
    let (mut harness, roof) = selecting_the_gable_roof();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label("Side 1 of 4");
    // Its gables closed first: the side made a gable is closed as they are, in the same edit.
    harness.get_by_label("Close the gables with walls").click();
    harness.run();
    let closing = |harness: &Harness<'static, App>| {
        first_floor(harness)
            .walls
            .iter()
            .filter(|wall| wall.closes.is_some_and(|closing| closing.roof == roof.id))
            .count()
    };
    let closed = closing(&harness);
    assert!(closed >= 2, "{closed}");
    // Near the north edge, a little off its middle's handle: its side shown, the roof still selected.
    let (a, b) = (corner_of(&roof, 2), corner_of(&roof, 3));
    let near = a + (b - a) * 0.3 + DVec2::new(0.0, -0.05);
    tap_model(&mut harness, near.into());
    assert_eq!(harness.state().selected(), Some(roof.id));
    harness.get_by_label("Side 3 of 4");
    harness.get_by_label("Gable side").click();
    harness.run();
    let made = first_floor(&harness).roofs[0].clone();
    assert_eq!(made.sides[2].kind, h3d_core::model::RoofSideKind::Gable);
    assert_eq!(made.sides[0].kind, roof.sides[0].kind);
    assert!(
        closing(&harness) > closed,
        "the north wall raised under its gable"
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(closing(&harness), closed, "one edit");
}

#[test]
fn a_side_tapped_in_the_3d_view_is_shown() {
    let (mut harness, roof) = selecting_the_gable_roof();
    // The roof selected, its north side shown by a tap near its edge in the plan.
    harness.state_mut().select(Some(roof.id));
    harness.run();
    let (a, b) = (corner_of(&roof, 2), corner_of(&roof, 3));
    tap_model(&mut harness, (a + (b - a) * 0.3).into());
    harness.get_by_label("Side 3 of 4");
    // Its south slope, which the 3D view faces, tapped there over (3.0, 1.5): that side shown, the roof kept.
    let at = DVec2::new(3.0, 1.5);
    let top = h3d_core::solid::slope_at(&roof, at).expect("its south slope");
    let project = harness.state().project().unwrap().clone();
    let z = top.height.in_metres() + project.storeys[1].elevation.in_metres();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "metres of a house, well within f32"
    )]
    let point = glam::Vec3::new(at.x as f32, at.y as f32, z as f32);
    let pos = crate::select::in_3d_view(&harness, point);
    crate::tap(&mut harness, pos);
    assert_eq!(harness.state().selected(), Some(roof.id));
    harness.get_by_label("Side 1 of 4");
}

#[test]
fn a_roof_selected_shows_its_first_sloped_side() {
    let (mut harness, roof) = selecting_the_gable_roof();
    // Its ridge turned: its first side a gable now, its second sloped.
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label("Turn a quarter").click();
    harness.run();
    let turned = first_floor(&harness).roofs[0].clone();
    assert_eq!(turned.sides[0].kind, h3d_core::model::RoofSideKind::Gable);
    harness.state_mut().select(None);
    harness.run();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label("Side 2 of 4");
}

#[test]
fn the_pitch_of_every_slope_is_set_at_once() {
    let (mut harness, roof) = selecting_the_gable_roof();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    type_into(&mut harness, "Pitch of every slope (°)", "42");
    let set = first_floor(&harness).roofs[0].clone();
    for (side, was) in set.sides.iter().zip(&roof.sides) {
        match was.kind {
            h3d_core::model::RoofSideKind::Slope { .. } => assert_eq!(
                side.kind,
                h3d_core::model::RoofSideKind::Slope {
                    pitch: h3d_core::Angle::degrees(42.0)
                }
            ),
            _ => assert_eq!(side.kind, was.kind),
        }
    }
}

#[test]
fn a_segment_is_added_above_and_its_pitch_set() {
    // A side's segments (lot 11g): the sample roof's first slope given a segment over it, a gambrel's gentler slope,
    // its pitch typed; the lower one chosen again, its height typed. Each an edit the generator builds.
    let bundle = h3d_core::sample::bundle();
    let mut harness = roofing_bundle(&bundle);
    let roof = first_floor(&harness).roofs[0].clone();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    harness.get_by_label_contains("Segment 1 of 1");
    harness.get_by_label("Add a segment above").click();
    harness.run();
    harness.get_by_label_contains("Segment 2 of 2");
    type_into(&mut harness, "Side pitch (°)", "20");
    let edited = first_floor(&harness).roofs[0].clone();
    let side = &edited.sides[0];
    assert_eq!(side.above.len(), 1, "{side:?}");
    assert_eq!(
        side.above[0].kind,
        RoofSideKind::Slope {
            pitch: h3d_core::units::Angle::degrees(20.0)
        }
    );
    assert_eq!(side.above[0].under, h3d_core::roofing::SEGMENT_HEIGHT);
    assert_eq!(h3d_core::solid::generates(&edited), Ok(()));
    harness.get_by_label("Lower segment").click();
    harness.run();
    harness.get_by_label_contains("Segment 1 of 2");
    type_into(&mut harness, "Segment height (m)", "1.5");
    let edited = first_floor(&harness).roofs[0].clone();
    assert_eq!(
        edited.sides[0].above[0].under,
        h3d_core::units::Length::metres(1.5)
    );
    assert_eq!(h3d_core::solid::generates(&edited), Ok(()));
    // The top one has no height of its own: greyed.
    harness.get_by_label("Higher segment").click();
    harness.run();
    assert!(
        harness
            .get_by_label("Segment height (m)")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn the_segment_shown_is_drawn_and_a_tap_in_3d_chooses_one() {
    // Lot 11g: the segment the side panel shows drawn over the roof, the one added at once; a tap on another in the
    // 3D view shows it. The window's size set before the sample opens: the 3D view's fit, made then, is the one
    // `in_3d_view` reckons; tall enough for the side's fields, wide enough for the views side by side.
    let mut harness = crate::harness(Capabilities::default());
    harness.set_size(egui::vec2(1800.0, 1400.0));
    crate::open_demo(&mut harness, "A sample house");
    harness.get_by_label("Edit mode").click();
    harness.run();
    show_level(&mut harness, "First floor");
    crate::choose(&mut harness, "Roof");
    harness.run();
    let roof = first_floor(&harness).roofs[0].clone();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    // The sample's roof keeps LH3D's faces, which the 3D view draws: none of ours to draw over them.
    assert_eq!(harness.state().segment_drawn(), None);
    harness.get_by_label("Add a segment above").click();
    harness.run();
    let (side, segment, triangles) = harness.state().segment_drawn().expect("the segment added");
    assert_eq!((side, segment), (0, 1));
    assert!(triangles > 0);
    harness.get_by_label("Lower segment").click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .segment_drawn()
            .map(|(_, segment, _)| segment),
        Some(0)
    );

    // The upper one tapped in 3D with Select, inwards from the side's middle.
    harness.get_by_label("Select").click();
    harness.run();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    let edited = first_floor(&harness).roofs[0].clone();
    let points = edited.outline.points();
    let (a, b) = (points[0], points[1 % points.len()]);
    let inwards = (b - a).normalize().perp()
        * if edited.outline.signed_area() > 0.0 {
            1.0
        } else {
            -1.0
        };
    // The middle of its stretch there, away from where it meets the segment under it.
    let over: Vec<DVec2> = (1..200)
        .map(|step| a.midpoint(b) + inwards * (f64::from(step) * 0.05))
        .filter(|&p| h3d_core::solid::roof_segment_at(&edited, p) == Some((0, 1)))
        .collect();
    let at = *over
        .get(over.len() / 2)
        .expect("a point over the upper segment");
    let top = h3d_core::solid::slope_at(&edited, at).expect("its slope");
    let project = harness.state().project().unwrap().clone();
    let z = top.height.in_metres() + project.storeys[1].elevation.in_metres();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "metres of a house, well within f32"
    )]
    let point = glam::Vec3::new(at.x as f32, at.y as f32, z as f32);
    let pos = crate::select::in_3d_view(&harness, point);
    crate::tap(&mut harness, pos);
    assert_eq!(harness.state().selected(), Some(roof.id));
    harness.get_by_label_contains("Segment 2 of 2");
    assert_eq!(
        harness
            .state()
            .segment_drawn()
            .map(|(side, segment, _)| (side, segment)),
        Some((0, 1))
    );
}

#[test]
fn a_template_is_applied_to_the_roof_selected() {
    // Lot 11h: a gable roof of ours over the first floor, its first slope dressed, made a gambrel from the template
    // list, one edit: its slopes two segments, its gables still, its material kept; undone, the gable roof back.
    let mut bundle = h3d_core::sample::bundle();
    let tiles = bundle.project.materials[0].id;
    let mut dressed = h3d_core::roofing::over(
        h3d_core::Id::from_u128(0x7700),
        h3d_core::geometry::Polygon::rectangle(DVec2::ZERO, DVec2::new(9.0, 7.0)),
        h3d_core::units::Length::metres(2.3),
        &h3d_core::roofing::RoofSettings {
            shape: h3d_core::roofing::RoofShape::Gable,
            pitch: h3d_core::Angle::degrees(35.0),
            overhang: h3d_core::units::Length::metres(0.4),
            thickness: h3d_core::units::Length::metres(0.25),
            turned: false,
            level_ridges: true,
        },
    );
    dressed.sides[0].materials.top = Some(tiles);
    // A window high on the first slope: above a gambrel's steep band, it no longer fits.
    dressed.sides[0].windows.push(h3d_core::model::SlopeWindow {
        id: h3d_core::Id::from_u128(0x7701),
        name: String::new(),
        offset: DVec2::new(4.0, 2.5),
        size: DVec2::new(0.6, 0.5),
        asset: None,
    });
    bundle.project.storeys[1].level.roofs = vec![dressed.clone()];
    let mut harness = roofing_bundle(&bundle);
    let roof = dressed.clone();
    harness.state_mut().select(Some(roof.id));
    harness.run();
    choose_template(&mut harness, "Gambrel");
    harness.get_by_label("Apply to the roof").click();
    harness.run();
    let made = first_floor(&harness).roofs[0].clone();
    assert_eq!(h3d_core::solid::generates(&made), Ok(()));
    for (k, side) in made.sides.iter().enumerate() {
        match dressed.sides[k].kind {
            RoofSideKind::Slope { .. } => assert_eq!(side.above.len(), 1, "side {k}: {side:?}"),
            _ => assert_eq!(side.kind, RoofSideKind::Gable, "side {k}"),
        }
    }
    assert_eq!(made.sides[0].materials.top, Some(tiles));
    assert_eq!(made.sides[0].windows, []);
    harness.get_by_label_contains("a window that no longer fits removed");
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(first_floor(&harness).roofs[0], dressed);
}

/// Chooses the Roof tool's template `name` from its list (lot 11h).
fn choose_template(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label("Template").click();
    harness.run();
    harness.get_by_label(name).click();
    harness.run();
}

#[test]
fn a_template_is_applied_to_a_roof_of_the_storey_below() {
    // The user's check of 11h: on the roof demo's first floor, a wing's roof of the ground floor, drawn with it, is
    // selected; Apply to the roof takes it, as its side panel edits it.
    let mut harness = crate::harness(Capabilities::default());
    harness.set_size(egui::vec2(1800.0, 1400.0));
    crate::open_demo(&mut harness, "Roofs");
    harness.get_by_label("Edit mode").click();
    harness.run();
    show_level(&mut harness, "First floor");
    crate::choose(&mut harness, "Roof");
    harness.run();
    let ground = harness.state().project().unwrap().storeys[0].level.clone();
    let wing = ground.roofs.first().expect("a wing's roof").clone();
    harness.state_mut().select(Some(wing.id));
    harness.run();
    assert!(
        !harness
            .get_by_label("Apply to the roof")
            .accesskit_node()
            .is_disabled()
    );
    choose_template(&mut harness, "Hip");
    harness.get_by_label("Apply to the roof").click();
    harness.run();
    let ground = harness.state().project().unwrap().storeys[0].level.clone();
    let made = ground.roofs.iter().find(|roof| roof.id == wing.id).unwrap();
    assert!(
        made.sides
            .iter()
            .all(|side| matches!(side.kind, RoofSideKind::Slope { .. })),
        "{made:?}"
    );
}

#[test]
fn an_l_s_wings_of_two_widths_have_their_ridges_at_one_height_unless_unchecked() {
    // The user's check of 11h: over an L whose wings are 4.2 and 5.2 m wide, a gable roof's narrow wing made steeper,
    // its ridge at the wide one's; unchecked, every wing at the pitch typed.
    let mut bundle = h3d_core::sample::bundle();
    let outline = h3d_core::geometry::Polygon::new(
        [
            [-5.0, -5.0],
            [5.0, -5.0],
            [5.0, -0.8],
            [0.2, -0.8],
            [0.2, 4.0],
            [-5.0, 4.0],
        ]
        .map(DVec2::from)
        .to_vec(),
    );
    let roof = h3d_core::roofing::over(
        h3d_core::Id::from_u128(0x7800),
        outline,
        h3d_core::units::Length::metres(2.3),
        &h3d_core::roofing::RoofSettings {
            shape: h3d_core::roofing::RoofShape::Hip,
            pitch: h3d_core::Angle::degrees(35.0),
            overhang: h3d_core::units::Length::metres(0.4),
            thickness: h3d_core::units::Length::metres(0.25),
            turned: false,
            level_ridges: false,
        },
    );
    bundle.project.storeys[1].level.roofs = vec![roof.clone()];
    let mut harness = roofing_bundle(&bundle);
    harness.state_mut().select(Some(roof.id));
    harness.run();
    let pitches = |harness: &Harness<'static, App>| -> Vec<i64> {
        first_floor(harness).roofs[0]
            .sides
            .iter()
            .filter_map(|side| match side.kind {
                RoofSideKind::Slope { pitch } =>
                {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "a pitch in tenths of a degree"
                    )]
                    Some((pitch.in_degrees() * 10.0).round() as i64)
                }
                _ => None,
            })
            .collect()
    };
    choose_template(&mut harness, "Gable");
    harness.get_by_label("Apply to the roof").click();
    harness.run();
    // The narrow wing (sides 0 and 2) at atan(5.2 / 4.2 tan 35°), about 40.9°.
    assert_eq!(pitches(&harness), vec![409, 409, 350, 350]);
    harness.get_by_label("Ridges at one height").click();
    harness.run();
    harness.get_by_label("Apply to the roof").click();
    harness.run();
    assert_eq!(pitches(&harness), vec![350; 4]);
}

#[test]
fn ridges_the_roof_cannot_close_at_one_height_are_left_and_said() {
    // A cross whose arms are 4, 4, 4 and 6 m wide: its ridges at one height would all meet at one point, which the
    // generator does not close; the gable roof is made at the pitch, said.
    let mut bundle = h3d_core::sample::bundle();
    let outline = h3d_core::geometry::Polygon::new(
        [
            [-2.0, -10.0],
            [2.0, -10.0],
            [2.0, -2.0],
            [10.0, -2.0],
            [10.0, 2.0],
            [2.0, 2.0],
            [2.0, 10.0],
            [-2.0, 10.0],
            [-2.0, 3.0],
            [-10.0, 3.0],
            [-10.0, -3.0],
            [-2.0, -3.0],
        ]
        .map(DVec2::from)
        .to_vec(),
    );
    let roof = h3d_core::roofing::over(
        h3d_core::Id::from_u128(0x7900),
        outline,
        h3d_core::units::Length::metres(2.3),
        &h3d_core::roofing::RoofSettings {
            shape: h3d_core::roofing::RoofShape::Hip,
            pitch: h3d_core::Angle::degrees(35.0),
            overhang: h3d_core::units::Length::metres(0.4),
            thickness: h3d_core::units::Length::metres(0.25),
            turned: false,
            level_ridges: false,
        },
    );
    bundle.project.storeys[1].level.roofs = vec![roof.clone()];
    let mut harness = roofing_bundle(&bundle);
    harness.state_mut().select(Some(roof.id));
    harness.run();
    choose_template(&mut harness, "Gable");
    harness.get_by_label("Apply to the roof").click();
    harness.run();
    let made = first_floor(&harness).roofs[0].clone();
    assert_eq!(h3d_core::solid::generates(&made), Ok(()));
    harness.get_by_label_contains("Ridges left at two heights");
}
