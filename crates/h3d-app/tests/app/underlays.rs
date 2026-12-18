//! Underlays (lot 9j): a picture imported as the level's underlay, its turn, opacity and level set in the side panel,
//! placed by two points and a distance or by two points matched to the plan, the storey below seen through meanwhile.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use glam::DVec2;
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};
use h3d_core::model::Underlay;
use h3d_core::underlay::PicturePoint;

use crate::{close_menus, harness_picking, open_menu, show_level, tap_model, type_into};

/// The sample's site plan, a 16 × 16 px PNG, as a file the user picks.
fn picture(name: &str) -> PickedFile {
    PickedFile {
        name: name.to_owned(),
        bytes: h3d_core::sample::bundle().files["images/site-plan.png"].clone(),
    }
}

/// The sample open on its ground floor, `picked` the file the platform's picker hands over.
fn sample_picking(picked: PickedFile) -> Harness<'static, App> {
    let mut harness = harness_picking(Capabilities::default(), Some(picked));
    crate::open_sample(&mut harness);
    harness
}

/// Level > Import underlay…, the level shown `level`.
fn import_underlay(harness: &mut Harness<'static, App>, level: &str) {
    open_menu(harness, &format!("Level: {level}"));
    harness.get_by_label("Import underlay…").click();
    harness.run();
    close_menus(harness);
}

/// The ground floor's underlays.
fn ground_underlays(harness: &Harness<'static, App>) -> Vec<Underlay> {
    harness.state().project().unwrap().storeys[0]
        .level
        .underlays
        .clone()
}

/// The sample with a picture imported on its ground floor, selected: the underlay as imported.
fn imported() -> (Harness<'static, App>, Underlay) {
    let mut harness = sample_picking(picture("ground plan.png"));
    import_underlay(&mut harness, "Ground floor");
    let underlay = ground_underlays(&harness)
        .pop()
        .expect("an underlay imported");
    (harness, underlay)
}

#[test]
fn an_imported_image_becomes_the_level_s_underlay() {
    let (mut harness, underlay) = imported();
    let project = harness.state().project().unwrap();
    assert_eq!(project.storeys[0].level.underlays.len(), 1);
    // Stored in the bundle's `images/`, named after its file, square as its picture, half see-through.
    assert_eq!(underlay.image, "images/ground-plan.png");
    assert_eq!(underlay.name, "ground plan");
    assert_eq!(
        harness.state().files().unwrap()[&underlay.image],
        picture("x.png").bytes
    );
    assert!(underlay.size.x > 1.0 && (underlay.size.x - underlay.size.y).abs() < 1e-9);
    assert!((underlay.opacity - 0.5).abs() < 1e-9);
    // Selected, its fields and its placing in the side panel; the status bar says how to place it.
    assert_eq!(harness.state().selected(), Some(underlay.id));
    harness.get_by_label("Underlay");
    harness.get_by_label("Scale by two points");
    harness.get_by_label("Place on two points");
    harness.get_by_label_contains("ground plan.png: an underlay of Ground floor");
    harness.get_by_label_contains("View > Elements");
    // Found again in the Elements list by its name, no tap selecting it in the plan.
    open_menu(&mut harness, "View");
    harness.get_by_label("Elements…").click();
    harness.run();
    close_menus(&mut harness);
    harness.get_by_label_contains("Underlay ground plan ");
    // Turned and made more opaque by its fields, each an edit.
    type_into(&mut harness, "Underlay angle (°)", "90");
    type_into(&mut harness, "Underlay opacity", "0.8");
    let turned = ground_underlays(&harness).pop().unwrap();
    assert!((turned.rotation.in_degrees() - 90.0).abs() < 1e-9);
    assert!((turned.opacity - 0.8).abs() < 1e-9);
    assert_eq!(turned.centre, underlay.centre);
    // Given to the storey above: shown there, still selected.
    harness.get_by_label("Underlay level").click();
    harness.run();
    harness.get_by_label("First floor").click();
    harness.run();
    let project = harness.state().project().unwrap();
    assert_eq!(project.storeys[0].level.underlays, [] as [Underlay; 0]);
    assert_eq!(project.storeys[1].level.underlays, [turned]);
    harness.get_by_label("Level: First floor");
    assert_eq!(harness.state().selected(), Some(underlay.id));
    // Four edits, undone one by one: the import last.
    for _ in 0..3 {
        harness.get_by_label("Undo").click();
        harness.run();
    }
    assert_eq!(
        harness.state().project().unwrap().storeys[0]
            .level
            .underlays,
        [underlay]
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_underlays(&harness), [] as [Underlay; 0]);
}

