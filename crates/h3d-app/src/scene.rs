//! What the 3D view hands the GPU (journal/D-008): each level's solids, derived by the core, packed into one
//! vertex and one index buffer per level, a colour per vertex: a part's own (a mesh's material), or the palette's
//! by surface.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use h3d_core::library::Library;
use h3d_core::model::{Colour, Material, MaterialSlot, WallFace};
use h3d_core::solid::{self, LibraryPicture, Solids, Surface};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use h3d_core::{Bundle, Id};
use image::RgbaImage;

/// One vertex as the scene's shader reads it: the core's `f64` metres as `f32`, converted once here.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Vertex {
    pub(crate) position: [f32; 3],
    pub(crate) normal: [f32; 3],
    /// RGBA, 8 bits per channel, sRGB-encoded: the texture's tint where it is textured.
    pub(crate) colour: [u8; 4],
    /// Texture coordinates, a copy of the picture one unit across.
    pub(crate) uv: [f32; 2],
    /// The layer of the scene's texture array it samples, or [`NO_TEXTURE`].
    pub(crate) layer: u32,
}

/// The layer of a vertex that samples no texture.
pub(crate) const NO_TEXTURE: u32 = u32::MAX;

/// The bit of a vertex's layer that cuts the picture's clear pixels out (a texture's `cut_out`).
pub(crate) const CUT_OUT: u32 = 1 << 31;

/// The side of every layer of the scene's texture array, pixels (journal/D-008, R9).
pub(crate) const LAYER_SIDE: u32 = 256;

/// The most pictures the texture array holds: WebGL2 allows 256 layers, of which a few may pad it (see
/// `render::array_layers`). Past them, materials draw in their colour.
pub(crate) const MAX_PICTURES: usize = 250;

/// What turns a surface's coordinates into a picture's (`MaterialTexture::transform`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Transform([[f64; 3]; 2]);

impl Transform {
    pub(crate) const IDENTITY: Self = Self(h3d_core::model::MaterialTexture::IDENTITY);

    fn apply(self, uv: glam::DVec2) -> glam::DVec2 {
        let [u, v] = self.0;
        glam::DVec2::new(
            u[0] * uv.x + u[1] * uv.y + u[2],
            v[0] * uv.x + v[1] * uv.y + v[2],
        )
    }
}

/// The textures the scene's parts sample, by their material: each one's layer, its tile size (metres), its transform
/// and whether it cuts out.
type Layers = BTreeMap<Id, (u32, glam::DVec2, Transform, bool)>;

/// The colour of a surface, sRGB: the front end's palette, as the plan's colours by layer (journal/D-007).
fn colour(surface: Surface) -> [u8; 4] {
    match surface {
        Surface::WallFace(WallFace::Left | WallFace::Right) => [236, 232, 224, 255],
        Surface::WallEdge | Surface::WallTop | Surface::Reveal => [196, 190, 180, 255],
        Surface::Slab => [170, 170, 168, 255],
        Surface::Floor => [206, 190, 160, 255],
        Surface::Roof => [164, 78, 58, 255],
        Surface::Mesh => [182, 182, 186, 255],
        Surface::Panel => [40, 52, 90, 255],
        Surface::Stair => [176, 140, 100, 255],
        Surface::Riser => [150, 118, 84, 255],
    }
}

/// The selection's tint, sRGB, blended over the element's own colours: the plan's selection orange.
pub(crate) const SELECTION: [u8; 4] = [255, 140, 0, 120];

/// The tint of a roof's segment the side panel shows (lot 11g), sRGB, blended over the selection's, in both views: a
/// yellow that stands out of the selection's orange.
pub(crate) const SEGMENT: [u8; 4] = [255, 225, 40, 150];

/// The segment of the roof selected that the side panel shows (lot 11g), drawn again over the roof in both views.
#[derive(Debug, Clone)]
pub(crate) struct SegmentDrawn {
    /// What it was made for: the project's generation, the roof, its side and the segment, from the eaves up.
    pub(crate) key: SegmentKey,
    /// Its triangles, as [`h3d_core::solid::roof_segment`] gives them, the very ones of the roof's solid.
    pub(crate) mesh: Arc<h3d_core::solid::Mesh>,
}

