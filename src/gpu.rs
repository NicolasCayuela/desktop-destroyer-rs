//! wgpu renderer: persistent damage canvases, lit composite, particles, ray-marched tools and UI.

use crate::sim::TOOLS;
use bytemuck::{Pod, Zeroable};
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};
use wgpu::util::DeviceExt;

/// One quad. The meaning of the three vectors is documented in each shader.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, Pod, Zeroable)]
pub struct Inst {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, Pod, Zeroable)]
pub struct Light {
    pub p: [f32; 4],
    pub c: [f32; 4],
}

pub const MAX_LIGHTS: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    res: [f32; 2],
    u: f32,
    time: f32,
    n_lights: f32,
    pad: f32,
    shake: [f32; 2],
    warp: [f32; 4],
    view: [f32; 4],
    lights: [Light; MAX_LIGHTS],
}

/// RGBA8 image, top row first.
#[derive(Clone)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// Everything needed to draw one frame.
#[derive(Default)]
pub struct Frame {
    pub time: f32,
    pub unit: f32,
    /// Multiplier applied to heat and wetness this frame.
    pub cooling: f32,
    pub decals: Vec<Inst>,
    pub particles: Vec<Inst>,
    pub lights: Vec<Light>,
    pub shake: [f32; 2],
    /// Centre x, y and radius in pixels, then 1 = black hole or 2 = magnet.
    pub warp: [f32; 4],
    /// Rectangles (x, y, w, h) whose heat and wetness must fade.
    pub fading: Vec<[u32; 4]>,
    /// Rectangles whose lighting is out of date.
    pub relight: Vec<[u32; 4]>,
    /// Drawn before `tools`.
    pub ui: Vec<Inst>,
    /// (tool index, instance)
    pub tools: Vec<(usize, Inst)>,
    /// The tool in hand, cached between frames.
    pub held: Option<(usize, Inst)>,
    /// Redraw the cached tool in this many slices, one per frame.
    pub slices: u32,
    /// Menu icons, drawn once into a sheet covering `icon_area` and then copied.
    pub icons: Vec<(usize, Inst)>,
    pub icon_area: [f32; 4],
    pub icon_key: u32,
    /// Optional custom destination/UV quad for blitting the icon sheet (used for scrolling).
    pub icon_quad: Option<Inst>,
    /// Drawn after `tools`.
    pub ui_top: Vec<Inst>,
    /// Skip the damaged screen (used by the title window).
    pub ui_only: bool,
}

/// The tool in hand is the costliest thing on screen, so it is ray marched into a texture
/// slice by slice, while the finished picture follows the mouse at full frame rate.
struct Held {
    size: u32,
    views: [wgpu::TextureView; 2],
    binds: [wgpu::BindGroup; 2],
    /// Pose being drawn into `views[1 - front]`, its rectangle in pixels and the next slice.
    work: Option<(usize, Inst, [f32; 4], u32)>,
    front: usize,
    /// Tool, cursor and rectangle of the finished picture.
    done: Option<(usize, Inst, [f32; 4])>,
}

/// Menu icons already drawn, one bit per tool.
struct Sheet {
    key: u32,
    area: [f32; 4],
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    ready: u128,
}

/// One pipeline per tool. Drivers need a while to compile them, so threads do it
/// in the background, starting with the tool the player is asking for.
struct ToolShaders {
    device: wgpu::Device,
    layout: wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    samples: u32,
    ready: [OnceLock<wgpu::RenderPipeline>; TOOLS],
    wanted: AtomicUsize,
    /// Tools taken by a background thread, one bit each (up to 128 tools).
    claimed: [AtomicU64; 2],
}