#[test]
fn a_file_that_is_no_picture_is_refused_as_an_underlay() {
    let mut harness = sample_picking(PickedFile {
        name: "plan.png".to_owned(),
        bytes: b"not a picture".to_vec(),
    });
    import_underlay(&mut harness, "Ground floor");
    assert_eq!(ground_underlays(&harness), [] as [Underlay; 0]);
    harness.get_by_label_contains("plan.png: not a picture this app reads");
}

#[test]
fn a_photo_or_a_pdf_picked_for_an_underlay_is_refused_as_one() {
    let mut harness = sample_picking(PickedFile {
        name: "photo.heic".to_owned(),
        bytes: b"HEIC".to_vec(),
    });
    import_underlay(&mut harness, "Ground floor");
    // Neither an underlay nor a project opening: a picture's message.
    assert_eq!(ground_underlays(&harness), [] as [Underlay; 0]);
    harness.get_by_label_contains("photo.heic: PNG or JPEG only");
    assert_eq!(
        harness.state().project().unwrap().name,
        h3d_core::sample::house().name
    );
    // Asked once: the next file picked is a project's again.
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    harness.get_by_label_contains("photo.heic: not a project");
}

#[test]
fn a_large_picture_is_reduced_once_at_import() {
    // A scan 5000 px wide: stored 4096 px wide, the status bar saying so.
    let mut bytes = Vec::new();
    image::RgbImage::from_pixel(5000, 20, image::Rgb([200, 200, 200]))
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    let mut harness = sample_picking(PickedFile {
        name: "scan.png".to_owned(),
        bytes,
    });
    import_underlay(&mut harness, "Ground floor");
    let underlay = ground_underlays(&harness)
        .pop()
        .expect("an underlay imported");
    let stored =
        image::load_from_memory(&harness.state().files().unwrap()[&underlay.image]).unwrap();
    assert_eq!((stored.width(), stored.height()), (4096, 16));
    // Its proportions the stored picture's, rounded to the pixel.
    assert!((underlay.size.x / underlay.size.y - 256.0).abs() < 1e-9);
    harness.get_by_label_contains("reduced from 5000 × 20 px to 4096 × 16");
}

#[test]
fn two_points_and_a_distance_typed_scale_the_underlay() {
    let (mut harness, underlay) = imported();
    harness.get_by_label("Scale by two points").click();
    harness.run();
    harness.get_by_label_contains("Scale: tap a first point of the picture");
    let points = [DVec2::new(0.25, 0.25), DVec2::new(0.75, 0.25)].map(PicturePoint);
    let [first, second] = points.map(|point| underlay.plan_point(point).to_array());
    tap_model(&mut harness, first);
    harness.get_by_label_contains("Scale: tap a second point of the picture");
    // The same point again: refused, the step kept.
    tap_model(&mut harness, first);
    harness.get_by_label_contains("too near the first point");
    tap_model(&mut harness, second);
    harness.get_by_label_contains("type the distance between the two points");
    // A third tap on the picture: the second point moved there, said so.
    let third = underlay
        .plan_point(PicturePoint(DVec2::new(0.6, 0.25)))
        .to_array();
    tap_model(&mut harness, third);
    harness.get_by_label_contains("second point moved");
    tap_model(&mut harness, second);
    type_into(&mut harness, "Distance (m)", "9");
    let scaled = ground_underlays(&harness).pop().unwrap();
    let [a, b] = points.map(|point| scaled.plan_point(point));
    assert!((a.distance(b) - 9.0).abs() < 0.05, "{}", a.distance(b));
    assert!(a.distance(DVec2::from_array(first)) < 0.05, "{a}");
    assert_eq!(scaled.rotation, underlay.rotation);
    // Done: back to Select, the underlay still selected.
    harness.get_by_label_contains("Select: tap an element");
    assert_eq!(harness.state().selected(), Some(underlay.id));
}

#[test]
fn two_points_matched_by_taps_place_the_underlay() {
    let (mut harness, underlay) = imported();
    harness.get_by_label("Place on two points").click();
    harness.run();
    let points = [DVec2::new(0.3, 0.2), DVec2::new(0.8, 0.7)].map(PicturePoint);
    let [first, second] = points.map(|point| underlay.plan_point(point).to_array());
    harness.get_by_label_contains("Place: tap a first point of the picture");
    tap_model(&mut harness, first);
    harness.get_by_label_contains("Place: tap where that point goes");
    // Near the ground floor's south-west corner: snapped onto it.
    tap_model(&mut harness, [0.05, -0.04]);
    harness.get_by_label_contains("Place: tap a second point of the picture");
    tap_model(&mut harness, second);
    harness.get_by_label_contains("Place: tap where that point goes");
    tap_model(&mut harness, [9.0, 7.0]);
    let placed = ground_underlays(&harness).pop().unwrap();
    let [a, b] = points.map(|point| placed.plan_point(point));
    assert!(a.distance(DVec2::ZERO) < 0.03, "{a}");
    assert!(b.distance(DVec2::new(9.0, 7.0)) < 0.03, "{b}");
    // One edit, undone at once.
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(ground_underlays(&harness), [underlay]);
}