/// What a [`SegmentDrawn`] was made for: the project's generation, the roof, its side and the segment.
pub(crate) type SegmentKey = (u64, Id, usize, usize);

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
    /// The level's parts packed, those of a textured material (`layers`, with `tints`) sampling its layer: a mesh's
    /// own coordinates, a derived face's in metres divided by the tile size; those dressed in a library picture
    /// (`library`) sampling its layer with the mesh's coordinates, tinted with their colour.
    fn of(
        solids: &Solids,
        layers: &Layers,
        tints: &BTreeMap<Id, Colour>,
        library: &BTreeMap<LibraryPicture, Option<u32>>,
    ) -> Self {
        let mut mesh = Self::default();
        for part in &solids.parts {
            let first = u32::try_from(mesh.vertices.len())
                .expect("a level holds fewer than 4 billion vertices");
            // A mesh without coordinates has nothing to lay its texture with: its colour, then.
            let texture = part
                .material
                .filter(|_| !part.mesh.uvs.is_empty())
                .and_then(|id| Some((layers.get(&id)?, tints.get(&id)?)));
            let picture = part
                .picture
                .as_ref()
                .filter(|_| !part.mesh.uvs.is_empty())
                .and_then(|picture| *library.get(picture)?);
            let (colour, layer, tile, transform) = match (texture, picture) {
                (_, Some(layer)) => (
                    part.colour.map_or([255; 4], srgb),
                    layer,
                    glam::DVec2::ONE,
                    Transform::IDENTITY,
                ),
                (Some((&(layer, size, transform, cut_out), &tint)), None) => {
                    let tile = if part.surface == Surface::Mesh {
                        glam::DVec2::ONE
                    } else {
                        size
                    };
                    let layer = if cut_out { layer | CUT_OUT } else { layer };
                    (srgb(tint), layer, tile, transform)
                }
                // A picture that got no layer (past the most, not decoded): its baked material's colour is white,
                // the palette's says more.
                (None, None) if part.picture.is_some() => (
                    colour(part.surface),
                    NO_TEXTURE,
                    glam::DVec2::ONE,
                    Transform::IDENTITY,
                ),
                (None, None) => (
                    part.colour.map_or_else(|| colour(part.surface), srgb),
                    NO_TEXTURE,
                    glam::DVec2::ONE,
                    Transform::IDENTITY,
                ),
            };
            let see_through = part.colour.is_some_and(Colour::is_see_through);
            let uvs = part
                .mesh
                .uvs
                .iter()
                .copied()
                .chain(std::iter::repeat(glam::DVec2::ZERO));
            mesh.vertices.extend(
                part.mesh
                    .positions
                    .iter()
                    .zip(&part.mesh.normals)
                    .zip(uvs)
                    .map(|((position, normal), uv)| Vertex {
                        position: position.as_vec3().to_array(),
                        normal: normal.as_vec3().to_array(),
                        colour,
                        uv: transform.apply(uv / tile).as_vec2().to_array(),
                        layer,
                    }),
            );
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

/// The texture array's layers and what each material and library picture samples. The materials' are built when a
/// project opens, and again when a material is added (a picture imported, lot 9k): no edit changes them
/// (journal/D-009), so the scenes built after an edit share them. The library
/// pictures' follow, added as the objects dressed in them appear (journal/D-011, R1).
#[derive(Debug, Clone)]
pub(crate) struct SceneTextures {
    /// The project opened they were built for.
    pub(crate) opened: u64,
    /// Which layers these are: the renderer uploads them again when it changes, a project opened or a picture added.
    pub(crate) id: u64,
    /// The texture array's layers, each a picture and its mipmaps (journal/D-008, R9): the materials' first.
    pub(crate) pictures: Vec<Vec<RgbaImage>>,
    /// How many of `pictures` are the materials'.
    materials: usize,
    layers: Layers,
    /// Each textured material's tint.
    tints: BTreeMap<Id, Colour>,
    /// The version of the app's library the library pictures were read from.
    library_version: u64,
    /// Each library picture's layer: `None` for one that does not decode, or past the most.
    library: BTreeMap<LibraryPicture, Option<u32>>,
}

/// A new [`SceneTextures::id`].
fn next_textures() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl SceneTextures {
    /// The textures of `bundle`'s materials, for the project opened `opened`.
    pub(crate) fn of(bundle: &Bundle, opened: u64) -> Self {
        let (pictures, layers) = textures(bundle);
        let tints = bundle
            .project
            .materials
            .iter()
            .filter_map(|m| Some((m.id, m.texture.as_ref()?.tint)))
            .collect();
        Self {
            opened,
            id: next_textures(),
            materials: pictures.len(),
            pictures,
            layers,
            tints,
            library_version: 0,
            library: BTreeMap::new(),
        }
    }

    /// Whether they hold every textured material of `materials`: a material added since needs them built again.
    fn cover(&self, materials: &[Material]) -> bool {
        materials
            .iter()
            .filter(|material| material.texture.is_some())
            .all(|material| self.tints.contains_key(&material.id))
    }

    /// These textures with the library pictures `all`'s parts are dressed in, read from the export each is drawn from
    /// (`bundle`'s copy, `library`'s at `version`): kept as they are when they hold every one, read again whole when
    /// the library moved.
    fn dressing(
        self: Arc<Self>,
        all: &[Solids],
        bundle: &Bundle,
        (library, version): (&Library, u64),
    ) -> Arc<Self> {
        let stale = self.library_version != version;
        let missing: BTreeSet<&LibraryPicture> = all
            .iter()
            .flat_map(|solids| &solids.parts)
            .filter_map(|part| part.picture.as_ref())
            .filter(|picture| stale || !self.library.contains_key(*picture))
            .collect();
        if missing.is_empty() && !stale {
            return self;
        }
        let mut grown = Arc::unwrap_or_clone(self);
        if stale {
            grown.pictures.truncate(grown.materials);
            grown.library.clear();
            grown.library_version = version;
        }
        for picture in missing {
            let layer = (grown.pictures.len() < MAX_PICTURES)
                .then(|| solid::library_picture(picture, &bundle.files, library))
                .flatten()
                .and_then(layer_of)
                .and_then(|chain| {
                    grown.pictures.push(chain);
                    u32::try_from(grown.pictures.len() - 1).ok()
                });
            grown.library.insert(picture.clone(), layer);
        }
        grown.id = next_textures();
        Arc::new(grown)
    }
}

/// A project's levels in 3D, in [`Project::levels`]' order, as the renderer uploads them.
#[derive(Debug, Clone)]
pub(crate) struct Scene {
    /// The project's generation it was built for: the renderer uploads it again when it changes.
    pub(crate) generation: u64,
    /// Each level's version it was built for (the app's counters): the levels whose version moved are built again.
    pub(crate) versions: Vec<u64>,
    /// The version of the app's library it was built with: built again whole when it moves (detailed assets read).
    pub(crate) library: u64,
    pub(crate) levels: Vec<LevelMesh>,
    /// The core's solids of every level, which a tap searches (journal/D-008).
    pub(crate) solids: Vec<Solids>,
    /// What of each level, as built, the level above it is built from: the level above a level whose stairs
    /// changed is built again, its floor opened where they reach it (lot 9m), and so is one whose walls or hidden
    /// marks changed, its slab cut by the walls it rests on (D-008, R18).
    under: Vec<Under>,
    /// Each level's roofs that cut the others (journal/D-008, R-new-roofsmeeting): those not hidden.
    cutting: Vec<Vec<h3d_core::model::Roof>>,
    /// The textures, shared by the scenes of one project opened.
    pub(crate) textures: Arc<SceneTextures>,
    /// The corners of the box around every level, metres, or `None` for a project with nothing to show.
    pub(crate) bounds: Option<(Vec3, Vec3)>,
    /// What building it took and what it holds, for the diagnostics (lot 3i).
    pub(crate) report: SceneReport,
    /// The elements left out, their layer hidden in 3D (journal/D-013): every level is built again when they
    /// change.
    pub(crate) hidden: HashSet<Id>,
}

/// What building a scene took and what it holds, for the diagnostics: times in milliseconds, sizes in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct SceneReport {
    /// Deriving every level's solids in the core.
    pub(crate) solids_ms: f64,
    /// Decoding the textures' pictures and making their mipmaps; nothing when they were kept from the scene before.
    pub(crate) textures_ms: f64,
    /// Whether the textures were kept from the scene before, the project's materials unchanged since it opened.
    pub(crate) textures_kept: bool,
    /// Packing the solids for the GPU.
    pub(crate) packing_ms: f64,
    /// Every level's triangles.
    pub(crate) triangles: usize,
    /// The vertex and index buffers, every level's.
    pub(crate) buffer_bytes: usize,
    /// The texture array's pictures and mipmaps, as the scene keeps them on the CPU.
    pub(crate) texture_bytes: usize,
    /// The texture array on the GPU: the pictures, and the white layers padding it (`render::array_layers`).
    pub(crate) gpu_texture_bytes: usize,
    /// The core's solids kept for picking (positions, normals, texture coordinates, indices).
    pub(crate) solids_bytes: usize,
}

impl SceneReport {
    /// What the GPU holds for the scene: its buffers and its texture array.
    pub(crate) fn gpu_bytes(&self) -> usize {
        self.buffer_bytes + self.gpu_texture_bytes
    }

    /// What the scene keeps on the CPU while the project is open: the solids, the packed buffers and the pictures
    /// (lengths, not the vectors' capacities).
    pub(crate) fn cpu_bytes(&self) -> usize {
        self.solids_bytes + self.buffer_bytes + self.texture_bytes
    }
}

impl Scene {
    /// The solids of every level of `bundle`'s project, derived by the core, meshes read from its files, and its
    /// textures, built anew.
    #[cfg(test)]
    pub(crate) fn of(bundle: &Bundle, generation: u64) -> Self {
        Self::with(
            bundle,
            (crate::library::embedded(), 0),
            generation,
            None,
            generation,
            &HashSet::new(),
        )
    }

    /// The solids of every level of `bundle`'s project, derived by the core, meshes read from its files; the
    /// textures `kept` when they were built for the project opened `opened`, else built anew for it.
    pub(crate) fn with(
        bundle: &Bundle,
        library: (&Library, u64),
        generation: u64,
        kept: Option<Arc<SceneTextures>>,
        opened: u64,
        hidden: &HashSet<Id>,
    ) -> Self {
        let kept = kept.filter(|textures| textures.opened == opened);
        Self::built(bundle, library, generation, kept, opened, (None, hidden))
    }

    /// The scene again after an edit: the levels `changed` (indices) derived and packed again, the others kept, for
    /// `versions`; every level, the elements `hidden` changed.
    pub(crate) fn rebuilt(
        &self,
        bundle: &Bundle,
        library: (&Library, u64),
        generation: u64,
        (changed, hidden): (&[usize], &HashSet<Id>),
        versions: Vec<u64>,
    ) -> Self {
        let textures = Some(Arc::clone(&self.textures));
        let opened = self.textures.opened;
        let mut scene = Self::built(
            bundle,
            library,
            generation,
            textures,
            opened,
            (Some((self, changed)), hidden),
        );
        scene.versions = versions;
        scene
    }

    /// The scene of `bundle`: each level's solids derived and packed, or kept from `previous` but for its `changed`
    /// levels; the textures `kept`, else built for the project opened `opened`.
    fn built(
        bundle: &Bundle,
        (library, library_version): (&Library, u64),
        generation: u64,
        kept: Option<Arc<SceneTextures>>,
        opened: u64,
        (previous, hidden): (Option<(&Scene, &[usize])>, &HashSet<Id>),
    ) -> Self {
        let begun = crate::stats::since_start_ms();
        let project = &bundle.project;
        let count = project.levels().count();
        let under: Vec<Under> = project.levels().map(Under::of).collect();
        let (cutting, roofed) = cutting(project, previous);
        let reused = |index: usize| {
            previous
                .filter(|_| !roofed[index])
                // A level whose stairs, walls or hidden marks changed changes the one above, whose floor its stairs
                // open (lot 9m) and its walls cut (D-008, R18).
                .filter(|(scene, changed)| {
                    scene.solids.len() == count
                        && scene.hidden == *hidden
                        && !changed.contains(&index)
                        && !index.checked_sub(1).is_some_and(|below| {
                            changed.contains(&below) && scene.under.get(below) != under.get(below)
                        })
                        // A level whose walls rise to roofs changes with the level above, which may hold them
                        // (journal/D-005, R-new-bound).
                        && !(changed.contains(&(index + 1)) && rises(project, index))
                })
                .map(|(scene, _)| scene)
        };
        let all: Vec<Solids> = (0..count)
            .map(|index| {
                if let Some(scene) = reused(index) {
                    return scene.solids[index].clone();
                }
                // What a layer hidden in 3D holds left out (journal/D-013).
                let mut solids = level_solids(bundle, index, library);
                solids
                    .parts
                    .retain(|part| part.element.is_none_or(|id| !hidden.contains(&id)));
                solids
            })
            .collect();
        let solids_done = crate::stats::since_start_ms();
        // A material added since they were built (a picture imported, lot 9k): built again, every level packed again.
        let kept = kept.filter(|textures| textures.cover(&project.materials));
        let repacked = previous.is_some() && kept.is_none();
        let textures_kept = kept.is_some();
        let textures = kept
            .unwrap_or_else(|| Arc::new(SceneTextures::of(bundle, opened)))
            .dressing(&all, bundle, (library, library_version));
        let textures_done = crate::stats::since_start_ms();
        let (layers, tints) = (&textures.layers, &textures.tints);
        let bounds = all
            .iter()
            .filter_map(Solids::bounds)
            .reduce(|(low, high), (l, h)| (low.min(l), high.max(h)))
            .map(|(low, high)| (low.as_vec3(), high.as_vec3()));
        let levels: Vec<LevelMesh> = all
            .iter()
            .enumerate()
            .map(
                |(index, solids)| match reused(index).filter(|_| !repacked) {
                    Some(scene) => scene.levels[index].clone(),
                    None => LevelMesh::of(solids, layers, tints, &textures.library),
                },
            )
            .collect();
        let packed = crate::stats::since_start_ms();
        let report = SceneReport {
            solids_ms: solids_done - begun,
            textures_ms: textures_done - solids_done,
            textures_kept,
            packing_ms: packed - textures_done,
            triangles: levels.iter().map(LevelMesh::triangles).sum(),
            buffer_bytes: levels
                .iter()
                .map(|level| {
                    level.vertices.len() * std::mem::size_of::<Vertex>()
                        + (level.indices.len() + level.see_through.len()) * 4
                })
                .sum(),
            texture_bytes: textures
                .pictures
                .iter()
                .flatten()
                .map(|level| level.as_raw().len())
                .sum(),
            gpu_texture_bytes: gpu_texture_bytes(&textures.pictures),
            solids_bytes: all
                .iter()
                .flat_map(|solids| &solids.parts)
                .map(|part| {
                    let mesh = &part.mesh;
                    (mesh.positions.len() + mesh.normals.len()) * 24
                        + mesh.uvs.len() * 16
                        + mesh.indices.len() * 4
                })
                .sum(),
        };
        Self {
            generation,
            versions: vec![0; count],
            library: library_version,
            levels,
            solids: all,
            under,
            cutting,
            textures,
            bounds,
            report,
            hidden: hidden.clone(),
        }
    }

    /// What a ray from `origin` along `direction` meets first among the levels `shown`, of the parts whose element
    /// `accept` takes (lot 9y): the level's index, the
    /// element (a storey's identifier for its floor slab, lot 9u; `None` for a part of no element, which hides what is
    /// behind it), the surface whose material dresses the part, for the materials' picker, and the point met, for a
    /// roof's segment (lot 11g); `None` when it meets nothing.
    pub(crate) fn pick_part(
        &self,
        shown: &[usize],
        (origin, direction): (glam::DVec3, glam::DVec3),
        accept: impl Fn(Option<Id>) -> bool,
    ) -> Option<(usize, Option<Id>, Option<MaterialSlot>, glam::DVec3)> {
        shown
            .iter()
            .filter_map(|&level| {
                let (part, distance) =
                    self.solids
                        .get(level)?
                        .hit_part_by(origin, direction, |part| accept(part.element))?;
                Some(((level, part.element, part.slot), distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|((level, element, slot), distance)| {
                (level, element, slot, origin + direction * distance)
            })
    }

    /// Where the ray from `origin` along `direction` first meets the levels `shown`, in space (lot 9t: an object
    /// placed by a tap in the 3D view); `None` when it meets nothing.
    pub(crate) fn pick_point(
        &self,
        shown: &[usize],
        origin: glam::DVec3,
        direction: glam::DVec3,
    ) -> Option<glam::DVec3> {
        shown
            .iter()
            .filter_map(|&level| Some(self.solids.get(level)?.hit_part(origin, direction)?.1))
            .min_by(f64::total_cmp)
            .map(|distance| origin + direction * distance)
    }

    /// The parts of the elements `ids` in the levels `shown`, tinted with [`SELECTION`], to draw over the scene:
    /// every triangle see-through, blended (journal/D-008); then a roof's `segment` (lot 11g), tinted with [`SEGMENT`]
    /// over them, when the roof is among them, shown. Empty when no shown level holds any of them.
    pub(crate) fn selection(
        &self,
        ids: &[Id],
        shown: &[usize],
        segment: Option<&SegmentDrawn>,
    ) -> LevelMesh {
        let mut roof_shown = false;
        let mut mesh = LevelMesh::default();
        for part in shown
            .iter()
            .filter_map(|&level| self.solids.get(level))
            .flat_map(|solids| ids.iter().flat_map(|&id| solids.of(id)))
        {
            roof_shown |= segment.is_some_and(|segment| part.element == Some(segment.key.1));
            let first = u32::try_from(mesh.vertices.len())
                .expect("an element holds fewer than 4 billion vertices");
            mesh.vertices
                .extend(part.mesh.positions.iter().zip(&part.mesh.normals).map(
                    |(position, normal)| Vertex {
                        position: position.as_vec3().to_array(),
                        normal: normal.as_vec3().to_array(),
                        colour: SELECTION,
                        uv: [0.0; 2],
                        layer: NO_TEXTURE,
                    },
                ));
            mesh.see_through
                .extend(part.mesh.indices.iter().map(|index| first + index));
        }
        if let Some(segment) = segment.filter(|_| roof_shown).map(|segment| &*segment.mesh) {
            let first = u32::try_from(mesh.vertices.len())
                .expect("an element holds fewer than 4 billion vertices");
            mesh.vertices
                .extend(segment.positions.iter().zip(&segment.normals).map(
                    |(position, normal)| Vertex {
                        position: position.as_vec3().to_array(),
                        normal: normal.as_vec3().to_array(),
                        colour: SEGMENT,
                        uv: [0.0; 2],
                        layer: NO_TEXTURE,
                    },
                ));
            mesh.see_through
                .extend(segment.indices.iter().map(|index| first + index));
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

/// What of a level the level above it is built from (`solid::level_at`): its stairs, which open the floor above,
/// and its walls with its hidden marks, which cut the slab above where they rise into it.
#[derive(Debug, Clone, PartialEq)]
struct Under {
    stairs: Vec<h3d_core::model::Stair>,
    walls: Vec<h3d_core::model::Wall>,
    hidden: std::collections::BTreeSet<h3d_core::Id>,
}

impl Under {
    fn of(level: &h3d_core::model::Level) -> Self {
        Self {
            stairs: level.stairs.clone(),
            walls: level.walls.clone(),
            hidden: level.hidden_ids(),
        }
    }
}

/// Each level's roofs that cut the others ([`cutting_roofs`]), and the levels to build again for them: a level's roofs
/// join those of every other level, so if those of a level `previous` names changed, every level holding a roof.
fn cutting(
    project: &h3d_core::Project,
    previous: Option<(&Scene, &[usize])>,
) -> (Vec<Vec<h3d_core::model::Roof>>, Vec<bool>) {
    let cutting: Vec<Vec<h3d_core::model::Roof>> = project.levels().map(cutting_roofs).collect();
    let changed = previous.is_some_and(|(scene, changed)| {
        changed
            .iter()
            .any(|&level| scene.cutting.get(level) != cutting.get(level))
    });
    let roofed = project
        .levels()
        .map(|level| changed && !level.roofs.is_empty())
        .collect();
    (cutting, roofed)
}

/// The roofs of `level` that cut the roofs they cross, of any level: those not hidden (journal/D-008,
/// R-new-roofsmeeting).
fn cutting_roofs(level: &h3d_core::model::Level) -> Vec<h3d_core::model::Roof> {
    let hidden = level.hidden_ids();
    level
        .roofs
        .iter()
        .filter(|roof| !hidden.contains(&roof.id))
        .cloned()
        .collect()
}

/// The solids of the level at `index` among `bundle`'s project's levels (0 the site), with what the levels around
/// it give (its stairs' rise, the voids the stairs below open in its floor).
fn level_solids(bundle: &Bundle, index: usize, library: &Library) -> Solids {
    solid::level_at(&bundle.project, index, &bundle.files, library).unwrap_or_default()
}

/// The texture array's layers for `bundle`'s textured materials, one per picture, each resized to
/// [`LAYER_SIDE`] square and given its mipmaps, [`MAX_PICTURES`] at most; and each material's layer, tile size,
/// transform and cut-out. A picture missing, that does not decode, or past the most gives no layer: its materials
/// draw in their colour.
fn textures(bundle: &Bundle) -> (Vec<Vec<RgbaImage>>, Layers) {
    let mut pictures: Vec<Vec<RgbaImage>> = Vec::new();
    let mut by_image: BTreeMap<&str, Option<u32>> = BTreeMap::new();
    let mut layers = Layers::new();
    for material in &bundle.project.materials {
        let Some(texture) = &material.texture else {
            continue;
        };
        let layer = *by_image.entry(texture.image.as_str()).or_insert_with(|| {
            if pictures.len() >= MAX_PICTURES {
                return None;
            }
            pictures.push(layer_of(bundle.files.get(&texture.image)?)?);
            u32::try_from(pictures.len() - 1).ok()
        });
        if let Some(layer) = layer {
            let transform = Transform(texture.transform);
            layers.insert(
                material.id,
                (layer, texture.size, transform, texture.cut_out),
            );
        }
    }
    (pictures, layers)
}

/// A layer of the texture array from a picture's encoded `bytes`: resized to [`LAYER_SIDE`] square, with its mipmaps;
/// `None` when it does not decode.
fn layer_of(bytes: &[u8]) -> Option<Vec<RgbaImage>> {
    let square = image::load_from_memory(bytes)
        .ok()?
        .resize_exact(
            LAYER_SIDE,
            LAYER_SIDE,
            image::imageops::FilterType::Triangle,
        )
        .to_rgba8();
    Some(crate::mipmaps::chain_linear(square))
}

/// The texture array's size on the GPU for `layers`: as many layers as `render::array_layers` makes, each a chain
/// of [`LAYER_SIDE`] square, or of one pixel without any picture.
fn gpu_texture_bytes(layers: &[Vec<RgbaImage>]) -> usize {
    let chain: usize = layers.first().map_or(4, |chain| {
        chain.iter().map(|level| level.as_raw().len()).sum()
    });
    crate::render::array_layers(layers.len()) * chain
}

/// Whether a wall of the level at `index` in `project`'s levels rises to a roof (journal/D-005, R-new-bound).
fn rises(project: &h3d_core::Project, index: usize) -> bool {
    project
        .levels()
        .nth(index)
        .is_some_and(|level| level.walls.iter().any(|wall| wall.roof.is_some()))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashSet};

    use std::sync::Arc;

    use h3d_core::model::Colour;

    use super::Scene;

    #[test]
    fn a_stair_put_downstairs_opens_the_floor_above_in_the_scene() {
        use h3d_core::model::{Flight, Stair, StairMaterials, StairShape};
        use h3d_core::solid::Surface;
        let mut bundle = h3d_core::sample::bundle();
        let library = (crate::library::embedded(), 0);
        let scene = Scene::of(&bundle, 1);
        // Over the ground floor's living room, the first floor's slab and floor, before any stair.
        let floor_over = |scene: &Scene| {
            scene.solids[2]
                .parts
                .iter()
                .filter(|part| matches!(part.surface, Surface::Slab | Surface::Floor))
                .any(|part| {
                    let from = glam::DVec3::new(2.5, 3.0, 1.0);
                    part.mesh.hit(from, glam::DVec3::Z, true).is_some()
                })
        };
        assert!(floor_over(&scene));
        let first_floor = scene.levels[2].clone();
        // A wall moved downstairs changes only the ground floor: the first floor is kept.
        bundle.project.storeys[0].level.walls[0].height_end = h3d_core::Length::metres(2.6);
        let walled = scene.rebuilt(&bundle, library, 2, (&[1], &HashSet::new()), vec![0; 3]);
        assert_eq!(walled.levels[2].vertices.len(), first_floor.vertices.len());
        assert!(floor_over(&walled));
        // A stair put on the ground floor (its level alone changed, as the edit names it): built, and the floor above
        // it opened.
        let stair = Stair {
            id: h3d_core::Id::from_u128(0x5_7a1),
            name: String::new(),
            start: glam::DVec2::new(1.0, 3.0),
            direction: h3d_core::Angle::ZERO,
            shape: StairShape::Straight,
            flights: vec![Flight { risers: 15 }],
            width: h3d_core::Length::metres(0.9),
            going: h3d_core::Length::metres(0.25),
            materials: StairMaterials::default(),
        };
        bundle.project.storeys[0].level.stairs.push(stair.clone());
        let stairs = walled.rebuilt(&bundle, library, 3, (&[1], &HashSet::new()), vec![0; 3]);
        assert!(stairs.solids[1].of(stair.id).count() > 0);
        assert!(
            stairs.levels[1].vertices.len() > walled.levels[1].vertices.len(),
            "its triangles packed"
        );
        assert!(!floor_over(&stairs), "the first floor opened over it");
    }

    #[test]
    fn walls_raised_into_the_slab_above_cut_it_in_the_scene() {
        // The review of the user's check of 2b: the slab above follows the walls under it (D-008, R18),
        // though the edit names the level below alone.
        use h3d_core::solid::Surface;
        let mut bundle = h3d_core::sample::bundle();
        let library = (crate::library::embedded(), 0);
        let scene = Scene::of(&bundle, 1);
        let slab = |scene: &Scene| -> f64 {
            scene.solids[2]
                .parts
                .iter()
                .filter(|part| part.surface == Surface::Slab)
                .map(|part| part.mesh.volume())
                .sum()
        };
        let whole = slab(&scene);
        let high = bundle.project.storeys[1].elevation + h3d_core::Length::metres(0.5);
        for wall in &mut bundle.project.storeys[0].level.walls {
            wall.height_start = high;
            wall.height_end = high;
        }
        let raised = scene.rebuilt(&bundle, library, 2, (&[1], &HashSet::new()), vec![0; 3]);
        assert!(slab(&raised) < whole - 1e-3, "{} of {whole}", slab(&raised));
    }

    #[test]
    fn a_roof_joined_to_a_roof_of_another_level_follows_it_in_the_scene() {
        // Found at 11i's review: a porch on the ground floor cut by the main roof of the first floor is built again
        // when that roof changes, though the edit names the first floor alone.
        use h3d_core::roofing::{RoofSettings, RoofShape, over};
        use h3d_core::{Angle, Length};
        let settings = |shape, degrees| RoofSettings {
            shape,
            pitch: Angle::degrees(degrees),
            overhang: Length::metres(0.4),
            thickness: Length::metres(0.25),
            turned: false,
            level_ridges: false,
        };
        let mut bundle = h3d_core::sample::bundle();
        let library = (crate::library::embedded(), 0);
        let [ground, first] = [0, 1].map(|storey| bundle.project.storeys[storey].elevation);
        let porch = over(
            h3d_core::Id::from_u128(0x11),
            h3d_core::geometry::Polygon::rectangle(
                glam::DVec2::new(3.0, -3.0),
                glam::DVec2::new(4.0, 3.0),
            ),
            Length::metres(2.5) - (ground - Length::ZERO),
            &settings(RoofShape::Shed, 10.0),
        );
        let main = over(
            h3d_core::Id::from_u128(0x12),
            h3d_core::geometry::Polygon::rectangle(glam::DVec2::ZERO, glam::DVec2::new(10.0, 8.0)),
            Length::metres(3.5) - (first - Length::ZERO),
            &settings(RoofShape::Gable, 35.0),
        );
        let (porch_id, main_id) = (porch.id, main.id);
        bundle.project.storeys[0].level.roofs = vec![porch];
        bundle.project.storeys[1].level.roofs = vec![main];
        let reach = |scene: &Scene| {
            scene.solids[1]
                .of(porch_id)
                .filter_map(|part| part.mesh.bounds())
                .map(|(_, high)| high.y)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let scene = Scene::of(&bundle, 1);
        // The join cuts a few micrometres off where the roofs meet (journal/D-008, R-new-roofsmeeting).
        assert!((reach(&scene) - -0.4).abs() < 1e-4, "{}", reach(&scene));
        bundle.project.storeys[1].level.hidden.insert(main_id);
        let hidden = scene.rebuilt(&bundle, library, 2, (&[2], &HashSet::new()), vec![0; 3]);
        assert!((reach(&hidden) - 0.4).abs() < 1e-6, "{}", reach(&hidden));
    }

    #[test]
    fn walls_rising_to_the_roof_above_follow_it_in_the_scene() {
        // Found at 11b's review: a ground-floor wall risen to the first floor's roof (generated, LH3D's faces dropped)
        // is built again when that roof changes, though the edit names the first floor alone.
        let mut bundle = h3d_core::sample::bundle();
        let library = (crate::library::embedded(), 0);
        bundle.project.storeys[1].level.roofs[0]
            .imported_faces
            .clear();
        bundle.project.storeys[1].level.roofs[0].windows.clear();
        let roof = bundle.project.storeys[1].level.roofs[0].id;
        let wall = bundle.project.storeys[0].level.walls[0].id;
        bundle.project.storeys[0].level.walls[0].roof = Some(roof);
        let scene = Scene::of(&bundle, 1);
        let top = |scene: &Scene| {
            scene.solids[1]
                .of(wall)
                .filter_map(|part| part.mesh.bounds())
                .map(|(_, high)| high.z)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let base = bundle.project.storeys[1].level.roofs[0].base;
        bundle.project.storeys[1].level.roofs[0].base = base + h3d_core::Length::metres(1.0);
        let raised = scene.rebuilt(&bundle, library, 2, (&[2], &HashSet::new()), vec![0; 3]);
        let fresh = Scene::of(&bundle, 3);
        assert!(
            (top(&raised) - top(&fresh)).abs() < 1e-9,
            "{} m, {} m",
            top(&raised),
            top(&fresh)
        );
        assert!(
            top(&raised) > top(&scene) + 0.5,
            "{} m, {} m before",
            top(&raised),
            top(&scene)
        );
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
        let mut solids =
            h3d_core::solid::project(&bundle.project, &bundle.files, crate::library::embedded());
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
        let packed = super::LevelMesh::of(
            &solids[0],
            &super::Layers::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert!(
            packed
                .vertices
                .iter()
                .any(|v| v.colour == [0, 255, 231, 255])
        );
    }

    #[test]
    fn see_through_parts_are_drawn_apart() {
        // The sample without our kits, whose windows are glazed: nothing of it is glass.
        let bundle = h3d_core::sample::bundle();
        let mut solids = h3d_core::solid::project(
            &bundle.project,
            &bundle.files,
            &h3d_core::library::Library::default(),
        );
        let opaque = super::LevelMesh::of(
            &solids[1],
            &super::Layers::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert!(
            opaque.see_through.is_empty(),
            "nothing of the sample is glass"
        );
        // A wall's face made glass: its triangles go apart, to the blended pass.
        let part = &mut solids[1].parts[0];
        let triangles = part.mesh.triangles();
        part.colour = Some(Colour::linear([0.5, 0.8, 0.9, 0.3]));
        let packed = super::LevelMesh::of(
            &solids[1],
            &super::Layers::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert_eq!(packed.see_through.len() / 3, triangles);
        assert_eq!(
            packed.indices.len() / 3 + triangles,
            opaque.indices.len() / 3
        );
        assert_eq!(packed.triangles(), opaque.triangles());
        let glass = packed.vertices[packed.see_through[0] as usize];
        assert_eq!(glass.colour[3], 77);
        // With our kits, the sample's windows are glazed: their glass seen through.
        let glazed =
            h3d_core::solid::project(&bundle.project, &bundle.files, crate::library::embedded());
        let packed = super::LevelMesh::of(
            &glazed[1],
            &super::Layers::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert!(!packed.see_through.is_empty(), "the windows' glass");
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
        let selection = scene.selection(&[wall], &[0, 1], None);
        assert_eq!(selection.triangles(), triangles);
        assert!(selection.indices.is_empty(), "drawn over, blended");
        assert!(
            selection
                .vertices
                .iter()
                .all(|v| v.colour == super::SELECTION)
        );
        // An element on a level not shown, or no element: nothing.
        assert_eq!(scene.selection(&[wall], &[0], None).triangles(), 0);
        assert_eq!(
            scene
                .selection(&[h3d_core::Id::from_u128(999_999)], &[0, 1, 2], None)
                .triangles(),
            0
        );
    }

    #[test]
    fn a_roof_s_segment_is_drawn_over_its_selection_alone() {
        // Lot 11g: the roof demo's first floor roof, its first side's first segment drawn again over the roof's tint.
        let bundle = h3d_core::demo::bundle();
        let scene = Scene::of(&bundle, 1);
        let storey = &bundle.project.storeys[1];
        let roof = &storey.level.roofs[0];
        let mesh =
            h3d_core::solid::roof_segment(&bundle.project, 2, roof.id, 0, 0).expect("generated");
        assert!(mesh.triangles() > 0);
        let segment = super::SegmentDrawn {
            key: (scene.generation, roof.id, 0, 0),
            mesh: Arc::new(mesh),
        };
        let alone = scene.selection(&[roof.id], &[2], None);
        let over = scene.selection(&[roof.id], &[2], Some(&segment));
        assert_eq!(
            over.triangles(),
            alone.triangles() + segment.mesh.triangles()
        );
        let tinted = over
            .vertices
            .iter()
            .filter(|vertex| vertex.colour == super::SEGMENT)
            .count();
        assert_eq!(tinted, segment.mesh.positions.len());
        // The roof not selected, or its level not shown: no segment drawn alone.
        let wall = storey.level.walls[0].id;
        let others = scene.selection(&[wall], &[2], Some(&segment));
        assert!(
            others
                .vertices
                .iter()
                .all(|vertex| vertex.colour != super::SEGMENT)
        );
        assert_eq!(
            scene
                .selection(&[roof.id], &[1], Some(&segment))
                .triangles(),
            0
        );
    }

    /// A `.glb` of a unit cube with texture coordinates, its material dressed in `picture`, which it embeds: a
    /// detailed export, as Blender writes one with its baked picture (journal/D-011, R1).
    fn textured_glb(picture: &[u8]) -> Vec<u8> {
        let corners: [[f32; 3]; 8] = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        let indices: [u32; 36] = [
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6,
            5, 0, 4, 7, 0, 7, 3,
        ];
        let mut binary: Vec<u8> = corners
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        binary.extend(
            corners
                .iter()
                .flat_map(|c| [c[0], c[2]])
                .flat_map(f32::to_le_bytes),
        );
        binary.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
        binary.extend(picture);
        while !binary.len().is_multiple_of(4) {
            binary.push(0);
        }
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"TEXCOORD_0":1}},"indices":2,"material":0}}]}}],
            "materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],
            "textures":[{{"source":0}}],"images":[{{"bufferView":3,"mimeType":"image/png"}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}},
            {{"bufferView":1,"componentType":5126,"count":8,"type":"VEC2"}},
            {{"bufferView":2,"componentType":5125,"count":36,"type":"SCALAR"}}],
            "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":96}},{{"buffer":0,"byteOffset":96,"byteLength":64}},
            {{"buffer":0,"byteOffset":160,"byteLength":144}},{{"buffer":0,"byteOffset":304,"byteLength":{}}}],
            "buffers":[{{"byteLength":{}}}]}}"#,
            picture.len(),
            binary.len()
        )
        .into_bytes();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let length = |n: usize| u32::try_from(n).unwrap().to_le_bytes();
        let mut glb = b"glTF".to_vec();
        glb.extend(2_u32.to_le_bytes());
        glb.extend(length(12 + 8 + json.len() + 8 + binary.len()));
        glb.extend(length(json.len()));
        glb.extend(b"JSON");
        glb.extend(&json);
        glb.extend(length(binary.len()));
        glb.extend(b"BIN\0");
        glb.extend(&binary);
        glb
    }

    /// A picture of four pixels, as PNG.
    fn four_pixels(colour: [u8; 4]) -> Vec<u8> {
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(2, 2, image::Rgba(colour)))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        png
    }

    #[test]
    fn the_texture_array_holds_a_detailed_asset_s_picture() {
        // A detailed export's baked picture (lot 5n) is a layer of the texture array, which the object's vertices
        // sample with the mesh's own coordinates.
        let mut bundle = h3d_core::sample::bundle();
        let library = |colour: [u8; 4]| {
            let mut library = h3d_core::library::Library::default();
            library.set_detailed(
                h3d_core::library::Library::read([(
                    "shapes/cube.glb".to_owned(),
                    textured_glb(&four_pixels(colour)),
                )])
                .0,
            );
            library
        };
        bundle.project.site.objects[0].asset =
            Some(h3d_core::model::AssetRef::Library("cube".to_owned()));
        let red = library([255, 0, 0, 255]);
        let scene = Scene::with(&bundle, (&red, 1), 1, None, 1, &HashSet::new());
        let layers = scene.textures.pictures.len();
        assert_eq!(layers, 1, "the sample has no textured material");
        assert_eq!(
            scene.textures.pictures[0][0].get_pixel(0, 0).0,
            [255, 0, 0, 255]
        );
        assert!(scene.levels[0].vertices.iter().any(|v| v.layer == 0));
        // Built again after an edit, the picture is kept; another library's export is read again.
        let again = scene.rebuilt(&bundle, (&red, 1), 2, (&[0], &HashSet::new()), vec![0; 4]);
        assert!(Arc::ptr_eq(&again.textures, &scene.textures));
        let blue = library([0, 0, 255, 255]);
        let other = Scene::with(
            &bundle,
            (&blue, 2),
            3,
            Some(Arc::clone(&scene.textures)),
            1,
            &HashSet::new(),
        );
        assert_eq!(other.textures.pictures.len(), 1);
        assert_eq!(
            other.textures.pictures[0][0].get_pixel(0, 0).0,
            [0, 0, 255, 255]
        );
        assert_ne!(
            other.textures.id, scene.textures.id,
            "the renderer uploads it again"
        );
        // A picture that does not decode gets no layer: the object takes the palette's colour, not its baked
        // material's white.
        let broken = {
            let mut library = h3d_core::library::Library::default();
            library.set_detailed(
                h3d_core::library::Library::read([(
                    "shapes/cube.glb".to_owned(),
                    textured_glb(b"no picture"),
                )])
                .0,
            );
            library
        };
        let plain = Scene::with(&bundle, (&broken, 3), 4, None, 4, &HashSet::new());
        assert_eq!(plain.textures.pictures.len(), 0);
        let mesh = super::colour(h3d_core::solid::Surface::Mesh);
        assert!(plain.levels[0].vertices.iter().any(|v| v.colour == mesh));
        assert!(
            !plain.levels[0]
                .vertices
                .iter()
                .any(|v| v.colour == [255; 4])
        );
    }

    #[test]
    fn a_textured_material_added_builds_the_textures_again() {
        // The sample's car dressed in a library picture, layer 0 while no material is textured.
        let mut bundle = h3d_core::sample::bundle();
        let mut library = h3d_core::library::Library::default();
        library.set_detailed(
            h3d_core::library::Library::read([(
                "shapes/cube.glb".to_owned(),
                textured_glb(&four_pixels([255, 0, 0, 255])),
            )])
            .0,
        );
        bundle.project.site.objects[0].asset =
            Some(h3d_core::model::AssetRef::Library("cube".to_owned()));
        let scene = Scene::with(&bundle, (&library, 1), 1, None, 1, &HashSet::new());
        assert!(scene.levels[0].vertices.iter().any(|v| v.layer == 0));
        // A picture imported as a material (lot 9k), set on a ground floor's wall: that level alone changed.
        bundle.files.insert(
            "textures/blue.png".to_owned(),
            four_pixels([0, 0, 255, 255]),
        );
        let id = bundle.project.fresh_id();
        bundle.project.materials.push(h3d_core::model::Material {
            id,
            name: "Blue".to_owned(),
            colour: Colour::linear([0.0, 0.0, 1.0, 1.0]),
            texture: Some(h3d_core::model::MaterialTexture {
                image: "textures/blue.png".to_owned(),
                tint: Colour::linear([1.0; 4]),
                size: glam::DVec2::ONE,
                transform: h3d_core::model::MaterialTexture::IDENTITY,
                cut_out: false,
            }),
        });
        let ground = h3d_core::edit::LevelRef::Storey(bundle.project.storeys[0].id);
        let wall = bundle.project.storeys[0].level.walls[0].id;
        h3d_core::edit::apply(
            &mut bundle.project,
            &h3d_core::edit::Edit::SetMaterial {
                level: ground,
                slot: h3d_core::model::MaterialSlot::WallFace {
                    wall,
                    face: h3d_core::model::WallFace::Left,
                },
                material: Some(id),
            },
        )
        .unwrap();
        let again = scene.rebuilt(
            &bundle,
            (&library, 1),
            2,
            (&[1], &HashSet::new()),
            vec![0; 4],
        );
        assert!(
            !Arc::ptr_eq(&again.textures, &scene.textures),
            "built again"
        );
        assert_ne!(again.textures.id, scene.textures.id, "uploaded again");
        assert_eq!(again.textures.pictures.len(), 2);
        // The material's layer first: the wall's face samples it.
        assert_eq!(
            again.textures.pictures[0][0].get_pixel(0, 0).0,
            [0, 0, 255, 255]
        );
        assert!(again.levels[1].vertices.iter().any(|v| v.layer == 0));
        // The site, unchanged, packed again: its car samples the library picture's new layer.
        assert!(again.levels[0].vertices.iter().any(|v| v.layer == 1));
        assert!(!again.levels[0].vertices.iter().any(|v| v.layer == 0));
    }

    /// The sample, its render (the walls' outside) textured with a picture of four pixels tiling 0.5 by 0.25 m.
    fn textured_sample() -> (h3d_core::Bundle, h3d_core::Id) {
        let mut bundle = h3d_core::sample::bundle();
        let picture = image::RgbaImage::from_fn(2, 2, |x, y| {
            image::Rgba([
                if x == 0 { 0 } else { 255 },
                if y == 0 { 0 } else { 255 },
                0,
                255,
            ])
        });
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(picture)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        bundle.files.insert("textures/render.png".to_owned(), png);
        let render = &mut bundle.project.materials[0];
        render.texture = Some(h3d_core::model::MaterialTexture {
            image: "textures/render.png".to_owned(),
            tint: Colour::linear([0.5, 0.5, 0.5, 1.0]),
            size: glam::DVec2::new(0.5, 0.25),
            transform: h3d_core::model::MaterialTexture::IDENTITY,
            cut_out: false,
        });
        let id = render.id;
        (bundle, id)
    }

    #[test]
    fn a_textured_material_s_parts_sample_its_layer() {
        let (bundle, render) = textured_sample();
        let scene = Scene::of(&bundle, 1);
        // One layer, its whole chain, each level square.
        assert_eq!(scene.textures.pictures.len(), 1);
        let sizes: Vec<u32> = scene.textures.pictures[0]
            .iter()
            .map(image::RgbaImage::width)
            .collect();
        assert_eq!(sizes, [256, 128, 64, 32, 16, 8, 4, 2, 1]);
        // A wall's outside in that material: its layer, its tint, its coordinates in tiles; the rest untextured.
        let solids =
            h3d_core::solid::project(&bundle.project, &bundle.files, crate::library::embedded());
        let level = &scene.levels[1];
        let mut first = 0;
        let mut checked = 0;
        for part in &solids[1].parts {
            let vertices = &level.vertices[first..first + part.mesh.positions.len()];
            first += part.mesh.positions.len();
            if part.material == Some(render) {
                for (vertex, uv) in vertices.iter().zip(&part.mesh.uvs) {
                    assert_eq!(vertex.layer, 0);
                    assert_eq!(
                        vertex.colour,
                        super::srgb(Colour::linear([0.5, 0.5, 0.5, 1.0]))
                    );
                    let expected = [uv.x / 0.5, uv.y / 0.25];
                    let got = vertex.uv.map(f64::from);
                    assert!(
                        (got[0] - expected[0]).abs() < 1e-4 && (got[1] - expected[1]).abs() < 1e-4
                    );
                }
                checked += 1;
            } else {
                assert!(vertices.iter().all(|v| v.layer == super::NO_TEXTURE));
            }
        }
        assert!(checked > 0, "the sample's walls are rendered");
        // Without its picture, the material draws in its colour.
        let mut bare = bundle.clone();
        bare.files.remove("textures/render.png");
        assert_eq!(Scene::of(&bare, 2).textures.pictures.len(), 0);
    }

    #[test]
    fn a_texture_s_transform_and_cut_out_reach_the_vertices() {
        let (mut bundle, render) = textured_sample();
        let texture = bundle.project.materials[0].texture.as_mut().unwrap();
        texture.transform = [[5.0, 0.0, -2.0], [0.0, 5.0, -2.0]];
        texture.cut_out = true;
        let scene = Scene::of(&bundle, 1);
        let solids =
            h3d_core::solid::project(&bundle.project, &bundle.files, crate::library::embedded());
        let mut first = 0;
        for part in &solids[1].parts {
            let vertices = &scene.levels[1].vertices[first..first + part.mesh.positions.len()];
            first += part.mesh.positions.len();
            if part.material != Some(render) {
                continue;
            }
            for (vertex, uv) in vertices.iter().zip(&part.mesh.uvs) {
                assert_eq!(vertex.layer, super::CUT_OUT);
                let expected = [5.0 * uv.x / 0.5 - 2.0, 5.0 * uv.y / 0.25 - 2.0];
                let got = vertex.uv.map(f64::from);
                assert!((got[0] - expected[0]).abs() < 1e-3 && (got[1] - expected[1]).abs() < 1e-3);
            }
        }
        // A mesh's own coordinates are the picture's, not divided by the tile; a mesh without any draws in its
        // colour.
        let mut solids = solids;
        let layers: super::Layers = [(
            render,
            (
                0,
                glam::DVec2::new(0.5, 0.25),
                super::Transform::IDENTITY,
                false,
            ),
        )]
        .into();
        let tints: BTreeMap<_, _> = [(render, Colour::linear([1.0; 4]))].into();
        let part = &mut solids[0].parts[0];
        part.surface = h3d_core::solid::Surface::Mesh;
        part.material = Some(render);
        part.mesh.uvs = vec![glam::DVec2::new(0.25, 0.75); part.mesh.positions.len()];
        let packed = super::LevelMesh::of(&solids[0], &layers, &tints, &BTreeMap::new());
        assert_eq!(packed.vertices[0].uv, [0.25, 0.75]);
        assert_eq!(packed.vertices[0].layer, 0);
        solids[0].parts[0].mesh.uvs.clear();
        let packed = super::LevelMesh::of(&solids[0], &layers, &tints, &BTreeMap::new());
        assert_eq!(packed.vertices[0].layer, super::NO_TEXTURE);
    }

    #[test]
    fn a_project_of_too_many_pictures_draws_the_rest_untextured() {
        let (mut bundle, _) = textured_sample();
        let picture = bundle.files["textures/render.png"].clone();
        for n in 0..super::MAX_PICTURES + 3 {
            let image = format!("textures/{n}.png");
            bundle.files.insert(image.clone(), picture.clone());
            let mut material = bundle.project.materials[0].clone();
            material.id = h3d_core::Id::from_u128(0x7000 + n as u128);
            material.texture.as_mut().unwrap().image = image;
            bundle.project.materials.push(material);
        }
        let (layers, map) = super::textures(&bundle);
        assert_eq!(layers.len(), super::MAX_PICTURES);
        assert_eq!(map.len(), super::MAX_PICTURES);
    }

    #[test]
    fn the_report_counts_what_the_gpu_and_the_cpu_hold() {
        let (bundle, _) = textured_sample();
        let scene = Scene::of(&bundle, 1);
        let report = scene.report;
        // One picture, its chain of 256 px down to 1: the GPU holds it padded to two layers (`render::array_layers`),
        // the CPU the picture's alone.
        let chain: usize = scene.textures.pictures[0]
            .iter()
            .map(|level| level.as_raw().len())
            .sum();
        assert_eq!(report.texture_bytes, chain);
        assert_eq!(report.gpu_texture_bytes, 2 * chain);
        let buffers: usize = scene
            .levels
            .iter()
            .map(|level| {
                level.vertices.len() * 40 + (level.indices.len() + level.see_through.len()) * 4
            })
            .sum();
        assert_eq!(report.buffer_bytes, buffers);
        assert_eq!(report.gpu_bytes(), buffers + 2 * chain);
        assert_eq!(report.cpu_bytes(), report.solids_bytes + buffers + chain);
    }

    #[test]
    fn every_triangle_of_the_core_is_packed() {
        let bundle = h3d_core::sample::bundle();
        let scene = Scene::of(&bundle, 1);
        let solids =
            h3d_core::solid::project(&bundle.project, &bundle.files, crate::library::embedded());
        assert_eq!(scene.levels.len(), solids.len());
        for (packed, level) in scene.levels.iter().zip(&solids) {
            assert_eq!(packed.triangles(), level.triangles());
            let vertices: usize = level.parts.iter().map(|p| p.mesh.positions.len()).sum();
            assert_eq!(packed.vertices.len(), vertices);
            assert!(packed.indices.iter().all(|&i| (i as usize) < vertices));
        }
    }
}
