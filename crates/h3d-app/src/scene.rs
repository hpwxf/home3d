//! What the 3D view hands the GPU (journal/D-008): each level's solids, derived by the core, packed into one
//! vertex and one index buffer per level, a colour per vertex: a part's own (a mesh's material), or the palette's
//! by surface.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use h3d_core::model::{Colour, WallFace};
use h3d_core::solid::{self, Solids, Surface};
use h3d_core::{Bundle, Id};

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
        Surface::WallEdge | Surface::WallTop | Surface::Reveal => [196, 190, 180, 255],
        Surface::Slab => [170, 170, 168, 255],
        Surface::Floor => [206, 190, 160, 255],
        Surface::Roof => [164, 78, 58, 255],
        Surface::Mesh => [182, 182, 186, 255],
    }
}

/// The selection's tint, sRGB, blended over the element's own colours: the plan's selection orange.
pub(crate) const SELECTION: [u8; 4] = [255, 140, 0, 120];

/// A colour from the core, linear RGBA, as the vertex holds it: sRGB-encoded, 8 bits per channel.
fn srgb(colour: Colour) -> [u8; 4] {
    let linear = colour.to_array();
    let encode = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let v = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a channel within [0, 255] once clamped and scaled"
        )]
        let byte = (v * 255.0).round() as u8;
        byte
    };
    let [r, g, b, a] = linear;
    let alpha = (a.clamp(0.0, 1.0) * 255.0).round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "alpha within [0, 255] once clamped and scaled"
    )]
    let alpha = alpha as u8;
    [encode(r), encode(g), encode(b), alpha]
}

/// A level's triangles, packed for one draw.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LevelMesh {
    pub(crate) vertices: Vec<Vertex>,
    /// The opaque triangles, three indices each, counter-clockwise seen from outside.
    pub(crate) indices: Vec<u32>,
    /// The see-through triangles (glass), drawn after every opaque one, blended (journal/D-008).
    pub(crate) see_through: Vec<u32>,
}

impl LevelMesh {
    fn of(solids: &Solids) -> Self {
        let mut mesh = Self::default();
        for part in &solids.parts {
            let first = u32::try_from(mesh.vertices.len())
                .expect("a level holds fewer than 4 billion vertices");
            let colour = part.colour.map_or_else(|| colour(part.surface), srgb);
            let see_through = part.colour.is_some_and(Colour::is_see_through);
            mesh.vertices
                .extend(part.mesh.positions.iter().zip(&part.mesh.normals).map(
                    |(position, normal)| Vertex {
                        position: position.as_vec3().to_array(),
                        normal: normal.as_vec3().to_array(),
                        colour,
                    },
                ));
            let indices = if see_through {
                &mut mesh.see_through
            } else {
                &mut mesh.indices
            };
            indices.extend(part.mesh.indices.iter().map(|index| first + index));
        }
        mesh
    }

    /// The number of triangles, opaque and see-through.
    pub(crate) fn triangles(&self) -> usize {
        (self.indices.len() + self.see_through.len()) / 3
    }
}

/// A project's levels in 3D, in [`Project::levels`]' order, as the renderer uploads them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Scene {
    /// The project's generation it was built for: the renderer uploads it again when it changes.
    pub(crate) generation: u64,
    pub(crate) levels: Vec<LevelMesh>,
    /// The core's solids of every level, which a tap searches (journal/D-008).
    pub(crate) solids: Vec<Solids>,
    /// The corners of the box around every level, metres, or `None` for a project with nothing to show.
    pub(crate) bounds: Option<(Vec3, Vec3)>,
}

impl Scene {
    /// The solids of every level of `bundle`'s project, derived by the core, meshes read from its files.
    pub(crate) fn of(bundle: &Bundle, generation: u64) -> Self {
        let all = solid::project(&bundle.project, &bundle.files);
        let bounds = all
            .iter()
            .filter_map(Solids::bounds)
            .reduce(|(low, high), (l, h)| (low.min(l), high.max(h)))
            .map(|(low, high)| (low.as_vec3(), high.as_vec3()));
        Self {
            generation,
            levels: all.iter().map(LevelMesh::of).collect(),
            solids: all,
            bounds,
        }
    }

    /// The element a ray from `origin` along `direction` meets first among the levels `shown`: `None` when it meets
    /// nothing, or first a part of no element (a storey's slab).
    pub(crate) fn pick(
        &self,
        shown: &[usize],
        origin: glam::DVec3,
        direction: glam::DVec3,
    ) -> Option<Id> {
        shown
            .iter()
            .filter_map(|&level| self.solids.get(level)?.hit(origin, direction))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .and_then(|(element, _)| element)
    }

