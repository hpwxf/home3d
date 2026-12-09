//! The repository's `assets/` read as a library (journal/D-004, D-new-asset-library): every export describes itself
//! and has its picture, as the app will read it.

use std::path::{Path, PathBuf};

use h3d_core::library::{AssetKind, Library};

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
    let door = library.get("door").expect("the door");
    assert_eq!(door.category, ["openings"]);
    assert_eq!(door.metadata.kind, AssetKind::Kit);
    assert_eq!(door.metadata.label, "Door");
}
