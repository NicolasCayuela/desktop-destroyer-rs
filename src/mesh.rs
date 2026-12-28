//! Hybrid .glb / .gltf 3D mesh loader with multi-material/multi-texture PBR,
//! 64-bone skeletal skinning, and keyframe animation playback.

use bytemuck::{Pod, Zeroable};
use std::ops::Range;
use std::path::{Path, PathBuf};
use wgpu::util::DeviceExt;

const MAX_BONES: usize = 128;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
    pub col: [f32; 4],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MeshUni {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub view: [f32; 4],
    pub base_color: [f32; 4],
    pub emissive: [f32; 4],
}

type Mat4 = [[f32; 4]; 4];

const ID_MAT: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

struct NodePose {
    parent: Option<usize>,
    t: [f32; 3],
    r: [f32; 4],
    s: [f32; 3],
}

enum ChannelData {
    Trans(Vec<[f32; 3]>),
    Rot(Vec<[f32; 4]>),
    Scale(Vec<[f32; 3]>),
}

struct AnimChannel {
    node: usize,
    times: Vec<f32>,
    data: ChannelData,
}

struct Skeleton {
    nodes: Vec<NodePose>,
    joints: Vec<usize>,
    ibm: Vec<Mat4>,
    channels: Vec<AnimChannel>,
    duration: f32,
    norm_mat: Mat4,
}

struct MeshPart {
    index_range: Range<u32>,
    has_tex: bool,
    emissive: [f32; 3],
    uni: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

pub struct GpuMesh {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    bone_buf: wgpu::Buffer,
    parts: Vec<MeshPart>,
    skel: Option<Skeleton>,
    /// In-game held-tool adjustment (not applied to menu icons): `(scale_mul, offset_x_units, offset_y_units_down)`.
    held_xform: [f32; 3],
}

pub struct MeshRenderer {
    pub pipeline: wgpu::RenderPipeline,
    pub meshes: Vec<Option<GpuMesh>>,
    /// Persistent GPU staging slab reused across all draws in a frame (zero per-frame GPU buffer allocations!).
    stage_buf: wgpu::Buffer,
    stage_cap: u64,
    stage_cursor: u64,
}

impl MeshRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sampler: &wgpu::Sampler,
        format: wgpu::TextureFormat,
        names: &[&str],
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh_bgl"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh_pl"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh_wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/mesh.wgsl").into()),
        });
        let vb = [wgpu::VertexBufferLayout {
            array_stride: size_of::<MeshVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3,
                1 => Float32x3,
                2 => Float32x2,
                3 => Float32x4,
                4 => Uint32x4,
                5 => Float32x4
            ],
        }];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh_pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &vb,
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });

        let gltf_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mesh_repeat_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let _ = sampler;
        let dir = models_dir();
        // Load & decode all local .glb models in parallel across CPU cores!
        let meshes: Vec<Option<GpuMesh>> = std::thread::scope(|s| {
            let jobs: Vec<_> = names
                .iter()
                .map(|name| {
                    let path = dir.join(format!("{name}.glb"));
                    if path.exists() {
                        let sampler_ref = &gltf_sampler;
                        let layout_ref = &layout;
                        Some(s.spawn(move || match load_glb(device, queue, sampler_ref, layout_ref, &path) {
                            Ok(m) => Some(m),
                            Err(e) => {
                                eprintln!("failed to load {}: {e}", path.display());
                                None
                            }
                        }))
                    } else {
                        None
                    }
                })
                .collect();
            jobs.into_iter().map(|j| j.and_then(|h| h.join().ok().flatten())).collect()
        });
        let stage_cap = 256 * 1024u64;
        let stage_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh_stage_slab"),
            size: stage_cap,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline, meshes, stage_buf, stage_cap, stage_cursor: 0 }
    }

    pub fn begin_frame(&mut self) {
        self.stage_cursor = 0;
    }

    fn stage_copy(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        dst: &wgpu::Buffer,
        bytes: &[u8],
    ) {
        let len = bytes.len() as u64;
        let off = (self.stage_cursor + 3) & !3;
        if off + len > self.stage_cap {
            self.stage_cap = (off + len).next_power_of_two().max(self.stage_cap * 2);
            self.stage_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mesh_stage_slab"),
                size: self.stage_cap,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            // Safe fallback for the single frame where the slab grows
            let tmp = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh_grow_tmp"),
                contents: bytes,
                usage: wgpu::BufferUsages::COPY_SRC,
            });
            enc.copy_buffer_to_buffer(&tmp, 0, dst, 0, len);
            self.stage_cursor = off + len;
            return;
        }
        queue.write_buffer(&self.stage_buf, off, bytes);
        enc.copy_buffer_to_buffer(&self.stage_buf, off, dst, 0, len);
        self.stage_cursor = off + len;
    }

    pub fn has(&self, tool: usize) -> bool {
        self.meshes.get(tool).is_some_and(Option::is_some)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        tool: usize,
        a: [f32; 4],
        b: [f32; 4],
        view: [f32; 4],
        clear_color: bool,
        scissor: Option<[u32; 4]>,
    ) {
        let Some(Some(m)) = self.meshes.get(tool) else { return };
        let mut a = a;
        if a[3] < 0.5 {
            // Apply per-model in-game scale & muzzle-alignment offset (leaves menu icons centered!)
            let [sc, ox, oy] = m.held_xform;
            a[0] += ox * a[2];
            a[1] += oy * a[2];
            a[2] *= sc;
        }
        // Compute bones & uniform bytes before mutably borrowing `self` for staging
        let bones_opt = m.skel.as_ref().filter(|sk| sk.duration > 1e-4).map(|sk| eval_skeleton(sk, b[1], a[3] > 0.5));
        let unis: Vec<MeshUni> = m
            .parts
            .iter()
            .map(|part| MeshUni {
                a,
                b,
                view,
                base_color: [1.0, 1.0, 1.0, if part.has_tex { 1.0 } else { 0.0 }],
                emissive: [part.emissive[0], part.emissive[1], part.emissive[2], 1.0],
            })
            .collect();
        // Stage all bytes into the persistent GPU slab (zero per-frame GPU buffer allocations!)
        if let Some(bones) = bones_opt {
            let dst = self.meshes[tool].as_ref().unwrap().bone_buf.clone();
            self.stage_copy(device, queue, enc, &dst, bytemuck::cast_slice(&bones));
        }
        for (pi, uni) in unis.iter().enumerate() {
            let dst = self.meshes[tool].as_ref().unwrap().parts[pi].uni.clone();
            self.stage_copy(device, queue, enc, &dst, bytemuck::bytes_of(uni));
        }
        let m = self.meshes[tool].as_ref().unwrap();
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if clear_color { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if let Some([sx, sy, sw, sh]) = scissor {
            p.set_scissor_rect(sx, sy, sw.max(1), sh.max(1));
        }
        p.set_pipeline(&self.pipeline);
        p.set_vertex_buffer(0, m.vbuf.slice(..));
        p.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
        for part in &m.parts {
            p.set_bind_group(0, &part.bind, &[]);
            p.draw_indexed(part.index_range.clone(), 0, 0..1);
        }
    }
}

