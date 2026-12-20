//! 3D renderer: draws the world into a low-res target (pixel scaling), then the HUD,
//! then a post pass upscales it with dithering/palette/scanlines into the final output.

use crate::assets::{Assets, WHITE_TEX};
use crate::hud::{HudCmd, HudRenderer};
use crate::mesh::Vertex;
use crate::world::{lin3, srgb_to_linear, Camera, World};
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3, Vec4};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

pub const GAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_SIZE: u32 = 2048;
const MAX_LIGHTS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlobalsRaw {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    sun_dir: [f32; 4],
    sun_col: [f32; 4],
    amb_sky: [f32; 4],
    amb_ground: [f32; 4],
    fog_col: [f32; 4],
    fog: [f32; 4],
    screen: [f32; 4],
    sky_top: [f32; 4],
    sky_bot: [f32; 4],
    lpos: [[f32; 4]; MAX_LIGHTS],
    lcol: [[f32; 4]; MAX_LIGHTS],
    nlights: [u32; 4],
    look: [f32; 4],
    look2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct InstanceRaw {
    m: [[f32; 4]; 4],
    n: [[f32; 4]; 3],
    tint: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostRaw {
    src: [f32; 4],
    fx: [f32; 4],
    pal: [u32; 4],
    fx2: [f32; 4],
    colors: [[f32; 4]; 32],
    lab: [[f32; 4]; 32],
}

/// sRGB (0..1) to OKLab, matching `oklab()` in post.wgsl.
fn oklab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = [srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2])];
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).max(0.0).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).max(0.0).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).max(0.0).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

struct GpuMesh {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    count: u32,
}

struct Target {
    size: [u32; 2],
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    hud_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    post_bg: wgpu::BindGroup,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct RenderStats {
    pub draw_calls: u32,
    pub triangles: u64,
    pub instances: u32,
    pub culled: u32,
    pub game_size: [u32; 2],
}

pub struct Renderer {
    scene: wgpu::RenderPipeline,
    scene_blend: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    globals_buf: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    tex_bgl: wgpu::BindGroupLayout,
    samp_near: wgpu::Sampler,
    samp_lin: wgpu::Sampler,
    gpu_meshes: Vec<Option<GpuMesh>>,
    gpu_tex: Vec<Option<wgpu::BindGroup>>,
    assets_gen: u64,
    instance_buf: wgpu::Buffer,
    instance_cap: u64,
    target: Option<Target>,
    post_bgl: wgpu::BindGroupLayout,
    post_layout: wgpu::PipelineLayout,
    post_shader: wgpu::ShaderModule,
    post_pipes: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    post_buf: wgpu::Buffer,
    pub hud: HudRenderer,
    pub stats: RenderStats,
    /// View-projection of the last rendered frame (used for world_to_screen and editor picking).
    pub last_view_proj: Mat4,
    start: std::time::Instant,
}

fn instance_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
        4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
        8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4
    ];
    wgpu::VertexBufferLayout { array_stride: 144, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRS }
}

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4];
    wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ATTRS }
}

fn frustum_planes(vp: Mat4) -> [Vec4; 6] {
    let r0 = vp.row(0);
    let r1 = vp.row(1);
    let r2 = vp.row(2);
    let r3 = vp.row(3);
    let mut p = [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2];
    for pl in &mut p {
        let len = pl.truncate().length();
        if len > 0.0 {
            *pl /= len;
        }
    }
    p
}

