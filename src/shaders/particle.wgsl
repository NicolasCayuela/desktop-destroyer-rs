// a = (x px, y px, z units, half size px)  b = (rotation, kind, seed, life 0..1)  c = colour / params
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) b: vec4f, @location(2) @interpolate(flat) c: vec4f, @location(3) @interpolate(flat) z: f32 }
fn stretch(kind: f32, c: vec4f) -> vec2f {
    if (kind == 9.0) { return vec2f(c.w, 1.0); }   // beam
    if (kind == 7.0 || kind == 10.0) { return vec2f(3.0, 0.6); } // sparks and water
    return vec2f(1.0);
}
@vertex fn vs(@builtin(vertex_index) i: u32, in: Inst) -> V {
    let q = corner(i);
    let p = in.a.xy + rot(q * in.a.w * stretch(in.b.y, in.c), in.b.x);
    return V(to_clip(p), q, in.b, in.c, in.a.z);
}
@vertex fn vs_shadow(@builtin(vertex_index) i: u32, in: Inst) -> V {
    let q = corner(i);
    let k = in.b.y;
    var size = in.a.w * (1.15 + in.a.z * 0.12);
    if (k == 3.0 || k == 6.0 || k == 7.0 || k == 8.0 || k == 9.0 || k == 11.0) { size = 0.0; }
    let off = vec2f(-KEY.x, KEY.y) / KEY.z * in.a.z * G.u;
    return V(to_clip(in.a.xy + off + rot(q * size * stretch(k, in.c), in.b.x)), q, in.b, in.c, in.a.z);
}
fn shard(uv: vec2f, seed: f32) -> f32 { // irregular triangle, > 0 inside
    var d = 9.0;
    for (var i = 0; i < 3; i++) {
        let a = f32(i) * 2.094 + hash1(seed * 90.0 + f32(i)) * 1.1;
        d = min(d, 0.28 + 0.2 * hash1(seed * 50.0 + f32(i)) - dot(uv, vec2f(cos(a), sin(a))));
    }
    return d;
}
fn legs(uv: vec2f, t: f32) -> f32 {
    var d = 9.0; let y = abs(uv.y); let side = sign(uv.y);
    for (var i = 0; i < 3; i++) {
        let fi = f32(i); let sw = sin(t + fi * 2.1 + side * 1.57) * 0.10;
        let a = vec2f(0.16 - fi * 0.14, 0.08); let k = vec2f(0.32 - fi * 0.30 + sw, 0.42); let f = vec2f(0.42 - fi * 0.46 + sw * 1.8, 0.72);
        let q = vec2f(uv.x, y);
        d = min(d, min(seg(q, a, k), seg(q, k, f)));
    }
    return min(d, seg(vec2f(uv.x, y), vec2f(0.6, 0.08), vec2f(0.92, 0.3)));
}
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let pa = p - a; let ba = b - a; return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0)); }

