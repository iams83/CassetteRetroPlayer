use crate::label::{RgbaBitmap, bake_window_glass_texture};
use crate::mesh::cassette_mesh::{
    CassetteMesh, ROLLER_SPIN_MULT, ROLLER_X, ROLLER_Y, SPOOL_X, SPOOL_Y,
};
use crate::mesh::{DynamicTransform, TextureSlot, Vertex3D};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

const MSAA_SAMPLES: u32 = 4;
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    mvp: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    camera_pos: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct MaterialUniform {
    color: [f32; 4],
    params: [f32; 4],
    flags: [f32; 4],
}

struct GpuPart {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
    transform: DynamicTransform,
    is_shell_translucent: bool,
    is_translucent: bool,
    mat_bind_group: wgpu::BindGroup,
}

/// GPU-uploaded cassette mesh + label textures ready for instant 60/120 FPS rendering.
pub struct GpuCassetteAsset {
    parts: Vec<GpuPart>,
}

/// Reusable offscreen MSAA render target resolved to a display `wgpu::Texture` (for `egui` zero-copy display).
pub struct RenderTarget {
    pub width: u32,
    pub height: u32,
    msaa_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    pub resolve_texture: wgpu::Texture,
    pub resolve_view: wgpu::TextureView,
}

impl RenderTarget {
    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let width = width.max(1);
        let height = height.max(1);

        let msaa_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("crp_msaa_color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: MSAA_SAMPLES,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let msaa_view = msaa_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let resolve_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("crp_resolve_color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let resolve_view = resolve_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("crp_depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: MSAA_SAMPLES,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            width,
            height,
            msaa_view,
            depth_view,
            resolve_texture,
            resolve_view,
        }
    }
}

/// 3-pass GPU renderer (`Pass 0`: back translucent wall, `Pass 1`: opaque internals/labels, `Pass 2`: front translucent & glass).
pub struct CassetteGpuRenderer {
    pipeline_opaque: wgpu::RenderPipeline,
    pipeline_trans_back: wgpu::RenderPipeline,
    pipeline_trans_front: wgpu::RenderPipeline,
    mat_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white_tex_view: wgpu::TextureView,
    glass_tex_view: wgpu::TextureView,
    // 5 dynamic transform slots: Static, LeftSpool, RightSpool, LeftRoller, RightRoller
    cam_buffers: [wgpu::Buffer; 5],
    cam_bind_groups: [wgpu::BindGroup; 5],
}