#[inline]
fn mat_mul(a: Mat4, b: Mat4) -> Mat4 {
    let mut out = [[0.0; 4]; 4];
    for c in 0..4 {
        let (b0, b1, b2, b3) = (b[c][0], b[c][1], b[c][2], b[c][3]);
        for r in 0..4 {
            out[c][r] = a[0][r] * b0 + a[1][r] * b1 + a[2][r] * b2 + a[3][r] * b3;
        }
    }
    out
}

fn trs_mat(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> Mat4 {
    let [x, y, z, w] = q;
    let (xx, yy, zz) = (x * x, y * y, z * z);
    let (xy, xz, yz, wx, wy, wz) = (x * y, x * z, y * z, w * x, w * y, w * z);
    [
        [(1.0 - 2.0 * (yy + zz)) * s[0], (2.0 * (xy + wz)) * s[0], (2.0 * (xz - wy)) * s[0], 0.0],
        [(2.0 * (xy - wz)) * s[1], (1.0 - 2.0 * (xx + zz)) * s[1], (2.0 * (yz + wx)) * s[1], 0.0],
        [(2.0 * (xz + wy)) * s[2], (2.0 * (yz - wx)) * s[2], (1.0 - 2.0 * (xx + yy)) * s[2], 0.0],
        [t[0], t[1], t[2], 1.0],
    ]
}

fn sample_key(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    if t >= *times.last().unwrap() {
        let last = times.len() - 1;
        return (last, last, 0.0);
    }
    let hi = times.partition_point(|&x| x < t).min(times.len() - 1);
    let lo = hi.saturating_sub(1);
    let dt = (times[hi] - times[lo]).max(1e-6);
    (lo, hi, ((t - times[lo]) / dt).clamp(0.0, 1.0))
}

fn mat_vec(m: Mat4, v: [f32; 3], w: f32) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2] + m[3][0] * w,
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2] + m[3][1] * w,
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2] + m[3][2] * w,
    ]
}

