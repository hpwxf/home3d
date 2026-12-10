//! The materials' picker: a surface of the selection or the floor slab set, a picture made a material (lot 9k).

use eframe::egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::{Capabilities, PickedFile};

use crate::{ground_level, ground_wall, harness_picking, open_menu, show_level, tap_model};

/// The sample open on its ground floor, `picked` what the file picker gives.
fn sample_picking(picked: Option<PickedFile>) -> Harness<'static, App> {
    let mut harness = harness_picking(Capabilities::default(), picked);
    open_menu(&mut harness, "File");
    harness.get_by_label("Open the sample house").click();
    harness.run();
    harness
}

/// Opens Edit > Materials….
fn open_materials(harness: &mut Harness<'static, App>) {
    open_menu(harness, "Edit");
    harness.get_by_label("Materials…").click();
    harness.run();
}

/// The sample's material named `name`.
fn material(name: &str) -> h3d_core::Id {
    h3d_core::sample::house()
        .materials
        .iter()
        .find(|material| material.name == name)
        .unwrap()
        .id
}

fn chosen(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_picker_sets_the_selected_face() {
    let mut harness = sample_picking(None);
    let south = ground_wall(0);
    let before = ground_level(&harness).walls[0].materials;
    // A tap outside the south wall, which runs east: its right face; west of the door, whose gap takes a tap since
    // 9o.
    tap_model(&mut harness, [0.6, -0.08]);
    assert_eq!(harness.state().selected(), Some(south));
    open_materials(&mut harness);
    assert!(chosen(&harness, "Right face"));
    harness.get_by_label("Sample/Clay tiles").click();
    harness.run();
    let after = ground_level(&harness).walls[0].materials;
    assert_eq!(after.right, Some(material("Sample/Clay tiles")));
    assert_eq!(
        (after.left, after.top, after.ends),
        (before.left, before.top, before.ends)
    );
    // The other face, chosen in the window.
    harness.get_by_label("Left face").click();
    harness.run();
    harness.get_by_label("Sample/Oak floor").click();
    harness.run();
    let after = ground_level(&harness).walls[0].materials;
    assert_eq!(after.left, Some(material("Sample/Oak floor")));
    assert_eq!(after.right, Some(material("Sample/Clay tiles")));
    // Each one edit, undone alone.
    harness.get_by_label("Undo").click();
    harness.run();
    let undone = ground_level(&harness).walls[0].materials;
    assert_eq!(undone.left, before.left);
    assert_eq!(undone.right, Some(material("Sample/Clay tiles")));
    // The palette's colour: no material.
    harness.get_by_label("Right face").click();
    harness.run();
    harness.get_by_label("The palette's colour").click();
    harness.run();
    assert_eq!(ground_level(&harness).walls[0].materials.right, None);
    // The storey's floor slab, beside the selection's surfaces.
    harness.get_by_label("Slab underside").click();
    harness.run();
    harness.get_by_label("Sample/White paint").click();
    harness.run();
    let project = harness.state().project().unwrap();
    assert_eq!(
        project.storeys[0].floor.as_ref().unwrap().materials.under,
        Some(material("Sample/White paint"))
    );
}

#[test]
fn a_picture_becomes_a_new_material_on_the_face() {
    let bytes = h3d_core::sample::bundle().files["images/site-plan.png"].clone();
    let mut harness = sample_picking(Some(PickedFile {
        name: "Red bricks.png".to_owned(),
        bytes: bytes.clone(),
    }));
    harness.state_mut().select(Some(ground_wall(1)));
    harness.run();
    open_materials(&mut harness);
    harness.get_by_label("Top").click();
    harness.run();
    harness.get_by_label("New from a picture…").click();
    harness.run();
    let project = harness.state().project().unwrap().clone();
    let new = project.materials.last().unwrap();
    assert_eq!(new.name, "Red bricks");
    let texture = new.texture.as_ref().unwrap();
    assert_eq!(texture.image, "textures/Red-bricks.png");
    assert_eq!(harness.state().files().unwrap()[&texture.image], bytes);
    assert_eq!(
        project.storeys[0].level.walls[1].materials.top,
        Some(new.id)
    );
    // Not a project to open: the sample stays open.
    assert_eq!(project.name, "Sample house");
    // The surface's material undone; the table keeps the new one, unused.
    harness.get_by_label("Undo").click();
    harness.run();
    let project = harness.state().project().unwrap();
    assert_eq!(
        project.storeys[0].level.walls[1].materials.top,
        Some(material("Sample/Brick coping"))
    );
    assert_eq!(project.materials.last().unwrap().name, "Red bricks");
}

#[test]
fn a_surface_chosen_on_a_level_no_longer_shown_is_dropped() {
    let mut harness = sample_picking(None);
    open_materials(&mut harness);
    harness.get_by_label("Slab underside").click();
    harness.run();
    show_level(&mut harness, "First floor");
    // The window lists the first floor's slab: one of its surfaces chosen, the one set.
    assert!(chosen(&harness, "Slab top"));
    harness.get_by_label("Sample/White paint").click();
    harness.run();
    let project = harness.state().project().unwrap();
    let slab = |storey: usize| project.storeys[storey].floor.as_ref().unwrap().materials;
    assert_eq!(
        slab(0).under,
        None,
        "the ground floor's, not shown, untouched"
    );
    assert_eq!(slab(1).top, Some(material("Sample/White paint")));
}

#[test]
fn a_roof_offers_the_faces_its_sides_draw() {
    let mut harness = sample_picking(None);
    show_level(&mut harness, "First floor");
    let roof = h3d_core::sample::house().storeys[1].level.roofs[0].id;
    // Rooms and walls hidden, a tap on the roof's west outline, by its gable, lies on its south slope: side 1, not the
    // gable, whose edge is nearer.
    open_menu(&mut harness, "View");
    harness.get_by_label("Layers").click();
    harness.run();
    for layer in ["Rooms", "Walls"] {
        harness.get_by_label(layer).click();
        harness.run();
    }
    crate::close_menus(&mut harness);
    tap_model(&mut harness, [0.0, 3.0]);
    assert_eq!(harness.state().selected(), Some(roof));
    open_materials(&mut harness);
    assert!(chosen(&harness, "Roof top"));
    harness.get_by_label("Sample/Oak floor").click();
    harness.run();
    let sides = &harness.state().project().unwrap().storeys[1].level.roofs[0].sides;
    assert_eq!(sides[0].materials.top, Some(material("Sample/Oak floor")));
    assert_eq!(sides[3].materials.top, None);
    harness.get_by_label("Roof side").click();
    harness.run();
    harness.get_by_label("Side 4 (gable)").click();
    harness.run();
    // A gable draws its edge alone.
    assert!(harness.query_by_label("Roof top").is_none());
    assert!(chosen(&harness, "Roof edge"));
    harness.get_by_label("Sample/Clay tiles").click();
    harness.run();
    let project = harness.state().project().unwrap();
    assert_eq!(
        project.storeys[1].level.roofs[0].sides[3].materials.edge,
        Some(material("Sample/Clay tiles"))
    );
}

#[test]
fn the_same_picture_twice_is_one_material() {
    let bytes = h3d_core::sample::bundle().files["images/site-plan.png"].clone();
    let mut harness = sample_picking(Some(PickedFile {
        name: "Red bricks.png".to_owned(),
        bytes,
    }));
    harness.state_mut().select(Some(ground_wall(1)));
    harness.run();
    open_materials(&mut harness);
    let before = harness.state().project().unwrap().materials.len();
    for face in ["Top", "Left face"] {
        harness.get_by_label(face).click();
        harness.run();
        harness.get_by_label("New from a picture…").click();
        harness.run();
    }
    let project = harness.state().project().unwrap();
    assert_eq!(project.materials.len(), before + 1, "one material");
    let walls = &project.storeys[0].level.walls[1].materials;
    assert_eq!(walls.top, walls.left);
    let textures = harness
        .state()
        .files()
        .unwrap()
        .keys()
        .filter(|path| path.starts_with("textures/"))
        .count();
    assert_eq!(textures, 1, "one file");
}

#[test]
fn the_floor_slab_selected_offers_its_surfaces() {
    // A storey's identifier selects its floor slab since 9u (the Elements list, a tap in 3D): the picker lists that
    // slab's surfaces first and sets them (at landing, 9k beside 9u).
    let mut harness = sample_picking(None);
    let storey = harness.state().project().unwrap().storeys[0].id;
    harness.state_mut().select(Some(storey));
    harness.run();
    open_materials(&mut harness);
    assert!(chosen(&harness, "Slab top"));
    harness.get_by_label("Sample/Oak floor").click();
    harness.run();
    let floor = harness.state().project().unwrap().storeys[0].floor.clone();
    assert_eq!(
        floor.unwrap().materials.top,
        Some(material("Sample/Oak floor"))
    );
}

#[test]
fn a_colour_picked_is_made_a_plain_material() {
    // The user's check of 2b: with the palette's colour chosen, no way to give a surface a colour of its own.
    let mut harness = sample_picking(None);
    tap_model(&mut harness, [0.6, -0.08]);
    assert_eq!(harness.state().selected(), Some(ground_wall(0)));
    open_materials(&mut harness);
    harness.get_by_label("The palette's colour").click();
    harness.run();
    assert_eq!(ground_level(&harness).walls[0].materials.right, None);
    let before = harness.state().project().unwrap().materials.len();
    harness.get_by_label("New from this colour").click();
    harness.run();
    let project = harness.state().project().unwrap().clone();
    assert_eq!(project.materials.len(), before + 1);
    let made = project.materials.last().unwrap();
    assert!(made.texture.is_none(), "{made:?}");
    assert!(made.name.starts_with("Colour #"), "{made:?}");
    let right = project.storeys[0].level.walls[0].materials.right;
    assert_eq!(right, Some(made.id));
    // Asked again, the colour offered the surface's: the same material, none added.
    harness.get_by_label("New from this colour").click();
    harness.run();
    let project = harness.state().project().unwrap();
    assert_eq!(project.materials.len(), before + 1);
    assert_eq!(project.storeys[0].level.walls[0].materials.right, right);
}
