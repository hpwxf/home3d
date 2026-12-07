//! The 3D view, drawn by our own `wgpu` pipeline inside egui's render pass through a paint callback
//! (journal/D-002). It keeps to what WebGL2 allows: no compute, no storage buffers.
//!
//! Step 0 draws a ground grid and the axes only; the house's meshes come with step 3.

use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu};
use glam::Mat4;

/// The depth buffer the app asks eframe for, in bits; the pipeline uses the matching format.
pub(crate) const DEPTH_BITS: u8 = 24;

/// Half the grid's side, metres.
const GRID_HALF: i16 = 15;

/// One vertex as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    colour: [f32; 3],
}

/// The ground grid, a line every metre with a stronger one every five, and the three axes (x red, y green, z
/// blue), as a line list.
fn grid_lines() -> Vec<Vertex> {
    let mut vertices = Vec::new();
    let mut line = |from: [f32; 3], to: [f32; 3], colour: [f32; 3]| {
        vertices.push(Vertex {
            position: from,
            colour,
        });
        vertices.push(Vertex {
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
    vertices
}

const SHADER: &str = r"
struct Uniforms {
    view_projection: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec3<f32>,
};

@vertex
fn vs_main(@location(0) position: vec3<f32>, @location(1) colour: vec3<f32>) -> VertexOut {
    var out: VertexOut;
    out.position = uniforms.view_projection * vec4<f32>(position, 1.0);
    out.colour = colour;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.colour, 1.0);
}
";

/// The GPU side, kept in egui's callback resources between frames.
struct Gpu {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    grid: wgpu::Buffer,
    grid_vertices: u32,
}

/// Creates the pipeline and the grid once, and hands them to egui's renderer.
pub(crate) fn install(render_state: &egui_wgpu::RenderState) {
    use wgpu::util::DeviceExt as _;

    let device = &render_state.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scene"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("scene"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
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
        size: std::mem::size_of::<[[f32; 4]; 4]>() as u64,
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
        label: Some("grid"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            ..Default::default()
        },
        depth_stencil: egui_wgpu::depth_format_from_bits(DEPTH_BITS, 0).map(|format| {
            wgpu::DepthStencilState {
                format,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }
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
            pipeline,
            uniforms,
            bind_group,
            grid,
            grid_vertices,
        });
}

/// One frame of the 3D view: the camera to draw it with.
#[derive(Debug)]
pub(crate) struct SceneCallback {
    pub(crate) view_projection: Mat4,
}

impl egui_wgpu::CallbackTrait for SceneCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(gpu) = resources.get::<Gpu>() {
            queue.write_buffer(
                &gpu.uniforms,
                0,
                bytemuck::bytes_of(&self.view_projection.to_cols_array_2d()),
            );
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
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &gpu.bind_group, &[]);
        pass.set_vertex_buffer(0, gpu.grid.slice(..));
        pass.draw(0..gpu.grid_vertices, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::grid_lines;

    #[test]
    fn the_grid_is_whole_lines() {
        let lines = grid_lines();
        assert_eq!(lines.len() % 2, 0);
        // 30 lines per direction (the zero line is an axis), plus three axes.
        assert_eq!(lines.len() / 2, 2 * 30 + 3);
    }
}