impl CassetteGpuRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cassette_wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/cassette.wgsl").into()),
        });

        let cam_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crp_cam_bgl"),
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

        let mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crp_mat_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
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
                        view_dimension: wgpu::TextureViewDimension::D2,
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

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("crp_pipeline_layout"),
            bind_group_layouts: &[&cam_bgl, &mat_bgl],
            push_constant_ranges: &[],
        });

        let v_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex3D>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        };

        let make_pipeline = |label: &str, cull: Option<wgpu::Face>, depth_write: bool, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[v_layout.clone()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: TARGET_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: cull,
                    front_face: wgpu::FrontFace::Ccw,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: depth_write,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLES,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            })
        };

        let pipeline_opaque = make_pipeline("crp_opaque", None, true, Some(wgpu::BlendState::ALPHA_BLENDING));
        let pipeline_trans_back = make_pipeline(
            "crp_trans_back",
            Some(wgpu::Face::Front),
            false,
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let pipeline_trans_front = make_pipeline(
            "crp_trans_front",
            Some(wgpu::Face::Back),
            false,
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("crp_linear_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            anisotropy_clamp: 16,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let white_bmp = RgbaBitmap {
            width: 1,
            height: 1,
            rgba: vec![255, 255, 255, 255],
        };
        let white_tex_view = upload_rgba_texture(device, queue, "crp_white", &white_bmp);
        let glass_bmp = bake_window_glass_texture();
        let glass_tex_view = upload_rgba_texture(device, queue, "crp_window_glass", &glass_bmp);

        let init_cam = CameraUniform {
            mvp: Mat4::IDENTITY.to_cols_array_2d(),
            model: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 0.0, 1850.0, 1.0],
        };
        let cam_buffers = std::array::from_fn(|i| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("crp_cam_buf_{i}")),
                contents: bytemuck::bytes_of(&init_cam),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        });
        let cam_bind_groups = std::array::from_fn(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("crp_cam_bg_{i}")),
                layout: &cam_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: cam_buffers[i].as_entire_binding(),
                }],
            })
        });

        Self {
            pipeline_opaque,
            pipeline_trans_back,
            pipeline_trans_front,
            mat_bgl,
            sampler,
            white_tex_view,
            glass_tex_view,
            cam_buffers,
            cam_bind_groups,
        }
    }

    /// Uploads a CPU `CassetteMesh` + Side A/B label textures to GPU buffers.
    pub fn upload_cassette(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cassette: &CassetteMesh,
        label_a: &RgbaBitmap,
        label_b: &RgbaBitmap,
    ) -> GpuCassetteAsset {
        let tex_a = upload_rgba_texture(device, queue, "crp_label_a", label_a);
        let tex_b = upload_rgba_texture(device, queue, "crp_label_b", label_b);

        let mut parts = Vec::with_capacity(cassette.mesh.parts.len());
        for p in &cassette.mesh.parts {
            if p.indices.is_empty() || p.vertices.is_empty() {
                continue;
            }
            let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&p.name),
                contents: bytemuck::cast_slice(&p.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&p.name),
                contents: bytemuck::cast_slice(&p.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            let (tex_view, has_tex, is_glass) = match p.material.texture {
                TextureSlot::None => (&self.white_tex_view, 0.0, 0.0),
                TextureSlot::LabelA => (&tex_a, 1.0, 0.0),
                TextureSlot::LabelB => (&tex_b, 1.0, 0.0),
                TextureSlot::WindowGlass => (&self.glass_tex_view, 1.0, 1.0),
            };
            let mat_u = MaterialUniform {
                color: p.material.color,
                params: [
                    p.material.ks,
                    p.material.shininess,
                    p.material.fresnel,
                    p.material.metallic,
                ],
                flags: [has_tex, is_glass, 0.0, 0.0],
            };
            let mat_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&p.material.name),
                contents: bytemuck::bytes_of(&mat_u),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let mat_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&p.material.name),
                layout: &self.mat_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: mat_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(tex_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            parts.push(GpuPart {
                vbuf,
                ibuf,
                index_count: p.indices.len() as u32,
                transform: p.transform,
                is_shell_translucent: p.is_shell_translucent,
                is_translucent: p.material.is_translucent(),
                mat_bind_group,
            });
        }

        GpuCassetteAsset { parts }
    }

    /// Renders a `GpuCassetteAsset` into `target` with exact studio lighting & 3-pass translucency.
    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &RenderTarget,
        asset: &GpuCassetteAsset,
        yaw_rad: f32,
        pitch_rad: f32,
        spool_angle_rad: f32,
    ) {
        let aspect = target.width as f32 / target.height.max(1) as f32;
        let cam_z = 1650.0f32;
        let fov_y = 22.0f32.to_radians();
        // Fit the 770x483 cassette nicely even on wide or narrow viewports
        let proj = Mat4::perspective_rh(fov_y, aspect, 100.0, 6000.0);
        let fit_scale = if aspect < 1.62 { aspect / 1.62 } else { 1.0 };
        let view = Mat4::look_at_rh(Vec3::new(0.0, 0.0, cam_z), Vec3::ZERO, Vec3::Y);
        let base_model = Mat4::from_scale(Vec3::splat(fit_scale))
            * Mat4::from_rotation_x(pitch_rad)
            * Mat4::from_rotation_y(yaw_rad);

        let local_rot = |cx: f32, cy: f32, angle: f32| -> Mat4 {
            Mat4::from_translation(Vec3::new(cx, cy, 0.0))
                * Mat4::from_rotation_z(angle)
                * Mat4::from_translation(Vec3::new(-cx, -cy, 0.0))
        };

        let models = [
            base_model,
            base_model * local_rot(-SPOOL_X, SPOOL_Y, spool_angle_rad),
            base_model * local_rot(SPOOL_X, SPOOL_Y, spool_angle_rad),
            base_model * local_rot(-ROLLER_X, ROLLER_Y, spool_angle_rad * ROLLER_SPIN_MULT),
            base_model * local_rot(ROLLER_X, ROLLER_Y, spool_angle_rad * ROLLER_SPIN_MULT),
        ];

        for (i, m) in models.iter().enumerate() {
            let mvp = proj * view * *m;
            let u = CameraUniform {
                mvp: mvp.to_cols_array_2d(),
                model: m.to_cols_array_2d(),
                camera_pos: [0.0, 0.0, cam_z, 1.0],
            };
            queue.write_buffer(&self.cam_buffers[i], 0, bytemuck::bytes_of(&u));
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("crp_render_encoder"),
        });

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("crp_cassette_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.msaa_view,
                    resolve_target: Some(&target.resolve_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            let cam_idx = |t: DynamicTransform| -> usize {
                match t {
                    DynamicTransform::Static => 0,
                    DynamicTransform::LeftSpool => 1,
                    DynamicTransform::RightSpool => 2,
                    DynamicTransform::LeftRoller => 3,
                    DynamicTransform::RightRoller => 4,
                }
            };

            // Pass 0: Inner back-walls of translucent shells
            rpass.set_pipeline(&self.pipeline_trans_back);
            for p in &asset.parts {
                if p.is_shell_translucent {
                    rpass.set_bind_group(0, &self.cam_bind_groups[cam_idx(p.transform)], &[]);
                    rpass.set_bind_group(1, &p.mat_bind_group, &[]);
                    rpass.set_vertex_buffer(0, p.vbuf.slice(..));
                    rpass.set_index_buffer(p.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rpass.draw_indexed(0..p.index_count, 0, 0..1);
                }
            }

            // Pass 1: All opaque geometry (internals, spools, rollers, tape, labels, screws, opaque shells)
            rpass.set_pipeline(&self.pipeline_opaque);
            for p in &asset.parts {
                if !p.is_translucent {
                    rpass.set_bind_group(0, &self.cam_bind_groups[cam_idx(p.transform)], &[]);
                    rpass.set_bind_group(1, &p.mat_bind_group, &[]);
                    rpass.set_vertex_buffer(0, p.vbuf.slice(..));
                    rpass.set_index_buffer(p.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rpass.draw_indexed(0..p.index_count, 0, 0..1);
                }
            }

            // Pass 2: Front-facing translucent shells + acrylic window glass
            rpass.set_pipeline(&self.pipeline_trans_front);
            for p in &asset.parts {
                if p.is_translucent {
                    rpass.set_bind_group(0, &self.cam_bind_groups[cam_idx(p.transform)], &[]);
                    rpass.set_bind_group(1, &p.mat_bind_group, &[]);
                    rpass.set_vertex_buffer(0, p.vbuf.slice(..));
                    rpass.set_index_buffer(p.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    rpass.draw_indexed(0..p.index_count, 0, 0..1);
                }
            }
        }

        queue.submit(Some(encoder.finish()));
    }
}

fn upload_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    bmp: &RgbaBitmap,
) -> wgpu::TextureView {
    let w = bmp.width.max(1);
    let h = bmp.height.max(1);
    let (mip_levels, mip_data) = build_srgb_mip_chain(&bmp.rgba, w, h);

    let tex = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &mip_data,
    );
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Generates a full gamma-aware mipmap chain (packed tightly mip 0..N-1) so 3x-supersampled
/// cassette labels stay razor-sharp both zoomed-in and minified/tilted with 16x anisotropy.
fn build_srgb_mip_chain(base: &[u8], base_w: u32, base_h: u32) -> (u32, Vec<u8>) {
    let max_dim = base_w.max(base_h);
    let mip_levels = (32 - max_dim.leading_zeros()).max(1);
    if mip_levels == 1 {
        return (1, base.to_vec());
    }

    // Fast lookup table for sRGB u8 -> linear f32
    let mut srgb_to_lin = [0.0f32; 256];
    for (i, slot) in srgb_to_lin.iter_mut().enumerate() {
        let s = i as f32 / 255.0;
        *slot = if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        };
    }
    let lin_to_srgb = |l: f32| -> u8 {
        let l = l.clamp(0.0, 1.0);
        let s = if l <= 0.003_130_8 {
            l * 12.92
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round().clamp(0.0, 255.0) as u8
    };

    let mut all = Vec::with_capacity((base.len() * 4) / 3 + 64);
    all.extend_from_slice(base);

    let mut prev = base.to_vec();
    let mut pw = base_w as usize;
    let mut ph = base_h as usize;

    for _ in 1..mip_levels {
        let nw = (pw / 2).max(1);
        let nh = (ph / 2).max(1);
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            let sy0 = (y * 2).min(ph - 1);
            let sy1 = (y * 2 + 1).min(ph - 1);
            for x in 0..nw {
                let sx0 = (x * 2).min(pw - 1);
                let sx1 = (x * 2 + 1).min(pw - 1);
                let coords = [(sx0, sy0), (sx1, sy0), (sx0, sy1), (sx1, sy1)];
                let (mut r, mut g, mut b, mut a) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for (sx, sy) in coords {
                    let idx = (sy * pw + sx) * 4;
                    r += srgb_to_lin[prev[idx] as usize];
                    g += srgb_to_lin[prev[idx + 1] as usize];
                    b += srgb_to_lin[prev[idx + 2] as usize];
                    a += prev[idx + 3] as f32 / 255.0;
                }
                let dst = (y * nw + x) * 4;
                next[dst] = lin_to_srgb(r * 0.25);
                next[dst + 1] = lin_to_srgb(g * 0.25);
                next[dst + 2] = lin_to_srgb(b * 0.25);
                next[dst + 3] = (a * 0.25 * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        all.extend_from_slice(&next);
        prev = next;
        pw = nw;
        ph = nh;
    }

    (mip_levels, all)
}