impl Renderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/scene.wgsl").into()),
        });
        let globals_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[&globals_bgl, &tex_bgl],
            push_constant_ranges: &[],
        });

        let make = |vs: &str, fs: &str, blend: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[vertex_layout(), instance_layout()],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: GAME_FORMAT,
                        blend: if blend { Some(wgpu::BlendState::ALPHA_BLENDING) } else { None },
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: !blend,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let scene = make("vs_scene", "fs_scene", false);
        let scene_blend = make("vs_scene", "fs_scene", true);

        // The shadow pass can't see the shadow map it writes, so it gets a uniform-only group.
        let uniform_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals (uniform only)"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow"),
            bind_group_layouts: &[&uniform_bgl],
            push_constant_ranges: &[],
        });
        let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[&globals_bgl],
            push_constant_ranges: &[],
        });
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&shadow_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &[vertex_layout(), instance_layout()],
            },
            fragment: None,
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sky = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&sky_layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_sky"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(GAME_FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<GlobalsRaw>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&Default::default());
        let shadow_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&shadow_samp) },
            ],
        });
        let shadow_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow globals"),
            layout: &uniform_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() }],
        });
        let repeat = wgpu::AddressMode::Repeat;
        let samp_near = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: repeat,
            address_mode_v: repeat,
            ..Default::default()
        });
        let samp_lin = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: repeat,
            address_mode_v: repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let instance_cap = 1024;
        let instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: instance_cap * 144,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // post
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[&post_bgl],
            push_constant_ranges: &[],
        });
        let post_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post"),
            size: std::mem::size_of::<PostRaw>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            scene,
            scene_blend,
            shadow,
            sky,
            globals_buf,
            globals_bg,
            shadow_bg,
            shadow_view,
            tex_bgl,
            samp_near,
            samp_lin,
            gpu_meshes: Vec::new(),
            gpu_tex: Vec::new(),
            assets_gen: u64::MAX,
            instance_buf,
            instance_cap,
            target: None,
            post_bgl,
            post_layout,
            post_shader,
            post_pipes: HashMap::new(),
            post_buf,
            hud: HudRenderer::new(device, GAME_FORMAT),
            stats: RenderStats::default(),
            last_view_proj: Mat4::IDENTITY,
            start: std::time::Instant::now(),
        }
    }

    /// Low-res game resolution for a given output size and pixel scale.
    pub fn game_size(out: [u32; 2], pixel: f32) -> [u32; 2] {
        let p = pixel.max(1.0);
        [((out[0] as f32 / p).round() as u32).max(1), ((out[1] as f32 / p).round() as u32).max(1)]
    }

    fn ensure_target(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let ext = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("game color"),
            size: ext,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: GAME_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("game depth"),
            size: ext,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color.create_view(&Default::default());
        let hud = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hud layer"),
            size: ext,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: GAME_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let hud_view = hud.create_view(&Default::default());
        let post_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: &self.post_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color_view) },
                wgpu::BindGroupEntry { binding: 1, resource: self.post_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&hud_view) },
            ],
        });
        self.target = Some(Target { size, color, color_view, hud_view, depth_view: depth.create_view(&Default::default()), post_bg });
    }

    fn post_pipe(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        self.post_pipes.entry(format).or_insert_with(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("post"),
                layout: Some(&self.post_layout),
                vertex: wgpu::VertexState { module: &self.post_shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &self.post_shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        })
    }

    fn sync_assets(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, assets: &Assets) {
        if self.assets_gen != assets.generation {
            self.assets_gen = assets.generation;
            self.gpu_meshes.clear();
            self.gpu_tex.clear();
        }
        self.gpu_meshes.resize_with(assets.meshes.len(), || None);
        self.gpu_tex.resize_with(assets.textures.len(), || None);
        for (i, m) in assets.meshes.iter().enumerate() {
            if self.gpu_meshes[i].is_none() {
                let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("mesh vb"),
                    contents: bytemuck::cast_slice(&m.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("mesh ib"),
                    contents: bytemuck::cast_slice(&m.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
                self.gpu_meshes[i] = Some(GpuMesh { vb, ib, count: m.indices.len() as u32 });
            }
        }
        for (i, img) in assets.textures.iter().enumerate() {
            if self.gpu_tex[i].is_none() {
                // Images bigger than the GPU allows are scaled down to fit (otherwise wgpu aborts).
                let max = device.limits().max_texture_dimension_2d.max(1);
                let fitted;
                let img: &image::RgbaImage = if img.width() > max || img.height() > max {
                    let k = max as f32 / img.width().max(img.height()) as f32;
                    let (w, h) = (((img.width() as f32 * k) as u32).max(1), ((img.height() as f32 * k) as u32).max(1));
                    fitted = image::imageops::resize(&**img, w.min(max), h.min(max), image::imageops::FilterType::Triangle);
                    &fitted
                } else {
                    img
                };
                let size = wgpu::Extent3d { width: img.width(), height: img.height(), depth_or_array_layers: 1 };
                let tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("texture"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    img.as_raw(),
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * img.width()), rows_per_image: Some(img.height()) },
                    size,
                );
                let view = tex.create_view(&Default::default());
                self.gpu_tex[i] = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("texture"),
                    layout: &self.tex_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp_near) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.samp_lin) },
                    ],
                }));
            }
        }
    }

    /// Renders one game frame into `out_view` (size `out_size`, format `out_format`).
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        world: &World,
        assets: &Assets,
        cam: &Camera,
        hud: &[HudCmd],
        out_view: &wgpu::TextureView,
        out_format: wgpu::TextureFormat,
        out_size: [u32; 2],
    ) {
        let fx = &world.fx;
        let env = &world.env;
        let size = Self::game_size(out_size, fx.pixel);
        self.ensure_target(device, size);
        self.sync_assets(device, queue, assets);

        let aspect = size[0] as f32 / size[1] as f32;
        let vp = cam.view_proj(aspect);
        self.last_view_proj = vp;
        let planes = frustum_planes(vp);
        let look = &env.look;
        let shadows = env.shadows && look.shadow > 0.001;

        // ---- gather instances
        let mats = world.world_matrices();
        let mut opaque: Vec<(u64, InstanceRaw)> = Vec::new();
        let mut blended: Vec<(f32, u64, InstanceRaw)> = Vec::new();
        let mut lights: Vec<(f32, [f32; 4], [f32; 4])> = Vec::new();
        let mut culled = 0;
        for (h, o) in world.iter() {
            let Some(m) = mats[h.idx as usize] else { continue };
            if !o.visible {
                continue;
            }
            let wpos = m.w_axis.truncate();
            if let Some(l) = &o.light {
                let c = lin3(l.color);
                lights.push((
                    wpos.distance_squared(cam.pos),
                    [wpos.x, wpos.y, wpos.z, l.range.max(0.01)],
                    [c[0] * l.intensity, c[1] * l.intensity, c[2] * l.intensity, 0.0],
                ));
            }
            let Some(mesh) = o.mesh else { continue };
            let Some(md) = assets.meshes.get(mesh) else { continue };
            let max_scale = m.x_axis.truncate().length().max(m.y_axis.truncate().length()).max(m.z_axis.truncate().length());
            let r = md.radius * max_scale;
            if planes.iter().any(|p| p.truncate().dot(wpos) + p.w < -r) {
                culled += 1;
                continue;
            }
            let tex = o.texture.or_else(|| assets.mesh_textures.get(&mesh).copied()).unwrap_or(WHITE_TEX);
            let nm = Mat3::from_mat4(m).inverse().transpose();
            let inst = InstanceRaw {
                m: m.to_cols_array_2d(),
                n: [nm.x_axis.extend(0.0).into(), nm.y_axis.extend(0.0).into(), nm.z_axis.extend(0.0).into()],
                tint: [srgb_to_linear(o.color[0]), srgb_to_linear(o.color[1]), srgb_to_linear(o.color[2]), o.color[3]],
                params: [if o.unlit { 1.0 } else { 0.0 }, o.emissive, o.tile, 0.0],
            };
            let key = ((mesh as u64) << 32) | tex as u64;
            if o.color[3] < 0.999 {
                blended.push((wpos.distance_squared(cam.pos), key, inst));
            } else {
                opaque.push((key, inst));
            }
        }
        opaque.sort_by_key(|(k, _)| *k);
        blended.sort_by(|a, b| b.0.total_cmp(&a.0));
        lights.sort_by(|a, b| a.0.total_cmp(&b.0));
        lights.truncate(MAX_LIGHTS);

        let total = opaque.len() + blended.len();
        if total as u64 > self.instance_cap {
            self.instance_cap = (total as u64).next_power_of_two();
            self.instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: self.instance_cap * 144,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        let mut raw: Vec<InstanceRaw> = Vec::with_capacity(total);
        raw.extend(opaque.iter().map(|(_, i)| *i));
        raw.extend(blended.iter().map(|(_, _, i)| *i));
        if !raw.is_empty() {
            queue.write_buffer(&self.instance_buf, 0, bytemuck::cast_slice(&raw));
        }
        // batches: (key, start, count)
        let mut batches: Vec<(u64, u32, u32)> = Vec::new();
        for (i, (k, _)) in opaque.iter().enumerate() {
            match batches.last_mut() {
                Some(b) if b.0 == *k => b.2 += 1,
                _ => batches.push((*k, i as u32, 1)),
            }
        }
        let n_opaque_batches = batches.len();
        for (i, (_, k, _)) in blended.iter().enumerate() {
            batches.push((*k, (opaque.len() + i) as u32, 1));
        }

        // ---- globals
        let sun = Vec3::from(env.sun_dir).normalize_or(Vec3::Y);
        let shadow_extent = 28.0;
        let focus = cam.pos + cam.forward() * shadow_extent * 0.5;
        let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let rot_view = Mat4::look_to_rh(Vec3::ZERO, -sun, up);
        let mut fl = rot_view.transform_point3(focus);
        let texel = shadow_extent * 2.0 / SHADOW_SIZE as f32;
        fl.x = (fl.x / texel).round() * texel;
        fl.y = (fl.y / texel).round() * texel;
        let focus = rot_view.inverse().transform_point3(fl);
        let light_view = Mat4::look_to_rh(focus + sun * 80.0, -sun, up);
        let light_proj = Mat4::orthographic_rh(-shadow_extent, shadow_extent, -shadow_extent, shadow_extent, 0.1, 200.0);
        let light_vp = light_proj * light_view;

        let sunc = lin3(env.sun_color);
        let amb = lin3(env.ambient);
        let a = env.ambient_strength;
        let mut lpos = [[0.0; 4]; MAX_LIGHTS];
        let mut lcol = [[0.0; 4]; MAX_LIGHTS];
        for (i, l) in lights.iter().enumerate() {
            lpos[i] = l.1;
            lcol[i] = l.2;
        }
        let fogc = lin3(env.fog_color);
        let skyt = lin3(env.sky_top);
        let skyb = lin3(env.sky_bottom);
        let s = env.sun_strength;
        let g = GlobalsRaw {
            view_proj: vp.to_cols_array_2d(),
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            light_vp: light_vp.to_cols_array_2d(),
            cam_pos: [cam.pos.x, cam.pos.y, cam.pos.z, self.start.elapsed().as_secs_f32()],
            sun_dir: [sun.x, sun.y, sun.z, if shadows { look.shadow.clamp(0.0, 1.0) } else { 0.0 }],
            sun_col: [sunc[0] * s, sunc[1] * s, sunc[2] * s, 0.0],
            amb_sky: [amb[0] * a, amb[1] * a, amb[2] * a, 0.0],
            amb_ground: [amb[0] * a * 0.45, amb[1] * a * 0.42, amb[2] * a * 0.4, 0.0],
            fog_col: [fogc[0], fogc[1], fogc[2], 0.0],
            fog: [env.fog_start, env.fog_end, fx.jitter, fx.affine],
            screen: [size[0] as f32, size[1] as f32, 1.0 / size[0] as f32, 1.0 / size[1] as f32],
            sky_top: [skyt[0], skyt[1], skyt[2], 0.0],
            sky_bot: [skyb[0], skyb[1], skyb[2], 0.0],
            lpos,
            lcol,
            nlights: [lights.len() as u32, 0, 0, 0],
            look: [look.smooth_light.clamp(0.0, 1.0), look.smooth_tex.clamp(0.0, 1.0), look.shine.max(0.0), look.tonemap.clamp(0.0, 1.0)],
            look2: [look.shadow_soft.clamp(0.0, 1.0), 0.0, 0.0, 0.0],
        };
        queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&g));

        let mut stats = RenderStats { instances: total as u32, culled, game_size: size, ..Default::default() };

        // ---- shadow pass
        if shadows {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.shadow);
            pass.set_bind_group(0, &self.shadow_bg, &[]);
            pass.set_vertex_buffer(1, self.instance_buf.slice(..));
            for &(key, start, count) in &batches[..n_opaque_batches] {
                let Some(Some(gm)) = self.gpu_meshes.get((key >> 32) as usize) else { continue };
                pass.set_vertex_buffer(0, gm.vb.slice(..));
                pass.set_index_buffer(gm.ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..gm.count, 0, start..start + count);
                stats.draw_calls += 1;
            }
        }

        // ---- main pass
        let t = self.target.as_ref().unwrap();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.color_view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.globals_bg, &[]);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_vertex_buffer(1, self.instance_buf.slice(..));
            for (bi, &(key, start, count)) in batches.iter().enumerate() {
                let blend = bi >= n_opaque_batches;
                let pipe = if blend { &self.scene_blend } else { &self.scene };
                let Some(Some(gm)) = self.gpu_meshes.get((key >> 32) as usize) else { continue };
                let Some(Some(tb)) = self.gpu_tex.get((key & 0xffff_ffff) as usize) else { continue };
                pass.set_pipeline(pipe);
                pass.set_bind_group(1, tb, &[]);
                pass.set_vertex_buffer(0, gm.vb.slice(..));
                pass.set_index_buffer(gm.ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..gm.count, 0, start..start + count);
                stats.draw_calls += 1;
                stats.triangles += (gm.count / 3) as u64 * count as u64;
            }
        }

        // ---- HUD into its own low-res layer (composited in the post pass)
        let hud_view = t.hud_view.clone();
        self.hud.render(device, queue, encoder, &hud_view, size, hud);

        // ---- post
        let mut colors = [[0.0f32; 4]; 32];
        let mut lab = [[0.0f32; 4]; 32];
        let pal: &[[f32; 3]] = if fx.palette == "none" { &[] } else { &fx.palette_colors };
        for (i, c) in pal.iter().take(32).enumerate() {
            colors[i] = [c[0], c[1], c[2], 1.0];
            let o = oklab(*c);
            lab[i] = [o[0], o[1], o[2], 1.0];
        }
        let post = PostRaw {
            src: [size[0] as f32, size[1] as f32, out_size[0] as f32, out_size[1] as f32],
            fx: [fx.dither, fx.levels as f32, fx.scanlines, fx.vignette],
            pal: [pal.len().min(32) as u32, 0, 0, 0],
            fx2: [fx.palette_strength, fx.saturation, fx.contrast, 0.0],
            colors,
            lab,
        };
        queue.write_buffer(&self.post_buf, 0, bytemuck::bytes_of(&post));
        self.post_pipe(device, out_format);
        let pipe = &self.post_pipes[&out_format];
        let t = self.target.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: out_view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &t.post_bg, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        let _ = &t.color;
        self.stats = stats;
    }
}
