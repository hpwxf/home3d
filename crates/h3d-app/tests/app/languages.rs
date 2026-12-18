//! The app's language (lot 12a, journal/D-017): the browser's by default, else the one chosen in the
//! settings, applied at once and kept between sessions.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use h3d_app::App;
use h3d_app::platform::Capabilities;
use h3d_app::settings::Language;

use crate::{Disk, FakePlatform, MemoryStorage, close_menus, open_menu};

/// The app on a platform preferring `languages`, as a browser lists them, from the settings `storage` holds.
fn preferring(languages: &[&str], storage: Option<MemoryStorage>) -> Harness<'static, App> {
    let languages: Vec<String> = languages.iter().map(|&l| l.to_owned()).collect();
    let mut harness = Harness::builder()
        .with_size((1280.0, 800.0))
        .with_max_steps(16)
        .build_eframe(move |cc| {
            App::with_storage(
                cc,
                Box::new(FakePlatform {
                    capabilities: Capabilities::default(),
                    picked: None,
                    disk: Disk::default(),
                    languages,
                }),
                storage.as_ref().map(|s| s as &dyn eframe::Storage),
            )
        });
    harness.run();
    harness
}

/// Opens the settings from File, its item named `item` in the language shown, which names the menu too.
fn open_settings(harness: &mut Harness<'_, App>, item: &str) {
    open_menu(
        harness,
        if item == "Settings…" {
            "File"
        } else {
            "Fichier"
        },
    );
    harness.get_by_label(item).click();
    harness.run();
}

/// What the app kept of its settings, as eframe's storage holds them.
fn kept(harness: &mut Harness<'_, App>) -> MemoryStorage {
    let mut storage = MemoryStorage::default();
    eframe::App::save(harness.state_mut(), &mut storage);
    storage
}

#[test]
fn a_browser_preferring_french_opens_in_french() {
    let mut harness = preferring(&["fr-FR", "en-US"], None);
    open_settings(&mut harness, "Réglages…");
    harness.get_by_label("Réglages");
    harness.get_by_label("Automatique (Français)");
    harness.get_by_label("Fermer");
    assert_eq!(harness.state().settings().language, Language::Automatic);
}

#[test]
fn an_unknown_browser_language_opens_in_english() {
    let mut harness = preferring(&["de-DE"], None);
    open_settings(&mut harness, "Settings…");
    harness.get_by_label("Settings");
    harness.get_by_label("Automatic (English)");
    // Each pack listed by its own name.
    harness.get_by_label("English");
    harness.get_by_label("Français");
}

#[test]
fn french_chosen_in_the_settings_applies_at_once_and_is_kept() {
    let mut harness = preferring(&["en-US"], None);
    open_settings(&mut harness, "Settings…");
    harness.get_by_label("Français").click();
    harness.run();
    harness.get_by_label("Réglages");
    harness.get_by_label("Clavier\u{a0}:");
    harness.get_by_label("Fermer").click();
    harness.run();
    assert_eq!(
        harness.state().settings().language,
        Language::Chosen("fr".parse().unwrap())
    );
    // The next session, in a browser preferring English, opens in French.
    let mut next = preferring(&["en-US"], Some(kept(&mut harness)));
    open_settings(&mut next, "Réglages…");
    // Back to automatic: English again, at once.
    next.get_by_label("Automatique (English)").click();
    next.run();
    next.get_by_label("Settings");
}

#[test]
fn settings_kept_before_the_language_open_on_automatic() {
    let mut first = preferring(&["en-US"], None);
    open_settings(&mut first, "Settings…");
    first.get_by_label("Français").click();
    first.run();
    let mut older = kept(&mut first);
    let settings = older.0.get_mut("home3d settings").unwrap();
    let without = settings.replace(",language:Some(\"fr\")", "");
    assert_ne!(&without, settings, "the language kept: {settings}");
    *settings = without;
    let mut next = preferring(&["fr-CA"], Some(older));
    assert_eq!(next.state().settings().language, Language::Automatic);
    open_settings(&mut next, "Réglages…");
    next.get_by_label("Automatique (Français)");
}

#[test]
fn a_language_kept_with_its_region_shows_as_its_pack() {
    let mut first = preferring(&["en-US"], None);
    open_settings(&mut first, "Settings…");
    first.get_by_label("Français").click();
    first.run();
    let mut storage = kept(&mut first);
    let settings = storage.0.get_mut("home3d settings").unwrap();
    *settings = settings.replace("language:Some(\"fr\")", "language:Some(\"fr-FR\")");
    let mut next = preferring(&["en-US"], Some(storage));
    open_settings(&mut next, "Réglages…");
    assert_eq!(
        next.get_by_label("Français").accesskit_node().toggled(),
        Some(eframe::egui::accesskit::Toggled::True)
    );
}

