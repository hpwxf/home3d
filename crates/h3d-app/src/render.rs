//! The 3D view, drawn by our own `wgpu` pipeline through an egui paint callback (journal/D-002, D-008).
//!
//! The scene is drawn in the callback's `prepare` into targets of our own, multisampled four times where the GPU
//! allows it (eframe's web painter draws with one sample), resolved, and composited into egui's pass in `paint` as
//! one triangle covering the view. It keeps to what WebGL2 allows: no compute, no storage buffers.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu};
use glam::Mat4;

use h3d_core::Id;

use crate::scene::{LAYER_SIDE, LevelMesh, Scene, Vertex};

/// Half the grid's side, metres.
const GRID_HALF: i16 = 15;

/// The grid's height, metres: a centimetre under the ground, so that a floor at zero hides it rather than flickers
/// with it.
const GRID_Z: f32 = -0.01;

/// The samples per pixel asked of the GPU; one where it cannot.
const SAMPLES: u32 = 4;

/// The format of our own colour targets: sRGB-encoded values in a plain format, as egui's target holds them.
const COLOUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

/// The view's background, sRGB.
pub(crate) const BACKGROUND: [u8; 3] = [232, 236, 240];

/// One vertex of the grid as its shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LineVertex {
    position: [f32; 3],
    colour: [f32; 3],
}

/// The ground grid, a line every metre with a stronger one every five, and the three axes (x red, y green, z
/// blue), as a line list.
fn grid_lines() -> Vec<LineVertex> {
    let mut vertices = Vec::new();
    let mut line = |from: [f32; 3], to: [f32; 3], colour: [f32; 3]| {
        vertices.push(LineVertex {
            position: from,
            colour,
        });
        vertices.push(LineVertex {
            position: to,
            colour,
        });
    };
    let half = f32::from(GRID_HALF);
    for step in -GRID_HALF..=GRID_HALF {
        if step == 0 {
            continue;
        }
        let at = f32::from(step);
        let colour = if step % 5 == 0 { [0.62; 3] } else { [0.8; 3] };
        line([at, -half, 0.0], [at, half, 0.0], colour);
        line([-half, at, 0.0], [half, at, 0.0], colour);
    }
    line([-half, 0.0, 0.0], [half, 0.0, 0.0], [0.85, 0.25, 0.2]);
    line([0.0, -half, 0.0], [0.0, half, 0.0], [0.25, 0.65, 0.25]);
    line([0.0, 0.0, 0.0], [0.0, 0.0, 3.0], [0.25, 0.4, 0.9]);
    for vertex in &mut vertices {
        vertex.position[2] += GRID_Z;
    }
    vertices
}

/// The grid and the scene. Colours arrive and leave sRGB-encoded; light is computed in linear values.
const SHADER: &str = r"
struct Uniforms {
    view_projection: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var textures: texture_2d_array<f32>;
@group(0) @binding(2) var texture_sampler: sampler;

struct LineOut {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec3<f32>,
};

@vertex
fn line_vs(@location(0) position: vec3<f32>, @location(1) colour: vec3<f32>) -> LineOut {
    var out: LineOut;
    out.position = uniforms.view_projection * vec4<f32>(position, 1.0);
    out.colour = colour;
    return out;
}

@fragment
fn line_fs(in: LineOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.colour, 1.0);
}

struct SceneOut {
    // The same depth in every pipeline drawing a triangle: the selection lies on its own (`LessEqual`).
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) layer: u32,
};

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

@vertex
fn scene_vs(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) layer: u32,
) -> SceneOut {
    var out: SceneOut;
    out.position = uniforms.view_projection * vec4<f32>(position, 1.0);
    out.normal = normal;
    out.colour = vec4<f32>(to_linear(colour.rgb), colour.a);
    out.uv = uv;
    out.layer = layer;
    return out;
}