@fragment fn fs_shadow(v: V) -> @location(0) vec4f {
    let r = length(v.uv); var a = smoothstep(1.0, 0.2, r);
    let soft = 0.08 + v.z * 0.05;
    let k = i32(v.b.y + 0.5);
    if (k == 0) { a = smoothstep(-soft, soft, shard(v.uv, v.b.z)); }
    if (k == 1) { a = smoothstep(0.2, 0.0, abs(v.uv.y)) * smoothstep(1.0, 0.7, abs(v.uv.x)); }
    if (k == 2) { a = smoothstep(0.5, 0.25, abs(v.uv.y)) * smoothstep(1.0, 0.8, abs(v.uv.x)); }
    if (k == 5) { a = max(smoothstep(0.3, 0.1, length(v.uv * vec2f(0.35, 1.0))), smoothstep(0.08, 0.02, legs(v.uv, v.c.w))); }
    if (k == 12) { let tip = max(abs(cos(v.b.w * 9.0)), 0.08); a = smoothstep(1.0, 0.85, length(vec2f(v.uv.x, v.uv.y / tip))); }
    if (k == 10) { a *= 0.35; } // translucent water droplet shadows
    return vec4f(0.0, 0.0, 0.0, a * 0.42 / (1.0 + v.z * 0.25));
}
fn lit(n0: vec3f, base: vec3f, metal: f32, ang: f32) -> vec3f { // n0 has y down like uv
    let nxy = rot(n0.xy, ang); let n = vec3f(nxy.x, -nxy.y, n0.z);
    let r = reflect(vec3f(0.0, 0.0, -1.0), n);
    let sky = 0.25 + 0.75 * smoothstep(-0.3, 0.9, r.y) + 1.4 * pow(max(dot(r, KEY), 0.0), 14.0);
    let sp = pow(max(dot(r, KEY), 0.0), mix(36.0, 80.0, metal)) * mix(0.22, 1.75, metal);
    let sp_col = mix(vec3f(1.0), base, metal * 0.85);
    return mix(base * (0.32 + 0.85 * max(dot(n, KEY), 0.0)) + sky * 0.05, base * sky, metal) + sp_col * sp;
}
@fragment fn fs(v: V) -> @location(0) vec4f { // premultiplied
    let r = length(v.uv); let life = v.b.w; let seed = v.b.z; let uv = v.uv;
    switch i32(v.b.y + 0.5) {
        case 0: { // glass shard carrying the colour of the pixels it came from
            let d = shard(uv, seed); let a = smoothstep(0.0, 0.05, d);
            let tilt = vec3f(cos(life * 9.0 + seed * 40.0), sin(life * 7.0 + seed * 20.0), 1.6);
            let bev = smoothstep(0.10, 0.03, d);
            let c = lit(normalize(tilt + vec3f(uv * bev * 2.0, 0.0)), lin(v.c.rgb), 0.35, v.b.x);
            return vec4f(gam(c + bev * 0.25), 1.0) * a;
        }
        case 1: { // splinter
            let w = 0.17 * (1.0 - abs(uv.x)) + 0.02; let a = smoothstep(w, w - 0.05, abs(uv.y));
            let c = lit(normalize(vec3f(0.0, uv.y / w, 0.8)), lin(v.c.rgb), 0.0, v.b.x);
            return vec4f(gam(c), 1.0) * a;
        }
        case 2: { // brass case, ray traced cylinder
            let neck = mix(0.42, 0.30, smoothstep(0.45, 0.6, uv.x));
            let rim = select(neck, 0.47, uv.x < -0.82);
            let inside = smoothstep(rim, rim - 0.06, abs(uv.y)) * smoothstep(0.98, 0.93, abs(uv.x));
            let y = clamp(uv.y / rim, -1.0, 1.0);
            let n = vec3f(0.0, y, sqrt(max(0.0, 1.0 - y * y)));
            let groove = 1.0 - 0.6 * smoothstep(0.05, 0.02, abs(uv.x + 0.78));
            return vec4f(gam(lit(n, vec3f(0.95, 0.60, 0.18) * groove, 0.85, v.b.x)), 1.0) * inside;
        }
        case 3: { // fire: c.x = 1 when standing on the screen
            let st = v.c.x; let t = G.time * 2.4 + seed * 50.0;
            var q = uv; q.x += (vnoise(vec2f(uv.y * 2.0 + t * 1.5, seed * 9.0)) - 0.5) * 0.5 * st * (0.5 - uv.y);
            q = vec2f(q.x * (1.0 + 0.55 * st * (0.35 - uv.y)), q.y * mix(1.0, 0.9, st) - 0.12 * st);
            let n = fbm(q * 2.6 + vec2f(seed * 20.0, t)) - 0.47;
            let k = 1.0 - length(q) + n * mix(0.55, 1.15, st);
            let fade = smoothstep(0.0, 0.12, life) * smoothstep(1.0, 0.65, life);
            let d = smoothstep(0.12, 0.62, k) * fade * smoothstep(1.0, 0.74, r);
            let hot = smoothstep(0.3, 1.0, k * fade);
            var c = mix(vec3f(0.95, 0.20, 0.02), vec3f(1.0, 0.62, 0.08), smoothstep(0.0, 0.5, hot));
            c = mix(c, vec3f(1.0, 0.95, 0.55), smoothstep(0.45, 1.0, hot));
            let glow = vec3f(0.9, 0.32, 0.06) * pow(max(0.0, 1.0 - r), 2.0) * 0.22 * fade;
            return vec4f(c * d + glow, d * mix(0.45, 0.14, hot));
        }
        case 4: { // ray traced drop of paint
            let wob = 1.0 + 0.12 * sin(atan2(uv.y, uv.x) * 3.0 + life * 20.0);
            let q = uv * 1.15 * wob; let rr = length(q);
            let a = smoothstep(1.0, 0.94, rr);
            let n = vec3f(q, sqrt(max(0.0, 1.0 - rr * rr)));
            return vec4f(gam(lit(n, lin(v.c.rgb), 0.0, 0.0)), 1.0) * a;
        }
        case 5: { // termite: three ellipsoids, animated legs
            let leg = smoothstep(0.055, 0.03, legs(uv, v.c.w));
            var best = -1.0; var n = vec3f(0.0, 0.0, 1.0); var base = vec3f(0.30, 0.10, 0.035); var cover = 0.0;
            for (var i = 0; i < 3; i++) {
                let cx = array<f32, 3>(-0.48, 0.06, 0.5)[i]; let rx = array<f32, 3>(0.42, 0.20, 0.21)[i]; let ry = array<f32, 3>(0.27, 0.14, 0.19)[i];
                let q = vec2f((uv.x - cx) / rx, uv.y / ry); let m = 1.0 - dot(q, q);
                cover = max(cover, smoothstep(0.0, 0.18, m));
                if (m > 0.0 && sqrt(m) * ry > best) {
                    best = sqrt(m) * ry; n = normalize(vec3f(q.x / rx * ry, q.y, sqrt(m) + 0.02));
                    base = array<vec3f, 3>(vec3f(0.42, 0.17, 0.05), vec3f(0.26, 0.08, 0.03), vec3f(0.30, 0.09, 0.03))[i];
                    if (i == 0) { base *= 0.65 + 0.35 * smoothstep(-0.2, 0.4, sin(uv.x * 42.0)); }
                }
            }
            let c = mix(vec3f(0.05, 0.02, 0.01), lit(n, base, 0.0, v.b.x), cover);
            return vec4f(gam(c), 1.0) * max(leg, cover);
        }
        case 6: { // 3D volume-lit smoke (2-tap directional shading toward KEY)
            let p_n = uv * 1.8 + vec2f(seed * 30.0, G.time * 0.5);
            let n = fbm(p_n);
            let n_lit = fbm(p_n + vec2f(KEY.x, -KEY.y) * 0.35);
            let shade = clamp(0.68 + 0.65 * (n - n_lit) + 0.35 * n, 0.35, 1.28);
            let a = smoothstep(1.0, 0.1, r + (n - 0.5) * 0.9) * smoothstep(1.0, 0.72, r) * sin(clamp(life, 0.0, 1.0) * 3.14159) * v.c.w;
            return vec4f(v.c.rgb * shade, 1.0) * a;
        }
        case 7: { // tapered comet spark (pure additive glow)
            let head = smoothstep(-0.95, 0.55, uv.x);
            let w = mix(0.28, 0.92, head);
            let a = smoothstep(1.0, 0.0, length(vec2f(uv.x, uv.y / max(w, 0.12)))) * (1.0 - life);
            let c = mix(v.c.rgb, vec3f(1.0, 0.98, 0.92), clamp(a * head * 1.25, 0.0, 1.0));
            return vec4f(c * a * 1.15, 0.0);
        }
        case 8: { // muzzle flash (smooth integer-harmonic star)
            let ang = atan2(uv.y, uv.x);
            let star = 0.35 + 0.65 * pow(abs(cos(ang * 3.0 + seed * 6.0)), 3.0);
            let k = max(0.0, 1.0 - r / star) * (1.0 - life);
            return vec4f(mix(vec3f(1.0, 0.45, 0.08), vec3f(1.0, 0.97, 0.75), smoothstep(0.1, 0.5, k)) * smoothstep(0.0, 0.25, k), smoothstep(0.1, 0.5, k) * 0.75);
        }
        case 9: { // phaser / ray / tool beam with length-consistent noise & end-cap fade
            let freq = max(v.c.w, 1.0) * 3.4;
            let y = uv.y + (vnoise(vec2f(uv.x * freq + G.time * 40.0, seed * 9.0)) - 0.5) * 0.22;
            let cap = smoothstep(1.0, 0.78, abs(uv.x));
            let f = (1.0 - life) * cap; let core = exp(-y * y * 90.0) * f; let halo = exp(-y * y * 11.0) * f * (1.0 - smoothstep(0.7, 1.0, abs(y)));
            return vec4f(v.c.rgb * halo * 0.8 + vec3f(1.0) * core, core * 0.85);
        }
        case 10: { // clear refractive water droplet with Fresnel rim & sharp specular glint (premultiplied alpha)
            let m = 1.0 - dot(uv, uv); let edge = smoothstep(0.0, 0.28, m);
            let nz = sqrt(max(m, 0.02));
            let n = normalize(vec3f(uv, nz));
            let fres = pow(1.0 - nz, 2.4);
            let nxy = rot(n.xy, v.b.x);
            let wn = vec3f(nxy.x, -nxy.y, n.z);
            let spec = pow(max(dot(reflect(vec3f(0.0, 0.0, -1.0), wn), KEY), 0.0), 96.0);
            let fade = edge * (1.0 - life * life);
            let alpha = fade * (0.20 + 0.52 * fres);
            let rgb = vec3f(0.68, 0.88, 1.0) * alpha + vec3f(1.0) * spec * fade * 1.1;
            return vec4f(rgb, alpha);
        }
        case 11: { // soft glow
            let k = pow(max(0.0, 1.0 - r), 2.2) * (1.0 - life);
            return vec4f(v.c.rgb * k, 0.0);
        }
        case 12: { // disc of screen ripped off by the plunger; c = (source px, radius px)
            let tip = cos(life * 9.0); let q = vec2f(uv.x, uv.y / max(abs(tip), 0.06));
            let a = smoothstep(1.0, 0.95, length(q) + (vnoise(vec2f(atan2(q.y, q.x) * 6.0 + 30.0, seed * 60.0)) - 0.5) * 0.10);
            let px = clamp((v.c.xy + q * v.c.z) / G.res, vec2f(0.0), vec2f(1.0));
            let front = lin(textureSampleLevel(t_orig, smp, px, 0.0).rgb);
            let base = select(vec3f(0.02, 0.22, 0.10), front, tip > 0.0);
            return vec4f(gam(lit(normalize(vec3f(0.0, sin(life * 9.0), abs(tip) + 0.05)), base, 0.1, v.b.x)), 1.0) * a;
        }
        default: { return vec4f(0.0); }
    }
}