impl ToolShaders {
    fn get(&self, tool: usize) -> &wgpu::RenderPipeline {
        self.ready[tool].get_or_init(|| {
            let m = module(
                &self.device,
                &tool_source(include_str!("shaders/tool.wgsl"), tool),
                &format!("const TOOL: i32 = {tool};\nconst SS: i32 = {};\n", self.samples),
            );
            let target = wgpu::ColorTargetState {
                format: self.format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            };
            pipeline(&self.device, &self.layout, &m, "vs", "fs", true, &[Some(target)])
        })
    }
    fn is_free(&self, i: usize) -> bool {
        (self.claimed[i / 64].load(Ordering::Relaxed) >> (i % 64)) & 1 == 0
    }
    fn compile_all(&self) {
        let mut order: Vec<usize> = crate::game::TAB_TOOLS.iter().flat_map(|t| t.iter().copied()).collect();
        order.push(crate::sim::BOWLING_PIN);
        loop {
            let wanted = Some(self.wanted.load(Ordering::Relaxed)).filter(|&i| i < TOOLS && self.is_free(i));
            let Some(next) = wanted.or_else(|| order.iter().copied().find(|&i| self.is_free(i))) else { return };
            let bit = 1u64 << (next % 64);
            if self.claimed[next / 64].fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                self.get(next);
            }
        }
    }
}

/// Pixel rectangle (x, y, w, h) covered by a tool instance.
fn tool_rect(i: &Inst) -> [f32; 4] {
    let (x0, y0) = ((i.a[0] + i.c[0] * i.a[2]).floor(), (i.a[1] - i.c[3] * i.a[2]).floor());
    [x0, y0, ((i.c[2] - i.c[0]) * i.a[2]).ceil() + 1.0, ((i.c[3] - i.c[1]) * i.a[2]).ceil() + 1.0]
}

struct HeldSlice {
    tool: usize,
    pose: Inst,
    area: [f32; 4],
    clear: bool,
    y: (u32, u32),
    target: usize,
}

struct Canvas {
    size: (u32, u32),
    albedo: wgpu::TextureView,
    surf: wgpu::TextureView,
    /// Lit screen, kept between frames.
    lit: wgpu::TextureView,
    fresh: bool,
    copy_bg: wgpu::BindGroup,
    paint_bg: wgpu::BindGroup,
    view_bg: wgpu::BindGroup,
    ui_bg: wgpu::BindGroup,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_name: String,
    layout: wgpu::BindGroupLayout,
    globals: wgpu::Buffer,
    sampler: wgpu::Sampler,
    instances: wgpu::Buffer,
    capacity: usize,
    p_decal: wgpu::RenderPipeline,
    p_cool: wgpu::RenderPipeline,
    p_scene: wgpu::RenderPipeline,
    p_copy: wgpu::RenderPipeline,
    p_shadow: wgpu::RenderPipeline,
    p_part: wgpu::RenderPipeline,
    tools: Arc<ToolShaders>,
    /// Wait for missing pipelines instead of drawing without them.
    blocking: bool,
    /// Something was left out of the last frame.
    pub incomplete: bool,
    /// The toolbar and the menu each keep their icons.
    sheets: Vec<Sheet>,
    format: wgpu::TextureFormat,
    p_ui: wgpu::RenderPipeline,
    atlas: wgpu::TextureView,
    panel: wgpu::TextureView,
    dummy: wgpu::TextureView,
    canvas: Canvas,
    /// Globals seen by the off-screen tool pass.
    held_globals: wgpu::Buffer,
    held_bg: wgpu::BindGroup,
    held: Option<Held>,
    /// Off-screen target reused by the headless modes.
    scratch: Option<((u32, u32), wgpu::TextureView)>,
    /// Hybrid .glb 3D mesh renderer for custom models in `models/<tool>.glb`.
    meshes: crate::mesh::MeshRenderer,
    /// Depth buffer reused for .glb 3D mesh rendering.
    depth: Option<((u32, u32), wgpu::TextureView)>,
}

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SURF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Vulkan alone when it is there: loading a second graphics API costs memory.
pub fn instance() -> wgpu::Instance {
    let with = |backends| wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
    let vulkan = with(wgpu::Backends::VULKAN);
    if vulkan.enumerate_adapters(wgpu::Backends::VULKAN).is_empty() { with(wgpu::Backends::PRIMARY) } else { vulkan }
}