@fragment
fn scene_fs(in: SceneOut) -> @location(0) vec4<f32> {
    // Sampled everywhere, as a sampler's derivatives need, and kept where the vertex has a texture: the array's
    // values are linear (an sRGB format), as the tint is.
    // The layer's top bit cuts the picture's clear pixels out (`scene::CUT_OUT`).
    let textured = in.layer != 0xffffffffu;
    let last = textureNumLayers(textures) - 1u;
    let texel = textureSample(textures, texture_sampler, in.uv, min(in.layer & 0x7fffffffu, last));
    if textured && (in.layer & 0x80000000u) != 0u && texel.a < 0.5 {
        discard;
    }
    let colour = in.colour * select(vec4<f32>(1.0), texel, textured);
    let n = normalize(in.normal);
    // A sun high in the south-west of the plan's axes, a sky above and a ground below.
    let sun = normalize(vec3<f32>(-0.45, -0.6, 0.75));
    let diffuse = max(dot(n, sun), 0.0);
    let ambient = mix(vec3<f32>(0.30, 0.28, 0.26), vec3<f32>(0.55, 0.58, 0.62), n.z * 0.5 + 0.5);
    let light = ambient + vec3<f32>(0.62, 0.60, 0.56) * diffuse;
    return vec4<f32>(to_srgb(clamp(colour.rgb * light, vec3<f32>(0.0), vec3<f32>(1.0))), colour.a);
}
";