#[test]
fn the_storey_below_shows_through_while_placing_an_underlay() {
    // The sample with a plan under each of its two storeys.
    let mut bundle = h3d_core::sample::bundle();
    let site = bundle.project.site.underlays[0].clone();
    for (index, name) in [(0, "ground"), (1, "first")] {
        let image = format!("images/{name}.png");
        bundle.files.insert(image.clone(), picture("x.png").bytes);
        let id = bundle.project.fresh_id();
        bundle.project.storeys[index]
            .level
            .underlays
            .push(Underlay {
                id,
                name: name.to_owned(),
                image,
                ..site.clone()
            });
    }
    let upstairs = bundle.project.storeys[1].level.underlays[0].id;
    let mut harness = harness_picking(
        Capabilities::default(),
        Some(PickedFile {
            name: "plans.h3d".to_owned(),
            bytes: bundle.write().unwrap(),
        }),
    );
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    show_level(&mut harness, "First floor");
    harness.state_mut().select(Some(upstairs));
    harness.run();
    // Outside the edit mode, and in it with Select, the storey below's underlays are not drawn.
    assert!(!harness.state_mut().storey_below_underlays_drawn());
    harness.get_by_label("Edit mode").click();
    harness.run();
    assert!(harness.state_mut().storey_below_drawn());
    assert!(!harness.state_mut().storey_below_underlays_drawn());
    // Placing the first floor's: the ground floor's plan seen through beside its walls.
    harness.state_mut().select(Some(upstairs));
    harness.run();
    harness.get_by_label("Place on two points").click();
    harness.run();
    assert!(harness.state_mut().storey_below_drawn());
    assert!(harness.state_mut().storey_below_underlays_drawn());
    // Escape: back to Select, no longer drawn.
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label_contains("Select: tap an element");
    assert!(!harness.state_mut().storey_below_underlays_drawn());
    // On the lowest storey, the site's plan stands for the storey below, the site under the storeys or not.
    show_level(&mut harness, "Ground floor");
    crate::toggle_eye(&mut harness, "Site in plan");
    close_menus(&mut harness);
    let ground = harness.state().project().unwrap().storeys[0]
        .level
        .underlays[0]
        .id;
    harness.state_mut().select(Some(ground));
    harness.run();
    assert!(!harness.state_mut().storey_below_underlays_drawn());
    harness.get_by_label("Scale by two points").click();
    harness.run();
    assert!(harness.state_mut().storey_below_underlays_drawn());
}

#[test]
fn the_storeys_window_lists_each_level_s_underlays() {
    // Under its level in the Storeys window (lot 9z): the site's, while the ground floor is shown, tapped, shows the
    // site and selects it; Import underlay… there too, for the level shown.
    let (mut harness, ground) = imported();
    let site = h3d_core::sample::house().site.underlays[0].clone();
    // Nothing selected: the side panel names no underlay.
    harness.state_mut().select(None);
    harness.run();
    crate::open_storeys(&mut harness);
    let (site_row, ground_row, site_level) = (
        harness.get_by_label(&site.name).rect(),
        harness.get_by_label(&ground.name).rect(),
        harness.get_by_label("Site").rect(),
    );
    // Each under its own level, from the top: the ground floor's above the site.
    assert!(ground_row.top() < site_level.top() && site_level.top() < site_row.top());
    harness.get_by_label(&site.name).click();
    harness.run();
    harness.get_by_label("Level: Site");
    assert_eq!(harness.state().selected(), Some(site.id));
    harness.get_by_label("Underlay opacity");
    // Import underlay… there: a picture made an underlay of the level shown, the site now.
    let before = harness.state().project().unwrap().site.underlays.len();
    harness.get_by_label("Import underlay…").click();
    harness.run();
    assert_eq!(
        harness.state().project().unwrap().site.underlays.len(),
        before + 1
    );
}

#[test]
fn an_underlay_without_a_name_is_listed_by_its_identifier() {
    // LH3D's underlays may come without a name (the review of 9z): its row says its identifier, as the Elements
    // list does.
    let mut bundle = h3d_core::sample::bundle();
    bundle.project.site.underlays[0].name = String::new();
    let id = bundle.project.site.underlays[0].id;
    let mut harness = harness_picking(
        Capabilities::default(),
        Some(PickedFile {
            name: "nameless.h3d".to_owned(),
            bytes: bundle.write().unwrap(),
        }),
    );
    open_menu(&mut harness, "File");
    harness.get_by_label("Open…").click();
    harness.run();
    crate::open_storeys(&mut harness);
    let name = format!("Underlay {}", id.short());
    harness.get_by_label(&format!("Shown: underlay {name}"));
    harness.get_by_label(&name).click();
    harness.run();
    assert_eq!(harness.state().selected(), Some(id));
}