impl Gpu {
    pub fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface>,
        format: impl FnOnce(&wgpu::Adapter) -> wgpu::TextureFormat,
        atlas: &Image,
        samples: Option<u32>,
        blocking: bool,
    ) -> Result<Self, String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
        }))
        .ok_or("no compatible GPU found")?;
        let info = adapter.get_info();
        let format = format(&adapter);
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .map_err(|e| e.to_string())?;
        let ss = samples.unwrap_or(if info.device_type == wgpu::DeviceType::DiscreteGpu { 4 } else { 2 });

        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex(2),
                tex(3),
                tex(4),
                tex(5),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let make = |m: &wgpu::ShaderModule, vs: &str, fs: &str, inst: bool, targets: &[Option<wgpu::ColorTargetState>]| {
            pipeline(&device, &pl, m, vs, fs, inst, targets)
        };
        let target = |format, blend, write_mask| Some(wgpu::ColorTargetState { format, blend, write_mask });
        let all = wgpu::ColorWrites::ALL;
        let premul = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let over = Some(wgpu::BlendState::ALPHA_BLENDING);
        let keep = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::Constant,
            operation: wgpu::BlendOperation::Add,
        };
        let decal = module(&device, include_str!("shaders/decal.wgsl"), "");
        let scene = module(&device, include_str!("shaders/scene.wgsl"), "");
        let part = module(&device, include_str!("shaders/particle.wgsl"), "");
        let ui = module(&device, include_str!("shaders/ui.wgsl"), "");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let meshes = crate::mesh::MeshRenderer::new(&device, &queue, &sampler, format, &crate::demo::NAMES);
        let claimed = [AtomicU64::new(0), AtomicU64::new(0)];
        // Skip compiling unused WGSL ray-marching pipelines for tools overridden by local .glb meshes!
        for t in 0..TOOLS {
            if meshes.has(t) {
                claimed[t / 64].fetch_or(1u64 << (t % 64), Ordering::Relaxed);
            }
        }
        let tools = Arc::new(ToolShaders {
            device: device.clone(),
            layout: pl.clone(),
            format,
            samples: ss,
            ready: std::array::from_fn(|_| OnceLock::new()),
            wanted: AtomicUsize::new(0),
            claimed,
        });
        if !blocking {
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
            for _ in 0..(cores * 2 / 3).clamp(3, 8) {
                let t = tools.clone();
                std::thread::spawn(move || t.compile_all());
            }
        }
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let capacity = 4096;
        let instances = Self::instance_buffer(&device, capacity);
        let blank = Image { w: 1, h: 1, px: vec![0; 4] };
        let atlas = upload(&device, &queue, atlas);
        let panel = upload(&device, &queue, &blank);
        let dummy = upload(&device, &queue, &blank);
        let held_globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let held_bg = bind(&device, &layout, &held_globals, &sampler, [&dummy; 4]);
        let canvas = Self::make_canvas(&device, &queue, &layout, &globals, &sampler, &atlas, &panel, &dummy, &blank);
        Ok(Self {
            p_decal: make(&decal, "vs", "fs", true, &[target(COLOR, over, all), target(SURF, over, all)]),
            p_cool: make(
                &decal,
                "vs_full",
                "fs_cool",
                false,
                &[target(SURF, Some(wgpu::BlendState { color: keep, alpha: keep }), wgpu::ColorWrites::BLUE)],
            ),
            p_scene: make(&scene, "vs", "fs", false, &[target(COLOR, None, all)]),
            p_copy: make(&scene, "vs", "fs_copy", false, &[target(format, None, all)]),
            p_shadow: make(&part, "vs_shadow", "fs_shadow", true, &[target(format, premul, all)]),
            p_part: make(&part, "vs", "fs", true, &[target(format, premul, all)]),
            p_ui: make(&ui, "vs", "fs", true, &[target(format, premul, all)]),
            tools,
            blocking,
            incomplete: false,
            sheets: Vec::new(),
            format,
            adapter_name: format!("{} ({:?})", info.name, info.backend),
            device,
            queue,
            layout,
            globals,
            sampler,
            instances,
            capacity,
            atlas,
            panel,
            dummy,
            canvas,
            held_globals,
            held_bg,
            held: None,
            scratch: None,
            meshes,
            depth: None,
        })
    }

    fn instance_buffer(device: &wgpu::Device, n: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (n * size_of::<Inst>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn make_canvas(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        globals: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        atlas: &wgpu::TextureView,
        panel: &wgpu::TextureView,
        dummy: &wgpu::TextureView,
        img: &Image,
    ) -> Canvas {
        let source = upload_texture(device, queue, img);
        let mut enc = device.create_command_encoder(&Default::default());
        let mut twin = || {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: source.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: COLOR,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            enc.copy_texture_to_texture(source.as_image_copy(), t.as_image_copy(), source.size());
            t.create_view(&Default::default())
        };
        let (albedo, lit) = (twin(), twin());
        queue.submit([enc.finish()]);
        let original = source.create_view(&Default::default());
        let surf = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("relief"),
                size: wgpu::Extent3d { width: img.w, height: img.h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SURF,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let bind = |a, s, x| bind(device, layout, globals, sampler, [a, s, &original, x]);
        Canvas {
            size: (img.w, img.h),
            paint_bg: bind(dummy, dummy, atlas),
            view_bg: bind(&albedo, &surf, atlas),
            ui_bg: bind(dummy, dummy, panel),
            copy_bg: bind(&lit, dummy, atlas),
            albedo,
            surf,
            lit,
            fresh: true,
        }
    }

    /// Replace the screen being destroyed with a fresh picture.
    pub fn set_desktop(&mut self, img: &Image) {
        self.canvas = Self::make_canvas(
            &self.device, &self.queue, &self.layout, &self.globals, &self.sampler, &self.atlas, &self.panel, &self.dummy, img,
        );
        self.held_bg = bind(
            &self.device,
            &self.layout,
            &self.held_globals,
            &self.sampler,
            [&self.canvas.albedo, &self.canvas.surf, &self.dummy, &self.atlas],
        );
        self.held = None;
        // Keep the title screen's 80-icon sheet (key 300) cached in VRAM so Esc returns instantaneously!
        self.sheets.retain(|s| s.key == 300);
    }

    /// Replace the UI texture and rebind it immediately so switching tabs keeps the damaged desktop.
    pub fn set_panel(&mut self, img: &Image) {
        self.panel = upload(&self.device, &self.queue, img);
        self.canvas.ui_bg = bind(&self.device, &self.layout, &self.globals, &self.sampler, [&self.dummy, &self.dummy, &self.dummy, &self.panel]);
    }

    /// Choose what to ray march this frame. Returns the slice to draw, and the quad to show.
    fn plan_held(&mut self, f: &Frame) -> Option<(HeldSlice, Inst)> {
        let (tool, inst) = f.held?;
        self.tools.wanted.store(tool, Ordering::Relaxed);
        if !self.available(tool) {
            self.incomplete = true;
            return None;
        }
        let rect = tool_rect(&inst);
        let need = rect[2].max(rect[3]) as u32;
        if self.held.as_ref().is_none_or(|h| h.size < need) {
            let size = need.next_multiple_of(128);
            let views = [self.target((size, size), self.format), self.target((size, size), self.format)].map(|t| t.create_view(&Default::default()));
            let binds = [0, 1].map(|i| {
                bind(&self.device, &self.layout, &self.globals, &self.sampler, [&self.dummy, &self.dummy, &self.dummy, &views[i]])
            });
            self.held = Some(Held { size, views, binds, work: None, front: 0, done: None });
        }
        let h = self.held.as_mut()?;
        // a freshly picked tool must appear at once
        let stale = h.done.is_none_or(|d| d.0 != tool);
        // at rest only its reflections change, which a slower refresh hides well
        let resting = h.done.is_some_and(|d| d.1.b == inst.b);
        let slices = if stale { 1 } else { f.slices.max(1) * if resting { 3 } else { 1 } };
        if stale {
            h.work = None;
        }
        let (tool, pose, area, k) = h.work.take().unwrap_or((tool, inst, rect, 0));
        let k = k.min(slices - 1);
        let (y0, y1) = ((area[3] * k as f32 / slices as f32) as u32, (area[3] * (k + 1) as f32 / slices as f32) as u32);
        let slice = HeldSlice { tool, pose, area, clear: k == 0, y: (y0, y1), target: 1 - h.front };
        if k + 1 == slices {
            h.front = 1 - h.front;
            h.done = Some((tool, pose, area));
        } else {
            h.work = Some((tool, pose, area, k + 1));
        }
        let (_, at, r) = h.done?;
        let s = h.size as f32;
        let quad = Inst {
            a: [r[0] + inst.a[0] - at.a[0], r[1] + inst.a[1] - at.a[1], r[2], r[3]],
            b: [0.0, 0.0, r[2] / s, r[3] / s],
            c: [1.0, 0.0, 0.0, 0.0],
        };
        Some((slice, quad))
    }

    /// Compile the pipeline of a tool and return the seconds it took.
    pub fn compile(&self, tool: usize) -> f32 {
        let start = std::time::Instant::now();
        self.tools.get(tool);
        start.elapsed().as_secs_f32()
    }
    fn depth_view(&mut self, size: (u32, u32)) -> wgpu::TextureView {
        if self.depth.as_ref().is_none_or(|(s, _)| *s != size) {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("mesh_depth"),
                size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth = Some((size, tex.create_view(&Default::default())));
        }
        self.depth.as_ref().unwrap().1.clone()
    }

    fn available(&self, tool: usize) -> bool {
        self.blocking || self.meshes.has(tool) || self.tools.ready[tool].get().is_some()
    }

    /// Draw the missing menu icons, as far as their pipelines are ready.
    fn draw_icons(&mut self, f: &Frame, g: &Globals) {
        let (k, a) = (f.icon_key, f.icon_area);
        if self.sheets.iter().all(|s| s.key != k || s.area != a) {
            let view = self.target((a[2] as u32, a[3] as u32), self.format).create_view(&Default::default());
            let bind = bind(&self.device, &self.layout, &self.globals, &self.sampler, [&self.dummy, &self.dummy, &self.dummy, &view]);
            self.sheets.push(Sheet { key: k, area: a, view, bind, ready: 0 });
        }
        let Some(sheet) = self.sheets.iter().find(|s| s.key == k && s.area == a) else { return };
        // Allocation-free fast path once all icons for this sheet are cached in VRAM
        if f.icons.iter().all(|(t, _)| (sheet.ready >> *t) & 1 != 0) {
            return;
        }
        let missing: Vec<_> = f.icons.iter().filter(|(t, _)| (sheet.ready >> *t) & 1 == 0).collect();
        let todo: Vec<_> = missing.iter().filter(|(t, _)| self.available(*t)).collect();
        self.incomplete |= todo.len() < missing.len();
        if todo.is_empty() {
            return;
        }
        let g = Globals { view: a, ..*g };
        let globals = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&g),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let data: Vec<Inst> = todo.iter().map(|(_, i)| *i).collect();
        let instances = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&data),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let bg = bind(&self.device, &self.layout, &globals, &self.sampler, [&self.canvas.albedo, &self.canvas.surf, &self.dummy, &self.atlas]);
        let mut enc = self.device.create_command_encoder(&Default::default());
        let load = if sheet.ready == 0 { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
        let sdf_todo: Vec<_> = todo.iter().enumerate().filter(|(_, (t, _))| !self.meshes.has(*t)).collect();
        let mesh_todo: Vec<_> = todo.iter().filter(|(t, _)| self.meshes.has(*t)).collect();
        if !sdf_todo.is_empty() || sheet.ready == 0 {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &sheet.view,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            p.set_bind_group(0, &bg, &[]);
            p.set_vertex_buffer(0, instances.slice(..));
            for (i, (t, _)) in &sdf_todo {
                p.set_pipeline(self.tools.get(*t));
                p.draw(0..4, *i as u32..*i as u32 + 1);
            }
        }
        if !mesh_todo.is_empty() {
            let dtex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("icon_mesh_depth"),
                size: wgpu::Extent3d { width: (a[2] as u32).max(1), height: (a[3] as u32).max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let dv = dtex.create_view(&Default::default());
            for (t, inst) in &mesh_todo {
                let (fit_a, rect) = crate::game::glb_icon_fit(*t, inst);
                let sx = (rect[0] - a[0]).max(0.0).floor() as u32;
                let sy = (rect[1] - a[1]).max(0.0).floor() as u32;
                let sw = (rect[2].ceil() as u32).min((a[2] as u32).saturating_sub(sx)).max(1);
                let sh = (rect[3].ceil() as u32).min((a[3] as u32).saturating_sub(sy)).max(1);
                self.meshes.draw(&self.device, &mut enc, &sheet.view, &dv, *t, fit_a, inst.b, a, false, Some([sx, sy, sw, sh]));
            }
        }
        self.queue.submit([enc.finish()]);
        let done = todo.iter().fold(0u128, |m, (t, _)| m | (1u128 << *t));
        if let Some(s) = self.sheets.iter_mut().find(|s| s.key == k && s.area == a) {
            s.ready |= done;
        }
    }

    pub fn render(&mut self, view: &wgpu::TextureView, size: (u32, u32), f: &Frame) {
        let mut lights = [Light::default(); MAX_LIGHTS];
        let n = f.lights.len().min(MAX_LIGHTS);
        lights[..n].copy_from_slice(&f.lights[..n]);
        let mut g = Globals {
            res: [size.0 as f32, size.1 as f32],
            u: f.unit,
            time: f.time,
            n_lights: n as f32,
            pad: 0.0,
            shake: f.shake,
            warp: f.warp,
            view: [0.0, 0.0, size.0 as f32, size.1 as f32],
            lights,
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        self.incomplete = false;
        if !f.icons.is_empty() {
            self.draw_icons(f, &g);
        }
        let mesh_held = f.held.filter(|(t, _)| self.meshes.has(*t));
        let held = if mesh_held.is_some() { None } else { self.plan_held(f) };
        if let Some((s, _)) = &held {
            let side = self.held.as_ref().map_or(1.0, |h| h.size as f32);
            g.view = [s.area[0], s.area[1], side, side];
            self.queue.write_buffer(&self.held_globals, 0, bytemuck::bytes_of(&g));
        }

        let mut all: Vec<Inst> = Vec::with_capacity(f.decals.len() + f.particles.len() + 64);
        let mut push = |s: &[Inst]| {
            let start = all.len() as u32;
            all.extend_from_slice(s);
            start..all.len() as u32
        };
        let decals = push(&f.decals);
        let parts = push(&f.particles);
        let ui = push(&f.ui);
        let shown = f.tools.iter().filter(|(k, _)| self.available(*k)).count();
        self.incomplete |= shown < f.tools.len();
        let icon_quad = (!f.icons.is_empty()).then(|| {
            let q = f.icon_quad.unwrap_or(Inst { a: f.icon_area, b: [0.0, 0.0, 1.0, 1.0], c: [1.0, 0.0, 0.0, 0.0] });
            push(&[q])
        });
        let tools: Vec<_> = f
            .tools
            .iter()
            .filter(|(k, _)| self.available(*k) && !self.meshes.has(*k))
            .map(|(k, i)| (*k, push(std::slice::from_ref(i))))
            .collect();
        let mesh_tools: Vec<_> = f.tools.iter().copied().filter(|(k, _)| self.meshes.has(*k)).collect();
        let slice = held.as_ref().map(|(s, _)| push(&[s.pose]));
        let held_quad = held.as_ref().map(|(_, q)| push(&[*q]));
        let top = push(&f.ui_top);
        if all.len() > self.capacity {
            self.capacity = all.len().next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.capacity);
        }
        if !all.is_empty() {
            self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&all));
        }

        let mut enc = self.device.create_command_encoder(&Default::default());
        fn load(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })
        }
        // The canvas always keeps the size of the captured screen.
        if !f.ui_only {
            if !f.fading.is_empty() {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[load(&self.canvas.surf)],
                    ..Default::default()
                });
                let k = f.cooling as f64;
                p.set_pipeline(&self.p_cool);
                p.set_bind_group(0, &self.canvas.paint_bg, &[]);
                p.set_blend_constant(wgpu::Color { r: k, g: k, b: k, a: k });
                for r in &f.fading {
                    p.set_scissor_rect(r[0], r[1], r[2], r[3]);
                    p.draw(0..4, 0..1);
                }
            }
            if !decals.is_empty() && self.canvas.size == size {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[load(&self.canvas.albedo), load(&self.canvas.surf)],
                    ..Default::default()
                });
                p.set_pipeline(&self.p_decal);
                p.set_bind_group(0, &self.canvas.paint_bg, &[]);
                p.set_vertex_buffer(0, self.instances.slice(..));
                p.draw(0..4, decals);
            }
            let whole = [[0, 0, self.canvas.size.0, self.canvas.size.1]];
            let relight = if self.canvas.fresh { &whole[..] } else { &f.relight[..] };
            if !relight.is_empty() && self.canvas.size == size {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[load(&self.canvas.lit)],
                    ..Default::default()
                });
                p.set_pipeline(&self.p_scene);
                p.set_bind_group(0, &self.canvas.view_bg, &[]);
                for r in relight {
                    p.set_scissor_rect(r[0], r[1], r[2], r[3]);
                    p.draw(0..4, 0..1);
                }
                drop(p);
                self.canvas.fresh = false;
            }
        }
        if let (Some((s, _)), Some(r), Some(h)) = (&held, slice, &self.held) {
            let ops = if s.clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &h.views[s.target],
                    resolve_target: None,
                    ops: wgpu::Operations { load: ops, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            p.set_pipeline(self.tools.get(s.tool));
            p.set_bind_group(0, &self.held_bg, &[]);
            p.set_vertex_buffer(0, self.instances.slice(..));
            p.set_scissor_rect(0, s.y.0, h.size, s.y.1 - s.y.0);
            p.draw(0..4, r);
        }
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            p.set_vertex_buffer(0, self.instances.slice(..));
            p.set_bind_group(0, &self.canvas.view_bg, &[]);
            if !f.ui_only {
                p.set_pipeline(&self.p_copy);
                p.set_bind_group(0, &self.canvas.copy_bg, &[]);
                p.draw(0..4, 0..1);
                p.set_bind_group(0, &self.canvas.view_bg, &[]);
                if !parts.is_empty() {
                    p.set_pipeline(&self.p_shadow);
                    p.draw(0..4, parts.clone());
                    p.set_pipeline(&self.p_part);
                    p.draw(0..4, parts);
                }
            }
            if !ui.is_empty() {
                p.set_pipeline(&self.p_ui);
                p.set_bind_group(0, &self.canvas.ui_bg, &[]);
                p.draw(0..4, ui);
                p.set_bind_group(0, &self.canvas.view_bg, &[]);
            }
            if let (Some(q), Some(s)) = (&icon_quad, self.sheets.iter().find(|s| s.key == f.icon_key && s.area == f.icon_area)) {
                p.set_pipeline(&self.p_ui);
                p.set_bind_group(0, &s.bind, &[]);
                p.draw(0..4, q.clone());
                p.set_bind_group(0, &self.canvas.view_bg, &[]);
            }
            for (k, r) in &tools {
                p.set_pipeline(self.tools.get(*k));
                p.draw(0..4, r.clone());
            }
            if let (Some(q), Some(h)) = (&held_quad, &self.held) {
                p.set_pipeline(&self.p_ui);
                p.set_bind_group(0, &h.binds[h.front], &[]);
                p.draw(0..4, q.clone());
                p.set_bind_group(0, &self.canvas.view_bg, &[]);
            }
        }
        // Pass 2: GLB 3D meshes render BEFORE ui_top so overlays/borders/tooltips always stay on top
        if !mesh_tools.is_empty() || mesh_held.is_some() {
            let dv = self.depth_view(size);
            let sv = [0.0, 0.0, size.0 as f32, size.1 as f32];
            for (k, inst) in &mesh_tools {
                let a = if inst.a[3] > 0.5 { crate::game::glb_icon_fit(*k, inst).0 } else { inst.a };
                self.meshes.draw(&self.device, &mut enc, view, &dv, *k, a, inst.b, sv, false, None);
            }
            if let Some((k, inst)) = mesh_held {
                self.meshes.draw(&self.device, &mut enc, view, &dv, k, inst.a, inst.b, sv, false, None);
            }
        }
        // Pass 3: Top UI overlays (toolbar highlights, tooltips, sticky header, Esc banner)
        if !top.is_empty() {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[load(view)],
                ..Default::default()
            });
            p.set_vertex_buffer(0, self.instances.slice(..));
            p.set_pipeline(&self.p_ui);
            p.set_bind_group(0, &self.canvas.ui_bg, &[]);
            p.draw(0..4, top);
        }
        self.queue.submit([enc.finish()]);
    }

    fn target(&self, size: (u32, u32), format: wgpu::TextureFormat) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    /// Advance by one frame without looking at the result, and wait for the GPU.
    pub fn render_blind(&mut self, size: (u32, u32), f: &Frame) {
        let view = match self.scratch.take() {
            Some((s, v)) if s == size => v,
            _ => self.target(size, COLOR).create_view(&Default::default()),
        };
        self.render(&view, size, f);
        self.scratch = Some((size, view));
        self.device.poll(wgpu::Maintain::Wait);
    }

    /// Render into memory; used by the headless demo.
    pub fn render_image(&mut self, size: (u32, u32), f: &Frame) -> Image {
        let tex = self.target(size, COLOR);
        self.render(&tex.create_view(&Default::default()), size, f);
        let stride = (size.0 * 4).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (stride * size.1) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
            },
            tex.size(),
        );
        self.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("readback failed"));
        self.device.poll(wgpu::Maintain::Wait);
        let data = buf.slice(..).get_mapped_range();
        let px = data.chunks(stride as usize).flat_map(|row| row[..size.0 as usize * 4].iter().copied()).collect();
        Image { w: size.0, h: size.1, px }
    }
}