/// The composite: the resolved scene copied into egui's target, as one triangle covering the viewport egui sets to
/// the view's rectangle.
const COMPOSITE: &str = r"
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) index: u32) -> Out {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: Out;
    out.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

// egui's target holds sRGB-encoded values in a plain format, as ours: a copy.
@fragment
fn fs_gamma(in: Out) -> @location(0) vec4<f32> {
    return textureSample(scene, scene_sampler, in.uv);
}

// An sRGB target encodes what it is given: decode first.
@fragment
fn fs_linear(in: Out) -> @location(0) vec4<f32> {
    let c = textureSample(scene, scene_sampler, in.uv);
    return vec4<f32>(select(pow((c.rgb + 0.055) / 1.055, vec3<f32>(2.4)), c.rgb / 12.92, c.rgb <= vec3<f32>(0.04045)), c.a);
}
";

/// The targets the scene is drawn into, for one size of the view.
struct Targets {
    size: [u32; 2],
    /// Multisampled; `None` with one sample, the scene then drawn straight into `resolved`.
    colour: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    resolved: wgpu::TextureView,
    composite: wgpu::BindGroup,
}

/// A level's buffers on the GPU.
struct LevelBuffers {
    vertices: wgpu::Buffer,
    /// The opaque triangles, and how many indices.
    indices: Option<(wgpu::Buffer, u32)>,
    /// The see-through ones, and how many indices.
    see_through: Option<(wgpu::Buffer, u32)>,
}

/// The GPU side, kept in egui's callback resources between frames.
struct Gpu {
    samples: u32,
    line_pipeline: wgpu::RenderPipeline,
    scene_pipeline: wgpu::RenderPipeline,
    /// The see-through parts', drawn after every opaque one.
    glass_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    composite_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    /// The uniforms, the scene's texture array and its sampler; made again with each scene's textures.
    bind_group: wgpu::BindGroup,
    scene_layout: wgpu::BindGroupLayout,
    texture_sampler: wgpu::Sampler,
    grid: wgpu::Buffer,
    grid_vertices: u32,
    targets: Option<Targets>,
    levels: Vec<Option<LevelBuffers>>,
    /// The scene's generation uploaded, if any.
    uploaded: Option<u64>,
    /// The textures uploaded ([`crate::scene::SceneTextures::id`]), if any: an edit keeps them (journal/D-009).
    uploaded_textures: Option<u64>,
    /// The selection's tinted parts, and the scene's generation, the element and the levels they were made for.
    selection: Option<(SelectionKey, Option<LevelBuffers>)>,
}

/// What the selection's buffers were made for: the scene's generation, the elements, the levels shown, a roof's
/// segment shown (lot 11g).
type SelectionKey = (u64, Vec<Id>, Vec<usize>, Option<crate::scene::SegmentKey>);

/// A level's buffers, or `None` for a level with nothing to draw.
fn level_buffers(device: &wgpu::Device, level: &LevelMesh) -> Option<LevelBuffers> {
    use wgpu::util::DeviceExt as _;

    let indices = |indices: &[u32], label| {
        let count = u32::try_from(indices.len())
            .ok()
            .filter(|&count| count > 0)?;
        Some((
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count,
        ))
    };
    (!level.vertices.is_empty()).then(|| LevelBuffers {
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("level vertices"),
            contents: bytemuck::cast_slice(&level.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        indices: indices(&level.indices, "level indices"),
        see_through: indices(&level.see_through, "level see-through indices"),
    })
}

/// Four samples where the GPU takes them for both targets, otherwise one.
fn samples(render_state: &egui_wgpu::RenderState) -> u32 {
    let takes = |format: wgpu::TextureFormat| {
        render_state
            .adapter
            .get_texture_format_features(format)
            .flags
            .sample_count_supported(SAMPLES)
    };
    if takes(COLOUR_FORMAT) && takes(DEPTH_FORMAT) {
        SAMPLES
    } else {
        1
    }
}

/// What tells the grid's pipeline and the scene's apart.
struct Drawing<'a> {
    shader: &'a wgpu::ShaderModule,
    /// The shader's entry points are `<entry>_vs` and `<entry>_fs`.
    entry: &'static str,
    stride: usize,
    attributes: &'a [wgpu::VertexAttribute],
    topology: wgpu::PrimitiveTopology,
    samples: u32,
    /// See-through: blended over what is drawn, both sides shown, the depth tested but not written, so that glass
    /// hides nothing behind it.
    see_through: bool,
}

/// A pipeline drawing into our own targets, with depth.
fn drawing_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    drawing: &Drawing<'_>,
) -> wgpu::RenderPipeline {
    let vertex_entry = format!("{}_vs", drawing.entry);
    let fragment_entry = format!("{}_fs", drawing.entry);
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(drawing.entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: drawing.shader,
            entry_point: Some(&vertex_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: drawing.stride as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: drawing.attributes,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: drawing.topology,
            front_face: wgpu::FrontFace::Ccw,
            // Solids are closed and face out (journal/D-008): their insides are never seen. Lines have no face.
            cull_mode: if drawing.see_through {
                None
            } else {
                Some(wgpu::Face::Back)
            },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!drawing.see_through),
            // Equal passes for what is blended: the selection drawn again over its own triangles.
            depth_compare: Some(if drawing.see_through {
                wgpu::CompareFunction::LessEqual
            } else {
                wgpu::CompareFunction::Less
            }),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: drawing.samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: drawing.shader,
            entry_point: Some(&fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOUR_FORMAT,
                blend: Some(if drawing.see_through {
                    wgpu::BlendState::ALPHA_BLENDING
                } else {
                    wgpu::BlendState::REPLACE
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The scene's pipelines (grid and solids), their uniforms and their bind group, for targets of `samples` samples.
struct ScenePipelines {
    line: wgpu::RenderPipeline,
    scene: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

fn scene_pipelines(device: &wgpu::Device, queue: &wgpu::Queue, samples: u32) -> ScenePipelines {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scene"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("scene"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scene uniforms"),
        size: std::mem::size_of::<[[f32; 4]; 4]>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let texture_sampler = repeating_sampler(device);
    let bind_group = scene_bind_group(
        device,
        &layout,
        &uniforms,
        &texture_array(device, queue, &[]),
        &texture_sampler,
    );
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("scene"),
        bind_group_layouts: &[Some(&layout)],
        ..Default::default()
    });
    let line_pipeline = drawing_pipeline(
        device,
        &pipeline_layout,
        &Drawing {
            shader: &shader,
            entry: "line",
            stride: std::mem::size_of::<LineVertex>(),
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
            topology: wgpu::PrimitiveTopology::LineList,
            samples,
            see_through: false,
        },
    );
    let scene = |see_through| {
        drawing_pipeline(
            device,
            &pipeline_layout,
            &Drawing {
                shader: &shader,
                entry: "scene",
                stride: std::mem::size_of::<Vertex>(),
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32x2, 4 => Uint32
                ],
                topology: wgpu::PrimitiveTopology::TriangleList,
                samples,
                see_through,
            },
        )
    };
    ScenePipelines {
        line: line_pipeline,
        scene: scene(false),
        glass: scene(true),
        uniforms,
        bind_group,
        layout,
        sampler: texture_sampler,
    }
}

/// The textures' sampler: repeated, as tiles cover a surface, linear between pixels and between mip levels.
fn repeating_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("scene textures"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

/// The scene's bind group: its uniforms, its texture array, its sampler.
fn scene_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms: &wgpu::Buffer,
    textures: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(textures),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// How many layers the texture array holds for `pictures`: as many, and more when that would be one or a multiple of
/// six. wgpu's GL backend (WebGL2) chooses a texture's kind by its shape: a square one of a single layer becomes a
/// plain 2D texture, and one of 6n layers a cube map array, neither of which samples as an array (everything
/// textured then black). The layers past the pictures are white.
pub(crate) fn array_layers(pictures: usize) -> usize {
    let layers = pictures.max(2);
    if layers.is_multiple_of(6) {
        layers + 1
    } else {
        layers
    }
}

/// The scene's texture array (journal/D-008, R9): its `layers`, each a picture and its mipmaps, all
/// [`LAYER_SIDE`] square, white ones after them (see [`array_layers`]), so that the shader always has one to sample.
fn texture_array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layers: &[Vec<image::RgbaImage>],
) -> wgpu::TextureView {
    let side = if layers.is_empty() { 1 } else { LAYER_SIDE };
    let white = crate::mipmaps::chain_linear(image::RgbaImage::from_pixel(
        side,
        side,
        image::Rgba([255; 4]),
    ));
    let count = array_layers(layers.len());
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene textures"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: u32::try_from(count).expect("a few hundred layers at most"),
        },
        mip_level_count: u32::try_from(white.len()).expect("a dozen levels at most"),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let written = layers
        .iter()
        .map(Vec::as_slice)
        .chain(std::iter::repeat(white.as_slice()))
        .take(count);
    for (z, chain) in (0..).zip(written) {
        for (mip_level, level) in (0..).zip(chain) {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level,
                    origin: wgpu::Origin3d { x: 0, y: 0, z },
                    aspect: wgpu::TextureAspect::All,
                },
                level.as_raw(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * level.width()),
                    rows_per_image: Some(level.height()),
                },
                wgpu::Extent3d {
                    width: level.width(),
                    height: level.height(),
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// The pipeline copying the resolved scene into egui's target of `format`, its layout and its sampler.
struct Composite {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

fn composite(device: &wgpu::Device, format: wgpu::TextureFormat) -> Composite {
    let composite = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("composite"),
        source: wgpu::ShaderSource::Wgsl(COMPOSITE.into()),
    });
    let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("composite"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let composite_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite"),
            bind_group_layouts: &[Some(&composite_layout)],
            ..Default::default()
        });
    let composite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("composite"),
        layout: Some(&composite_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &composite,
            entry_point: Some("vs"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        // eframe asks for no depth buffer: egui's pass has none.
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &composite,
            entry_point: Some(if format.is_srgb() {
                "fs_linear"
            } else {
                "fs_gamma"
            }),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("composite"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    Composite {
        pipeline: composite_pipeline,
        layout: composite_layout,
        sampler,
    }
}

/// Creates the pipelines and the grid once, and hands them to egui's renderer.
pub(crate) fn install(render_state: &egui_wgpu::RenderState) {
    use wgpu::util::DeviceExt as _;

    let device = &render_state.device;
    let samples = samples(render_state);
    let pipelines = scene_pipelines(device, &render_state.queue, samples);
    let composite = composite(device, render_state.target_format);
    let vertices = grid_lines();
    let grid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("grid"),
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let grid_vertices = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(Gpu {
            samples,
            line_pipeline: pipelines.line,
            scene_pipeline: pipelines.scene,
            glass_pipeline: pipelines.glass,
            composite_pipeline: composite.pipeline,
            composite_layout: composite.layout,
            sampler: composite.sampler,
            uniforms: pipelines.uniforms,
            bind_group: pipelines.bind_group,
            scene_layout: pipelines.layout,
            texture_sampler: pipelines.sampler,
            grid,
            grid_vertices,
            targets: None,
            levels: Vec::new(),
            uploaded: None,
            uploaded_textures: None,
            selection: None,
        });
}

impl Gpu {
    /// Makes the targets for a view of `size` pixels when the size changed.
    fn fit_targets(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = |label, format, samples, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let resolved = texture(
            "scene resolved",
            COLOUR_FORMAT,
            1,
            attachment | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let composite = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("composite"),
            layout: &self.composite_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&resolved),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.targets = Some(Targets {
            size,
            colour: (self.samples > 1)
                .then(|| texture("scene colour", COLOUR_FORMAT, self.samples, attachment)),
            depth: texture("scene depth", DEPTH_FORMAT, self.samples, attachment),
            resolved,
            composite,
        });
    }

    /// Uploads the scene's levels when its generation is not the one on the GPU, and its textures when they were
    /// built for another project opened.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) {
        if self.uploaded == Some(scene.generation) {
            return;
        }
        if self.uploaded_textures != Some(scene.textures.id) {
            self.bind_group = scene_bind_group(
                device,
                &self.scene_layout,
                &self.uniforms,
                &texture_array(device, queue, &scene.textures.pictures),
                &self.texture_sampler,
            );
            self.uploaded_textures = Some(scene.textures.id);
        }
        self.levels = scene
            .levels
            .iter()
            .map(|level| level_buffers(device, level))
            .collect();
        self.uploaded = Some(scene.generation);
    }

    /// Uploads the selection's tinted parts when the selection, the levels shown or the scene changed.
    fn upload_selection(
        &mut self,
        device: &wgpu::Device,
        scene: &Scene,
        selected: &[Id],
        shown: &[usize],
        segment: Option<&crate::scene::SegmentDrawn>,
    ) {
        if selected.is_empty() {
            self.selection = None;
            return;
        }
        let key = (
            scene.generation,
            selected.to_vec(),
            shown.to_vec(),
            segment.map(|segment| segment.key),
        );
        if self
            .selection
            .as_ref()
            .is_some_and(|(made, _)| *made == key)
        {
            return;
        }
        let mesh = scene.selection(selected, shown, segment);
        let buffers = level_buffers(device, &mesh);
        self.selection = Some((key, buffers));
    }

    /// Draws the grid and the levels `shown` into the targets.
    fn draw(&self, encoder: &mut wgpu::CommandEncoder, shown: &[usize]) {
        let Some(targets) = &self.targets else {
            return;
        };
        let [r, g, b] = BACKGROUND.map(|c| f64::from(c) / 255.0);
        let (view, resolve_target) = match &targets.colour {
            Some(colour) => (colour, Some(&targets.resolved)),
            None => (&targets.resolved, None),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                    // Only the resolve is read: a tiled GPU (the iPad's) need not write the samples back.
                    store: if resolve_target.is_some() {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_pipeline(&self.line_pipeline);
        pass.set_vertex_buffer(0, self.grid.slice(..));
        pass.draw(0..self.grid_vertices, 0..1);
        let levels = || {
            shown
                .iter()
                .filter_map(|&index| self.levels.get(index).and_then(Option::as_ref))
        };
        let selection = self
            .selection
            .as_ref()
            .and_then(|(_, buffers)| buffers.as_ref());
        // Every opaque triangle first, then the glass over them, which writes no depth, then the selection.
        for (pipeline, see_through) in [(&self.scene_pipeline, false), (&self.glass_pipeline, true)]
        {
            pass.set_pipeline(pipeline);
            for level in levels().chain(selection.filter(|_| see_through)) {
                let indices = if see_through {
                    &level.see_through
                } else {
                    &level.indices
                };
                if let Some((buffer, count)) = indices {
                    pass.set_vertex_buffer(0, level.vertices.slice(..));
                    pass.set_index_buffer(buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..*count, 0, 0..1);
                }
            }
        }
    }
}

/// One frame of the 3D view.
#[derive(Debug)]
pub(crate) struct SceneCallback {
    pub(crate) view_projection: Mat4,
    /// The view, points: its size in pixels is computed as egui computes the viewport it paints into.
    pub(crate) rect: eframe::egui::Rect,
    /// The project's scene, if one is open.
    pub(crate) scene: Option<Arc<Scene>>,
    /// The levels drawn, as indices into the scene's.
    pub(crate) shown: Vec<usize>,
    /// The elements selected, drawn again tinted.
    pub(crate) selected: Vec<Id>,
    /// The segment of the roof selected that the side panel shows, drawn again over it (lot 11g).
    pub(crate) segment: Option<crate::scene::SegmentDrawn>,
}

impl egui_wgpu::CallbackTrait for SceneCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = resources.get_mut::<Gpu>() else {
            return Vec::new();
        };
        let viewport = eframe::egui::PaintCallbackInfo {
            viewport: self.rect,
            clip_rect: self.rect,
            pixels_per_point: screen_descriptor.pixels_per_point,
            screen_size_px: screen_descriptor.size_in_pixels,
        }
        .viewport_in_pixels();
        let (Ok(width), Ok(height)) = (
            u32::try_from(viewport.width_px),
            u32::try_from(viewport.height_px),
        ) else {
            return Vec::new();
        };
        if width == 0 || height == 0 {
            return Vec::new();
        }
        if let Some(scene) = &self.scene {
            gpu.upload(device, queue, scene);
            gpu.upload_selection(
                device,
                scene,
                &self.selected,
                &self.shown,
                self.segment.as_ref(),
            );
        }
        queue.write_buffer(
            &gpu.uniforms,
            0,
            bytemuck::bytes_of(&self.view_projection.to_cols_array_2d()),
        );
        gpu.fit_targets(device, [width, height]);
        gpu.draw(encoder, &self.shown);
        Vec::new()
    }

    fn paint(
        &self,
        _info: eframe::egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(gpu) = resources.get::<Gpu>() else {
            return;
        };
        let Some(targets) = &gpu.targets else {
            return;
        };
        pass.set_pipeline(&gpu.composite_pipeline);
        pass.set_bind_group(0, &targets.composite, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::grid_lines;

    #[test]
    fn the_texture_array_is_never_taken_for_a_cube_or_a_plain_texture() {
        use super::array_layers;
        // wgpu's GL backend (WebGL2) makes a square texture of 6n layers a cube map array, and one of a single
        // layer a plain 2D texture; neither samples as an array.
        for pictures in 0..100 {
            let layers = array_layers(pictures);
            assert!(
                layers >= pictures.max(2) && !layers.is_multiple_of(6),
                "{pictures} pictures, {layers} layers"
            );
        }
        assert_eq!(array_layers(23), 23);
        assert_eq!(array_layers(24), 25);
    }

    #[test]
    fn the_grid_is_whole_lines() {
        let lines = grid_lines();
        assert_eq!(lines.len() % 2, 0);
        // 30 lines per direction (the zero line is an axis), plus three axes.
        assert_eq!(lines.len() / 2, 2 * 30 + 3);
    }
}