#[test]
fn an_underlay_hidden_from_the_storeys_window_is_marked_hidden() {
    // Its eye is its hidden mark, one edit, as the Elements list's (lot 9z).
    let (mut harness, ground) = imported();
    crate::open_storeys(&mut harness);
    let eye = format!("Shown: underlay {}", ground.name);
    harness.get_by_label(&eye).click();
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .hidden
            .contains(&ground.id)
    );
    assert_eq!(
        harness.get_by_label(&eye).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert!(
        harness.state().project().unwrap().storeys[0]
            .level
            .hidden
            .is_empty()
    );
}

#[test]
fn an_underlay_s_picture_is_replaced_in_place() {
    // Replace picture… (lot 9z): the site's underlay, 24 m wide, given a picture twice as wide as high, keeps its
    // middle, width, turn, opacity and name, its height following; one edit, undone at once.
    let mut bytes = Vec::new();
    image::RgbImage::from_pixel(32, 16, image::Rgb([90, 90, 90]))
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    let mut harness = sample_picking(PickedFile {
        name: "new plan.png".to_owned(),
        bytes: bytes.clone(),
    });
    show_level(&mut harness, "Site");
    let site = |harness: &Harness<'static, App>| {
        harness.state().project().unwrap().site.underlays[0].clone()
    };
    let before = site(&harness);
    harness.state_mut().select(Some(before.id));
    harness.run();
    harness.get_by_label("Replace picture…").click();
    harness.run();
    let after = site(&harness);
    assert_eq!(after.id, before.id);
    assert_eq!(after.image, "images/new-plan.png");
    assert_eq!(harness.state().files().unwrap()[&after.image], bytes);
    assert_eq!(
        (after.centre, after.rotation, after.name.as_str()),
        (before.centre, before.rotation, before.name.as_str())
    );
    assert!((after.opacity - before.opacity).abs() < 1e-12);
    assert!((after.size.x - 24.0).abs() < 1e-9);
    assert!((after.size.y - 12.0).abs() < 1e-9, "{:?}", after.size);
    assert_eq!(
        harness.state().selected(),
        Some(before.id),
        "still selected"
    );
    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(site(&harness), before);
}

#[test]
fn a_large_replacing_picture_is_reduced_and_said() {
    // As at import (the review of 9z): a scan 5000 px wide replacing the site's underlay is stored 4096 px wide, the
    // status bar saying so.
    let mut bytes = Vec::new();
    image::RgbImage::from_pixel(5000, 20, image::Rgb([200, 200, 200]))
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    let mut harness = sample_picking(PickedFile {
        name: "scan.png".to_owned(),
        bytes,
    });
    show_level(&mut harness, "Site");
    let id = harness.state().project().unwrap().site.underlays[0].id;
    harness.state_mut().select(Some(id));
    harness.run();
    harness.get_by_label("Replace picture…").click();
    harness.run();
    harness.get_by_label_contains(
        "scan.png: the underlay's new picture (reduced from 5000 × 20 px to 4096 × 16)",
    );
}

#[test]
fn placing_an_underlay_leaves_the_roof_plan() {
    // Found at 11k's review: the roof plan is for reading, its taps nobody's; placing an underlay needs the level's
    // plan and its taps.
    let (mut harness, underlay) = imported();
    open_menu(&mut harness, "View");
    harness.get_by_label("Roof plan").click();
    harness.run();
    close_menus(&mut harness);
    // Showing it forgets the selection; the underlay chosen again, from the 3D view as the Storeys window would.
    assert_eq!(harness.state().selection(), Vec::new());
    harness.state_mut().select_in_3d(Some(underlay.id));
    harness.run();
    harness.get_by_label("Scale by two points").click();
    harness.run();
    harness.get_by_label_contains("Scale: tap a first point of the picture");
    let plan = harness.state_mut().plan().expect("a project open").clone();
    assert!(
        plan.items
            .iter()
            .any(|item| item.family == h3d_core::plan::Family::Walls),
        "the level's plan again"
    );
    open_menu(&mut harness, "View");
    assert_eq!(
        harness
            .get_by_label("Roof plan")
            .accesskit_node()
            .data()
            .toggled(),
        Some(egui::accesskit::Toggled::False)
    );
}
