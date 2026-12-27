// Damage is painted permanently into two canvases: colour and relief.
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) b: vec4f, @location(2) c: vec4f, @location(3) size: vec2f, @location(4) px: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32, in: Inst) -> V {
    let q = corner(i);
    let p = in.a.xy + rot(q * in.a.zw, in.b.x);
    return V(to_clip(p), q, in.b, in.c, in.a.zw / G.u, p);
}
struct Out { @location(0) col: vec4f, @location(1) surf: vec4f }

fn voronoi(p: vec2f) -> vec3f { // x: edge distance, yz: cell id
    let ip = floor(p); let f = fract(p);
    var d1 = 9.0; var mr = vec2f(0.0); var id = vec2f(0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let g = vec2f(f32(x), f32(y)); let r = g + hash22(ip + g) - f; let d = dot(r, r);
        if (d < d1) { d1 = d; mr = r; id = ip + g; }
    } }
    var e = 9.0;
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
        let g = vec2f(f32(x), f32(y)); let r = g + hash22(ip + g) - f;
        if (dot(mr - r, mr - r) > 1e-5) { e = min(e, dot(0.5 * (mr + r), normalize(r - mr))); }
    } }
    return vec3f(e, id);
}

@fragment fn fs(v: V) -> Out {
    let kind = i32(v.b.y + 0.5); let seed = v.b.z; let r = length(v.uv);
    let ang = atan2(v.uv.y, v.uv.x);
    let p = v.uv * v.size; // units
    let sp = p + seed * 13.7;
    var o: Out;
    o.col = vec4f(0.0); o.surf = vec4f(0.0);
    switch kind {
        case 0: { // crack segment: c = (core half width, depth, taper)
            let along = clamp(v.uv.x * 0.5 + 0.5, 0.0, 1.0);
            let w = v.c.x * mix(1.0, v.c.z, along);
            let d = abs(p.y + (vnoise(vec2f(p.x * 9.0, seed * 91.0)) - 0.5) * v.c.x * 1.5);
            let a = smoothstep(w, w * 0.45, d) * smoothstep(1.0, 0.9, abs(v.uv.x));
            o.col = vec4f(vec3f(0.012), a * 0.96);
            o.surf = vec4f(-v.c.y, 0.7, 0.0, a);
        }
        case 1: { // crushed glass at the centre of a hammer blow
            let q = voronoi(sp * 3.6);
            let id = hash22(q.yz + seed);
            let edge = 1.0 - smoothstep(0.0, 0.09, q.x);
            let a = smoothstep(1.0, 0.72, r + (fbm(sp * 3.0) - 0.45) * 0.7);
            let tone = mix(0.03, 0.8, pow(hash2(q.yz * 3.1 + seed), 2.0));
            o.col = vec4f(mix(vec3f(tone), vec3f(0.0), edge), a * mix(0.42, 0.95, edge));
            let tilt = dot(fract(sp * 3.6) - 0.5, id - 0.5) * 0.5;
            o.surf = vec4f(-0.1 * (1.0 - r) + tilt * 0.25 - edge * 0.06, 0.95, 0.0, a);
        }
        case 2: { // bullet hole
            let rr = r * (1.0 + 0.3 * (vnoise(vec2f(ang * 2.5 + 20.0, seed * 50.0)) - 0.5));
            let hole = smoothstep(0.34, 0.27, rr);
            let rim = smoothstep(0.72, 0.36, rr);
            let rays = smoothstep(0.93, 1.0, vnoise(vec2f(ang * 5.0 + 40.0, seed * 77.0)) + 0.1) * smoothstep(1.0, 0.5, r);
            let chip = 0.55 + 0.45 * vnoise(sp * 14.0);
            o.col = vec4f(mix(vec3f(chip * 0.62), vec3f(0.0), max(hole, rays)), max(max(hole, rim * 0.72), rays * 0.9));
            o.surf = vec4f(mix(-0.1 * rim, -0.5, hole), 0.5, hole * 0.0 + rim * 0.35 * (1.0 - hole), max(max(hole, rim), rays));
        }
        case 3: { // scorch
            let n = fbm(sp * 1.7); let n2 = fbm(sp * 5.0 + 9.0);
            let k = 1.0 - r + (n - 0.5) * 1.5;
            let a = smoothstep(0.18, 0.5, k);
            let ember = smoothstep(0.45, 0.62, n2) * a;
            o.col = vec4f(mix(vec3f(0.10, 0.045, 0.02), vec3f(0.012, 0.01, 0.01), smoothstep(0.2, 0.6, k)), a * 0.93);
            o.surf = vec4f(-0.05 - 0.13 * n2, 0.05, 0.25 + ember * 0.8, a * v.c.x);
        }
        case 4: { // paint blot, a lobed flower like the original
            let s = seed * 40.0;
            var f = 0.0; // metaballs: a body and round lobes
            f += 0.30 / (dot(v.uv, v.uv) * 1.6 + 0.02);
            let n = 5.0 + floor(hash1(s) * 2.99);
            for (var i = 0; i < i32(n); i++) {
                let fi = f32(i);
                let la = (fi + (hash1(s + fi) - 0.5) * 0.5) / n * 6.283 + s; let lr = 0.52 + 0.12 * hash1(s + fi * 5.0);
                let q = v.uv - vec2f(cos(la), sin(la)) * lr;
                f += (0.022 + 0.020 * hash1(s + fi * 9.0)) / (dot(q, q) + 0.004);
            }
            var d = pow(1.12 / f, 0.6);
            for (var i = 0; i < 4; i++) { // droplets thrown around
                let fi = f32(i); let da = hash1(s + fi) * 6.283; let dr = 0.88 + 0.07 * hash1(s + fi * 3.0);
                let rr = 0.025 + 0.045 * hash1(s + fi * 7.0);
                d = min(d, length(v.uv - vec2f(cos(da), sin(da)) * dr) / rr);
            }
            let px = fwidth(d) + 0.001;
            let a = 1.0 - smoothstep(1.0 - px, 1.0, d);
            let line = smoothstep(0.945 - px, 0.965, d);
            o.col = vec4f(mix(v.c.rgb, v.c.rgb * 0.12, line * 0.85), a);
            let dome = sqrt(max(0.0, 1.0 - d * d));
            o.surf = vec4f(0.22 * pow(dome, 0.7) + 0.03 * sin(r * 9.0 + s), 1.0, 0.0, a);
        }
        case 5: { // phaser melt
            let rr = r + (fbm(sp * 4.0) - 0.5) * 0.35;
            let a = smoothstep(0.95, 0.75, rr); let core = smoothstep(0.62, 0.4, rr);
            o.col = vec4f(mix(vec3f(0.05, 0.02, 0.05), vec3f(0.0), core), a * 0.96);
            o.surf = vec4f(mix(0.06, -0.55, core), 0.8, mix(1.15, 0.3, core), a);
        }
        case 6: { // stamp print
            let cell = floor(v.c.w + 0.5);
            let q = (v.uv * 0.5 + 0.5);
            let ink = textureSampleLevel(t_extra, smp, vec2f((q.x + cell) / 10.0, q.y), 0.0).r;
            let worn = smoothstep(0.18, 0.5, fbm(sp * 6.0) + 0.12);
            o.col = vec4f(v.c.rgb, ink * worn * 0.94);
            o.surf = vec4f(0.008, 0.35, 0.0, ink * worn * 0.8);
        }
        case 7: { // termite tunnel
            let a = smoothstep(1.0, 0.7, r + (vnoise(sp * 12.0) - 0.5) * 0.7);
            o.col = vec4f(vec3f(0.09, 0.055, 0.03) * (0.4 + vnoise(sp * 20.0)), a);
            o.surf = vec4f(-0.17 - 0.06 * vnoise(sp * 15.0), 0.05, 0.0, a);
        }
        case 8: { // squished termite
            let n = fbm(vec2f(cos(ang), sin(ang)) * 2.4 + seed * 30.0);
            var d = r / (0.28 + 0.62 * n);
            for (var i = 0; i < 9; i++) {
                let fi = f32(i) + seed * 31.0; let da = hash1(fi) * 6.283; let dr = 0.45 + 0.45 * hash1(fi * 3.3);
                d = min(d, length(v.uv - vec2f(cos(da), sin(da)) * dr) / (0.03 + 0.07 * hash1(fi * 7.1)));
            }
            let a = 1.0 - smoothstep(0.9, 1.0, d);
            let bits = smoothstep(0.62, 0.7, vnoise(sp * 9.0)) * smoothstep(0.5, 0.2, r);
            o.col = vec4f(mix(vec3f(0.55, 0.012, 0.01) * (0.6 + 0.6 * n), vec3f(0.10, 0.04, 0.02), bits), a * 0.97);
            o.surf = vec4f(0.10 * sqrt(max(0.0, 1.0 - min(d, 1.0))) + bits * 0.1 + 0.02, 0.95, 0.0, a);
        }
        case 9: { // saw cut: c = (half width, depth)
            let cap = max(abs(p.x) - (v.size.x - v.size.y), 0.0);
            let d = length(vec2f(cap, p.y)) + (vnoise(v.px * 0.45) - 0.5) * v.c.x * 1.1;
            let core = smoothstep(v.c.x, v.c.x * 0.7, d);
            let burr = smoothstep(v.c.x * 2.1, v.c.x, d) * (1.0 - core);
            o.col = vec4f(mix(vec3f(0.55, 0.5, 0.42) * (0.5 + hash2(floor(v.px))), vec3f(0.008), core), max(core, burr * 0.55));
            o.surf = vec4f(mix(0.07, -v.c.y, core), 0.15, 0.0, max(core, burr));
        }
        case 10: { // washing: bring the original pixels back
            let a = smoothstep(1.0, 0.75, r + (fbm(sp * 2.0) - 0.5) * 0.35);
            o.col = vec4f(textureLoad(t_orig, vec2i(v.pos.xy), 0).rgb, a);
            o.surf = vec4f(0.0, 0.0, -1.0, a);
        }
        case 11: { // void left by the black hole, with matter smeared around it
            let sw = ang + 5.0 * r;
            let streak = vnoise(vec2f(sw * 4.0 + 30.0, r * 5.0 + seed * 40.0)) * 0.6 + vnoise(vec2f(sw * 11.0 + 80.0, r * 3.0)) * 0.4;
            let core = smoothstep(0.62, 0.55, r + (streak - 0.5) * 0.10);
            let a = max(core, smoothstep(1.0, 0.6, r + streak * 0.35) * smoothstep(0.35, 0.65, streak));
            o.col = vec4f(mix(vec3f(0.03, 0.01, 0.05), vec3f(0.0), core), a * 0.97);
            o.surf = vec4f(mix(-0.10 * streak, -0.8, core), 0.4, 0.45 * smoothstep(0.5, 0.62, r) * (1.0 - smoothstep(0.62, 0.75, r)), a);
        }
        case 12: { // magnetised picture tube
            let n = fbm(sp * 0.35);
            let a = smoothstep(1.0, 0.1, r) * v.c.x;
            o.col = vec4f(hue(r * 0.9 + n * 1.3 + v.c.y) * 0.95 + 0.03, a);
            o.surf = vec4f(0.0);
        }
        case 13: { // coffee
            // colour and depth depend on the place, not on the drop, so puddles merge without seams
            let rr = r + (fbm(sp * 0.9) - 0.5) * 0.5 * (1.0 - v.c.x); let n = fbm(v.px / G.u * 0.7);
            let a = smoothstep(0.90, 0.84 - 0.2 * v.c.x, rr);
            o.col = vec4f(mix(vec3f(0.30, 0.155, 0.065), vec3f(0.17, 0.075, 0.025), smoothstep(0.3, 0.65, n)), a * 0.86);
            o.surf = vec4f(0.04, 0.2, 0.0, smoothstep(0.92, 0.60, rr));
        }
        case 14: { // whipped cream
            let n = vnoise(sp * 1.1); let fold = 0.5 + 0.5 * sin(ang * 3.0 + r * 13.0 + vnoise(sp * 0.8 + 4.0) * 7.0);
            let lobes = 0.78 + 0.07 * sin(ang * 7.0 + seed * 40.0) + 0.06 * sin(ang * 4.0 + seed * 77.0);
            var d = r / lobes + (n - 0.5) * 0.14;
            for (var i = 0; i < 7; i++) { // blobs thrown around
                let fi = f32(i) + seed * 53.0; let da = hash1(fi) * 6.283; let dr = 0.84 + 0.09 * hash1(fi * 3.3);
                d = min(d, length(v.uv - vec2f(cos(da), sin(da)) * dr) / (0.03 + 0.045 * hash1(fi * 7.1)));
            }
            let a = smoothstep(1.0, 0.95, d);
            o.col = vec4f(vec3f(1.0, 0.965, 0.89) - vec3f(0.03, 0.05, 0.08) * fold, a);
            o.surf = vec4f(0.10 + 0.26 * pow(max(0.0, 1.0 - d), 0.5) + 0.06 * fold * smoothstep(1.0, 0.6, d), 0.55, 0.0, a);
        }
        case 15: { // dent: c = (depth, darkness)
            let rr = r + (fbm(sp * 1.4) - 0.5) * 0.25;
            let a = smoothstep(1.0, 0.8, rr); let bowl = max(0.0, 1.0 - rr * rr);
            let web = 1.0 - smoothstep(0.0, 0.05, voronoi(sp * 1.9).x);
            o.col = vec4f(mix(vec3f(0.10, 0.10, 0.12), vec3f(0.01), web), a * mix(v.c.y * bowl, 0.85, web));
            o.surf = vec4f(-v.c.x * bowl - web * 0.05, 0.75, 0.0, a);
        }
        case 16: { // disc torn out by the plunger, showing the board behind
            let rr = r + (vnoise(vec2f(ang * 6.0 + 30.0, seed * 60.0)) - 0.5) * 0.10;
            let a = smoothstep(0.98, 0.94, rr);
            let g = abs(fract(p * 2.6 + seed) - 0.5); let id = hash2(floor(p * 2.6 + seed) + seed * 90.0);
            let trace = smoothstep(0.07, 0.04, select(g.x, g.y, id > 0.5));
            let chip = step(0.86, id) * step(max(g.x, g.y), 0.36);
            var c = mix(vec3f(0.02, 0.20, 0.09), vec3f(0.55, 0.42, 0.12), trace);
            c = mix(c, vec3f(0.03), chip);
            let rim = smoothstep(0.86, 0.95, rr);
            o.col = vec4f(mix(c, vec3f(0.5), rim * 0.7), a);
            o.surf = vec4f(mix(-0.55 + trace * 0.05 + chip * 0.16, -0.05, rim), 0.45, 0.0, a);
        }
        default: {}
    }
    return o;
}
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(corner(i), 0.0, 1.0); }
@fragment fn fs_cool() -> @location(0) vec4f { return vec4f(0.0); }
