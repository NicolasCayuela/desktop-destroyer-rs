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
            let a = smoothstep(1.0, 0.72, r + (fbm(sp * 3.0) - 0.45) * 0.7) * smoothstep(1.0, 0.86, r);
            let tone = mix(0.03, 0.8, pow(hash2(q.yz * 3.1 + seed), 2.0));
            o.col = vec4f(mix(vec3f(tone), vec3f(0.0), edge), a * mix(0.42, 0.95, edge));
            let tilt = dot(fract(sp * 3.6) - 0.5, id - 0.5) * 0.5;
            o.surf = vec4f(-0.1 * (1.0 - r) + tilt * 0.25 - edge * 0.06, 0.95, 0.0, a);
        }
        case 2: { // bullet hole
            let dir = vec2f(cos(ang), sin(ang));
            let rr = r * (1.0 + 0.3 * (vnoise(dir * 2.5 + seed * 50.0) - 0.5));
            let hole = smoothstep(0.34, 0.27, rr);
            let rim = smoothstep(0.72, 0.36, rr);
            let rays = smoothstep(0.93, 1.0, vnoise(dir * 5.0 + seed * 77.0) + 0.1) * smoothstep(1.0, 0.5, r);
            let chip = 0.55 + 0.45 * vnoise(sp * 14.0);
            o.col = vec4f(mix(vec3f(chip * 0.62), vec3f(0.0), max(hole, rays)), max(max(hole, rim * 0.72), rays * 0.9));
            o.surf = vec4f(mix(-0.1 * rim, -0.5, hole), 0.5, hole * 0.0 + rim * 0.35 * (1.0 - hole), max(max(hole, rim), rays));
        }
        case 3: { // scorch
            let n = fbm(sp * 1.7); let n2 = fbm(sp * 5.0 + 9.0);
            let k = 1.0 - r + (n - 0.5) * 1.5;
            let a = smoothstep(0.18, 0.5, k) * smoothstep(1.0, 0.82, r);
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
            o.surf = vec4f(0.22 * pow(max(dome, 1e-4), 0.7) + 0.03 * sin(r * 9.0 + s), 1.0, 0.0, a);
        }
        case 5: { // phaser melt with true violet neon-cooling rim
            let rr = r + (fbm(sp * 4.0) - 0.5) * 0.35;
            let a = smoothstep(0.95, 0.75, rr) * smoothstep(1.0, 0.86, r); let core = smoothstep(0.62, 0.4, rr);
            o.col = vec4f(mix(vec3f(0.32, 0.06, 0.46), vec3f(0.0), core), a * 0.96);
            o.surf = vec4f(mix(0.06, -0.55, core), 0.8, mix(1.15, 0.3, core), a);
        }
        case 6: { // wet glossy rubber-stamp print
            let cell = floor(v.c.w + 0.5);
            let q = (v.uv * 0.5 + 0.5);
            let ink = textureSampleLevel(t_extra, smp, vec2f((q.x + cell) / 12.0, q.y), 0.0).r;
            let worn = smoothstep(0.18, 0.5, fbm(sp * 6.0) + 0.12);
            o.col = vec4f(v.c.rgb, ink * worn * 0.95);
            o.surf = vec4f(0.028 * ink, 0.78, 0.0, ink * worn * 0.88);
        }
        case 7: { // termite tunnel with raised chewed-sawdust rim
            let rr = r + (vnoise(sp * 12.0) - 0.5) * 0.55;
            let a = smoothstep(1.0, 0.72, rr) * smoothstep(1.0, 0.85, r);
            let rim = smoothstep(0.45, 0.75, rr) * a;
            let pit = 1.0 - rim;
            let col = mix(vec3f(0.07, 0.04, 0.02), vec3f(0.24, 0.16, 0.09), rim) * (0.55 + 0.75 * vnoise(sp * 20.0));
            o.col = vec4f(col, a);
            o.surf = vec4f(mix(-0.20, 0.045, rim) - 0.04 * vnoise(sp * 15.0) * pit, 0.08, 0.0, a);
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
        case 9: { // saw cut / razor slit: c = (half width, depth, clean_slit 0/1)
            let cap = max(abs(p.x) - (v.size.x - v.size.y), 0.0);
            let clean = step(0.5, v.c.z);
            let jitter = (vnoise(v.px * 0.45) - 0.5) * v.c.x * mix(1.1, 0.25, clean);
            let d = length(vec2f(cap, p.y)) + jitter;
            let core = smoothstep(v.c.x, v.c.x * 0.7, d);
            let burr = smoothstep(v.c.x * mix(2.1, 1.5, clean), v.c.x, d) * (1.0 - core);
            let edge_col = mix(vec3f(0.55, 0.5, 0.42) * (0.5 + hash2(floor(v.px))), vec3f(0.82, 0.88, 0.96), clean);
            o.col = vec4f(mix(edge_col, vec3f(0.008), core), max(core, burr * mix(0.55, 0.72, clean)));
            o.surf = vec4f(mix(0.07, -v.c.y, core), mix(0.15, 0.85, clean), burr * mix(0.55, 0.0, clean), max(core, burr));
        }
        case 10: { // washing: bring the original pixels back
            let a = smoothstep(1.0, 0.75, r + (fbm(sp * 2.0) - 0.5) * 0.35);
            o.col = vec4f(textureLoad(t_orig, vec2i(v.pos.xy), 0).rgb, a);
            o.surf = vec4f(0.0, 0.0, -1.0, a);
        }
        case 11: { // permanent gravitational-lensing vortex scar left when a black hole collapses
            let warp_a = smoothstep(1.0, 0.20, r);
            let sw = ang + 5.8 * pow(max(1.0 - r, 0.0), 1.85);
            let sdir = vec2f(cos(sw), sin(sw));
            let streak = vnoise(sdir * 4.0 + vec2f(r * 5.0, seed * 40.0)) * 0.6 + vnoise(sdir * 10.0 + vec2f(r * 3.0, 19.0)) * 0.4;
            // Tight collapsed singularity core so 76% of the area shows vividly warped desktop pixels!
            let core = smoothstep(0.25, 0.19, r + (streak - 0.5) * 0.04);
            // Gravitational lens pinch + spiral drag with chromatic R/G/B dispersion
            let pulled_r = mix(r, pow(max(r, 1e-4), 0.52) * 1.15, warp_a);
            let base_uv = sdir * pulled_r;
            let disp_px = rot((base_uv - v.uv) * v.size * G.u, v.b.x);
            let ca = rot(vec2f(-sin(ang), cos(ang)) * (0.045 * warp_a * v.size.x * G.u), v.b.x);
            let uv_r = clamp((v.pos.xy + disp_px + ca) / G.res, vec2f(0.0), vec2f(1.0));
            let uv_g = clamp((v.pos.xy + disp_px) / G.res, vec2f(0.0), vec2f(1.0));
            let uv_b = clamp((v.pos.xy + disp_px - ca) / G.res, vec2f(0.0), vec2f(1.0));
            let warped = vec3f(
                textureSampleLevel(t_orig, smp, uv_r, 0.0).r,
                textureSampleLevel(t_orig, smp, uv_g, 0.0).g,
                textureSampleLevel(t_orig, smp, uv_b, 0.0).b,
            );
            // Glowing Einstein photon ring + subtle fiery accretion rim around the collapsed singularity
            let dp = (r - 0.25) * 18.0; let dh = (r - 0.34) * 7.5;
            let photon = exp(-(dp * dp));
            let halo = exp(-(dh * dh)) * (0.55 + 0.65 * streak);
            var col = warped * mix(1.0, 0.72, smoothstep(0.55, 0.24, r));
            col = mix(col, vec3f(0.01, 0.008, 0.02), core);
            col += vec3f(1.35, 0.52, 0.14) * halo * 0.65 + vec3f(1.2, 0.95, 0.85) * photon * 0.95;
            let alpha = max(core, smoothstep(1.0, 0.68, r) * 0.98);
            o.col = vec4f(clamp(col, vec3f(0.0), vec3f(1.0)), alpha);
            o.surf = vec4f(mix(-0.24 * warp_a, -0.92, core), 0.72, (photon * 1.1 + halo * 0.6), alpha);
        }
        case 12: { // magnetised CRT picture tube: real RGB degauss shift + scanlines preserving desktop
            let n = fbm(sp * 0.35);
            let fall = smoothstep(1.0, 0.08, r);
            let a = fall * min(v.c.x * 2.4, 0.85);
            let dir = vec2f(cos(ang + n * 1.5), sin(ang + n * 1.5)) * (fall * 10.0);
            let uv_r = clamp((v.pos.xy + dir) / G.res, vec2f(0.0), vec2f(1.0));
            let uv_g = clamp(v.pos.xy / G.res, vec2f(0.0), vec2f(1.0));
            let uv_b = clamp((v.pos.xy - dir) / G.res, vec2f(0.0), vec2f(1.0));
            let crt = vec3f(
                textureSampleLevel(t_orig, smp, uv_r, 0.0).r,
                textureSampleLevel(t_orig, smp, uv_g, 0.0).g,
                textureSampleLevel(t_orig, smp, uv_b, 0.0).b,
            );
            let tint = hue(r * 0.9 + n * 1.3 + v.c.y);
            let scan = 0.88 + 0.12 * sin(v.pos.y * 2.1);
            o.col = vec4f(mix(crt, tint * (0.45 + 0.65 * crt), 0.52) * scan, a);
            o.surf = vec4f(0.0);
        }
        case 13: { // glossy coffee puddle with dried capillary coffee-ring rim
            let rr = r + (fbm(sp * 0.9) - 0.5) * 0.5 * (1.0 - v.c.x); let n = fbm(v.px / G.u * 0.7);
            let a = smoothstep(0.90, 0.84 - 0.2 * v.c.x, rr);
            let ring = smoothstep(0.68, 0.86, rr) * a;
            var col = mix(vec3f(0.32, 0.165, 0.07), vec3f(0.18, 0.08, 0.028), smoothstep(0.3, 0.65, n));
            col = mix(col, vec3f(0.09, 0.035, 0.01), ring * 0.65);
            o.col = vec4f(col, a * mix(0.84, 0.95, ring));
            o.surf = vec4f(0.045 + 0.015 * ring, 0.85, 0.0, smoothstep(0.92, 0.60, rr));
        }
        case 14: { // whipped cream pie with glossy maraschino cherry & optional flavor tint (c.a > 0.5)
            let n = vnoise(sp * 1.1); let fold = 0.5 + 0.5 * sin(ang * 3.0 + r * 13.0 + vnoise(sp * 0.8 + 4.0) * 7.0);
            let lobes = 0.78 + 0.07 * sin(ang * 7.0 + seed * 40.0) + 0.06 * sin(ang * 4.0 + seed * 77.0);
            var d = r / lobes + (n - 0.5) * 0.14;
            for (var i = 0; i < 7; i++) { // blobs thrown around
                let fi = f32(i) + seed * 53.0; let da = hash1(fi) * 6.283; let dr = 0.84 + 0.09 * hash1(fi * 3.3);
                d = min(d, length(v.uv - vec2f(cos(da), sin(da)) * dr) / (0.03 + 0.045 * hash1(fi * 7.1)));
            }
            let a = smoothstep(1.0, 0.95, d);
            let cream_base = select(vec3f(1.0, 0.965, 0.89), v.c.rgb, v.c.a > 0.5);
            let ch_off = vec2f(hash1(seed * 17.0) - 0.5, hash1(seed * 29.0) - 0.5) * 0.24;
            let ch_d = length(v.uv - ch_off);
            let cherry = smoothstep(0.115, 0.085, ch_d);
            let ch_glint = smoothstep(0.045, 0.01, length(v.uv - ch_off - vec2f(-0.035, -0.035))) * cherry;
            var col = cream_base - vec3f(0.03, 0.05, 0.08) * fold;
            col = mix(col, vec3f(0.76, 0.03, 0.05) + vec3f(0.9) * ch_glint, cherry);
            o.col = vec4f(col, a);
            let h_cream = 0.10 + 0.26 * sqrt(max(0.0, 1.0 - d)) + 0.06 * fold * smoothstep(1.0, 0.6, d);
            o.surf = vec4f(mix(h_cream, 0.42, cherry), mix(0.58, 0.98, cherry), 0.0, a);
        }
        case 15: { // dent (c.z < 0.5) or Steamroller ribbed drum track (c.z > 0.5): c = (depth, darkness, track_mode)
            if (v.c.z > 0.5) {
                let box_a = smoothstep(1.0, 0.86, abs(v.uv.x)) * smoothstep(1.0, 0.84, abs(v.uv.y));
                let ribs = 0.5 + 0.5 * sin(v.uv.x * 22.0);
                let edge_tire = smoothstep(0.62, 0.78, abs(v.uv.y));
                let tread = mix(ribs * 0.55, 0.85, edge_tire);
                o.col = vec4f(vec3f(0.08, 0.08, 0.09), box_a * v.c.y * (0.45 + 0.55 * tread));
                o.surf = vec4f(-v.c.x * (0.4 + 0.6 * tread), 0.55, 0.0, box_a);
            } else {
                let rr = r + (fbm(sp * 1.4) - 0.5) * 0.25;
                let a = smoothstep(1.0, 0.8, rr) * smoothstep(1.0, 0.88, r); let bowl = max(0.0, 1.0 - rr * rr);
                let web = 1.0 - smoothstep(0.0, 0.05, voronoi(sp * 1.9).x);
                o.col = vec4f(mix(vec3f(0.10, 0.10, 0.12), vec3f(0.01), web), a * mix(v.c.y * bowl, 0.85, web));
                o.surf = vec4f(-v.c.x * bowl - web * 0.05, 0.75, 0.0, a);
            }
        }
        case 16: { // disc torn out by the plunger, showing the board behind
            let rr = r + (vnoise(vec2f(cos(ang), sin(ang)) * 5.0 + seed * 60.0) - 0.5) * 0.10;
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
        case 17: { // ice crystal / frost (Snowball, Freeze ray): tilted crystal facets & refracted desktop
            let cr = voronoi(sp * 2.8);
            let cr2 = voronoi(sp * 7.2 + seed * 5.0);
            let id = hash22(cr.yz + seed);
            let facet_tilt = dot(fract(sp * 2.8) - 0.5, id - 0.5);
            let crystal = smoothstep(0.0, 0.20, cr.x);
            let edge = max(1.0 - smoothstep(0.0, 0.065, cr.x), (1.0 - smoothstep(0.0, 0.08, cr2.x)) * 0.55);
            let a = smoothstep(0.94, 0.42, r + (fbm(sp * 2.4) - 0.5) * 0.52) * smoothstep(1.0, 0.84, r);
            let refr_px = clamp((v.pos.xy + (id - 0.5) * 10.0 * a) / G.res, vec2f(0.0), vec2f(1.0));
            let bg = textureSampleLevel(t_orig, smp, refr_px, 0.0).rgb;
            let glint = pow(max(hash2(cr.yz * 5.3 + seed), 1e-4), 6.0) * crystal;
            let ice = mix(vec3f(0.62, 0.87, 1.0), vec3f(0.96, 0.99, 1.0), clamp(edge * 0.85 + glint * 0.7 + id.x * 0.25, 0.0, 1.0));
            o.col = vec4f(mix(bg * vec3f(0.85, 0.95, 1.0), ice, clamp(0.45 + 0.45 * edge + 0.25 * a, 0.0, 0.95)), a * 0.90);
            o.surf = vec4f(0.14 * crystal + facet_tilt * 0.16 + 0.09 * edge, 0.98, 0.0, a);
        }
        case 18: { // geometric / screen effect: c.w = 0 white eraser, 1 vacuum checkerboard, 2 BSOD blue, 3 bevelled block
            let mode = i32(v.c.w + 0.5);
            if (mode == 0) {
                // Soft rubber smudge streaks + tiny pink/white eraser crumb flecks
                let smudge = 0.88 + 0.12 * fbm(vec2f(v.px.x * 0.18, v.px.y * 0.06) + seed * 17.0);
                let a = smoothstep(1.0, 0.64, r + (fbm(sp * 3.0) - 0.5) * 0.16) * smoothstep(1.0, 0.88, r);
                let crumb = smoothstep(0.18, 0.06, voronoi(sp * 9.0 + seed * 23.0).x) * step(0.76, hash2(floor(sp * 9.0) + seed)) * smoothstep(0.95, 0.55, r);
                var c = vec3f(0.96, 0.95, 0.93) * smudge;
                c = mix(c, vec3f(0.96, 0.72, 0.76), crumb * 0.75);
                o.col = vec4f(c, max(a * 0.94, crumb * 0.88));
                o.surf = vec4f(0.06 * crumb, 0.12, 0.0, max(a, crumb));
            } else if (mode == 1) {
                // Vacuum transparency cutout with recessed inner shadow rim
                let a = smoothstep(1.0, 0.78, r);
                let rim = smoothstep(0.68, 0.94, r) * a;
                let chk = (i32(floor(v.px.x / 14.0)) + i32(floor(v.px.y / 14.0))) & 1;
                let base = select(vec3f(0.76), vec3f(0.94), chk == 0) * mix(1.0, 0.68, rim);
                o.col = vec4f(base, a);
                o.surf = vec4f(mix(-0.18, -0.02, rim), 0.08, 0.0, a);
            } else if (mode == 2) {
                // Authentic Windows 10/11 Blue Screen of Death with glitch-row tearing, scanlines & glow!
                let b = smoothstep(1.0, 0.992, max(abs(v.uv.x), abs(v.uv.y)));
                let row = floor(v.uv.y * 34.0);
                let tear = (hash1(row + seed * 19.0) - 0.5) * 0.075 * step(0.88, hash1(row * 3.1 + seed));
                let q = vec2f(clamp(v.uv.x * 0.5 + 0.5 + tear, 0.0, 1.0), v.uv.y * 0.5 + 0.5);
                let ink = textureSampleLevel(t_extra, smp, vec2f((10.0 + q.x * 2.0) / 12.0, q.y), 0.0).r;
                let scan = 0.94 + 0.06 * sin(v.px.y * 1.5);
                o.col = vec4f(mix(vec3f(0.0, 0.47, 0.84), vec3f(1.0, 1.0, 1.0), ink) * scan, b * 0.99);
                o.surf = vec4f(0.0, 0.08, 0.45 * b, b);
            } else if (mode == 3) {
                // Crisp 4-sided directional 3D bevelled Tetris block
                let d = max(abs(v.uv.x), abs(v.uv.y));
                let a = smoothstep(1.0, 0.94, d);
                let top_left = smoothstep(0.74, 0.92, max(-v.uv.x, -v.uv.y));
                let bot_right = smoothstep(0.74, 0.92, max(v.uv.x, v.uv.y));
                let inner = smoothstep(0.68, 0.54, d);
                var c = v.c.rgb * (0.94 + 0.16 * inner);
                c = mix(c, min(v.c.rgb * 1.45 + 0.22, vec3f(1.0)), top_left * 0.75);
                c = mix(c, v.c.rgb * 0.38, bot_right * 0.85);
                o.col = vec4f(c, a * 0.98);
                o.surf = vec4f(mix(0.22, 0.04, max(top_left, bot_right)), 0.90, 0.0, a);
            } else if (mode == 4) {
                // Retro neon-blue Pac-Man arcade tunnel with occasional glowing yellow pellet dot
                let a = smoothstep(1.0, 0.84, r);
                let rim = smoothstep(0.72, 0.88, r) * smoothstep(1.0, 0.88, r);
                let dot_m = smoothstep(0.18, 0.12, r) * step(0.70, hash1(seed * 41.0));
                var c = mix(vec3f(0.01, 0.01, 0.03), vec3f(0.14, 0.36, 1.0), rim * 0.92);
                c = mix(c, vec3f(1.0, 0.92, 0.22), dot_m);
                o.col = vec4f(c, a);
                o.surf = vec4f(-0.35, 0.25, max(rim * 0.85, dot_m * 1.1), a);
            } else {
                // MCU Blip Voronoi ash-void with glowing amber-gold dissolution rim (Gauntlet)
                let v_c = voronoi(sp * 5.2 + seed * 17.0);
                let rr = r + (v_c.x - 0.35) * 0.42;
                let a = smoothstep(0.95, 0.72, rr) * smoothstep(1.0, 0.86, r);
                let rim = smoothstep(0.58, 0.82, rr) * a;
                let flake = smoothstep(0.22, 0.08, v_c.x) * a;
                var c = mix(vec3f(0.03, 0.025, 0.03), vec3f(0.18, 0.14, 0.10), flake * 0.7);
                c = mix(c, vec3f(1.0, 0.72, 0.24), rim * 0.9);
                o.col = vec4f(c, a * 0.96);
                o.surf = vec4f(mix(-0.28, 0.06, rim), 0.35, rim * 1.15, a);
            }
        }
        case 19: { // glowing portal oval / keyhole / acid melt ring: c.rgb = color, c.w = 0 portal, 1 keyhole, 2 acid burn
            let mode = i32(v.c.w + 0.5);
            if (mode == 0) {
                let q = v.uv * vec2f(1.35, 1.0);
                let d = length(q);
                let pa = atan2(q.y, q.x);
                let swirl = fbm(vec2f(cos(pa + d * 4.5), sin(pa + d * 4.5)) * 2.4 + d * 3.0 + seed * 11.0);
                let core = smoothstep(0.76, 0.58, d);
                let ring = smoothstep(0.20, 0.02, abs(d - 0.76));
                let hot = smoothstep(0.07, 0.0, abs(d - 0.75));
                let a = max(core, ring);
                let inner_c = mix(vec3f(0.015, 0.02, 0.06), v.c.rgb * 0.55, swirl * smoothstep(0.15, 0.72, d));
                var c = mix(v.c.rgb * 1.35, inner_c, core * (1.0 - ring * 0.85));
                c = mix(c, vec3f(1.0, 0.98, 0.96), hot * 0.85);
                o.col = vec4f(c, a * 0.97);
                o.surf = vec4f(mix(0.16, -0.68, core), 0.95, ring * 1.25 + hot * 0.8, a);
            } else if (mode == 1) {
                // Kingdom Hearts radiant Keyhole Seal: beveled metallic lockplate + recessed keyhole + light rays!
                let top = length(v.uv - vec2f(0.0, -0.25)) - 0.34;
                let bot = max(abs(v.uv.x) - mix(0.13, 0.28, clamp(v.uv.y + 0.1, 0.0, 1.0)), abs(v.uv.y - 0.34) - 0.42);
                let d = min(top, bot);
                let hole = smoothstep(0.05, -0.02, d);
                let plate = smoothstep(0.24, 0.14, d) * (1.0 - hole);
                let rays = smoothstep(0.98, 0.25, r) * pow(max(0.5 + 0.5 * cos(ang * 8.0), 0.0), 4.0) * 0.65;
                var c = mix(vec3f(0.32, 0.26, 0.14), vec3f(1.0, 0.96, 0.72), hole);
                c = mix(v.c.rgb * 1.2, c, max(hole, plate));
                let a = max(max(hole, plate), rays);
                o.col = vec4f(c, a * 0.97);
                o.surf = vec4f(mix(0.20 * plate, -0.52, hole), 0.94, hole * 1.3 + rays * 0.9, a);
            } else {
                // deeply eaten corrosive acid pit with terraced floor, charred rim & sizzling Voronoi bubbles
                let rr = r + (fbm(sp * 3.2) - 0.5) * 0.36;
                let guard = smoothstep(1.0, 0.86, r);
                let a = smoothstep(0.90, 0.66, rr) * guard;
                let pit = smoothstep(0.68, 0.38, rr) * a;
                let rim = smoothstep(0.46, 0.72, rr) * smoothstep(0.92, 0.74, rr) * guard;
                let char_ring = smoothstep(0.94, 0.78, rr) * (1.0 - pit) * guard;
                let b_vor = voronoi(sp * 6.5 + seed * 11.0);
                let bub = smoothstep(0.16, 0.04, b_vor.x) * step(0.55, hash2(b_vor.yz + seed)) * a;
                let bub_rim = smoothstep(0.10, 0.02, abs(b_vor.x - 0.08)) * step(0.55, hash2(b_vor.yz + seed)) * a;
                let floor_tex = 0.4 + 0.6 * fbm(sp * 9.0);
                var c = mix(vec3f(0.03, 0.03, 0.02), vec3f(0.015, 0.045, 0.02) * floor_tex, pit);
                c = mix(c, v.c.rgb * 1.15, clamp(rim * 0.95 + bub * 0.55 + bub_rim * 0.9, 0.0, 1.0));
                o.col = vec4f(c, max(a, char_ring * 0.75) * 0.97);
                let h = mix(mix(-0.08, 0.11, rim), -0.72 + 0.10 * floor_tex, pit) + bub * 0.22;
                o.surf = vec4f(h, mix(0.25, 0.96, max(pit, max(rim, bub))), max(rim * 1.15, bub_rim * 1.3), max(a, char_ring * 0.6));
            }
        }
        case 20: { // special imprint: c.w = 0 swatter grid, 1 lipstick kiss, 2 colored goo/yolk/ketchup/slime
            let mode = i32(v.c.w + 0.5);
            if (mode == 0) {
                // Framed fly swatter paddle grid with rounded outer rim
                let d_box = max(abs(v.uv.x), abs(v.uv.y));
                let box_a = smoothstep(0.98, 0.92, d_box);
                let rim = smoothstep(0.84, 0.90, d_box) * box_a;
                let g = min(abs(fract(v.uv.x * 5.0) - 0.5), abs(fract(v.uv.y * 5.0) - 0.5));
                let wire = max(smoothstep(0.14, 0.06, g) * box_a, rim);
                o.col = vec4f(v.c.rgb * (0.82 + 0.28 * rim), wire * 0.86);
                o.surf = vec4f(mix(-0.08, 0.06, rim), 0.45, 0.0, wire);
            } else if (mode == 1) {
                // Pillowed lipstick kiss with fine radial lip-crease texture & organic edge breakup
                let x = abs(v.uv.x);
                let upper = length(vec2f((x - 0.28) * 1.5, (v.uv.y + 0.22 + 0.14 * cos(x * 4.0)) * 2.6)) - 0.62;
                let lower = length(vec2f(x * 1.2, (v.uv.y - 0.22) * 2.2)) - 0.70;
                let ld = min(upper, lower);
                let gap = smoothstep(0.02, 0.11, abs(v.uv.y));
                let crease = 0.72 + 0.28 * sin(v.uv.x * 44.0 + fbm(sp * 5.0) * 4.0);
                let edge_n = (fbm(sp * 6.0) - 0.5) * 0.08;
                let a = smoothstep(0.07, -0.05, ld + edge_n) * gap;
                let pillow = clamp(-ld / 0.35, 0.0, 1.0);
                o.col = vec4f(v.c.rgb * crease * (0.85 + 0.25 * pillow), a * 0.94);
                o.surf = vec4f(0.11 * pillow * crease, 0.88, 0.0, a);
            } else {
                // 3D glossy translucent gelatinous goo (slime, ketchup, egg white, egg yolk) with Beer-Lambert absorption
                let rr = r + (fbm(sp * 2.0) - 0.5) * 0.36;
                let guard = smoothstep(1.0, 0.86, r);
                let a = smoothstep(0.92, 0.70, rr) * guard;
                let dome = sqrt(max(0.0, 1.0 - min(rr * rr / 0.85, 1.0)));
                let refract_px = clamp((v.pos.xy - rot(v.uv, v.b.x) * dome * 14.0) / G.res, vec2f(0.0), vec2f(1.0));
                let bg = textureSampleLevel(t_orig, smp, refract_px, 0.0).rgb;
                let l_dir = rot(vec2f(-0.28, -0.28), -v.b.x);
                let sp_k = max(0.0, 1.0 - length(v.uv - l_dir) * 1.85);
                let spec = sp_k * sp_k * sp_k * sp_k * sp_k;
                let ca_k = max(0.0, 1.0 - length(v.uv + l_dir * 0.95) * 1.45);
                let caustic = ca_k * ca_k * dome;
                let meniscus = smoothstep(0.68, 0.90, rr);
                let absorb = 1.0 - exp(-dome * 2.1);
                let trans = bg * mix(vec3f(0.88), v.c.rgb, 0.65);
                var jelly = mix(trans, v.c.rgb, 0.32 + 0.58 * absorb);
                jelly += v.c.rgb * 0.35 * caustic + vec3f(0.75) * spec;
                jelly *= mix(1.0, 0.78, meniscus * 0.65);
                let ripple = (fbm(sp * 3.8) - 0.5) * 0.035 * dome;
                o.col = vec4f(jelly, a * mix(0.72, 0.94, absorb));
                o.surf = vec4f(0.30 * pow(max(dome, 1e-4), 0.72) + ripple, 1.0, 0.0, a);
            }
        }
        case 21: { // planted steel nail (Nail Gun): 3D bevelled steel head, glint, shadow & glass stress cracks
            let head = smoothstep(0.50, 0.44, r);
            let bevel = smoothstep(0.49, 0.34, r);
            let rim = smoothstep(0.06, 0.015, abs(r - 0.36)) * head;
            let waffle = 0.92 + 0.08 * sin(v.uv.x * 42.0) * sin(v.uv.y * 42.0);
            let l_off = rot(vec2f(-0.15, -0.15), -v.b.x);
            let gl_k = max(0.0, 1.0 - length(v.uv - l_off) * 2.5);
            let glint = gl_k * gl_k * gl_k * head;
            let sh = smoothstep(0.74, 0.42, length(v.uv - rot(vec2f(0.10, 0.12), -v.b.x))) * (1.0 - head);
            let n_rays = 4.0 + floor(hash1(seed * 37.0) * 2.0);
            let ray_a = fract((ang / 6.283185 + 0.5) * n_rays + hash1(seed * 13.0));
            let crack_w = abs(ray_a - 0.5) * max(r, 0.25);
            let crack = smoothstep(0.022, 0.005, crack_w) * smoothstep(0.42, 0.50, r) * smoothstep(0.95, 0.62, r + (vnoise(sp * 8.0) - 0.5) * 0.25) * (1.0 - head);
            let metal = mix(vec3f(0.38, 0.41, 0.46), vec3f(0.92, 0.95, 1.0), glint * 0.85 + rim * 0.3) * waffle;
            let a = max(max(head, sh * 0.55), crack * 0.85);
            var col = mix(vec3f(0.02), vec3f(0.75, 0.82, 0.88), crack * 0.45);
            col = mix(col, metal, head);
            o.col = vec4f(col, a);
            let h = select(-0.16 * crack, 0.14 + 0.22 * bevel + 0.05 * rim, head > 0.5);
            o.surf = vec4f(h, mix(0.25 * crack, 0.98, head), 0.0, max(head, crack));
        }
        case 22: { // paint texture: c.w < 0.5 aerosol spray mist, c.w >= 0.5 wide paint roller band (wetness = c.w - 1.0)
            if (v.c.w < 0.5) {
                // Organic Voronoi/noise aerosol mist droplets (no grid artifacts) + wet glossy center
                let mist = pow(max(1e-4, 1.0 - r), 1.65) * step(r, 1.0);
                let drop = 1.0 - smoothstep(0.08, 0.36, voronoi(sp * 11.0 + seed * 37.0).x);
                let fine = vnoise(v.px * 0.55 + seed * 71.0);
                let a = mist * clamp(0.45 + 0.55 * max(drop, fine), 0.0, 1.0) * 0.72;
                o.col = vec4f(v.c.rgb, a);
                o.surf = vec4f(0.025 * mist, mix(0.25, 0.75, mist), 0.0, a);
            } else {
                // Dry-brush fbm edge stippling & micro-nap paint roller texture (wetness in c.w)
                let wet = clamp(v.c.w - 1.0, 0.25, 1.0);
                let dry = (fbm(vec2f(v.uv.x * 4.5 + seed * 13.0, v.uv.y * 14.0)) - 0.5) * 0.24;
                let edge_x = smoothstep(1.0, 0.78, abs(v.uv.x) + dry * 0.55);
                let edge_y = smoothstep(1.0, 0.76, abs(v.uv.y) + dry);
                let edge = edge_x * edge_y * smoothstep(1.0, 0.94, max(abs(v.uv.x), abs(v.uv.y)));
                let nap = 0.76 + 0.24 * vnoise(v.px * 0.42) + 0.08 * (fbm(v.px * 0.15) - 0.5);
                let stipple = smoothstep(mix(0.55, 0.15, wet), 0.78, edge + 0.38 * vnoise(v.px * 0.65));
                o.col = vec4f(v.c.rgb * nap, edge * stipple * 0.94);
                o.surf = vec4f(0.045 * nap, 0.52 * wet, 0.0, edge * stipple);
            }
        }
        case 23: { // glowing tapered plasma slash (c.w=0) or 2-octave forked lightning bolt (c.w=1)
            let mode = i32(v.c.w + 0.5);
            if (mode == 0) {
                let taper = smoothstep(1.0, 0.45, abs(v.uv.x));
                let wob = (fbm(vec2f(v.uv.x * 5.0 + seed * 17.0, v.uv.y * 3.0)) - 0.5) * 0.14;
                let dy = abs(v.uv.y + wob) / max(taper, 0.15);
                let core = smoothstep(0.22, 0.04, dy) * smoothstep(1.0, 0.86, abs(v.uv.x));
                let lip = smoothstep(0.58, 0.18, dy) * smoothstep(1.0, 0.84, abs(v.uv.x));
                let sear = smoothstep(0.92, 0.35, dy) * smoothstep(1.0, 0.82, abs(v.uv.x));
                var col = mix(vec3f(0.03, 0.025, 0.03), v.c.rgb, lip * 0.85);
                col = mix(col, vec3f(1.0), core * 0.82);
                o.col = vec4f(col, sear * 0.96);
                o.surf = vec4f(mix(0.09 * lip, -0.48, core), 0.88, max(lip * 1.1, core * 1.35), sear);
            } else {
                let taper = smoothstep(1.0, 0.72, abs(v.uv.x));
                let n1 = (abs(vnoise(vec2f(v.uv.x * 5.5 + seed * 40.0, seed * 19.0)) - 0.5) - 0.25) * 1.1;
                let n2 = (vnoise(vec2f(v.uv.x * 18.0 + seed * 73.0, seed * 31.0)) - 0.5) * 0.22;
                let jag = (n1 + n2) * taper;
                let d1 = abs(v.uv.y - jag);
                let fork_jag = jag + (v.uv.x * 0.35 + (vnoise(vec2f(v.uv.x * 12.0, seed * 53.0)) - 0.5) * 0.25);
                let d2 = abs(v.uv.y - fork_jag) / max(smoothstep(0.1, 0.5, v.uv.x) * smoothstep(0.95, 0.65, abs(v.uv.x)), 0.001);
                let d = min(d1, d2 * 1.45);
                let bolt = smoothstep(0.11, 0.025, d) * smoothstep(1.0, 0.88, abs(v.uv.x));
                let halo = smoothstep(0.42, 0.06, d) * smoothstep(1.0, 0.84, abs(v.uv.x));
                let col = mix(mix(vec3f(0.03), v.c.rgb, halo), vec3f(1.0, 1.0, 0.96), bolt);
                o.col = vec4f(col, halo * 0.95);
                o.surf = vec4f(-0.18 * bolt, 0.75, max(halo * 1.05, bolt * 1.35), halo);
            }
        }
        case 24: { // LittleBigPlanet Popit craft stickers: c.w = 0 felt heart, 1 golden star, 2 sewn 4-hole button, 3 LBP smiley badge, 4 stitched fabric patch
            let mode = i32(v.c.w + 0.5);
            let weave = 0.86 + 0.14 * sin(v.uv.x * 40.0) * sin(v.uv.y * 40.0);
            if (mode == 0) {
                // LBP knitted crimson/pink felt heart sticker with white die-cut border & dashed stitches
                let p = vec2f(abs(v.uv.x), -v.uv.y - 0.14) * 1.38;
                let h = length(p - vec2f(0.28, 0.34)) - 0.52;
                let lobe = length(vec2f(p.x * 0.92, p.y - 0.12 - sqrt(max(p.x, 0.0)) * 0.48)) - 0.62;
                let d = min(h * 0.35 + lobe * 0.65, lobe);
                let border = smoothstep(0.11, 0.06, d) * smoothstep(1.0, 0.90, r);
                let fill = smoothstep(0.02, -0.03, d);
                let stitch = step(0.45, fract((v.uv.x - v.uv.y) * 9.0)) * smoothstep(0.05, 0.015, abs(d + 0.12)) * fill;
                var c = mix(vec3f(0.97, 0.96, 0.94), v.c.rgb * weave, fill);
                c = mix(c, vec3f(0.98, 0.96, 0.92), stitch);
                o.col = vec4f(c, border * 0.98);
                o.surf = vec4f(mix(0.05, 0.16, fill), 0.72, 0.0, border);
            } else if (mode == 1) {
                // LBP 5-pointed glossy craft star sticker with white sticker outline
                let a5 = atan2(v.uv.y, v.uv.x) + 1.5708;
                let k = 6.283185 / 5.0;
                let sa = abs(((a5 % k) + k) % k - k * 0.5);
                let rad = 0.42 + 0.36 * cos(sa * 2.5);
                let d = r - rad;
                let border = smoothstep(0.11, 0.06, d) * smoothstep(1.0, 0.90, r);
                let fill = smoothstep(0.02, -0.02, d);
                let inner = smoothstep(-0.08, -0.22, d);
                var c = mix(vec3f(0.98, 0.97, 0.94), mix(v.c.rgb * 0.85, v.c.rgb * 1.15, inner), fill);
                o.col = vec4f(c, border * 0.98);
                o.surf = vec4f(mix(0.05, 0.18 + 0.08 * inner, fill), 0.88, 0.0, border);
            } else if (mode == 2) {
                // LBP glossy 4-hole sewn craft button with bevelled rim & X-stitched thread
                let btn = smoothstep(0.86, 0.80, r);
                let rim = smoothstep(0.09, 0.02, abs(r - 0.68)) * btn;
                let holes = min(
                    min(length(v.uv - vec2f(0.20, 0.20)), length(v.uv - vec2f(-0.20, 0.20))),
                    min(length(v.uv - vec2f(0.20, -0.20)), length(v.uv - vec2f(-0.20, -0.20)))
                );
                let hole_m = smoothstep(0.11, 0.07, holes);
                let x1 = abs(v.uv.x - v.uv.y) * 0.707;
                let x2 = abs(v.uv.x + v.uv.y) * 0.707;
                let thread = smoothstep(0.055, 0.02, min(x1, x2)) * smoothstep(0.32, 0.24, r);
                var c = mix(v.c.rgb * (0.85 + 0.22 * rim), vec3f(0.08, 0.06, 0.08), hole_m);
                c = mix(c, vec3f(0.96, 0.93, 0.86), thread);
                o.col = vec4f(c, btn * 0.98);
                o.surf = vec4f(0.16 + 0.14 * rim + 0.08 * thread - 0.18 * hole_m, 0.90, 0.0, btn);
            } else if (mode == 3) {
                // LBP cheerful yellow smiley Popit sticker badge
                let border = smoothstep(0.90, 0.84, r);
                let fill = smoothstep(0.80, 0.74, r);
                let sx = vec2f(abs(v.uv.x), v.uv.y);
                let eye = smoothstep(0.12, 0.08, length(sx - vec2f(0.26, -0.18)));
                let smile = smoothstep(0.065, 0.025, abs(length(v.uv - vec2f(0.0, -0.02)) - 0.42)) * step(0.12, v.uv.y);
                let cheek = smoothstep(0.15, 0.06, length(sx - vec2f(0.46, 0.06)));
                var c = mix(vec3f(0.98, 0.97, 0.94), vec3f(1.0, 0.84, 0.12) * weave, fill);
                c = mix(c, vec3f(1.0, 0.36, 0.42), cheek * 0.65 * fill);
                c = mix(c, vec3f(0.10, 0.08, 0.08), max(eye, smile) * fill);
                o.col = vec4f(c, border * 0.98);
                o.surf = vec4f(mix(0.05, 0.15, fill), 0.78, 0.0, border);
            } else if (mode == 4) {
                // LBP stitched woven craft fabric patch
                let sq = max(abs(v.uv.x), abs(v.uv.y));
                let border = smoothstep(0.95, 0.89, sq);
                let fill = smoothstep(0.87, 0.81, sq);
                let stitch = step(0.5, fract((v.uv.x + v.uv.y) * 9.0)) * smoothstep(0.055, 0.02, abs(sq - 0.72)) * fill;
                var c = mix(vec3f(0.96, 0.94, 0.90), v.c.rgb * weave, fill);
                c = mix(c, vec3f(0.98, 0.96, 0.90), stitch);
                o.col = vec4f(c, border * 0.97);
                o.surf = vec4f(mix(0.05, 0.14, fill), 0.68, 0.0, border);
            } else if (mode == 5) {
                // 3D LBP Corrugated Cardboard Craft Block with masking tape & cast relief
                let sq = max(abs(v.uv.x), abs(v.uv.y));
                let a = smoothstep(0.96, 0.90, sq);
                let bev = smoothstep(0.76, 0.92, sq);
                let corr = 0.88 + 0.12 * sin(v.uv.y * 46.0) + 0.06 * (fbm(sp * 6.0) - 0.5);
                let tape = smoothstep(0.16, 0.12, abs(v.uv.x - v.uv.y * 0.25)) * smoothstep(0.92, 0.82, abs(v.uv.y));
                var c = vec3f(0.68, 0.49, 0.30) * corr * mix(1.0, 0.62, bev);
                c = mix(c, vec3f(0.88, 0.82, 0.66), tape * 0.78);
                o.col = vec4f(c, a * 0.98);
                o.surf = vec4f(mix(0.36, 0.08, bev) + 0.02 * corr, 0.45, 0.0, a);
            } else if (mode == 6) {
                // 3D LBP Pink Grab-Sponge Cushion Prop (iconic porous foam block)
                let q = abs(v.uv) - vec2f(0.72);
                let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - 0.18;
                let a = smoothstep(0.04, -0.02, d);
                let dome = clamp(-d / 0.30, 0.0, 1.0);
                let pores = smoothstep(0.28, 0.08, voronoi(sp * 8.5 + seed * 13.0).x);
                let c = mix(vec3f(0.96, 0.34, 0.64), vec3f(0.62, 0.14, 0.38), pores * 0.65) * (0.78 + 0.28 * dome);
                o.col = vec4f(c, a * 0.98);
                o.surf = vec4f(0.38 * sqrt(dome) - 0.08 * pores, 0.55, 0.0, a);
            } else {
                // 3D LBP Bolted Pine-Wood Craft Plank Prop with 4 metal rivets
                let sq = max(abs(v.uv.x), abs(v.uv.y) * 1.45);
                let a = smoothstep(0.96, 0.90, sq);
                let bev = smoothstep(0.74, 0.92, sq);
                let grain = 0.82 + 0.18 * sin(v.uv.y * 28.0 + fbm(sp * 4.0) * 5.0);
                let bolt_p = abs(v.uv) - vec2f(0.72, 0.44);
                let bolt = smoothstep(0.11, 0.07, length(bolt_p));
                var c = vec3f(0.76, 0.54, 0.28) * grain * mix(1.0, 0.58, bev);
                c = mix(c, vec3f(0.72, 0.75, 0.80), bolt);
                o.col = vec4f(c, a * 0.98);
                o.surf = vec4f(mix(0.34, 0.06, bev) + 0.12 * bolt, mix(0.62, 0.98, bolt), 0.0, a);
            }
        }
        case 25: { // Halo Needler sharp faceted glowing pink crystal shard planted in the screen
            let hw = 0.26 * (1.0 - max(v.uv.x, -0.4) * 0.68);
            let body = smoothstep(hw + 0.02, hw - 0.02, abs(v.uv.y)) * smoothstep(1.0, 0.86, abs(v.uv.x));
            let facet = select(0.72, 1.18, v.uv.y < 0.0);
            let ridge = smoothstep(0.05, 0.005, abs(v.uv.y)) * body;
            let pit = smoothstep(0.24, 0.08, length(v.uv - vec2f(-0.78, 0.0))) * (1.0 - body);
            let c = mix(v.c.rgb * facet, vec3f(1.0, 0.90, 1.0), ridge * 0.85);
            o.col = vec4f(mix(vec3f(0.04, 0.02, 0.05), c, body), max(body * 0.98, pit * 0.75));
            o.surf = vec4f(mix(-0.25 * pit, 0.28 * (1.0 - abs(v.uv.y) / max(hw, 0.02)), body), 0.98, body * (1.1 + ridge * 0.6), max(body, pit));
        }
        case 26: { // Dandelion weed & grass tuft (v.c.a = 0 lush full bloom -> 1 munched stubs)
            let eaten = clamp(v.c.a, 0.0, 1.0);
            let ang = atan2(v.uv.y, v.uv.x);
            // Jagged radial dandelion leaf rosette
            let leaf_wave = 0.5 + 0.5 * sin(ang * 7.0 + seed * 6.28);
            let tooth = 0.5 + 0.5 * sin(r * 24.0 + ang * 3.0);
            let max_r = mix(0.92, 0.36, eaten) * (0.48 + 0.46 * pow(leaf_wave, 1.4) + 0.08 * tooth);
            let leaf = smoothstep(max_r + 0.04, max_r - 0.04, r);
            let vein = smoothstep(0.08, 0.01, abs(sin(ang * 3.5 + seed * 3.14))) * smoothstep(0.85, 0.15, r);
            var col = mix(vec3f(0.12, 0.44, 0.09), vec3f(0.32, 0.66, 0.14), 0.45 + 0.55 * leaf_wave);
            col = mix(col, vec3f(0.48, 0.78, 0.22), vein * 0.45);
            var a = leaf * 0.96;
            // Sunny yellow fluffy dandelion flower heads (disappear once munched by the tortoise!)
            if (eaten < 0.5) {
                let f1 = length(v.uv - vec2f(0.16, -0.14));
                let f2 = length(v.uv - vec2f(-0.24, 0.18));
                let p1 = 0.26 + 0.055 * sin(atan2(v.uv.y + 0.14, v.uv.x - 0.16) * 16.0);
                let p2 = 0.19 + 0.042 * sin(atan2(v.uv.y - 0.18, v.uv.x + 0.24) * 14.0);
                let fl1 = smoothstep(p1 + 0.03, p1 - 0.02, f1);
                let fl2 = smoothstep(p2 + 0.03, p2 - 0.02, f2);
                let fl = max(fl1, fl2);
                let ctr = max(smoothstep(0.11, 0.04, f1), smoothstep(0.08, 0.03, f2));
                let fcol = mix(vec3f(1.0, 0.86, 0.08), vec3f(0.96, 0.56, 0.04), ctr * 0.75);
                col = mix(col, fcol, fl);
                a = max(a, fl * 0.99);
            }
            o.col = vec4f(col, a);
            o.surf = vec4f(0.16 * a, 0.55, 0.0, a);
        }
        case 27: { // Glistening iridescent snail slime trail
            let wob = 0.10 * sin(v.uv.x * 7.0 + seed * 12.0);
            let ribbon = smoothstep(0.62, 0.12, abs(v.uv.y + wob)) * smoothstep(1.0, 0.65, abs(v.uv.x));
            let edge_glint = smoothstep(0.58, 0.34, abs(v.uv.y + wob)) * smoothstep(0.12, 0.36, abs(v.uv.y + wob));
            let iri = 0.5 + 0.5 * sin(vec3f(0.0, 2.1, 4.2) + v.uv.x * 5.0 + seed * 8.0);
            let col = mix(vec3f(0.84, 0.92, 0.96), 0.72 + 0.28 * iri, 0.45 + 0.35 * edge_glint);
            o.col = vec4f(col, ribbon * 0.34);
            o.surf = vec4f(0.04 * ribbon, 0.98, 0.0, ribbon * 0.85);
        }
        case 28: { // Kirby glowing 3D golden Warp Star!
            let sa = atan2(v.uv.y, v.uv.x) + 1.5708;
            let star_r = 0.58 + 0.34 * cos(sa * 5.0);
            let sd = r - star_r;
            let body = smoothstep(0.06, -0.02, sd);
            let dome = clamp(-sd / 0.48, 0.0, 1.0);
            let rim = smoothstep(0.16, 0.0, abs(sd + 0.04)) * body;
            let rays = smoothstep(0.96, 0.52, r) * pow(max(0.5 + 0.5 * cos(sa * 5.0), 0.0), 3.0) * 0.45;
            let col = mix(vec3f(1.0, 0.68, 0.06), vec3f(1.0, 0.98, 0.72), sqrt(dome) * 0.85);
            let final_c = mix(col, vec3f(1.0, 0.46, 0.04), rim * 0.55);
            o.col = vec4f(final_c, max(body * 0.98, rays));
            o.surf = vec4f(0.32 * sqrt(dome) * body, 0.95, body * 1.15 + rays, max(body, rays));
        }
        case 29: { // Iconic 3D metallic Golden Sonic Ring with 4-point sparkle glint!
            let q = v.uv * vec2f(1.15, 1.0);
            let qr = length(q);
            let tube = abs(qr - 0.62);
            let ring_a = smoothstep(0.20, 0.14, tube);
            let tnorm = sqrt(max(0.0, 1.0 - min(tube * tube / (0.18 * 0.18), 1.0)));
            let glint = pow(max(0.0, 1.0 - abs(v.uv.x + 0.42) * 5.5) * max(0.0, 1.0 - abs(v.uv.y + 0.42) * 5.5), 2.0);
            let gold = mix(vec3f(0.76, 0.48, 0.02), vec3f(1.0, 0.92, 0.28), tnorm) + vec3f(1.0, 0.98, 0.85) * glint * 1.4;
            o.col = vec4f(clamp(gold, vec3f(0.0), vec3f(1.0)), ring_a * 0.98);
            o.surf = vec4f(0.28 * tnorm * ring_a, 1.0, ring_a * 0.45 + glint, ring_a);
        }
        case 30: { // Minecraft Mined Ore Block recess (cobblestone/deepslate + sparkling diamond/gold/emerald/redstone ore!)
            let d = max(abs(v.uv.x), abs(v.uv.y));
            let a = smoothstep(1.0, 0.94, d);
            let cell = floor((v.uv * 0.5 + 0.5) * 8.0);
            let h = hash2(cell + seed * 31.0);
            let h2 = hash2(cell * 1.7 + seed * 17.0);
            let stone = mix(vec3f(0.18, 0.19, 0.22), vec3f(0.34, 0.36, 0.40), h);
            let is_ore = step(0.80, h2) * step(d, 0.82);
            let border = smoothstep(0.80, 0.96, d);
            var c = mix(stone, v.c.rgb * (0.9 + 0.35 * h), is_ore);
            c = mix(c, vec3f(0.08, 0.09, 0.11), border * 0.72);
            o.col = vec4f(c, a * 0.97);
            o.surf = vec4f(mix(-0.34 + 0.12 * h + 0.18 * is_ore, -0.04, border), mix(0.35, 0.98, is_ore), is_ore * 0.95, a);
        }
        case 31: { // Smashed Grand Piano Keys wreckage (ivory white keys + ebony black sharps + cracked wood!)
            let d = max(abs(v.uv.x), abs(v.uv.y) * 1.45);
            let a = smoothstep(0.98, 0.92, d);
            let kx = (v.uv.x + 1.0) * 3.5; // 7 white keys across
            let k_idx = i32(floor(kx));
            let k_frac = fract(kx);
            let gap = smoothstep(0.08, 0.02, min(k_frac, 1.0 - k_frac));
            let sharp_slot = (k_idx != 2 && k_idx != 6) && v.uv.y < 0.08 && abs(k_frac - 0.92) < 0.24;
            let sharp_prev = (k_idx != 0 && k_idx != 3) && v.uv.y < 0.08 && k_frac < 0.16;
            let is_black = sharp_slot || sharp_prev;
            var c = select(mix(vec3f(0.95, 0.93, 0.87), vec3f(0.15, 0.12, 0.10), gap), vec3f(0.06, 0.06, 0.08), is_black);
            let crack = smoothstep(0.06, 0.01, abs(v.uv.y - 0.18 * sin(v.uv.x * 4.0 + seed * 9.0)));
            c = mix(c, vec3f(0.28, 0.14, 0.06), crack * 0.55);
            o.col = vec4f(c, a * 0.96);
            o.surf = vec4f(select(0.16 * (1.0 - gap), 0.28, is_black), 0.92, 0.0, a);
        }
        default: {}
    }
    return o;
}
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(corner(i), 0.0, 1.0); }
@fragment fn fs_cool() -> @location(0) vec4f { return vec4f(0.0); }
