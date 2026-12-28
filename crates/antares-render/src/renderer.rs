//! Isolated `wgpu` renderer with GPU mesh caching by `geometry_revision`,
//! `Z-up` studio floor grid + axes, shaded panels, and crisp CAD contour edges.

use std::collections::{HashMap, HashSet};

use antares_geom::Point3;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::camera::Camera3D;
use crate::ir::{LineVertex, PickId, RenderScene, RenderVertex};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct ModelUniform {
    model: [[f32; 4]; 4],
    color: [f32; 4],
    flags: [f32; 4],
}

struct GpuMesh {
    geometry_revision: u64,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    model_buffer: wgpu::Buffer,
    model_bind_group: wgpu::BindGroup,
}

/// Isolated `wgpu` renderer managing CAD pipelines, cached panel GPU buffers, and frame rendering.
pub struct AntaresRenderer {
    target_format: wgpu::TextureFormat,
    camera: Camera3D,
    mesh_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    overlay_line_pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    model_bind_group_layout: wgpu::BindGroupLayout,
    grid_vertex_buffer: wgpu::Buffer,
    grid_vertex_count: u32,
    dynamic_line_buffer: Option<wgpu::Buffer>,
    dynamic_line_capacity: usize,
    dynamic_line_count: u32,
    overlay_line_buffer: Option<wgpu::Buffer>,
    overlay_line_capacity: usize,
    overlay_line_count: u32,
    gpu_meshes: HashMap<PickId, GpuMesh>,
    draw_order: Vec<PickId>,
}

impl AntaresRenderer {
    /// Initializes all `wgpu` pipelines, static `XY` floor grid, and `Z-up` origin axes.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        depth_format: Option<wgpu::TextureFormat>,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("antares_cad_shaders"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders.wgsl").into()),
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("antares_camera_bgl"),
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

        let model_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("antares_model_bgl"),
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

