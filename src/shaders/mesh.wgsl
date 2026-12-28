// PBR 3D mesh shader with 64-bone glTF skeletal skinning and per-material textures/emissive.
// Matches tool.wgsl studio lighting, key direction, and filmic tone mapping.
struct MeshUni {
    // a = (cursor_x px, cursor_y px, px_per_unit, icon_flag)
    a: vec4f,
    // b = (press 0..1, anim, fire 0..1, lift)
    b: vec4f,
    // view = (view_x, view_y, view_w, view_h)
    view: vec4f,
    // base_color = (r, g, b, has_tex)
    base_color: vec4f,
    // emissive = (r, g, b, alpha)
    emissive: vec4f,
}

struct Bones {
    m: array<mat4x4<f32>, 128>,
}

@group(0) @binding(0) var<uniform> M: MeshUni;
@group(0) @binding(1) var m_smp: sampler;
@group(0) @binding(2) var m_tex: texture_2d<f32>;
@group(0) @binding(3) var<uniform> BONES: Bones;

struct VIn {
    @location(0) pos: vec3f,
    @location(1) nrm: vec3f,
    @location(2) uv: vec2f,
    @location(3) col: vec4f,
    @location(4) joints: vec4<u32>,
    @location(5) weights: vec4f,
}

struct VOut {
    @builtin(position) clip: vec4f,
    @location(0) nrm: vec3f,
    @location(1) uv: vec2f,
    @location(2) col: vec4f,
}

fn rot2(v: vec2f, a: f32) -> vec2f {
    let c = cos(a);
    let s = sin(a);
    return vec2f(v.x * c - v.y * s, v.x * s + v.y * c);
}

@vertex fn vs(v: VIn) -> VOut {
    let press = M.b.x;
    let anim = M.b.y;
    let fire = M.b.z;
    let lift = M.b.w;
    let icon = M.a.w;
    let j = min(v.joints, vec4<u32>(127u));
    let wsum = v.weights.x + v.weights.y + v.weights.z + v.weights.w;
    let w = select(vec4f(1.0, 0.0, 0.0, 0.0), v.weights / wsum, wsum > 1e-4);
    let skin = BONES.m[j.x] * w.x + BONES.m[j.y] * w.y + BONES.m[j.z] * w.z + BONES.m[j.w] * w.w;
    var p = (skin * vec4f(v.pos, 1.0)).xyz;
    let n0 = (skin * vec4f(v.nrm, 0.0)).xyz;
    var n = select(vec3f(0.0, 0.0, 1.0), normalize(n0), dot(n0, n0) > 1e-18);
    let yaw = select(0.24 * sin(anim * 4.5) * press, anim * 0.65, icon > 0.5);
    let pitch = -0.18 + 0.22 * press - 0.14 * fire;
    let waddle = select(0.22 * sin(anim * 9.0) * smoothstep(0.02, 0.35, lift), 0.0, icon > 0.5);
    let sq = select(1.0 + 0.10 * cos(anim * 13.0) * smoothstep(0.02, 0.35, lift), 1.0, icon > 0.5);
    p = vec3f(p.x / sqrt(sq), p.y * sq, p.z / sqrt(sq));
    let xy = rot2(p.xy, waddle); p = vec3f(xy.x, xy.y, p.z);
    let nxy = rot2(n.xy, waddle); n = vec3f(nxy.x, nxy.y, n.z);
    let xz = rot2(p.xz, yaw); p = vec3f(xz.x, p.y, xz.y);
    let nxz = rot2(n.xz, yaw); n = vec3f(nxz.x, n.y, nxz.y);
    let yz = rot2(p.yz, pitch); p = vec3f(p.x, yz.x, yz.y);
    let nyz = rot2(n.yz, pitch); n = vec3f(n.x, nyz.x, nyz.y);
    let z = p.z + 1.15 + lift - 0.18 * fire;
    let persp = 30.0 / max(30.0 - z, 1.0);
    let sx = M.a.x + p.x * persp * M.a.z;
    let sy = M.a.y - p.y * persp * M.a.z;
    let ndc_x = (sx - M.view.x) / M.view.z * 2.0 - 1.0;
    let ndc_y = 1.0 - (sy - M.view.y) / M.view.w * 2.0;
    let depth = clamp(0.5 - z * 0.04, 0.01, 0.99);
    return VOut(vec4f(ndc_x, ndc_y, depth, 1.0), normalize(n), v.uv, v.col);
}

fn curve(x: vec3f) -> vec3f {
    return clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
}

@fragment fn fs(v: VOut) -> @location(0) vec4f {
    let tex = textureSample(m_tex, m_smp, v.uv);
    if (M.base_color.w > 0.5 && tex.a < 0.15) { discard; }
    let albedo = select(v.col.rgb, tex.rgb * v.col.rgb, M.base_color.w > 0.5) * M.base_color.rgb;
    let n = normalize(v.nrm);
    let key = normalize(vec3f(-0.48, 0.62, 0.62));
    let fill = normalize(vec3f(0.75, 0.10, 0.62));
    let view = vec3f(0.0, 0.0, 1.0);
    let h = normalize(key + view);
    let ndl = max(dot(n, key), 0.0);
    let ndf = max(dot(n, fill), 0.0);
    let spec = pow(max(dot(n, h), 0.0), 36.0) * 0.35;
    let rim = pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 3.0) * 0.25;
    let sky = mix(vec3f(0.18, 0.19, 0.23), vec3f(0.45, 0.48, 0.54), n.y * 0.5 + 0.5);
    let lin_col = albedo * (vec3f(2.15, 2.05, 1.90) * ndl * 0.62 + vec3f(0.22, 0.26, 0.35) * ndf + sky * 0.85)
        + vec3f(spec) + albedo * rim + M.emissive.rgb * 1.6;
    let mapped = pow(curve(lin_col), vec3f(1.0 / 2.2));
    let alpha = v.col.a * select(1.0, tex.a, M.base_color.w > 0.5);
    return vec4f(mapped * alpha, alpha);
}
