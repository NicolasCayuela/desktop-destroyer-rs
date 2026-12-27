// Shared by every pipeline: globals, bindings and noise.
struct Light { p: vec4f, c: vec4f } // p.xy = pixels, p.z = height (units), p.w = radius (units)
struct Globals {
    res: vec2f, u: f32, time: f32,
    n_lights: f32, pad0: f32, shake: vec2f,
    warp: vec4f, // xy = centre px, z = radius px, w = 1 black hole, 2 magnet
    view: vec4f, // origin and size, in screen pixels, of the target being drawn
    lights: array<Light, 16>,
}
@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var t_albedo: texture_2d<f32>;
@group(0) @binding(3) var t_surf: texture_2d<f32>;   // r height, g gloss, b heat(+)/wet(-)
@group(0) @binding(4) var t_orig: texture_2d<f32>;
@group(0) @binding(5) var t_extra: texture_2d<f32>;  // stamp atlas or UI panel

struct Inst { @location(0) a: vec4f, @location(1) b: vec4f, @location(2) c: vec4f }

const KEY = vec3f(-0.4016, 0.5622, 0.7229); // key light, y up

fn corner(i: u32) -> vec2f { return vec2f(f32(i & 1u) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0); }
fn to_clip(p: vec2f) -> vec4f { let q = (p - G.view.xy) / G.view.zw; return vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0); }
fn rot(v: vec2f, a: f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(c * v.x - s * v.y, s * v.x + c * v.y); }
fn hash1(n: f32) -> f32 { return fract(sin(n * 12.9898) * 43758.547); }
fn hash2(p: vec2f) -> f32 { var q = fract(vec3f(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn hash22(p: vec2f) -> vec2f { return vec2f(hash2(p), hash2(p + 71.7)); }
fn vnoise(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2f(1, 0)), w.x), mix(hash2(i + vec2f(0, 1)), hash2(i + vec2f(1, 1)), w.x), w.y);
}
fn fbm(p0: vec2f) -> f32 {
    var p = p0; var s = 0.0; var a = 0.5;
    for (var i = 0; i < 4; i++) { s += a * vnoise(p); p = rot(p, 0.6) * 2.03 + 17.0; a *= 0.5; }
    return s;
}
fn hash3(p: vec3f) -> f32 { var q = fract(p * 0.1031); q += dot(q, q.zyx + 31.32); return fract((q.x + q.y) * q.z); }
fn noise3(p: vec3f) -> f32 {
    let i = floor(p); let f = fract(p); let w = f * f * (3.0 - 2.0 * f); let e = vec2f(0.0, 1.0);
    let a = mix(mix(hash3(i), hash3(i + e.yxx), w.x), mix(hash3(i + e.xyx), hash3(i + e.yyx), w.x), w.y);
    let b = mix(mix(hash3(i + e.xxy), hash3(i + e.yxy), w.x), mix(hash3(i + e.xyy), hash3(i + e.yyy), w.x), w.y);
    return mix(a, b, w.z);
}
fn hue(h: f32) -> vec3f { return clamp(abs(fract(h + vec3f(0.0, 0.667, 0.333)) * 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0)); }
fn lin(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(2.2)); }
fn gam(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.2)); }
fn blackbody(h: f32) -> vec3f { return vec3f(2.6, 0.75, 0.12) * h * h + vec3f(1.2, 0.8, 0.45) * pow(h, 6.0); }
