//! Sets `H3D_BUILD_ID` and `H3D_VERSION`, the build identifier shown beside the version (journal/D-new-build-id).

fn main() {
    h3d_buildinfo::emit();
}