#[test]
fn the_menus_read_in_french() {
    let mut harness = preferring(&["fr-FR"], None);
    open_menu(&mut harness, "Fichier");
    harness.get_by_label("Nouveau");
    harness.get_by_label("Ouvrir…");
    harness.get_by_label("Démos").click();
    harness.run();
    harness.get_by_label("Une maison exemple").click();
    harness.run();
    open_menu(&mut harness, "Fichier");
    harness.get_by_label("Enregistrer");
    harness.get_by_label("Exporter un dessin…");
    open_menu(&mut harness, "Édition");
    harness.get_by_label("Supprimer la sélection");
    harness.get_by_label("Nettoyer les murs");
    harness.get_by_label("Copier les murs de l'étage du dessous");
    open_menu(&mut harness, "Affichage");
    harness.get_by_label("Réinitialiser les vues");
    harness.get_by_label("Orbite");
    harness.get_by_label("Contenu du plan");
    close_menus(&mut harness);
    harness.get_by_label("Défaire");
    harness.get_by_label("Refaire");
    harness.get_by_label("Vue en plan");
    // Opened on its site.
    harness.get_by_label("Niveau\u{a0}: Terrain");
}

#[test]
fn the_status_bar_reads_in_french() {
    let mut harness = preferring(&["fr"], None);
    harness.get_by_label("Ouvrez un projet depuis le menu Fichier, ou l'une de ses démos");
    open_menu(&mut harness, "Fichier");
    harness.get_by_label("Démos").click();
    harness.run();
    harness.get_by_label("Une maison exemple").click();
    harness.run();
    harness.get_by_label(
        "Dans le plan, touchez pour sélectionner, glissez pour déplacer la vue, pincez ou faites défiler pour \
         zoomer\u{a0}; le mode édition pour le modifier",
    );
}

/// The sample open in French, the edit mode on.
fn editing_in_french() -> Harness<'static, App> {
    let mut harness = preferring(&["fr"], None);
    open_menu(&mut harness, "Fichier");
    harness.get_by_label("Démos").click();
    harness.run();
    harness.get_by_label("Une maison exemple").click();
    harness.run();
    harness.get_by_label("Mode édition").click();
    harness.run();
    harness
}

#[test]
fn the_edit_mode_reads_in_french() {
    let mut harness = editing_in_french();
    for tool in [
        "Ajouter",
        "Sélectionner",
        "Couper",
        "Fusionner avec…",
        "Pièce",
        "Trémie",
        "Cote",
    ] {
        harness.get_by_label(tool);
    }
    harness.get_by_label("Ajouter").click();
    harness.run();
    harness.get_by_label("Mur").click();
    harness.run();
    harness.get_by_label("Outil Mur");
    harness.get_by_label("Épaisseur du mur (m)");
    harness.get_by_label("Angle droit");
    harness.get_by_label_contains("Mur\u{a0}: touchez là où le mur commence");
    harness.get_by_label("Toit").click();
    harness.run();
    harness.get_by_label("Outil Toit");
    harness.get_by_label("Modèle");
    harness.get_by_label("Appliquer au toit");
    harness.get_by_label_contains("Toit\u{a0}: touchez");
    harness.get_by_label("Porte").click();
    harness.run();
    harness.get_by_label("Outil Porte");
    harness.get_by_label("Largeur de porte (m)");
    harness.get_by_label("Escalier").click();
    harness.run();
    harness.get_by_label("Outil Escalier");
    harness.get_by_label("Giron (m)");
}

#[test]
fn select_narrowed_to_a_kind_reads_in_french() {
    let mut harness = editing_in_french();
    harness.get_by_label("Porte").click();
    harness.run();
    harness.get_by_label_contains("Sélectionner\u{a0}: touchez une porte, le reste est ignoré");
}

/// The sample open in French, the edit mode off.
fn sample_in_french() -> Harness<'static, App> {
    let mut harness = preferring(&["fr"], None);
    open_menu(&mut harness, "Fichier");
    harness.get_by_label("Démos").click();
    harness.run();
    harness.get_by_label("Une maison exemple").click();
    harness.run();
    // Opened on its site: its ground floor shown.
    harness.get_by_label_contains("Niveau\u{a0}: ").click();
    harness.run();
    harness.get_by_label("Ground floor").click();
    harness.run();
    harness
}

