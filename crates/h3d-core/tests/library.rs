//! The repository's `assets/` read as a library (journal/D-004, D-new-asset-library): every export describes itself
//! and has its picture, as the app will read it.

use std::path::{Path, PathBuf};

use h3d_core::library::{AssetKind, Library, Placement, PlanSymbol};

/// Every file under `dir`, as its path below `base` and its bytes.
fn files(base: &Path, dir: &Path, found: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(dir).expect("assets/ reads").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(base, &path, found);
        } else {
            let relative = path.strip_prefix(base).expect("below the base");
            let relative = relative.to_string_lossy().replace('\\', "/");
            found.push((relative, std::fs::read(&path).expect("a file reads")));
        }
    }
}

#[test]
fn the_repository_s_assets_form_a_library() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut found = Vec::new();
    files(&root, &root, &mut found);
    let (library, issues) = Library::read(found);
    assert!(issues.is_empty(), "{issues:?}");
    assert!(!library.is_empty());
    for asset in library.assets() {
        assert!(asset.picture.is_some(), "{}: no picture", asset.name);
        assert!(!asset.category.is_empty(), "{}: in no category", asset.name);
    }
    for (kit, label) in [("door-kit", "Door"), ("window-kit", "Window")] {
        let asset = library.get(kit).unwrap_or_else(|| panic!("{kit}"));
        assert_eq!(asset.category, ["openings"]);
        assert_eq!(asset.metadata.kind, AssetKind::Kit);
        assert_eq!(asset.metadata.label, label);
        let sizes = asset.metadata.kit.expect("a kit's sizes");
        assert!(sizes.frame.in_metres() > 0.0, "{kit}: its frame's width");
    }
    // The trees the user asked for (2026-12-09), each a tree of the site, round in plan but the hedge, light enough
    // for a garden of them on the iPad.
    for tree in [
        "broadleaf-tree",
        "large-oak",
        "weeping-willow",
        "conifer",
        "fruit-tree",
        "shrub",
        "hedge",
    ] {
        let asset = library.get(tree).unwrap_or_else(|| panic!("{tree}"));
        assert_eq!(asset.metadata.kind, AssetKind::Tree, "{tree}");
        assert_eq!(asset.metadata.placement, Placement::Site, "{tree}");
        let round = asset.metadata.symbol == PlanSymbol::Round;
        assert_eq!(round, tree != "hedge", "{tree}");
        let triangles = triangles(&asset.export);
        assert!(triangles <= TREE_TRIANGLES, "{tree}: {triangles} triangles");
    }
}

/// The most triangles a tree may have (`assets/src/_lib/h3d_trees.py`'s budget).
const TREE_TRIANGLES: usize = 3000;

/// How many triangles an export holds.
fn triangles(export: &[u8]) -> usize {
    let gltf = gltf::Gltf::from_slice(export).expect("a glTF binary");
    gltf.document
        .meshes()
        .flat_map(|mesh| mesh.primitives())
        .map(|primitive| {
            primitive.indices().map_or_else(
                || {
                    primitive
                        .get(&gltf::Semantic::Positions)
                        .map_or(0, |a| a.count())
                },
                |a| a.count(),
            ) / 3
        })
        .sum()
}