        let camera_init = CameraUniform {
            view_proj: [[0.0; 4]; 4],
            camera_pos: [0.0; 4],
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("antares_camera_uniform"),
            contents: bytemuck::bytes_of(&camera_init),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("antares_camera_bg"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let depth_stencil = depth_format.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        let mesh_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("antares_mesh_pl"),
            bind_group_layouts: &[&camera_bind_group_layout, &model_bind_group_layout],
            push_constant_ranges: &[],
        });

        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("antares_mesh_pipeline"),
            layout: Some(&mesh_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mesh"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<RenderVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32x2
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mesh"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                front_face: wgpu::FrontFace::Ccw,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: depth_stencil.clone(),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let line_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("antares_line_pl"),
            bind_group_layouts: &[&camera_bind_group_layout],
            push_constant_ranges: &[],
        });

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("antares_line_pipeline"),
            layout: Some(&line_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_line"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x4
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_line"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: depth_stencil.clone(),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let overlay_depth_stencil = depth_format.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::Always,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        let overlay_line_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("antares_overlay_line_pipeline"),
                layout: Some(&line_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_line"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3,
                            1 => Float32x4
                        ],
                    }],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_line"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::LineList,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: overlay_depth_stencil,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        let grid_verts = build_floor_grid_and_axes();
        let grid_vertex_count = u32::try_from(grid_verts.len()).unwrap_or(0);
        let grid_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("antares_floor_grid_vb"),
            contents: bytemuck::cast_slice(&grid_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        Self {
            target_format,
            camera: Camera3D::default(),
            mesh_pipeline,
            line_pipeline,
            overlay_line_pipeline,
            camera_buffer,
            camera_bind_group,
            model_bind_group_layout,
            grid_vertex_buffer,
            grid_vertex_count,
            dynamic_line_buffer: None,
            dynamic_line_capacity: 0,
            dynamic_line_count: 0,
            overlay_line_buffer: None,
            overlay_line_capacity: 0,
            overlay_line_count: 0,
            gpu_meshes: HashMap::new(),
            draw_order: Vec::new(),
        }
    }

    /// Returns a read-only reference to the active [`Camera3D`].
    #[must_use]
    pub fn camera(&self) -> &Camera3D {
        &self.camera
    }

    /// Returns a mutable reference to the active [`Camera3D`].
    pub fn camera_mut(&mut self) -> &mut Camera3D {
        &mut self.camera
    }

    /// Returns the configured `wgpu` color target format.
    #[must_use]
    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    /// Uploads camera uniforms, updates changed panel meshes (cached by `geometry_revision`),
    /// and prepares crisp wireframe contour lines for the next frame.
    #[allow(clippy::cast_possible_truncation)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        viewport_size: [u32; 2],
    ) {
        let aspect = (viewport_size[0].max(1) as f32) / (viewport_size[1].max(1) as f32);
        let eye = self.camera.eye();
        let cam_uniform = CameraUniform {
            view_proj: self.camera.view_proj_matrix_f32(aspect),
            camera_pos: [eye.x as f32, eye.y as f32, eye.z as f32, 1.0],
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&cam_uniform));

        let mut active_ids = HashSet::with_capacity(scene.meshes.len());
        self.draw_order.clear();

        let mut line_verts: Vec<LineVertex> = Vec::new();

        for mesh in &scene.meshes {
            active_ids.insert(mesh.pick_id);
            self.draw_order.push(mesh.pick_id);

            let model_u = ModelUniform {
                model: mesh.model_matrix,
                color: mesh.color,
                flags: [if mesh.selected { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            };

            let needs_geo_upload = self
                .gpu_meshes
                .get(&mesh.pick_id)
                .is_none_or(|g| g.geometry_revision != mesh.geometry_revision);

            if needs_geo_upload {
                let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("antares_panel_vb"),
                    contents: bytemuck::cast_slice(&mesh.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("antares_panel_ib"),
                    contents: bytemuck::cast_slice(&mesh.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
                let model_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("antares_panel_model_u"),
                    contents: bytemuck::bytes_of(&model_u),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
                let model_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("antares_panel_model_bg"),
                    layout: &self.model_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: model_buffer.as_entire_binding(),
                    }],
                });
                self.gpu_meshes.insert(
                    mesh.pick_id,
                    GpuMesh {
                        geometry_revision: mesh.geometry_revision,
                        vertex_buffer,
                        index_buffer,
                        index_count: u32::try_from(mesh.indices.len()).unwrap_or(0),
                        model_buffer,
                        model_bind_group,
                    },
                );
            } else if let Some(gpu) = self.gpu_meshes.get(&mesh.pick_id) {
                queue.write_buffer(&gpu.model_buffer, 0, bytemuck::bytes_of(&model_u));
            }

            // Transform panel-local contour edges into world space for crisp CAD wireframe overlay
            let edge_color = if mesh.selected {
                [0.976, 0.451, 0.086, 1.0]
            } else {
                [0.12, 0.13, 0.16, 0.95]
            };
            let m = &mesh.model_matrix;
            for &[a, b] in &mesh.local_edges {
                line_verts.push(LineVertex {
                    position: transform_point_mat4(m, a),
                    color: edge_color,
                });
                line_verts.push(LineVertex {
                    position: transform_point_mat4(m, b),
                    color: edge_color,
                });
            }
        }

        // Remove stale GPU buffers for deleted panels
        self.gpu_meshes.retain(|id, _| active_ids.contains(id));

        // Append extra world-space guide/dimension lines
        for line in &scene.edge_lines {
            line_verts.push(LineVertex::from_f64(line.start, line.color));
            line_verts.push(LineVertex::from_f64(line.end, line.color));
        }

        if line_verts.is_empty() {
            self.dynamic_line_count = 0;
        } else {
            self.dynamic_line_count = u32::try_from(line_verts.len()).unwrap_or(0);
            let bytes = bytemuck::cast_slice(&line_verts);
            if line_verts.len() <= self.dynamic_line_capacity
                && let Some(ref buf) = self.dynamic_line_buffer
            {
                queue.write_buffer(buf, 0, bytes);
            } else {
                let cap = line_verts.len().next_power_of_two().max(256);
                let buf = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("antares_dynamic_lines_vb"),
                    size: (cap * std::mem::size_of::<LineVertex>()) as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&buf, 0, bytes);
                self.dynamic_line_buffer = Some(buf);
                self.dynamic_line_capacity = cap;
            }
        }

        // Upload always-on-top overlay lines (3D gizmo arrows, snap guides, clash crosshairs)
        if scene.overlay_lines.is_empty() {
            self.overlay_line_count = 0;
        } else {
            let mut ov_verts = Vec::with_capacity(scene.overlay_lines.len() * 2);
            for line in &scene.overlay_lines {
                ov_verts.push(LineVertex::from_f64(line.start, line.color));
                ov_verts.push(LineVertex::from_f64(line.end, line.color));
            }
            self.overlay_line_count = u32::try_from(ov_verts.len()).unwrap_or(0);
            let bytes = bytemuck::cast_slice(&ov_verts);
            if ov_verts.len() <= self.overlay_line_capacity
                && let Some(ref buf) = self.overlay_line_buffer
            {
                queue.write_buffer(buf, 0, bytes);
            } else {
                let cap = ov_verts.len().next_power_of_two().max(256);
                let buf = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("antares_overlay_lines_vb"),
                    size: (cap * std::mem::size_of::<LineVertex>()) as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&buf, 0, bytes);
                self.overlay_line_buffer = Some(buf);
                self.overlay_line_capacity = cap;
            }
        }
    }

    /// Renders floor grid + `Z-up` axes, shaded panels, crisp contour edges, and always-on-top 3D gizmo overlays.
    pub fn render(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        // 1. Floor grid + X/Y/Z origin axes
        render_pass.set_pipeline(&self.line_pipeline);
        render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
        render_pass.set_vertex_buffer(0, self.grid_vertex_buffer.slice(..));
        render_pass.draw(0..self.grid_vertex_count, 0..1);

        // 2. Shaded panels
        render_pass.set_pipeline(&self.mesh_pipeline);
        render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
        for id in &self.draw_order {
            if let Some(gpu) = self.gpu_meshes.get(id) {
                render_pass.set_bind_group(1, &gpu.model_bind_group, &[]);
                render_pass.set_vertex_buffer(0, gpu.vertex_buffer.slice(..));
                render_pass.set_index_buffer(gpu.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                render_pass.draw_indexed(0..gpu.index_count, 0, 0..1);
            }
        }

        // 3. Crisp CAD contour edges & ghost wireframes
        if self.dynamic_line_count > 0
            && let Some(ref line_buf) = self.dynamic_line_buffer
        {
            render_pass.set_pipeline(&self.line_pipeline);
            render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
            render_pass.set_vertex_buffer(0, line_buf.slice(..));
            render_pass.draw(0..self.dynamic_line_count, 0..1);
        }

        // 4. Always-on-top X-Ray overlays (3D gizmo arrows, snap guides, clash crosshairs)
        if self.overlay_line_count > 0
            && let Some(ref ov_buf) = self.overlay_line_buffer
        {
            render_pass.set_pipeline(&self.overlay_line_pipeline);
            render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
            render_pass.set_vertex_buffer(0, ov_buf.slice(..));
            render_pass.draw(0..self.overlay_line_count, 0..1);
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
fn transform_point_mat4(m: &[[f32; 4]; 4], p: Point3) -> [f32; 3] {
    let x = p.x as f32;
    let y = p.y as f32;
    let z = p.z as f32;
    [
        m[0][0] * x + m[1][0] * y + m[2][0] * z + m[3][0],
        m[0][1] * x + m[1][1] * y + m[2][1] * z + m[3][1],
        m[0][2] * x + m[1][2] * y + m[2][2] * z + m[3][2],
    ]
}

fn build_floor_grid_and_axes() -> Vec<LineVertex> {
    let mut verts = Vec::new();
    let extent = 2000.0_f32;
    let step = 100.0_f32;
    let minor = [1.0, 1.0, 1.0, 0.055];
    let major = [1.0, 1.0, 1.0, 0.12];

    let steps = (extent / step) as i32;
    for i in -steps..=steps {
        if i == 0 {
            continue;
        }
        let c = i as f32 * step;
        let col = if i % 5 == 0 { major } else { minor };
        verts.push(LineVertex { position: [c, -extent, 0.0], color: col });
        verts.push(LineVertex { position: [c, extent, 0.0], color: col });
        verts.push(LineVertex { position: [-extent, c, 0.0], color: col });
        verts.push(LineVertex { position: [extent, c, 0.0], color: col });
    }

    // Z-up RGB origin axes matching test.html (--axis-x #ef4444, --axis-y #22c55e, --axis-z #3b82f6)
    let axis_len = 600.0_f32;
    let x_col = [0.937, 0.267, 0.267, 0.9];
    let y_col = [0.133, 0.773, 0.369, 0.9];
    let z_col = [0.231, 0.510, 0.965, 0.9];

    verts.push(LineVertex { position: [0.0, 0.0, 0.0], color: x_col });
    verts.push(LineVertex { position: [axis_len, 0.0, 0.0], color: x_col });
    verts.push(LineVertex { position: [0.0, 0.0, 0.0], color: y_col });
    verts.push(LineVertex { position: [0.0, axis_len, 0.0], color: y_col });
    verts.push(LineVertex { position: [0.0, 0.0, 0.0], color: z_col });
    verts.push(LineVertex { position: [0.0, 0.0, axis_len], color: z_col });

    verts
}