#[test]
fn the_side_panel_reads_in_french() {
    let mut harness = sample_in_french();
    harness.state_mut().select(Some(crate::sample_door()));
    harness.run();
    harness.get_by_label("Porte");
    harness.get_by_label("Inverser les paumelles");
    harness.get_by_label("Coulissant");
    harness.get_by_label("Masquer");
    harness.get_by_label("Calque");
    harness.get_by_label_contains("Largeur\u{a0}: ");
}

#[test]
fn a_window_s_leaves_fit_one_row_in_french() {
    // The longer name, "Vantaux :", and 0 to 3 after it, within the field column.
    let mut harness = sample_in_french();
    harness.state_mut().select(Some(crate::sample_window()));
    harness.run();
    let leaves = harness.get_by_label("Vantaux\u{a0}:").rect();
    for count in ["0", "1", "2", "3"] {
        let count = harness.get_by_label(count).rect();
        assert!(
            (count.top() - leaves.top()).abs() < 3.0 && count.left() > leaves.right(),
            "{leaves:?} {count:?}"
        );
    }
}

#[test]
fn the_windows_read_in_french() {
    let mut harness = sample_in_french();
    open_menu(&mut harness, "Affichage");
    harness.get_by_label("Éléments…").click();
    harness.run();
    harness.get_by_label("Par catégorie");
    harness.get_by_label("Chercher");
    open_menu(&mut harness, "Affichage");
    harness.get_by_label("Étages…").click();
    harness.run();
    harness.get_by_label("Ajouter un étage au-dessus");
    harness.get_by_label("Ajouter un calque");
    open_menu(&mut harness, "Affichage");
    harness.get_by_label("Diagnostics…").click();
    harness.run();
    harness.get_by_label("Redessiner en continu");
    open_menu(&mut harness, "Fichier");
    harness.get_by_label("Exporter un dessin…").click();
    harness.run();
    harness.get_by_label("Exporter le dessin…");
    harness.get_by_label("Élévation sud");
    harness.get_by_label("Placer un trait de coupe");
}

#[test]
fn a_new_storey_is_named_by_its_rank_in_french() {
    let mut harness = sample_in_french();
    open_menu(&mut harness, "Affichage");
    harness.get_by_label("Étages…").click();
    harness.run();
    harness.get_by_label("First floor").click();
    harness.run();
    harness.get_by_label("Ajouter un étage au-dessus").click();
    harness.run();
    harness.get_by_label("Niveau\u{a0}: R+2");
}

#[test]
fn a_new_storey_s_rank_name_taken_is_numbered() {
    let mut harness = sample_in_french();
    open_menu(&mut harness, "Affichage");
    harness.get_by_label("Étages…").click();
    harness.run();
    harness.get_by_label("First floor").click();
    harness.run();
    // Under the first floor, at its floor: the rank the first floor had.
    harness.get_by_label("Ajouter un étage en dessous").click();
    harness.run();
    harness.get_by_label("Niveau\u{a0}: R+1");
    harness.get_by_label("Ajouter un étage en dessous").click();
    harness.run();
    harness.get_by_label("Niveau\u{a0}: R+1 (2)");
}

#[test]
fn a_new_project_s_storey_is_named_by_its_rank() {
    let mut harness = preferring(&["fr"], None);
    open_menu(&mut harness, "Fichier");
    harness.get_by_label("Nouveau").click();
    harness.run();
    harness.get_by_label("Niveau\u{a0}: R+0");
}

#[test]
fn a_refused_edit_says_why_in_french() {
    let mut harness = sample_in_french();
    open_menu(&mut harness, "Affichage");
    harness.get_by_label("Étages…").click();
    harness.run();
    harness.get_by_label("First floor").click();
    harness.run();
    crate::type_into(&mut harness, "Élévation de l'étage (m)", "-1");
    harness.get_by_label_contains(
        "le sol d'un étage doit être au-dessus de celui de l'étage du dessous",
    );
}

#[test]
fn a_typed_length_with_a_comma_applies() {
    let mut harness = sample_in_french();
    let wall = crate::ground_wall(0);
    harness.state_mut().select(Some(wall));
    harness.run();
    crate::type_into(&mut harness, "Épaisseur (m)", "0,3");
    let thickness = crate::ground_level(&harness)
        .walls
        .iter()
        .find(|w| w.id == wall)
        .unwrap()
        .thickness
        .in_metres();
    assert!((thickness - 0.3).abs() < 1e-9, "{thickness}");
    // The field itself shows a comma (its value, beside its label).
    assert_eq!(
        harness
            .get_by_label("Épaisseur (m)")
            .accesskit_node()
            .value(),
        Some("0,300".to_owned())
    );
}
