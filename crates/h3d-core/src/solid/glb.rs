//! Meshes read from glTF binary files (`.glb`, journal/D-003, D-008): the importer's and our library's.

use glam::{DMat3, DMat4, DVec2, DVec3, Mat4};

use super::mesh::Mesh;

/// A part of a `.glb` mesh: its triangles in the model's frame (`z` up), and its material's base colour, linear RGBA.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub(crate) mesh: Mesh,
    pub(crate) colour: Option<crate::model::Colour>,
    /// The model's material the piece's glTF material names (its name an identifier), if any.
    pub(crate) material: Option<crate::id::Id>,
    /// The name of the node it hangs from: a kit's part's role (journal/D-new-asset-library).
    pub(crate) node: Option<String>,
}

/// The pieces of a `.glb`, every node of its default scene (or its first) carried by its transform; `None` when the
/// bytes are no glTF binary. glTF's `y` up is turned back to `z` up, as `h3d_lh3d::glb` turned it on writing.
pub(crate) fn read(bytes: &[u8]) -> Option<Vec<Piece>> {
    let gltf = gltf::Gltf::from_slice(bytes).ok()?;
    let blob = gltf.blob.as_deref();
    let scene = gltf
        .document
        .default_scene()
        .or_else(|| gltf.document.scenes().next())?;
    // glTF's frame to ours: (x, y, z) up `y` → (x, -z, y) up `z`.
    let to_z_up = DMat4::from_cols_array(&[
        1.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, -1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);
    let mut pieces = Vec::new();
    // Each node with its transform and the name of the nearest named node from it up: a part under an unnamed
    // child (Blender's parenting) keeps its parent's role.
    let mut stack: Vec<(gltf::Node<'_>, DMat4, Option<String>)> =
        scene.nodes().map(|node| (node, to_z_up, None)).collect();
    // A node met twice (a file listing a node among its own descendants) is read once: a cycle would never end.
    let mut seen = std::collections::HashSet::new();
    while let Some((node, parent, named)) = stack.pop() {
        if !seen.insert(node.index()) {
            continue;
        }
        let local = Mat4::from_cols_array_2d(&node.transform().matrix()).as_dmat4();
        let transform = parent * local;
        let named = node.name().map(str::to_owned).or(named);
        stack.extend(
            node.children()
                .map(|child| (child, transform, named.clone())),
        );
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let normal_matrix = DMat3::from_mat4(transform).inverse().transpose();
        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = primitive.reader(|buffer| match buffer.source() {
                gltf::buffer::Source::Bin => blob,
                gltf::buffer::Source::Uri(_) => None,
            });
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<DVec3> = positions
                .map(|p| transform.transform_point3(DVec3::from(p.map(f64::from))))
                .collect();
            let indices: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..u32::try_from(positions.len()).ok()?).collect(),
            };
            if indices.iter().any(|&i| i as usize >= positions.len()) {
                continue;
            }
            // A mirroring transform turns the triangles inside out: turn them back, before any normal is computed
            // from them.
            let indices = if transform.determinant() < 0.0 {
                super::mesh::reversed(&indices)
            } else {
                indices
            };
            let normals: Vec<DVec3> = match reader.read_normals() {
                Some(normals) => normals
                    .map(|n| (normal_matrix * DVec3::from(n.map(f64::from))).normalize_or_zero())
                    .collect(),
                None => flat_normals(&positions, &indices),
            };
            if normals.len() != positions.len() {
                continue;
            }
            let uvs: Vec<DVec2> = match reader.read_tex_coords(0) {
                Some(uvs) => uvs
                    .into_f32()
                    .map(|[u, v]| DVec2::new(f64::from(u), f64::from(v)))
                    .collect(),
                None => Vec::new(),
            };
            if !uvs.is_empty() && uvs.len() != positions.len() {
                continue;
            }
            // glTF's default material, for a primitive without one, is no colour of the file's.
            let material = primitive.material();
            // glTF draws a material opaque, its alpha ignored, unless it says it blends.
            let colour = material.index().map(|_| {
                let mut colour = crate::model::Colour::linear(
                    material.pbr_metallic_roughness().base_color_factor(),
                );
                if material.alpha_mode() != gltf::material::AlphaMode::Blend {
                    colour.a = 1.0;
                }
                colour
            });
            pieces.push(Piece {
                mesh: Mesh {
                    positions,
                    normals,
                    indices,
                    uvs,
                },
                colour,
                material: material.name().and_then(|name| name.parse().ok()),
                node: named.clone(),
            });
        }
    }
    Some(pieces)
}

/// A normal per vertex from the triangles that use it, for meshes written without normals.
fn flat_normals(positions: &[DVec3], indices: &[u32]) -> Vec<DVec3> {
    let mut normals = vec![DVec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| positions[i as usize]);
        let normal = (b - a).cross(c - a);
        for &i in triangle {
            normals[i as usize] += normal;
        }
    }
    normals.into_iter().map(DVec3::normalize_or_zero).collect()
}
