// fs lights the damaged screen into a cache, only where something changed.
// fs_copy puts the cache on screen every frame. Untouched pixels come out exactly as captured.
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(corner(i), 0.0, 1.0); }
fn hgt(p: vec2f) -> f32 { return textureSampleLevel(t_surf, smp, p / G.res, 0.0).r; }
fn studio(r: vec3f) -> f32 { // soft boxes for reflections
    let q = r.xy / max(r.z, 0.15);
    let box1 = smoothstep(0.42, 0.3, abs(q.x + 0.55)) * smoothstep(0.62, 0.45, abs(q.y - 0.7));
    let strip = smoothstep(0.1, 0.05, abs(q.x - 0.9)) * smoothstep(1.4, 1.0, abs(q.y));
    return box1 * 1.6 + strip * 0.6 + 0.10 * max(r.y, 0.0);
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let u = G.u; let at = pos.xy;
    var p = at;
    // relief parallax: the eye sits above the middle of the screen
    let view = (p - G.res * 0.5) / 30.0;
    for (var i = 0; i < 3; i++) { p = at - view * hgt(p); }
    let s = textureSampleLevel(t_surf, smp, p / G.res, 0.0);
    let e = max(1.0, u / 32.0);
    let hx = hgt(p + vec2f(e, 0.0)) - hgt(p - vec2f(e, 0.0));
    let hy = hgt(p + vec2f(0.0, e)) - hgt(p - vec2f(0.0, e));
    var grad = vec2f(hx, -hy) * u / (2.0 * e);
    let wet = clamp(-s.b, 0.0, 1.0);
    if (wet > 0.02) { // running water film
        let q = vec2f(pos.x, pos.y - G.time * u * 1.2) / u;
        let a = fbm(q * vec2f(2.6, 1.1)); let bx = fbm((q + vec2f(0.06, 0.0)) * vec2f(2.6, 1.1)); let by = fbm((q + vec2f(0.0, 0.06)) * vec2f(2.6, 1.1));
        grad += vec2f(bx - a, a - by) * 2.6 * smoothstep(0.0, 0.7, wet);
    }
    let steep = length(grad);
    let n = normalize(vec3f(-grad, 1.0));
    // glass refracts what is behind it (smooth boundary to prevent hard jump)
    let refr = clamp(-grad, vec2f(-1.5), vec2f(1.5)) * vec2f(1.0, -1.0) * u * 0.05 * max(s.g * smoothstep(-0.02, 0.04, s.r), wet);
    let alb = lin(textureSampleLevel(t_albedo, smp, (p + refr) / G.res, 0.0).rgb);

    // height-field shadow ray to the key light
    var sh = 1.0; let ldir = vec2f(KEY.x, -KEY.y) / KEY.z * u;
    for (var i = 1; i <= 9; i++) {
        let t = f32(i) * f32(i) * 0.0062;
        sh = min(sh, 1.0 - clamp((hgt(p + ldir * t) - s.r - t) * 9.0, 0.0, 1.0));
    }
    let ndl = max(dot(n, KEY), 0.0) / KEY.z;
    let ao = clamp(1.0 + min(s.r, 0.0) * 0.9, 0.35, 1.0);
    var col = alb * (0.38 * ao + 0.62 * ndl * sh);

    let gloss = clamp(max(s.g * smoothstep(0.0, 0.06, steep + abs(s.r) * 4.0), wet * 0.8), 0.0, 1.0);
    let vdir = normalize(vec3f(-view.x / u, view.y / u, 1.0));
    if (gloss > 0.01) {
        let rf = reflect(-vdir, n);
        let fres = 0.05 + 0.95 * pow(1.0 - clamp(dot(n, vdir), 0.0, 1.0), 5.0);
        col += vec3f(studio(rf)) * gloss * (fres * 2.2 + 0.06) * (0.35 + 0.65 * sh);
        col += vec3f(1.0, 0.97, 0.9) * pow(max(dot(rf, KEY), 0.0), 90.0) * gloss * sh * 1.6;
    }
    // moving lights: fire, muzzle flash, phaser
    for (var i = 0; i < i32(G.n_lights); i++) {
        let l = G.lights[i];
        let d2 = (l.p.xy - p) / u; let d = vec3f(d2.x, -d2.y, l.p.z - s.r);
        let q = dot(d, d) / (l.p.w * l.p.w);
        if (q > 1.0) { continue; }
        let dn = normalize(d); let att = (1.0 - q) * (1.0 - q);
        var lsh = 1.0;
        if (i < 4 && att > 0.05) {
            for (var k = 1; k <= 5; k++) {
                let t = f32(k * k) * 0.02;
                lsh = min(lsh, 1.0 - clamp((hgt(p + d2 * u * t) - s.r - d.z * t) * 7.0, 0.0, 1.0));
            }
        }
        let k = max(dot(n, dn), 0.0) * att * lsh;
        col += (alb * 0.85 + 0.015) * l.c.rgb * k;
        col += l.c.rgb * pow(max(dot(reflect(-vdir, n), dn), 0.0), 40.0) * (gloss * 0.8 + 0.02) * att * lsh;
    }
    let heat = clamp(s.b, 0.0, 1.3);
    if (heat > 0.01) {
        let flick = heat * (0.78 + 0.44 * vnoise(p / u * 5.0 + vec2f(0.0, G.time * 1.6)));
        let chroma = max(alb.r, max(alb.g, alb.b));
        let tinted = smoothstep(0.03, 0.22, chroma);
        let fire_glow = blackbody(flick);
        let neon_glow = alb * (flick * flick * 2.1) + vec3f(0.45, 0.45, 0.5) * pow(max(flick, 1e-4), 4.5);
        col += mix(fire_glow, neon_glow, tinted);
    }
    return vec4f(gam(col), 1.0);
}