fn slerp(a: [f32; 4], mut b: [f32; 4], f: f32) -> [f32; 4] {
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        b = b.map(|x| -x);
        dot = -dot;
    }
    let q = if dot > 0.9995 {
        [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * f)
    } else {
        let theta = dot.clamp(-1.0, 1.0).acos();
        let s = theta.sin().max(1e-6);
        let wa = ((1.0 - f) * theta).sin() / s;
        let wb = (f * theta).sin() / s;
        [0, 1, 2, 3].map(|k| a[k] * wa + b[k] * wb)
    };
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-6);
    q.map(|x| x / len)
}

fn eval_skeleton_at(skel: &Skeleton, t: f32) -> [Mat4; MAX_BONES] {
    let t = if skel.duration > 1e-4 { t.rem_euclid(skel.duration) } else { 0.0 };
    let mut poses: Vec<([f32; 3], [f32; 4], [f32; 3])> = skel.nodes.iter().map(|n| (n.t, n.r, n.s)).collect();
    for ch in &skel.channels {
        if ch.node >= poses.len() {
            continue;
        }
        let (lo, hi, f) = sample_key(&ch.times, t);
        match &ch.data {
            ChannelData::Trans(v) => {
                let (a, b) = (v[lo], v[hi]);
                poses[ch.node].0 = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f);
            }
            ChannelData::Scale(v) => {
                let (a, b) = (v[lo], v[hi]);
                poses[ch.node].2 = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f);
            }
            ChannelData::Rot(v) => {
                poses[ch.node].1 = slerp(v[lo], v[hi], f);
            }
        }
    }
    let locals: Vec<Mat4> = poses.iter().map(|&(t, r, s)| trs_mat(t, r, s)).collect();
    let mut worlds = vec![None; skel.nodes.len()];
    fn world_of(i: usize, nodes: &[NodePose], locals: &[Mat4], cache: &mut [Option<Mat4>]) -> Mat4 {
        if let Some(m) = cache[i] {
            return m;
        }
        let m = match nodes[i].parent {
            Some(p) => mat_mul(world_of(p, nodes, locals, cache), locals[i]),
            None => locals[i],
        };
        cache[i] = Some(m);
        m
    }
    let mut out = [skel.norm_mat; MAX_BONES];
    for (j, &node_idx) in skel.joints.iter().take(MAX_BONES).enumerate() {
        let w = world_of(node_idx, &skel.nodes, &locals, &mut worlds);
        let ibm = skel.ibm.get(j).copied().unwrap_or(ID_MAT);
        out[j] = mat_mul(skel.norm_mat, mat_mul(w, ibm));
    }
    out
}

fn eval_skeleton(skel: &Skeleton, anim: f32, is_icon: bool) -> [Mat4; MAX_BONES] {
    // Deterministic 1x playback from `anim` (seconds) so multiple instances of the same GLB never speed each other up
    let t = if is_icon { 0.0 } else { anim };
    eval_skeleton_at(skel, t)
}

fn models_dir() -> PathBuf {
    let cwd = PathBuf::from("models");
    if cwd.is_dir() {
        return cwd;
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1).take(4) {
            let cand = anc.join("models");
            if cand.is_dir() {
                return cand;
            }
        }
    }
    cwd
}

fn upload_img(device: &wgpu::Device, queue: &wgpu::Queue, img: Option<&gltf::image::Data>) -> (wgpu::TextureView, bool) {
    let (tw, th, rgba, has_tex) = if let Some(img) = img {
        let px = match img.format {
            gltf::image::Format::R8G8B8A8 => img.pixels.clone(),
            gltf::image::Format::R8G8B8 => img.pixels.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
            _ => vec![255, 255, 255, 255],
        };
        if px.len() == (img.width * img.height * 4) as usize {
            (img.width, img.height, px, true)
        } else {
            (1, 1, vec![255, 255, 255, 255], false)
        }
    } else {
        (1, 1, vec![255, 255, 255, 255], false)
    };
    let tex = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("mesh_tex"),
            size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &rgba,
    );
    (tex.create_view(&Default::default()), has_tex)
}

