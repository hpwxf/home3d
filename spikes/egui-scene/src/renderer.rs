//! The 3D view drawn by our own `wgpu` pipeline inside egui's render pass, through a paint callback.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu};
use glam::Mat4;
use spike_scene::{MeshData, Wall};

/// One vertex as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    colour: [f32; 3],
}

/// The whole scene as one mesh, rebuilt when a wall or the selection changes.
#[derive(Debug, Default)]
pub struct SceneMesh {
    pub revision: u64,
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

const FLOOR: [f32; 3] = [0.55, 0.57, 0.52];
const WALL: [f32; 3] = [0.92, 0.9, 0.86];
const SELECTED: [f32; 3] = [0.95, 0.55, 0.2];

impl SceneMesh {
    /// The floor and every wall, the selected one highlighted.
    #[must_use]
    pub fn build(walls: &[Wall], selected: Option<usize>, revision: u64) -> Self {
        let mut mesh = Self {
            revision,
            ..Self::default()
        };
        mesh.push(&spike_scene::floor_mesh(walls), FLOOR);
        for (index, wall) in walls.iter().enumerate() {
            let colour = if selected == Some(index) {
                SELECTED
            } else {
                WALL
            };
            mesh.push(&wall.mesh(), colour);
        }
        mesh
    }

    fn push(&mut self, part: &MeshData, colour: [f32; 3]) {
        let base = u32::try_from(self.vertices.len())
            .expect("a spike mesh stays far below u32::MAX vertices");
        self.vertices
            .extend(
                part.positions
                    .iter()
                    .zip(&part.normals)
                    .map(|(&position, &normal)| Vertex {
                        position,
                        normal,
                        colour,
                    }),
            );
        self.indices.extend(part.indices.iter().map(|i| i + base));
    }
}

/// What the shader's uniform block holds.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    view_projection: [[f32; 4]; 4],
    light: [f32; 4],
}

const SHADER: &str = r"
struct Uniforms {
    view_projection: mat4x4<f32>,
    light: vec4<f32>,
};
@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec3<f32>,
};

@vertex
fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) colour: vec3<f32>) -> VertexOut {
    var out: VertexOut;
    out.position = uniforms.view_projection * vec4<f32>(position, 1.0);
    out.normal = normal;
    out.colour = colour;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let diffuse = max(dot(normalize(in.normal), normalize(uniforms.light.xyz)), 0.0);
    return vec4<f32>(in.colour * (0.4 + 0.6 * diffuse), 1.0);
}
";

/// The GPU side, kept in egui's callback resources between frames.
struct Gpu {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    mesh: Option<(wgpu::Buffer, wgpu::Buffer, u32, u64)>,
}

/// The depth buffer the app asks eframe for, in bits; the pipeline must use the same format.
pub const DEPTH_BITS: u8 = 24;

/// Creates the pipeline once and hands it to egui's renderer.
pub fn install(render_state: &egui_wgpu::RenderState) {
    let device = &render_state.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scene"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("scene"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scene uniforms"),
        size: std::mem::size_of::<Uniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniforms.as_entire_binding(),
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("scene"),
        bind_group_layouts: &[Some(&layout)],
        ..Default::default()
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("scene"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
            })],
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: egui_wgpu::depth_format_from_bits(DEPTH_BITS, 0).map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: render_state.target_format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(Gpu {
            pipeline,
            uniforms,
            bind_group,
            mesh: None,
        });
}

/// One frame of the 3D view: the camera and the mesh to draw.
pub struct SceneCallback {
    pub view_projection: Mat4,
    pub mesh: Arc<SceneMesh>,
}

impl egui_wgpu::CallbackTrait for SceneCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = resources.get_mut::<Gpu>() else {
            return Vec::new();
        };
        let uniforms = Uniforms {
            view_projection: self.view_projection.to_cols_array_2d(),
            light: [0.4, -0.6, 0.8, 0.0],
        };
        queue.write_buffer(&gpu.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let stale = gpu
            .mesh
            .as_ref()
            .is_none_or(|(_, _, _, revision)| *revision != self.mesh.revision);
        if stale {
            use wgpu::util::DeviceExt as _;
            let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("scene vertices"),
                contents: bytemuck::cast_slice(&self.mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("scene indices"),
                contents: bytemuck::cast_slice(&self.mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            let count = u32::try_from(self.mesh.indices.len()).unwrap_or(u32::MAX);
            gpu.mesh = Some((vertices, indices, count, self.mesh.revision));
        }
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
        let Some((vertices, indices, count, _)) = &gpu.mesh else {
            return;
        };
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &gpu.bind_group, &[]);
        pass.set_vertex_buffer(0, vertices.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..*count, 0, 0..1);
    }
}