@fragment fn fs_copy(@builtin(position) pos: vec4f) -> @location(0) vec4f { // t_albedo is the cache here
    let dims = vec2i(textureDimensions(t_albedo)) - vec2i(1);
    if (G.warp.w < 0.5) { return textureLoad(t_albedo, clamp(vec2i(pos.xy + G.shake), vec2i(0), dims), 0); }
    var at = pos.xy + G.shake;
    var hole = 0.0; var ring = vec3f(0.0);
    if (G.warp.w > 0.5) {
        let d = at - G.warp.xy; let r = length(d) + 0.001; let R = max(G.warp.z, 1.0);
        if (G.warp.w < 1.5) { // gravitational lens: light is bent and dragged around
            let k = R * R / (r * r);
            let turn = 2.6 * exp(-r / (R * 1.6)) + 0.25 * k * sin(G.time * 2.0);
            at = G.warp.xy + rot(d * (1.0 + 0.9 * k), turn);
            hole = smoothstep(R * 1.02, R * 0.94, r);
            let a = atan2(d.y, d.x) + G.time * 5.0 - r / R * 3.0;
            let u1 = (r / R - 1.28) * 4.2; let u2 = (r / R - 1.04) * 22.0;
            let disk = exp(-(u1 * u1)) * (0.45 + 0.8 * vnoise(vec2f(a * 3.0, r / R * 7.0)) + 0.4 * d.x / r);
            ring = vec3f(1.9, 0.75, 0.22) * max(disk, 0.0) + vec3f(1.6, 1.3, 1.0) * exp(-(u2 * u2));
        } else if (G.warp.w < 2.5) { // magnet: the beam misses its target
            let f = exp(-r * r / (R * R));
            at += rot(d, sin(r / R * 7.0 - G.time * 4.0) * 0.35) * f * 0.55 - d * f * 0.35;
        } else { // clean inward suction pinch (Plunger, Vacuum, Kirby) — no black hole or ring
            let f = exp(-r * r / (R * R));
            at += d * f * 0.42;
        }
        at = clamp(at, vec2f(0.5), G.res - 0.5);
    }
    let c = textureSampleLevel(t_albedo, smp, at / G.res, 0.0).rgb;
    return vec4f(gam(mix(lin(c), vec3f(0.0), hole) + ring), 1.0);
}