fn rot_euler_deg(rx: f32, ry: f32, rz: f32) -> Mat4 {
    let (ax, ay, az) = (rx.to_radians(), ry.to_radians(), rz.to_radians());
    let (sx, cx) = ax.sin_cos();
    let (sy, cy) = ay.sin_cos();
    let (sz, cz) = az.sin_cos();
    let mx: Mat4 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cx, sx, 0.0],
        [0.0, -sx, cx, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let my: Mat4 = [
        [cy, 0.0, -sy, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [sy, 0.0, cy, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mz: Mat4 = [
        [cz, sz, 0.0, 0.0],
        [-sz, cz, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    mat_mul(mz, mat_mul(my, mx))
}

fn read_rot_xform(path: &Path) -> (Mat4, [f32; 3]) {
    let rot_path = path.with_extension("rot");
    if let Ok(text) = std::fs::read_to_string(rot_path) {
        let nums: Vec<f32> = text.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if nums.len() >= 3 {
            let rot = rot_euler_deg(nums[0], nums[1], nums[2]);
            let sc = nums.get(3).copied().unwrap_or(1.0);
            let ox = nums.get(4).copied().unwrap_or(0.0);
            let oy = nums.get(5).copied().unwrap_or(0.0);
            return (rot, [sc, ox, oy]);
        }
    }
    (ID_MAT, [1.0, 0.0, 0.0])
}

fn load_glb(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    sampler: &wgpu::Sampler,
    layout: &wgpu::BindGroupLayout,
    path: &Path,
) -> Result<GpuMesh, String> {
    let (doc, buffers, images) = gltf::import(path).map_err(|e| e.to_string())?;
    let mut verts: Vec<MeshVertex> = Vec::new();
    let mut inds: Vec<u32> = Vec::new();
    let mut raw_parts: Vec<(Range<u32>, Option<usize>, [f32; 3])> = Vec::new();

    let has_skin = doc.skins().next().is_some();
    let has_anim = doc.animations().next().is_some();
    let mut unskinned_joints: Vec<usize> = Vec::new();

    // Traverse scene node hierarchy so static/node-animated GLBs preserve transforms
    let mut node_meshes: Vec<(usize, Mat4, usize)> = Vec::new();
    fn visit_node(node: gltf::Node<'_>, parent_world: Mat4, out: &mut Vec<(usize, Mat4, usize)>) {
        let world = mat_mul(parent_world, node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            out.push((node.index(), world, mesh.index()));
        }
        for c in node.children() {
            visit_node(c, world, out);
        }
    }
    for scene in doc.scenes() {
        for root in scene.nodes() {
            visit_node(root, ID_MAT, &mut node_meshes);
        }
    }
    let meshes_vec: Vec<_> = doc.meshes().collect();
    if node_meshes.is_empty() {
        for (mi, _) in meshes_vec.iter().enumerate() {
            node_meshes.push((0, ID_MAT, mi));
        }
    }

    for (node_idx, world, mesh_idx) in node_meshes {
        let mesh = &meshes_vec[mesh_idx];
        let node_joint = if !has_skin && has_anim {
            if let Some(p) = unskinned_joints.iter().position(|&n| n == node_idx) {
                p
            } else if unskinned_joints.len() < MAX_BONES {
                unskinned_joints.push(node_idx);
                unskinned_joints.len() - 1
            } else {
                0
            }
        } else {
            0
        };
        for prim in mesh.primitives() {
            let reader = prim.reader(|b| Some(&buffers[b.index()]));
            let Some(positions) = reader.read_positions() else { continue };
            let pos: Vec<[f32; 3]> = positions.collect();
            let nrm: Vec<[f32; 3]> = reader
                .read_normals()
                .map(|it| it.collect())
                .unwrap_or_else(|| vec![[0.0, 0.0, 1.0]; pos.len()]);
            let uv: Vec<[f32; 2]> = reader
                .read_tex_coords(0)
                .map(|c| c.into_f32().collect())
                .unwrap_or_else(|| vec![[0.0, 0.0]; pos.len()]);
            let joints: Vec<[u32; 4]> = if has_skin {
                reader
                    .read_joints(0)
                    .map(|j| j.into_u16().map(|a| a.map(u32::from)).collect())
                    .unwrap_or_else(|| vec![[0; 4]; pos.len()])
            } else {
                vec![[node_joint as u32, 0, 0, 0]; pos.len()]
            };
            let weights: Vec<[f32; 4]> = if has_skin {
                reader
                    .read_weights(0)
                    .map(|w| w.into_f32().collect())
                    .unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; pos.len()])
            } else {
                vec![[1.0, 0.0, 0.0, 0.0]; pos.len()]
            };
            let mat = prim.material();
            let pbr = mat.pbr_metallic_roughness();
            let col = pbr.base_color_factor();
            let emissive = mat.emissive_factor();
            let tex_idx = pbr.base_color_texture().map(|info| info.texture().source().index());
            let base = verts.len() as u32;
            let idx_start = inds.len() as u32;
            let bake_world = !has_skin && !has_anim;
            for i in 0..pos.len() {
                let p = if bake_world { mat_vec(world, pos[i], 1.0) } else { pos[i] };
                let n0 = nrm.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
                let n = if bake_world {
                    let nv = mat_vec(world, n0, 0.0);
                    let nl = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt().max(1e-6);
                    [nv[0] / nl, nv[1] / nl, nv[2] / nl]
                } else {
                    n0
                };
                verts.push(MeshVertex {
                    pos: p,
                    nrm: n,
                    uv: uv.get(i).copied().unwrap_or([0.0, 0.0]),
                    col,
                    joints: joints.get(i).copied().unwrap_or([0; 4]),
                    weights: weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]),
                });
            }
            if let Some(ri) = reader.read_indices() {
                inds.extend(ri.into_u32().map(|i| base + i));
            } else {
                inds.extend((0..pos.len() as u32).map(|i| base + i));
            }
            let idx_end = inds.len() as u32;
            if idx_end > idx_start {
                raw_parts.push((idx_start..idx_end, tex_idx, emissive));
            }
        }
    }
    if verts.is_empty() || inds.is_empty() {
        return Err("mesh has no geometry".into());
    }

    let build_nodes = || {
        let mut nodes: Vec<NodePose> = doc
            .nodes()
            .map(|n| {
                let (t, r, s) = n.transform().decomposed();
                NodePose { parent: None, t, r, s }
            })
            .collect();
        for n in doc.nodes() {
            for c in n.children() {
                if let Some(slot) = nodes.get_mut(c.index()) {
                    slot.parent = Some(n.index());
                }
            }
        }
        let mut channels = Vec::new();
        let mut duration = 0.0f32;
        // Prefer walk/jog/run animations over calibration or explode clips (e.g. Sonic `sn_jog_loop`, Zombie/Creeper `Walk`)
        let best_anim = doc.animations().max_by_key(|a| {
            let n = a.name().unwrap_or("").to_ascii_lowercase();
            let score: i32 = if n == "sn_jog_loop" {
                110
            } else if n == "walk" {
                105
            } else if n == "run" {
                100
            } else if n.contains("walk_loop") || n.contains("jog_loop") || n.contains("run_loop") {
                90
            } else if n.contains("walk") || n.contains("run") || n.contains("jog") {
                70
            } else if n.contains("idle") {
                40
            } else if n.contains("regulation") || n.contains("dead") || n.contains("explode") {
                -50
            } else {
                10
            };
            (score, a.channels().count())
        });
        if let Some(anim) = best_anim {
            for ch in anim.channels() {
                let reader = ch.reader(|b| Some(&buffers[b.index()]));
                let Some(times) = reader.read_inputs().map(|i| i.collect::<Vec<_>>()) else { continue };
                if let Some(&last) = times.last() {
                    duration = duration.max(last);
                }
                let data = match reader.read_outputs() {
                    Some(gltf::animation::util::ReadOutputs::Translations(it)) => ChannelData::Trans(it.collect()),
                    Some(gltf::animation::util::ReadOutputs::Rotations(it)) => ChannelData::Rot(it.into_f32().collect()),
                    Some(gltf::animation::util::ReadOutputs::Scales(it)) => ChannelData::Scale(it.collect()),
                    _ => continue,
                };
                channels.push(AnimChannel { node: ch.target().node().index(), times, data });
            }
        }
        (nodes, channels, duration)
    };

    let (rot_mat, held_xform) = read_rot_xform(path);
    let skel = if let Some(skin) = doc.skins().next() {
        let (nodes, channels, duration) = build_nodes();
        let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let ibm: Vec<Mat4> = skin
            .reader(|b| Some(&buffers[b.index()]))
            .read_inverse_bind_matrices()
            .map(|it| it.collect())
            .unwrap_or_else(|| vec![ID_MAT; joints.len()]);
        let mut sk = Skeleton { nodes, joints, ibm, channels, duration, norm_mat: ID_MAT };
        // Compute rest-pose skinned AABB so animated/skinned models center & scale cleanly
        let rest = eval_skeleton_at(&sk, 0.0);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in &verts {
            let mut p = [0.0f32; 3];
            let mut wsum = 0.0;
            for k in 0..4 {
                let w = v.weights[k];
                if w > 0.0 {
                    let b = rest[(v.joints[k] as usize).min(MAX_BONES - 1)];
                    let bp = mat_vec(b, v.pos, 1.0);
                    for a in 0..3 { p[a] += bp[a] * w; }
                    wsum += w;
                }
            }
            if wsum <= 1e-4 { p = v.pos; }
            for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); }
        }
        let center = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]).max(1e-4);
        let scale = 2.4 / extent;
        let base_norm = [
            [scale, 0.0, 0.0, 0.0],
            [0.0, scale, 0.0, 0.0],
            [0.0, 0.0, scale, 0.0],
            [-center[0] * scale, -center[1] * scale, -center[2] * scale, 1.0],
        ];
        sk.norm_mat = mat_mul(rot_mat, base_norm);
        Some(sk)
    } else if has_anim && !unskinned_joints.is_empty() {
        let (nodes, channels, duration) = build_nodes();
        let ibm = vec![ID_MAT; unskinned_joints.len()];
        let mut sk = Skeleton { nodes, joints: unskinned_joints, ibm, channels, duration, norm_mat: ID_MAT };
        let rest = eval_skeleton_at(&sk, 0.0);
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in &verts {
            let b = rest[(v.joints[0] as usize).min(MAX_BONES - 1)];
            let p = mat_vec(b, v.pos, 1.0);
            for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); }
        }
        let center = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]).max(1e-4);
        let scale = 2.4 / extent;
        let base_norm = [
            [scale, 0.0, 0.0, 0.0],
            [0.0, scale, 0.0, 0.0],
            [0.0, 0.0, scale, 0.0],
            [-center[0] * scale, -center[1] * scale, -center[2] * scale, 1.0],
        ];
        sk.norm_mat = mat_mul(rot_mat, base_norm);
        Some(sk)
    } else {
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in &verts {
            for k in 0..3 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        let center = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
        let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]).max(1e-4);
        let scale = 2.4 / extent;
        for v in &mut verts {
            let p = [0, 1, 2].map(|k| (v.pos[k] - center[k]) * scale);
            v.pos = mat_vec(rot_mat, p, 1.0);
            let n = mat_vec(rot_mat, v.nrm, 0.0);
            let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
            v.nrm = [n[0] / nl, n[1] / nl, n[2] / nl];
        }
        None
    };

    let init_bones = skel.as_ref().map(|sk| eval_skeleton(sk, 0.0, true)).unwrap_or([ID_MAT; MAX_BONES]);
    let bone_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh_bones"),
        contents: bytemuck::cast_slice(&init_bones),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });

    // Upload each primitive's own texture + uniform buffer so multi-material GLBs render faithfully
    let mut parts = Vec::with_capacity(raw_parts.len());
    for (index_range, tex_idx, emissive) in raw_parts {
        let (tv, has_tex) = upload_img(device, queue, tex_idx.and_then(|i| images.get(i)));
        let uni = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh_uni"),
            size: size_of::<MeshUni>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh_bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uni.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&tv) },
                wgpu::BindGroupEntry { binding: 3, resource: bone_buf.as_entire_binding() },
            ],
        });
        parts.push(MeshPart { index_range, has_tex, emissive, uni, bind });
    }

    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh_vb"),
        contents: bytemuck::cast_slice(&verts),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh_ib"),
        contents: bytemuck::cast_slice(&inds),
        usage: wgpu::BufferUsages::INDEX,
    });
    Ok(GpuMesh { vbuf, ibuf, bone_buf, parts, skel, held_xform })
}
