//! The assets built into the app, the binary and the wasm alike (journal/D-011): a few basic ones,
//! always at hand, within [`BUDGET`]. The others the user imports from the disk.

use std::sync::OnceLock;

use h3d_core::library::Library;

/// How many bytes of exports and pictures the app may embed: what the iPad downloads with every visit grows by it.
pub const BUDGET: usize = 1 << 20;

/// The embedded assets, as their paths in the repository's library (`assets/`) and their bytes.
const EMBEDDED: &[(&str, &[u8])] = &[
    (
        "openings/door-kit.glb",
        include_bytes!("../../../assets/openings/door-kit.glb"),
    ),
    (
        "openings/door-kit.png",
        include_bytes!("../../../assets/openings/door-kit.png"),
    ),
    (
        "openings/window-kit.glb",
        include_bytes!("../../../assets/openings/window-kit.glb"),
    ),
    (
        "openings/window-kit.png",
        include_bytes!("../../../assets/openings/window-kit.png"),
    ),
    // A garage door's kit, which a sectional door implies, and the roof window's, which a window placed on a slope
    // implies (journal/D-011, R2).
    (
        "openings/sectional-door-kit.glb",
        include_bytes!("../../../assets/openings/sectional-door-kit.glb"),
    ),
    (
        "openings/sectional-door-kit.png",
        include_bytes!("../../../assets/openings/sectional-door-kit.png"),
    ),
    (
        "openings/roof-window-kit.glb",
        include_bytes!("../../../assets/openings/roof-window-kit.glb"),
    ),
    (
        "openings/roof-window-kit.png",
        include_bytes!("../../../assets/openings/roof-window-kit.png"),
    ),
    // A few fixtures always at hand (journal/D-011).
    (
        "electrical/socket.glb",
        include_bytes!("../../../assets/electrical/socket.glb"),
    ),
    (
        "electrical/socket.png",
        include_bytes!("../../../assets/electrical/socket.png"),
    ),
    (
        "electrical/switch.glb",
        include_bytes!("../../../assets/electrical/switch.glb"),
    ),
    (
        "electrical/switch.png",
        include_bytes!("../../../assets/electrical/switch.png"),
    ),
    (
        "lights/ceiling-light.glb",
        include_bytes!("../../../assets/lights/ceiling-light.glb"),
    ),
    (
        "lights/ceiling-light.png",
        include_bytes!("../../../assets/lights/ceiling-light.png"),
    ),
    // Solar panels, laid on a roof's slope (lot 9t): asked for on every roof, kept at hand.
    (
        "utility/solar-panel.glb",
        include_bytes!("../../../assets/utility/solar-panel.glb"),
    ),
    (
        "utility/solar-panel.png",
        include_bytes!("../../../assets/utility/solar-panel.png"),
    ),
    // What LH3D's trees become on import.
    (
        "garden/trees/broadleaf-tree.glb",
        include_bytes!("../../../assets/garden/trees/broadleaf-tree.glb"),
    ),
    (
        "garden/trees/broadleaf-tree.png",
        include_bytes!("../../../assets/garden/trees/broadleaf-tree.png"),
    ),
];

/// The embedded library, read once.
pub fn embedded() -> &'static Library {
    static EMBEDDED_LIBRARY: OnceLock<Library> = OnceLock::new();
    EMBEDDED_LIBRARY.get_or_init(|| {
        Library::read(
            EMBEDDED
                .iter()
                .map(|(path, bytes)| ((*path).to_owned(), bytes.to_vec())),
        )
        .0
    })
}

#[cfg(test)]
mod tests {
    use h3d_core::library::Library;

    use super::{BUDGET, EMBEDDED, embedded};

    #[test]
    fn the_embedded_assets_stay_within_their_budget() {
        let bytes: usize = EMBEDDED.iter().map(|(_, bytes)| bytes.len()).sum();
        assert!(bytes <= BUDGET, "{bytes} bytes embedded, past {BUDGET}");
        // Each one reads as an asset, its picture with it.
        let (_, issues) = Library::read(
            EMBEDDED
                .iter()
                .map(|(path, bytes)| ((*path).to_owned(), bytes.to_vec())),
        );
        assert!(issues.is_empty(), "{issues:?}");
        let exports = EMBEDDED.iter().filter(|(path, _)| {
            std::path::Path::new(path)
                .extension()
                .is_some_and(|extension| extension == "glb")
        });
        assert_eq!(embedded().len(), exports.count());
        for asset in embedded().assets() {
            assert!(asset.picture.is_some(), "{}: no picture", asset.name);
        }
        // What LH3D's trees become on import.
        assert!(embedded().get(h3d_lh3d::TREE_ASSET).is_some());
        // The fixtures the ADR names.
        for fixture in ["socket", "switch", "ceiling-light", "solar-panel"] {
            assert!(embedded().get(fixture).is_some(), "{fixture} embedded");
        }
        // What new doors and windows are built from (journal/D-011) is always there.
        for kit in [
            "door-kit",
            "window-kit",
            "sectional-door-kit",
            "roof-window-kit",
        ] {
            let asset = embedded()
                .get(kit)
                .unwrap_or_else(|| panic!("{kit} embedded"));
            assert!(asset.metadata.kit.is_some(), "{kit} is a kit");
        }
    }
}