    /// The parts of element `id` in the levels `shown`, tinted with [`SELECTION`], to draw over the scene: every
    /// triangle see-through, blended (journal/D-008). Empty when no shown level holds the element.
    pub(crate) fn selection(&self, id: Id, shown: &[usize]) -> LevelMesh {
        let mut mesh = LevelMesh::default();
        for part in shown
            .iter()
            .filter_map(|&level| self.solids.get(level))
            .flat_map(|solids| solids.of(id))
        {
            let first = u32::try_from(mesh.vertices.len())
                .expect("an element holds fewer than 4 billion vertices");
            mesh.vertices
                .extend(part.mesh.positions.iter().zip(&part.mesh.normals).map(
                    |(position, normal)| Vertex {
                        position: position.as_vec3().to_array(),
                        normal: normal.as_vec3().to_array(),
                        colour: SELECTION,
                    },
                ));
            mesh.see_through
                .extend(part.mesh.indices.iter().map(|index| first + index));
        }
        mesh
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
    use h3d_core::model::Colour;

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
    fn a_part_s_own_colour_is_sent_srgb_encoded() {
        use super::srgb;
        assert_eq!(
            srgb(Colour::linear([0.0, 1.0, 0.8, 1.0])),
            [0, 255, 231, 255]
        );
        assert_eq!(
            srgb(Colour::linear([0.002, -1.0, 2.0, 0.5])),
            [7, 0, 255, 128]
        );
        // A coloured part takes its colour over the palette's.
        let bundle = h3d_core::sample::bundle();
        assert!(
            !bundle.project.site.objects.is_empty(),
            "the sample's site holds the car"
        );
        let scene = Scene::of(&bundle, 1);
        let site = &scene.levels[0];
        let mut solids = h3d_core::solid::project(&bundle.project, &bundle.files);
        let car = solids[0]
            .parts
            .iter_mut()
            .find(|part| part.surface == h3d_core::solid::Surface::Mesh)
            .expect("the car's box");
        assert_eq!(car.colour, None);
        assert!(
            site.vertices
                .iter()
                .any(|v| v.colour == super::colour(car.surface))
        );
        car.colour = Some(Colour::linear([0.0, 1.0, 0.8, 1.0]));
        let packed = super::LevelMesh::of(&solids[0]);
        assert!(
            packed
                .vertices
                .iter()
                .any(|v| v.colour == [0, 255, 231, 255])
        );
    }

    #[test]
    fn see_through_parts_are_drawn_apart() {
        let bundle = h3d_core::sample::bundle();
        let mut solids = h3d_core::solid::project(&bundle.project, &bundle.files);
        let opaque = super::LevelMesh::of(&solids[1]);
        assert!(
            opaque.see_through.is_empty(),
            "nothing of the sample is glass"
        );
        // A wall's face made glass: its triangles go apart, to the blended pass.
        let part = &mut solids[1].parts[0];
        let triangles = part.mesh.triangles();
        part.colour = Some(Colour::linear([0.5, 0.8, 0.9, 0.3]));
        let packed = super::LevelMesh::of(&solids[1]);
        assert_eq!(packed.see_through.len() / 3, triangles);
        assert_eq!(
            packed.indices.len() / 3 + triangles,
            opaque.indices.len() / 3
        );
        assert_eq!(packed.triangles(), opaque.triangles());
        let glass = packed.vertices[packed.see_through[0] as usize];
        assert_eq!(glass.colour[3], 77);
    }

    #[test]
    fn the_selection_is_its_element_s_parts_tinted() {
        let bundle = h3d_core::sample::bundle();
        let scene = Scene::of(&bundle, 1);
        let wall = bundle.project.storeys[0].level.walls[0].id;
        let triangles: usize = scene.solids[1]
            .of(wall)
            .map(|part| part.mesh.triangles())
            .sum();
        assert!(triangles > 0);
        let selection = scene.selection(wall, &[0, 1]);
        assert_eq!(selection.triangles(), triangles);
        assert!(selection.indices.is_empty(), "drawn over, blended");
        assert!(
            selection
                .vertices
                .iter()
                .all(|v| v.colour == super::SELECTION)
        );
        // An element on a level not shown, or no element: nothing.
        assert_eq!(scene.selection(wall, &[0]).triangles(), 0);
        assert_eq!(
            scene
                .selection(h3d_core::Id::from_u128(7), &[0, 1, 2])
                .triangles(),
            0
        );
    }

    #[test]
    fn every_triangle_of_the_core_is_packed() {
        let bundle = h3d_core::sample::bundle();
        let scene = Scene::of(&bundle, 1);
        let solids = h3d_core::solid::project(&bundle.project, &bundle.files);
        assert_eq!(scene.levels.len(), solids.len());
        for (packed, level) in scene.levels.iter().zip(&solids) {
            assert_eq!(packed.triangles(), level.triangles());
            let vertices: usize = level.parts.iter().map(|p| p.mesh.positions.len()).sum();
            assert_eq!(packed.vertices.len(), vertices);
            assert!(packed.indices.iter().all(|&i| (i as usize) < vertices));
        }
    }
}