/// Keep only the model of one tool, and the materials it mentions.
fn tool_source(src: &str, tool: usize) -> String {
    let mut used = String::new();
    let mut out = String::with_capacity(src.len());
    let (mut in_map, mut in_material, mut keep) = (false, false, true);
    for line in src.lines() {
        if line.starts_with("fn ") {
            (in_map, in_material) = (line.starts_with("fn map("), line.starts_with("fn material("));
        }
        if in_map {
            let branch = line.strip_prefix("    } else if (TOOL == ").or(line.strip_prefix("    if (TOOL == "));
            if let Some((n, _)) = branch.and_then(|b| b.split_once(')')) {
                keep = n.parse() == Ok(tool);
                continue;
            } else if line.starts_with("    } else {") {
                keep = tool == crate::sim::WASH;
                continue;
            } else if line == "    }" {
                keep = true;
                continue;
            } else if keep {
                used.push_str(line);
            }
        }
        if in_material && let Some((n, _)) = line.strip_prefix("        case ").and_then(|c| c.split_once(':')) {
            // material numbers are always written as float literals
            keep = used.split(|c: char| !c.is_ascii_digit() && c != '.').any(|w| w.strip_suffix(".0") == Some(n));
        }
        if in_material && line.starts_with("        default") {
            keep = true;
        }
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn module(device: &wgpu::Device, src: &str, prefix: &str) -> wgpu::ShaderModule {
    let code = format!("{prefix}{}\n{src}", include_str!("shaders/common.wgsl"));
    let desc = wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(code.into()) };
    // SAFETY: the shaders are our own, index only constant arrays within bounds, and all their loops end.
    unsafe { device.create_shader_module_trusted(desc, wgpu::ShaderRuntimeChecks::unchecked()) }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    m: &wgpu::ShaderModule,
    vs: &str,
    fs: &str,
    inst: bool,
    targets: &[Option<wgpu::ColorTargetState>],
) -> wgpu::RenderPipeline {
    let vb = [wgpu::VertexBufferLayout {
        array_stride: size_of::<Inst>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
    }];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: m,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers: if inst { &vb } else { &[] },
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: m,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets,
        }),
        multiview: None,
        cache: None,
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    t: [&wgpu::TextureView; 4],
) -> wgpu::BindGroup {
    let entries = [
        wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(t[0]) },
        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(t[1]) },
        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(t[2]) },
        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(t[3]) },
    ];
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, img: &Image) -> wgpu::TextureView {
    upload_texture(device, queue, img).create_view(&Default::default())
}
fn upload_texture(device: &wgpu::Device, queue: &wgpu::Queue, img: &Image) -> wgpu::Texture {
    device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: img.w, height: img.h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: COLOR,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &img.px,
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shader_is_valid() {
        let common = include_str!("shaders/common.wgsl");
        let check = |name: &str, src: String| {
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&m)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        };
        for (name, src) in [
            ("decal", include_str!("shaders/decal.wgsl")),
            ("scene", include_str!("shaders/scene.wgsl")),
            ("particle", include_str!("shaders/particle.wgsl")),
            ("ui", include_str!("shaders/ui.wgsl")),
        ] {
            check(name, format!("{common}\n{src}"));
        }
        check("mesh", include_str!("shaders/mesh.wgsl").to_string());
        for tool in 0..TOOLS {
            let src = tool_source(include_str!("shaders/tool.wgsl"), tool);
            assert!(!src.contains("TOOL == 0)") && src.contains("default: {}"), "layout of tool.wgsl changed");
            check(&format!("tool {tool}"), format!("const TOOL: i32 = {tool};\nconst SS: i32 = 2;\n{common}\n{src}"));
        }
    }
}
