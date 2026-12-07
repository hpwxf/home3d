//! What the 3D view hands the GPU (journal/D-008): each level's solids, derived by the core, packed into one
//! vertex and one index buffer per level, a colour per vertex from the palette by surface.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use h3d_core::Project;
use h3d_core::model::WallFace;
use h3d_core::solid::{self, Solids, Surface};

/// One vertex as the scene's shader reads it: the core's `f64` metres as `f32`, converted once here.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Vertex {
    pub(crate) position: [f32; 3],
    pub(crate) normal: [f32; 3],
    /// RGBA, 8 bits per channel, sRGB-encoded.
    pub(crate) colour: [u8; 4],
}

/// The colour of a surface, sRGB: the front end's palette, as the plan's colours by layer (journal/D-007).
fn colour(surface: Surface) -> [u8; 4] {
    match surface {
        Surface::WallFace(WallFace::Left | WallFace::Right) => [236, 232, 224, 255],
        Surface::WallEdge | Surface::Reveal => [196, 190, 180, 255],
        Surface::Slab => [170, 170, 168, 255],
        Surface::Floor => [206, 190, 160, 255],
        Surface::Roof => [164, 78, 58, 255],
    }
}

/// A level's triangles, packed for one draw.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LevelMesh {
    pub(crate) vertices: Vec<Vertex>,
    /// Three per triangle, counter-clockwise seen from outside.
    pub(crate) indices: Vec<u32>,
}

impl LevelMesh {
    fn of(solids: &Solids) -> Self {
        let mut mesh = Self::default();
        for part in &solids.parts {
            let first = u32::try_from(mesh.vertices.len())
                .expect("a level holds fewer than 4 billion vertices");
            let colour = colour(part.surface);
            mesh.vertices
                .extend(part.mesh.positions.iter().zip(&part.mesh.normals).map(
                    |(position, normal)| Vertex {
                        position: position.as_vec3().to_array(),
                        normal: normal.as_vec3().to_array(),
                        colour,
                    },
                ));
            mesh.indices
                .extend(part.mesh.indices.iter().map(|index| first + index));
        }
        mesh
    }

    /// The number of triangles.
    pub(crate) fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

/// A project's levels in 3D, in [`Project::levels`]' order, as the renderer uploads them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Scene {
    /// The project's generation it was built for: the renderer uploads it again when it changes.
    pub(crate) generation: u64,
    pub(crate) levels: Vec<LevelMesh>,
    /// The corners of the box around every level, metres, or `None` for a project with nothing to show.
    pub(crate) bounds: Option<(Vec3, Vec3)>,
}

impl Scene {
    /// The solids of every level of `project`, derived by the core.
    pub(crate) fn of(project: &Project, generation: u64) -> Self {
        let all = solid::project(project);
        let bounds = all
            .iter()
            .filter_map(Solids::bounds)
            .reduce(|(low, high), (l, h)| (low.min(l), high.max(h)))
            .map(|(low, high)| (low.as_vec3(), high.as_vec3()));
        Self {
            generation,
            levels: all.iter().map(LevelMesh::of).collect(),
            bounds,
        }
    }

    /// The number of triangles of the levels `shown`, as indices into [`Project::levels`].
    pub(crate) fn triangles(&self, shown: &[usize]) -> usize {
        shown
            .iter()
            .filter_map(|&level| self.levels.get(level))
            .map(LevelMesh::triangles)
            .sum()
    }
}

/// The levels the 3D view shows when `chosen` is the one chosen (journal/D-008): the site, then the storeys up to
/// the chosen one; every level when `all` is asked, or when the site itself is chosen, the house seen whole from it.
pub(crate) fn shown_levels(chosen: usize, levels: usize, all: bool) -> Vec<usize> {
    let top = if all || chosen == 0 {
        levels
    } else {
        (chosen + 1).min(levels)
    };
    (0..top).collect()
}

#[cfg(test)]
mod tests {
    use super::{Scene, shown_levels};

    #[test]
    fn the_storeys_up_to_the_chosen_one_show() {
        assert_eq!(shown_levels(1, 4, false), [0, 1]);
        assert_eq!(shown_levels(3, 4, false), [0, 1, 2, 3]);
        assert_eq!(shown_levels(1, 4, true), [0, 1, 2, 3]);
        assert_eq!(shown_levels(0, 4, false), [0, 1, 2, 3]);
        assert_eq!(shown_levels(9, 2, false), [0, 1]);
    }

    #[test]
    fn every_triangle_of_the_core_is_packed() {
        let project = h3d_core::sample::house();
        let scene = Scene::of(&project, 1);
        let solids = h3d_core::solid::project(&project);
        assert_eq!(scene.levels.len(), solids.len());
        for (packed, level) in scene.levels.iter().zip(&solids) {
            assert_eq!(packed.triangles(), level.triangles());
            let vertices: usize = level.parts.iter().map(|p| p.mesh.positions.len()).sum();
            assert_eq!(packed.vertices.len(), vertices);
            assert!(packed.indices.iter().all(|&i| (i as usize) < vertices));
        }
    }
}
