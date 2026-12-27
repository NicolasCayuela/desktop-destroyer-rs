// Every tool is a signed distance field, ray marched with shadows and reflections.
// TOOL and SS are prepended by the host. Space: units, y up, z towards the viewer, cursor at the origin.
// The host strips the models and materials a tool does not use, see gpu.rs: keep the layout of map() and material().
// Loops start at zero(), unknown to the driver, so that none is unrolled: compiling is far quicker.
// a = (cursor px, px per unit, icon flag)  b = (press 0..1, animation, firing 0..1, height)  c = quad rect
struct V { @builtin(position) pos: vec4f, @location(0) @interpolate(flat) a: vec4f, @location(1) @interpolate(flat) b: vec4f, @location(2) @interpolate(flat) c: vec4f }
@vertex fn vs(@builtin(vertex_index) i: u32, in: Inst) -> V {
    let q = corner(i) * 0.5 + 0.5; let p = mix(in.c.xy, in.c.zw, q);
    return V(to_clip(in.a.xy + vec2f(p.x, -p.y) * in.a.z), in.a, in.b, in.c);
}
fn zero() -> i32 { return i32(min(G.time, 0.0)); }
var<private> PRESS: f32; var<private> ANIM: f32; var<private> FIRE: f32; var<private> ICON: f32; var<private> LIFT: f32;
var<private> FACING: f32; // how much the last shaded surface faces the viewer
var<private> MARGIN: f32 = 0.35; // distance at which the bounding capsules give way to the model
var<private> OBJ: vec3f; // last position in the frame of the object, so that textures stick to it

fn box3(p: vec3f, b: vec3f, r: f32) -> f32 { let q = abs(p) - b + r; return length(max(q, vec3f(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r; }
fn cylx(p: vec3f, x0: f32, x1: f32, r: f32, e: f32) -> f32 { let d = vec2f(length(p.yz) - r + e, abs(p.x - (x0 + x1) * 0.5) - (x1 - x0) * 0.5 + e); return min(max(d.x, d.y), 0.0) + length(max(d, vec2f(0.0))) - e; }
fn cap3(p: vec3f, a: vec3f, b: vec3f, r: f32) -> f32 { let pa = p - a; let ba = b - a; return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0)) - r; }
fn ell(p: vec3f, r: vec3f) -> f32 { let k = length(p / r); return k * (k - 1.0) / max(length(p / (r * r)), 1e-3); }
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
fn u2(a: vec2f, d: f32, m: f32) -> vec2f { return select(a, vec2f(d, m), d < a.x); }
fn aim(p: vec3f, tip: vec3f, lift: f32) -> vec3f { // x runs from the tip to the lower right
    let a = normalize(vec3f(1.0, -1.0, lift)); let s = normalize(vec3f(1.0, 1.0, 0.0)); let q = p - tip;
    return vec3f(dot(q, a), dot(q, s), dot(q, cross(a, s)));
}
// materials: 1 steel 2 wood 3 red plastic 4 dark gunmetal 5 orange 6 green 7 blue 8 gold 9 purple
//            10 yellow lacquer 11 rubber 12 skin 13 cloth 14 cyan 15 white 16 termite 17 glow 18 soot 19 red paint
// Cheap capsules around the long tools: rays cross empty space without evaluating the model.
fn bound(p: vec3f) -> f32 {
    var a = vec3f(0.0); var b = vec3f(0.0); var r = 0.0; let d = vec3f(0.703, -0.703, 0.105);
    switch TOOL {
        case 1: { a = vec3f(-0.4, 0.0, 0.2); b = vec3f(6.8, 0.0, 1.0); r = 1.5; }
        case 2: { a = vec3f(0.5, -0.5, 0.75); b = a + d * 7.6; r = 2.6; }
        case 3, 4: { a = vec3f(2.75, -3.0, 0.8); b = a + d * 7.0; r = 0.9; }
        case 5: { a = vec3f(0.75, -0.75, 0.75); b = a + d * 6.2; r = 2.0; }
        case 7: { a = vec3f(-0.3, 0.0, 0.7); b = vec3f(4.7, -4.0, 1.0); r = 1.5; }
        case 8: { a = vec3f(1.1, -1.1, 0.9); b = a + d * 7.1; r = 1.4; }
        case 13: { a = vec3f(0.0, 0.0, 0.6); b = vec3f(5.4, -5.3, 1.6); r = 1.5; }
        case 14: { a = vec3f(0.35, -0.35, 0.75); b = a + d * 3.6; r = 1.7; }
        case 16: { a = vec3f(0.0); b = vec3f(3.8, -4.3, 3.8); r = 1.3; }
        default: { return 0.0; }
    }
    return cap3(p, a, b, r);
}
fn map(p0: vec3f) -> vec2f {
    let far = bound(p0 - vec3f(0.0, 0.0, LIFT)); if (far > MARGIN) { return vec2f(far, -1.0); }
    var r = vec2f(1e3, 0.0); var p = p0; p.z -= LIFT; OBJ = p;
    if (TOOL == 0) { // hammer
        let dir = vec2f(0.8, -0.6); let hc = vec2f(0.72, 0.96); let piv = hc + dir * 6.4;
        let up = 1.0 - PRESS;
        var q = p; q = vec3f(rot(p.xy - piv, 0.62 * up) + piv, p.z - 0.55 - up * 0.9);
        OBJ = vec3f(rot(q.xy, 0.6435), q.z);
        let reach = cap3(q, vec3f(hc, 0.0), vec3f(hc + dir * 6.4, 0.0), 1.75); if (reach > MARGIN) { return vec2f(reach, -1.0); }
        let l = vec3f(dot(q.xy - hc, dir), dot(q.xy - hc, vec2f(-0.6, -0.8)), q.z); // y: striking direction
        let hy = vec3f(l.y, l.x, l.z);
        r = u2(r, cylx(hy, 0.72, 1.2, 0.47, 0.06), 1.0);
        r = u2(r, cylx(hy, 0.3, 0.8, 0.34, 0.03), 1.0);
        r = u2(r, box3(l - vec3f(0.0, 0.0, 0.0), vec3f(0.42, 0.42, 0.40), 0.08), 1.0);
        let w = clamp((-l.y - 0.3) / 1.3, 0.0, 1.0); // wedge
        r = u2(r, box3(l - vec3f(0.0, -0.95, 0.0), vec3f(mix(0.38, 0.07, w), 0.65, 0.36), 0.03) * 0.75, 1.0);
        let g = 0.20 + 0.07 * smoothstep(2.0, 6.0, l.x) + 0.02 * sin(l.x * 1.6);
        r = u2(r, (length(vec2f(l.y, l.z * 0.8)) - g) * 0.85 + max(0.0, max(l.x - 6.4, -0.5 - l.x)), 2.0);
    } else if (TOOL == 1) { // chain-saw
        let shake = vec3f(sin(ANIM * 91.0), cos(ANIM * 77.0), 0.0) * (0.02 + 0.045 * PRESS);
        var q = p - vec3f(-0.35, 0.0, 0.25 - 0.2 * PRESS) - shake; q = vec3f(q.x, q.y, q.z - q.x * 0.12);
        let bar = vec2f(clamp(q.x, 0.45, 4.0), 0.0); let rd = length(q.xy - bar) - 0.40;
        r = u2(r, max(rd, abs(q.z) - 0.06), 1.0);
        let along = select(q.x + 0.0, atan2(q.y, 0.45 - q.x) * 0.5, q.x < 0.45) * sign(q.y + 1e-4);
        let tooth = abs(fract(along * 2.6 - ANIM * (3.0 + 16.0 * PRESS)) - 0.5);
        r = u2(r, max(abs(rd - 0.05) - 0.045 - 0.10 * smoothstep(0.32, 0.12, tooth), abs(q.z) - 0.11) * 0.7, 4.0);
        let b = q - vec3f(5.0, 0.12, 0.25);
        let egg = smin(ell(b, vec3f(1.5, 1.05, 0.85)), box3(b - vec3f(0.35, -0.15, 0.0), vec3f(1.2, 0.75, 0.7), 0.3), 0.3);
        r = u2(r, egg, 3.0);
        r = u2(r, box3(b - vec3f(-1.25, -0.1, 0.0), vec3f(0.3, 0.55, 0.45), 0.08), 4.0);
        let c = vec3f(b.z - 0.62, b.x - 0.15, b.y); // starter cover
        r = u2(r, cylx(c, 0.0, 0.32, 0.55, 0.05), 4.0);
        r = u2(r, max(abs(length(c.yz) - 0.33) - 0.05, abs(c.x - 0.33) - 0.04), 1.0);
        let h = b - vec3f(-0.75, 0.2, 0.2); // front bow handle
        r = u2(r, max(length(vec2f(length(h.yz - vec2f(0.0, 0.3)) - 1.0, h.x)) - 0.10, -h.y), 11.0);
        let k = b - vec3f(1.75, -0.05, 0.0); // rear handle
        r = u2(r, length(vec2f(length(k.xy * vec2f(0.8, 1.0)) - 0.55, k.z)) - 0.15, 11.0);
        r = u2(r, cylx((b - vec3f(-0.55, -1.0, 0.1)).yxz, -0.2, 0.15, 0.2, 0.03), 1.0);
    } else if (TOOL == 2) { // machine gun
        let rec = vec3f(0.707, -0.707, 0.0) * 0.16 * PRESS * abs(sin(ANIM * 44.0));
        let q = aim(p - rec, vec3f(0.55, -0.55, 0.75), 0.18); OBJ = q;
        var barrel = cylx(q, 0.0, 2.9, 0.34, 0.04);
        let hole = vec2f(abs(fract(q.x * 2.2) - 0.5) / 2.2, abs(fract(atan2(q.z, q.y) * 0.955) - 0.5) * 0.35);
        barrel = max(barrel, 0.10 - length(hole) - step(q.x, 0.35) - step(2.7, q.x));
        r = u2(r, barrel * 0.7, 1.0);
        r = u2(r, cylx(q, -0.15, 3.0, 0.17, 0.02), 4.0);
        r = u2(r, box3(q - vec3f(4.1, -0.05, 0.0), vec3f(1.4, 0.55, 0.5), 0.12), 4.0);
        r = u2(r, box3(q - vec3f(4.0, 0.0, 0.5), vec3f(1.0, 0.25, 0.08), 0.04), 1.0);
        let m = vec3f(rot(q.xy - vec2f(3.6, -0.5), 0.2), q.z); // magazine
        r = u2(r, box3(m - vec3f(0.0, -1.1, 0.0), vec3f(0.38, 1.1, 0.25), 0.07), 18.0);
        let g = vec3f(rot(q.xy - vec2f(5.1, -0.5), -0.3), q.z);
        r = u2(r, box3(g - vec3f(0.0, -0.65, 0.0), vec3f(0.27, 0.7, 0.24), 0.12), 11.0);
        r = u2(r, cylx(q - vec3f(0.0, 0.98, 0.1), 2.7, 5.4, 0.24, 0.05), 15.0); // sight
        r = u2(r, cylx(q - vec3f(0.0, 0.98, 0.1), 2.45, 2.75, 0.31, 0.03), 4.0);
        r = u2(r, box3(q - vec3f(4.0, 0.65, 0.05), vec3f(0.5, 0.25, 0.12), 0.04), 4.0);
        r = u2(r, box3(q - vec3f(6.4, -0.1, 0.0), vec3f(1.1, 0.12, 0.12), 0.05), 1.0);
        r = u2(r, box3(q - vec3f(7.4, -0.3, 0.0), vec3f(0.16, 0.65, 0.3), 0.1), 11.0);
    } else if (TOOL == 3) { // flame-thrower
        let q = aim(p, vec3f(2.75, -3.0, 0.8), 0.12); OBJ = q;
        let flare = 0.24 + 0.10 * smoothstep(0.5, 0.0, q.x);
        r = u2(r, max(cylx(q, 0.0, 2.6, flare, 0.03), flare - 0.09 - length(q.yz) - step(0.7, q.x)) * 0.9, 1.0);
        r = u2(r, cylx(q, 0.62, 0.8, 0.34, 0.04), 4.0);
        r = u2(r, cylx(q, 2.3, 2.75, 0.42, 0.08), 1.0);
        r = u2(r, cylx(q, 2.65, 6.9, 0.56, 0.22), 5.0);
        r = u2(r, cylx(q, 3.1, 3.22, 0.59, 0.03), 1.0);
        r = u2(r, cylx(q, 6.2, 6.32, 0.59, 0.03), 1.0);
        r = u2(r, cylx(q, 6.8, 7.1, 0.25, 0.06), 8.0);
        r = u2(r, cap3(q, vec3f(2.6, 0.0, 0.55), vec3f(0.35, 0.0, 0.42), 0.06), 8.0); // pilot line
        r = u2(r, length(q - vec3f(0.22, 0.0, 0.42)) - 0.07, 17.0);
    } else if (TOOL == 4) { // color-thrower
        let q = aim(p, vec3f(2.75, -3.0, 0.8), 0.12); OBJ = q;
        r = u2(r, max(cylx(q, 0.0, 2.3, 0.25, 0.03), 0.17 - length(q.yz) - step(0.7, q.x)), 1.0);
        r = u2(r, cylx(q, 0.0, 0.28, 0.33, 0.05), 1.0);
        r = u2(r, cylx(q, 2.1, 3.5, 0.45, 0.10), 19.0);
        r = u2(r, cylx(q, 3.55, 4.9, 0.51, 0.10), 6.0);
        r = u2(r, cylx(q, 4.95, 6.6, 0.57, 0.12), 7.0);
        r = u2(r, cylx(q, 3.44, 3.6, 0.54, 0.03), 1.0);
        r = u2(r, cylx(q, 4.84, 5.0, 0.60, 0.03), 1.0);
        r = u2(r, cylx(q, 6.5, 7.0, 0.50, 0.18), 2.0);
    } else if (TOOL == 5) { // phaser
        let q = aim(p, vec3f(0.75, -0.75, 0.75), 0.15); OBJ = q;
        let ring = 0.10 * cos(q.x * 12.0);
        r = u2(r, max(cylx(q, 0.0, 3.4, 0.46 + ring, 0.08) * 0.6, 0.2 - length(q.yz) - step(0.6, q.x)), 8.0);
        r = u2(r, cylx(q, 0.12, 3.3, 0.36, 0.05), 17.0);
        r = u2(r, length(q - vec3f(3.65, 0.0, 0.0)) - 0.62, 1.0);
        r = u2(r, cylx(q, 3.9, 5.1, 0.36, 0.1), 9.0);
        let g = vec3f(rot(q.xy - vec2f(5.0, 0.0), 0.75), q.z);
        r = u2(r, smin(box3(g - vec3f(0.8, 0.0, 0.0), vec3f(1.1, 0.36, 0.28), 0.2), length(g - vec3f(1.8, 0.05, 0.0)) - 0.42, 0.3), 9.0);
        r = u2(r, box3(q - vec3f(4.35, 0.42, 0.0), vec3f(0.32, 0.1, 0.12), 0.05), 1.0);
        r = u2(r, length(vec2f(length(q.xy - vec2f(4.6, -0.55)) - 0.34, q.z)) - 0.06, 1.0);
    } else if (TOOL == 6) { // stamp, a lacquered pawn
        let up = 1.0 - PRESS;
        p -= vec3f(0.25 * up, 0.3 * up, 0.02 + 1.1 * up);
        let a = normalize(mix(vec3f(0.10, 0.62, 0.78), vec3f(0.12, 0.86, 0.5), up * (1.0 - ICON) + ICON));
        let h = dot(p, a); let rr = length(p - a * h);
        let bulb = ell(vec3f(rr, h - 1.05, 0.0), vec3f(1.05, 0.95, 1.0));
        var b = smin(bulb, max(rr - 0.30, abs(h - 2.3) - 0.8), 0.5);
        b = smin(b, length(vec2f(rr, h - 3.15)) - 0.62, 0.18);
        r = u2(r, b * 0.9, 10.0);
        r = u2(r, max(rr - 1.18, abs(h - 0.32) - 0.13) - 0.03, 10.0);
        r = u2(r, max(rr - 1.10, abs(h - 0.09) - 0.08), 11.0);
        r = u2(r, length(vec2f(rr - 0.42, h - 2.62)) - 0.09, 8.0);
    } else if (TOOL == 7) { // fingers holding a termite
        p.z -= mix(0.95, 0.35, PRESS);
        let open = 0.16 * PRESS;
        var f = cap3(p, vec3f(0.18, 0.22 + open, 0.12), vec3f(1.25, 0.10 + open, 0.45), 0.22);
        f = smin(f, cap3(p, vec3f(1.25, 0.10 + open, 0.45), vec3f(2.3, -1.1, 0.35), 0.29), 0.15);
        var t = cap3(p, vec3f(0.0, -0.26 - open, 0.12), vec3f(0.75, -0.95, 0.3), 0.23);
        t = smin(t, cap3(p, vec3f(0.75, -0.95, 0.3), vec3f(2.0, -1.65, 0.25), 0.31), 0.15);
        var h = smin(min(f, t), ell(p - vec3f(2.55, -1.75, 0.2), vec3f(1.05, 0.85, 0.55)), 0.45);
        for (var i = 0; i < 3; i++) { // folded fingers
            let k = f32(i); h = smin(h, cap3(p, vec3f(2.6 + k * 0.05, -0.75 - k * 0.42, 0.62), vec3f(1.65 + k * 0.12, -1.0 - k * 0.36, 0.55), 0.24), 0.14);
        }
        r = u2(r, h * 0.9, 12.0);
        let nail = min(ell(p - vec3f(0.08, 0.30 + open, 0.30), vec3f(0.2, 0.13, 0.07)), ell(p - vec3f(-0.05, -0.33 - open, 0.30), vec3f(0.19, 0.13, 0.07)));
        r = u2(r, nail, 20.0);
        let s = aim(p, vec3f(3.05, -2.25, 0.2), 0.05);
        r = u2(r, cylx(s, 0.0, 0.5, 0.78, 0.12), 15.0);
        r = u2(r, cylx(s, 0.42, 2.0, 0.92, 0.12), 13.0);
        if (PRESS < 0.5) {
            var b = ell(p - vec3f(-0.42, 0.0, 0.05), vec3f(0.32, 0.17, 0.15));
            b = min(b, ell(p - vec3f(-0.02, 0.0, 0.05), vec3f(0.17, 0.11, 0.11))); b = min(b, length(p - vec3f(0.22, -0.02, 0.05)) - 0.13);
            for (var i = 0; i < 3; i++) { let k = f32(i); let w = 0.1 * sin(ANIM * 22.0 + k * 2.0);
                b = min(b, cap3(vec3f(p.x, abs(p.y), p.z), vec3f(-0.1 + k * 0.08, 0.05, 0.03), vec3f(-0.38 + k * 0.28 + w, 0.4, -0.12), 0.022)); }
            r = u2(r, b, 16.0);
        }
    } else if (TOOL == 9) { // anvil
        let q = p - vec3f(0.0, 0.3, 0.95); OBJ = q;
        let taper = mix(0.62, 1.0, smoothstep(0.0, 0.9, abs(q.y + 0.35)));
        r = u2(r, box3(q - vec3f(0.0, -1.2, 0.0), vec3f(1.35, 0.30, 0.85), 0.08), 21.0);
        r = u2(r, box3(q - vec3f(0.0, -0.4, 0.0), vec3f(0.95 * taper, 0.75, 0.60 * taper), 0.1) * 0.8, 21.0);
        r.x = smin(r.x, box3(q - vec3f(0.35, 0.65, 0.0), vec3f(1.5, 0.42, 0.72), 0.07), 0.16);
        let hx = clamp((-q.x - 0.9) / 1.9, 0.0, 1.0); // horn
        r.x = smin(r.x, (length(vec2f(q.y - 0.72 - 0.14 * hx, q.z)) - mix(0.40, 0.05, hx)) * 0.8 + max(0.0, max(-q.x - 2.8, q.x + 0.6)), 0.12);
        r.x = max(r.x, -box3(q - vec3f(1.45, 1.05, 0.0), vec3f(0.13, 0.3, 0.13), 0.0)); // hardy hole
        r.y = select(21.0, 1.0, q.y > 1.045);
    } else if (TOOL == 10) { // cream pie
        let a = -0.55 + 2.2 * PRESS; let q = vec3f(p.x, rot(p.yz - vec2f(0.0, 0.9), a)); OBJ = q;
        let h = vec3f(q.z, q.x, q.y); let rr = length(q.xy); let an = atan2(q.y, q.x);
        r = u2(r, cylx(h, -0.45, -0.12, 1.45 + 0.35 * smoothstep(-0.45, -0.1, q.z), 0.05) * 0.8, 1.0);
        r = u2(r, (length(vec2f(rr - 1.72, q.z + 0.06)) - 0.17 - 0.035 * sin(an * 26.0)) * 0.8, 23.0);
        var c = ell(q - vec3f(0.0, 0.0, -0.05), vec3f(1.62, 1.62, 0.62));
        let k = 6.2832 / 9.0; let s = (fract(an / k) - 0.5) * k; let d = vec3f(rr * cos(s) - 1.15, rr * sin(s), q.z - 0.33);
        let sw = 0.045 * sin(atan2(d.y, d.x) * 5.0 + d.z * 16.0);
        c = smin(c, ell(d, vec3f(0.36, 0.36, 0.40)) + sw, 0.12);
        let t = q - vec3f(0.0, 0.0, 0.62);
        c = smin(c, ell(t, vec3f(0.52, 0.52, 0.42)) + 0.05 * sin(atan2(t.y, t.x) * 6.0 + t.z * 14.0), 0.15);
        r = u2(r, c * 0.8, 22.0);
        r = u2(r, length(q - vec3f(0.0, 0.0, 1.12)) - 0.24, 19.0);
        r = u2(r, cap3(q, vec3f(0.0, 0.0, 1.3), vec3f(0.16, 0.28, 1.62), 0.022), 6.0);
    } else if (TOOL == 11) { // pocket black hole
        let q = p - vec3f(0.0, 0.0, 1.0); let f = vec3f(q.x, rot(q.yz, 1.1)); OBJ = f;
        r = u2(r, length(q) - 0.42 * (1.0 - PRESS) - 0.02, 24.0);
        let rr = length(f.xy); let w = 0.03 * sin(atan2(f.y, f.x) * 3.0 - ANIM * 9.0);
        r = u2(r, max(abs(rr - 0.86) - 0.26, abs(f.z + w) - 0.018) * 0.7 + PRESS * 3.0, 25.0);
    } else if (TOOL == 12) { // rubber duck with a fuse
        let sq = 1.0 + 0.10 * PRESS * sin(ANIM * 30.0);
        var q = p - vec3f(0.0, -0.1, 0.8); q = vec3f(q.x / sq, q.y * sq, q.z); OBJ = q;
        var b = ell(q - vec3f(0.15, -0.45, 0.0), vec3f(1.15, 0.72, 0.80));
        b = smin(b, ell(vec3f(rot(q.xy - vec2f(1.15, 0.0), 0.7), q.z), vec3f(0.50, 0.22, 0.34)), 0.4);
        b = smin(b, length(q - vec3f(-0.50, 0.52, 0.08)) - 0.60, 0.22);
        b = smin(b, ell(vec3f(rot(q.xy - vec2f(0.35, -0.35), -0.25), q.z - 0.68), vec3f(0.55, 0.34, 0.20)), 0.10);
        r = u2(r, b * 0.9, 10.0);
        let bk = vec3f(q.x + 1.12, q.y - 0.42, q.z - 0.12);
        r = u2(r, smin(ell(bk - vec3f(0.0, 0.05, 0.0), vec3f(0.34, 0.09, 0.26)), ell(bk + vec3f(-0.04, 0.09, 0.0), vec3f(0.26, 0.07, 0.22)), 0.03), 5.0);
        r = u2(r, length(q - vec3f(-0.72, 0.68, 0.58)) - 0.115, 11.0);
        r = u2(r, length(q - vec3f(-0.76, 0.72, 0.68)) - 0.035, 15.0);
        r = u2(r, cap3(q, vec3f(-0.42, 1.05, 0.05), vec3f(-0.32, 1.38, 0.10), 0.05), 13.0);
        r = u2(r, cap3(q, vec3f(-0.32, 1.38, 0.10), vec3f(-0.10, 1.55, 0.14), 0.045), 13.0);
        r = u2(r, length(q - vec3f(-0.08, 1.57, 0.14)) - 0.09 - 0.03 * sin(ANIM * 50.0), 17.0);
    } else if (TOOL == 13) { // cat paw
        p.z -= mix(0.55, 0.05, PRESS); OBJ = p;
        var b = cap3(p, vec3f(1.3, -1.15, 0.45), vec3f(4.6, -4.5, 1.0), 0.60 + 0.05 * p.x);
        let paw = aim(p, vec3f(0.95, -0.95, 0.42), 0.0);
        b = smin(b, ell(paw, vec3f(0.95, 1.12, 0.60)), 0.45);
        for (var i = 0; i < 4; i++) {
            let k = f32(i) - 1.5; let c = vec3f(0.12, 0.12, 0.0) + vec3f(0.707, 0.707, 0.0) * k * 0.54 + vec3f(0.6, -0.6, 0.0) * k * k * 0.17;
            b = smin(b, ell(aim(p, c + vec3f(0.22, -0.22, 0.40), 0.0), vec3f(0.50, 0.30, 0.36)), 0.07);
            let q = p - c - vec3f(-0.05, 0.05, 0.30); let e = vec3f(-0.42, 0.42, -0.30) * (0.15 + 0.85 * PRESS);
            let h = clamp(dot(q, e) / dot(e, e), 0.0, 1.0);
            r = u2(r, (length(q - e * h) - mix(0.085, 0.008, h)) * 0.8, 20.0);
        }
        if (b < 0.06) { b -= 0.022 * noise3(vec3f((p.x - p.y) * 4.0, (p.x + p.y) * 15.0, p.z * 22.0)); }
        r = u2(r, b * 0.85, 26.0);
    } else if (TOOL == 14) { // horseshoe magnet
        let shake = 0.03 * PRESS * sin(ANIM * vec3f(70.0, 83.0, 0.0));
        let q = aim(p - shake, vec3f(0.35, -0.35, 0.75), 0.12); OBJ = q;
        let ax = max(q.x, 0.0); let arm = vec2f(abs(q.y) - 1.0, q.z);
        let bend = vec2f(length(vec2f(max(q.x - 2.3, 0.0), q.y)) - 1.0, q.z);
        let sec = select(arm, bend, q.x > 2.3); let e = abs(sec) - vec2f(0.38, 0.33) + 0.08;
        let body = max(length(max(e, vec2f(0.0))) + min(max(e.x, e.y), 0.0) - 0.08, -q.x);
        r = u2(r, body, select(3.0, 1.0, q.x < 0.75));
    } else if (TOOL == 15) { // coffee mug
        let c = vec3f(1.55, 1.75, 1.0); let q0 = p - c;
        let a = 0.12 + 1.15 * PRESS; let q1 = vec3f(rot(q0.xy, -a), q0.z);
        let q = vec3f(q1.x, rot(q1.yz, -0.35)); OBJ = q; // y is the axis of the mug
        let h = vec3f(q.y, q.x, q.z);
        var m = max(cylx(h, -0.95, 0.95, 0.88, 0.10), -cylx(h, -0.80, 1.3, 0.77, 0.05));
        let hd = q - vec3f(0.98, 0.0, 0.0);
        m = smin(m, max(length(vec2f(length(hd.xy * vec2f(1.0, 0.85)) - 0.48, hd.z)) - 0.12, 0.76 - length(q.xz)), 0.08);
        r = u2(r, m, 27.0);
        r = u2(r, max(length(q.xz) - 0.79, abs(q.y - 0.52 + 0.02 * sin(ANIM * 5.0 + q.x * 4.0)) - 0.02), 28.0);
    } else if (TOOL == 16) { // plunger
        let a = normalize(vec3f(0.62, -0.70, 0.62)); let h = dot(p, a); OBJ = vec3f(h, p.x - a.x * h, p.y - a.y * h);
        let rr = length(p - a * h); let g = PRESS * 0.35;
        let prof = mix(1.02, 0.26, smoothstep(0.05, 1.25 - g, h)) + 0.12 * smoothstep(0.22, 0.05, h);
        r = u2(r, max(abs(rr - prof + 0.09) - 0.09, max(-h - 0.02, h - 1.35 + g)) * 0.6, 29.0);
        r = u2(r, max(rr - 0.30, abs(h - 1.42 + g) - 0.22) - 0.03, 29.0);
        r = u2(r, (length(vec2f(rr, max(max(h - 6.0, 1.4 - g - h), 0.0))) - 0.17) * 0.9, 2.0);
    } else if (TOOL == 17) { // bowling ball
        let q0 = p - vec3f(0.0, 0.0, 1.05);
        var q = vec3f(q0.x, rot(q0.yz, FIRE)); let xz = rot(q.xz, ANIM); q = vec3f(xz.x, q.y, xz.y); OBJ = q;
        var b = length(q0) - 1.05;
        for (var i = 0; i < 3; i++) {
            let h = normalize(array<vec3f, 3>(vec3f(-0.16, 0.42, 0.9), vec3f(0.20, 0.42, 0.9), vec3f(0.02, 0.05, 1.0))[i]);
            b = max(b, 0.13 - length(q - h * max(dot(q, h), 0.55)));
        }
        r = u2(r, b, 30.0);
    } else { // washing gun
        let q = aim(p, vec3f(1.1, -1.1, 0.9), 0.12); OBJ = q;
        r = u2(r, max(cylx(q, 0.0, 4.2, 0.56, 0.12), 0.38 - length(q.yz) - step(0.5, q.x)), 14.0);
        r = u2(r, cylx(q, 0.0, 0.22, 0.64, 0.06), 15.0);
        r = u2(r, cylx(q, 3.3, 3.45, 0.61, 0.04), 15.0);
        r = u2(r, smin(box3(q - vec3f(5.6, -0.1, 0.0), vec3f(1.25, 0.95, 0.75), 0.35), cylx(q, 3.6, 5.0, 0.56, 0.2), 0.4), 14.0);
        r = u2(r, box3(vec3f(rot(q.xy - vec2f(4.1, -0.85), 0.5), q.z), vec3f(0.14, 0.42, 0.13), 0.08), 15.0);
        r = u2(r, cylx(q - vec3f(0.0, -0.1, 0.0), 6.7, 7.15, 0.38, 0.08), 7.0);
    }
    return r;
}
struct Mat { base: vec3f, rough: f32, metal: f32, coat: f32, bump: f32, freq: f32, sss: vec3f }
fn material(m: i32, q: vec3f) -> Mat { // q is the position in the frame of the object
    var k = Mat(vec3f(0.5), 0.4, 0.0, 0.0, 0.0, 8.0, vec3f(0.0));
    let n = noise3(q * 3.1);
    switch m {
        case 1: { // brushed steel
            let brush = noise3(q * vec3f(4.0, 60.0, 60.0));
            k.base = vec3f(0.70, 0.72, 0.75) * (0.86 + 0.18 * brush); k.rough = 0.20 + 0.16 * brush + 0.12 * n; k.metal = 1.0; k.bump = 0.004; k.freq = 40.0;
        }
        case 2: { // varnished wood: rings stretched along the handle
            let g = length(q.yz * 1.0 + 0.35) * 15.0 + 2.2 * noise3(q * vec3f(0.7, 3.0, 3.0));
            let ring = pow(0.5 + 0.5 * sin(g * 2.3), 2.0); let fibre = noise3(q * vec3f(3.0, 55.0, 55.0));
            k.base = mix(vec3f(0.72, 0.41, 0.16), vec3f(0.40, 0.17, 0.05), ring * 0.75) * (0.80 + 0.35 * fibre); k.rough = 0.48; k.coat = 0.45; k.bump = 0.012; k.freq = 18.0;
        }
        case 3: { k.base = vec3f(0.72, 0.012, 0.010); k.rough = 0.42; k.coat = 1.0; k.bump = 0.002; k.freq = 60.0; }
        case 4: { k.base = vec3f(0.11, 0.12, 0.13) * (0.8 + 0.4 * n); k.rough = 0.42 + 0.15 * n; k.metal = 0.75; k.bump = 0.006; k.freq = 45.0; }
        case 5: { k.base = vec3f(0.90, 0.20, 0.010); k.rough = 0.38; k.coat = 1.0; }
        case 6: { k.base = vec3f(0.005, 0.40, 0.03); k.rough = 0.35; k.coat = 1.0; }
        case 7: { k.base = vec3f(0.006, 0.03, 0.62); k.rough = 0.35; k.coat = 1.0; }
        case 8: { k.base = vec3f(0.86, 0.58, 0.18) * (0.88 + 0.2 * n); k.rough = 0.22 + 0.15 * n; k.metal = 1.0; k.bump = 0.003; k.freq = 30.0; }
        case 9: { k.base = vec3f(0.17, 0.015, 0.30); k.rough = 0.45; k.coat = 0.7; k.bump = 0.010; k.freq = 30.0; }
        case 10: { k.base = vec3f(1.0, 0.56, 0.015); k.rough = 0.36; k.coat = 0.9; k.sss = vec3f(0.35, 0.12, 0.0); }
        case 11: { k.base = vec3f(0.018, 0.018, 0.020); k.rough = 0.62; k.bump = 0.02; k.freq = 34.0; }
        case 12: { // skin: pores, blotches and light bleeding through
            k.base = mix(vec3f(0.80, 0.46, 0.32), vec3f(0.88, 0.50, 0.38), n); k.rough = 0.50; k.coat = 0.12; k.bump = 0.012; k.freq = 30.0; k.sss = vec3f(0.42, 0.09, 0.05);
        }
        case 13: { // woven cloth
            let w = 0.5 + 0.5 * sin(q.x * 55.0) * sin(atan2(q.y, q.z) * 36.0);
            k.base = vec3f(0.24, 0.15, 0.09) * (0.65 + 0.55 * w); k.rough = 0.95; k.bump = 0.05; k.freq = 26.0;
        }
        case 14: { k.base = vec3f(0.0, 0.34, 0.72); k.rough = 0.36; k.coat = 1.0; k.bump = 0.002; k.freq = 60.0; }
        case 15: { k.base = vec3f(0.84, 0.85, 0.86); k.rough = 0.35; k.coat = 0.6; }
        case 16: { k.base = vec3f(0.22, 0.065, 0.02); k.rough = 0.3; k.coat = 0.8; }
        case 18: { k.base = vec3f(0.045, 0.050, 0.045); k.rough = 0.45; k.metal = 0.3; k.bump = 0.010; k.freq = 40.0; }
        case 19: { k.base = vec3f(0.62, 0.006, 0.010); k.rough = 0.35; k.coat = 1.0; k.sss = vec3f(0.12, 0.0, 0.0); }
        case 20: { k.base = vec3f(0.90, 0.70, 0.60); k.rough = 0.25; k.coat = 0.7; k.sss = vec3f(0.2, 0.06, 0.04); }
        case 21: { // cast iron
            let g = noise3(q * 9.0);
            k.base = mix(vec3f(0.060, 0.062, 0.070), vec3f(0.17, 0.075, 0.035), smoothstep(0.62, 0.85, n * 0.6 + g * 0.45)); k.rough = 0.55; k.metal = 0.6; k.bump = 0.035; k.freq = 16.0;
        }
        case 22: { k.base = vec3f(0.95, 0.90, 0.80); k.rough = 0.60; k.coat = 0.15; k.bump = 0.02; k.freq = 7.0; k.sss = vec3f(0.18, 0.15, 0.10); }
        case 23: { k.base = mix(vec3f(0.66, 0.34, 0.10), vec3f(0.33, 0.13, 0.03), noise3(q * 8.0)); k.rough = 0.75; k.bump = 0.04; k.freq = 14.0; }
        case 24: { k.base = vec3f(0.0); k.rough = 0.05; k.coat = 0.5; }
        case 26: { // tabby fur
            let st = smoothstep(0.35, 0.65, 0.5 + 0.5 * sin((q.x - q.y) * 3.4 + 2.0 * n));
            let tuft = noise3(vec3f((q.x - q.y) * 5.0, (q.x + q.y) * 24.0, q.z * 34.0)); // hairs lie along the leg
            k.base = mix(vec3f(0.84, 0.35, 0.09), vec3f(0.40, 0.11, 0.02), st * smoothstep(1.8, 2.8, q.x - q.y)) * (0.70 + 0.5 * tuft);
            k.base = mix(vec3f(0.92, 0.84, 0.74) * (0.75 + 0.4 * tuft), k.base, smoothstep(1.9, 2.7, q.x - q.y + 0.5 * n)); // white sock
            k.rough = 0.9; k.bump = 0.02; k.freq = 24.0; k.sss = vec3f(0.12, 0.07, 0.04);
        }
        case 27: { k.base = select(vec3f(0.86, 0.84, 0.80), vec3f(0.10, 0.22, 0.55), abs(abs(q.y) - 0.62) < 0.07); k.rough = 0.35; k.coat = 1.0; }
        case 28: { k.base = vec3f(0.10, 0.035, 0.010); k.rough = 0.15; k.coat = 1.0; }
        case 29: { k.base = vec3f(0.42, 0.028, 0.018) * (0.9 + 0.2 * n); k.rough = 0.55; k.coat = 0.35; k.bump = 0.008; k.freq = 22.0; }
        case 30: { // marbled resin
            let v = noise3(q * 2.2 + 2.5 * noise3(q * 1.7)); let w = pow(1.0 - abs(2.0 * v - 1.0), 5.0);
            k.base = mix(mix(vec3f(0.02, 0.03, 0.16), vec3f(0.10, 0.02, 0.20), n), vec3f(0.35, 0.55, 0.95), w); k.rough = 0.3; k.coat = 1.0;
        }
        default: {}
    }
    return k;
}
fn glow(m: i32) -> vec3f { // self-lit parts; negative when the material is not one
    if (m == 17) { return select(vec3f(1.0, 0.50, 0.10) * 3.0, vec3f(0.50, 0.13, 1.0) * (0.35 + 3.0 * FIRE), TOOL == 5); }
    if (m == 25) { let r = length(OBJ.xy); return mix(vec3f(3.2, 2.0, 1.1), vec3f(1.6, 0.30, 0.05), smoothstep(0.6, 1.1, r)) * (0.5 + 0.9 * vnoise(vec2f(atan2(OBJ.y, OBJ.x) * 4.0 - ANIM * 8.0, r * 9.0))); }
    return vec3f(-1.0);
}
fn normal(p: vec3f) -> vec3f {
    // a loop the driver cannot unroll: the model is compiled once instead of four times
    var n = vec3f(0.0);
    for (var i = zero(); i < 4; i++) {
        let e = vec3f(f32(((i + 3) >> 1u) & 1), f32((i >> 1u) & 1), f32(i & 1)) * 2.0 - 1.0;
        n += e * map(p + e * 0.0025).x;
    }
    return normalize(n);
}
fn march(ro: vec3f, rd: vec3f, tmax: f32, steps: i32) -> vec3f { // t, material, closest miss
    MARGIN = 0.35; var t = 0.0; var near = 1e3; var last = vec2f(1e3, 0.0);
    for (var i = zero(); i < steps; i++) {
        let h = map(ro + rd * t); last = h;
        near = min(near, h.x);
        if (h.x < 0.0025) { return vec3f(t, h.y, 0.0); }
        t += h.x * 0.92;
        if (t > tmax) { return vec3f(-1.0, 0.0, near); }
    }
    if (last.x < 0.03) { return vec3f(t, last.y, 0.0); } // a grazing ray that ran out of steps
    return vec3f(-1.0, 0.0, near);
}
// Penumbra of a lamp with a real size: sharp at the point of contact, wide far from it.
fn shadow(ro: vec3f, l: vec3f, tmin: f32) -> f32 {
    MARGIN = 0.9; var s = 1.0; var t = tmin;
    for (var i = zero(); i < 34; i++) {
        let h = map(ro + l * t);
        if (h.y < 0.0) { t += h.x - 0.6; if (ro.z + l.z * t > 4.4 + LIFT) { break; } continue; }
        s = min(s, h.x / (0.16 * t));
        t += clamp(h.x * 0.6, 0.04, 0.35);
        if (s < -1.0 || ro.z + l.z * t > 4.4 + LIFT) { break; }
    }
    s = clamp(s, -1.0, 1.0);
    return 0.25 * (1.0 + s) * (1.0 + s) * (2.0 - s);
}
fn screen_at(q: vec2f, org: vec4f) -> vec3f { // the damaged desktop, linear
    let px = org.xy + vec2f(q.x, -q.y) * org.z;
    return lin(textureSampleLevel(t_albedo, smp, clamp(px / G.res, vec2f(0.0), vec2f(1.0)), 0.0).rgb);
}
fn environment(ro: vec3f, r: vec3f, org: vec4f, rough: f32) -> vec3f {
    // a studio: grey room, big soft box up left, strip light on the right
    var c = mix(vec3f(0.07, 0.075, 0.09), vec3f(0.42, 0.46, 0.54), smoothstep(-0.8, 0.9, r.y));
    let q = r.xy / max(r.z + 0.35, 0.1); let e = 0.06 + rough * 0.7; let dim = 1.0 / (1.0 + rough * 2.2);
    c += vec3f(3.0, 2.85, 2.6) * dim * smoothstep(0.48 + e, 0.48 - e, abs(q.x + 0.50)) * smoothstep(0.42 + e, 0.42 - e, abs(q.y - 0.68));
    c += vec3f(0.75, 0.9, 1.2) * dim * smoothstep(0.10 + e, 0.10 - e * 0.4, abs(q.x - 1.15)) * smoothstep(1.6, 0.8, abs(q.y));
    if (r.z < 0.06 && ICON < 0.5) { // the tool mirrors the real desktop
        let d = ro + r * (ro.z / max(-r.z, 0.03));
        let w = 0.12 + 0.5 * rough; // a small blur keeps rows of text from sparkling
        let s = (screen_at(d.xy + vec2f(w, w), org) + screen_at(d.xy - vec2f(w, w), org) + screen_at(d.xy + vec2f(w, -w), org) + screen_at(d.xy - vec2f(w, -w), org)) * 0.25;
        c = mix(c, s * 0.8 + 0.04, smoothstep(0.10, -0.25, r.z));
    }
    return c;
}
fn ggx(nh: f32, nv: f32, nl: f32, rough: f32) -> f32 {
    let a = max(rough * rough, 0.012); let a2 = a * a; let d = nh * nh * (a2 - 1.0) + 1.0; let g = a * 0.5;
    return a2 / (3.1416 * d * d) * 0.25 / ((nl * (1.0 - g) + g) * (nv * (1.0 - g) + g));
}
fn shade(p: vec3f, ng: vec3f, obj: vec3f, sh: f32, rd: vec3f, m: i32, org: vec4f) -> vec3f {
    MARGIN = 0.35; OBJ = obj;
    let e = glow(m); if (e.x >= 0.0) { FACING = 1.0; return e; }
    let k = material(m, obj); FACING = dot(ng, -rd);
    var n = ng;
    if (k.bump > 0.0) { // grain, pores and casting marks
        let f = obj * k.freq; let c = noise3(f);
        let g = vec3f(noise3(f + vec3f(0.35, 0.0, 0.0)) - c, noise3(f + vec3f(0.0, 0.35, 0.0)) - c, noise3(f + vec3f(0.0, 0.0, 0.35)) - c);
        n = normalize(ng - (g - ng * dot(g, ng)) * k.bump * k.freq * 0.9);
    }
    // occlusion in crevices, wear on convex edges
    var ao = 0.0; var w = 1.0;
    for (var i = 1 + zero(); i <= 4; i++) { let h = 0.05 * f32(i * i); ao += max(h - map(p + ng * h).x, 0.0) / h * w; w *= 0.62; }
    var occ = clamp(1.0 - ao * 0.52, 0.0, 1.0);
    if (ICON < 0.5) { occ *= mix(0.55, 1.0, smoothstep(-0.2, 1.2, p.z + ng.z * 0.6)); } // the screen blocks light too
    let edge = clamp((map(p - ng * 0.07).x + 0.07) * 14.0, 0.0, 1.0);
    var base = k.base; var rough = k.rough;
    if (k.metal > 0.5) { base = mix(base, base * 1.5 + 0.16, edge * 0.6); rough = mix(rough, 0.22, edge * 0.5); }
    base *= 0.55 + 0.45 * smoothstep(0.1, 0.8, occ); // grime

    let v = -rd; let nv = clamp(dot(n, v), 0.03, 1.0);
    let f0 = mix(vec3f(0.04), base, k.metal); let diff = base * (1.0 - k.metal);
    let nl = dot(n, KEY); let h = normalize(KEY + v); let nh = max(dot(n, h), 0.0); let lit = max(nl, 0.0) * sh;
    let fh = f0 + (1.0 - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
    let sun = vec3f(2.75, 2.62, 2.42);
    var col = diff * sun * 0.62 * lit;
    // light entering the matter leaves past the terminator
    col += k.sss * sun * 0.5 * clamp((nl + 0.55) / 1.55, 0.0, 1.0) * mix(0.35, 1.0, sh) * occ;
    col += sun * fh * ggx(nh, nv, max(nl, 0.03), rough) * lit;
    // cool fill from the right, rim from behind
    let fill = normalize(vec3f(0.75, 0.10, 0.62));
    col += diff * vec3f(0.20, 0.25, 0.34) * max(dot(n, fill), 0.0) * occ;
    // ambient: room above, colours of the desktop bouncing from below
    var bounce = vec3f(0.12, 0.10, 0.16);
    if (ICON < 0.5) { let b = p.xy + n.xy * 0.8; bounce = (screen_at(b, org) + screen_at(b + 0.6, org) + screen_at(b - 0.6, org)) * 0.30; }
    let sky = mix(vec3f(0.20, 0.21, 0.24), vec3f(0.42, 0.44, 0.48), n.y * 0.5 + 0.5);
    col += diff * mix(bounce, sky, smoothstep(-0.55, 0.65, n.z)) * occ;
    // reflections; metals and lacquers also see the object itself
    let r = reflect(rd, n);
    let fr = f0 + (max(vec3f(1.0 - rough), f0) - f0) * pow(1.0 - nv, 5.0);
    var env = environment(p, r, org, rough);
    if (k.metal > 0.5 || k.coat > 0.75) {
        let hit = march(p + ng * 0.03, r, 2.6, 18);
        if (hit.x > 0.0) {
            let mm = i32(hit.y + 0.5); let g = glow(mm);
            env = select(material(mm, OBJ).base * 0.62, g, g.x >= 0.0);
        }
    }
    let so = clamp(occ * 1.25, 0.0, 1.0);
    col += env * fr * so;
    if (k.coat > 0.0) { // clear varnish on top
        let rc = reflect(rd, ng); let fc = (0.04 + 0.96 * pow(1.0 - clamp(dot(ng, v), 0.0, 1.0), 5.0)) * k.coat;
        col = col * (1.0 - fc) + environment(p, rc, org, 0.04) * fc * so;
        col += sun * 0.05 * k.coat * ggx(max(dot(ng, h), 0.0), nv, max(nl, 0.03), 0.16) * lit;
    }
    if (m == 26 || m == 13) { col += k.base * pow(1.0 - nv, 2.0) * 0.55 * occ; } // fuzz catches the light
    if (ICON < 0.5) {
        for (var i = zero(); i < min(i32(G.n_lights), 6); i++) {
            let l = G.lights[i]; let d = vec3f((l.p.x - org.x) / org.z, (org.y - l.p.y) / org.z, l.p.z) - p;
            let q = dot(d, d) / (l.p.w * l.p.w); if (q > 1.0) { continue; }
            let dn = normalize(d); let a = (1.0 - q) * (1.0 - q); let c = max(dot(n, dn), 0.0);
            col += l.c.rgb * a * (diff * c + f0 * ggx(max(dot(n, normalize(dn + v)), 0.0), nv, max(c, 0.05), max(rough, 0.2)) * c);
        }
    }
    return col;
}
fn curve(x: vec3f) -> vec3f { return clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0)); }
fn film(x: vec3f) -> vec3f { // keep the hue of saturated paints, let only strong highlights turn white
    let top = max(x.r, max(x.g, max(x.b, 1e-4)));
    return mix(x / top * curve(vec3f(top)).x, curve(x), 0.25 + 0.65 * smoothstep(0.9, 3.0, top));
}
fn slab(ro: vec3f, rd: vec3f, lo: vec3f, hi: vec3f) -> vec2f {
    let a = (lo - ro) / rd; let b = (hi - ro) / rd; let mn = min(a, b); let mx = max(a, b);
    return vec2f(max(max(mn.x, mn.y), max(mn.z, 0.0)), min(mx.x, min(mx.y, mx.z)));
}
@fragment fn fs(v: V) -> @location(0) vec4f {
    PRESS = v.b.x; ANIM = v.b.y; FIRE = v.b.z; LIFT = v.b.w; ICON = v.a.w;
    let mid = (v.c.xy + v.c.zw) * 0.5; let eye = vec3f(mid, 30.0);
    let lo = vec3f(v.c.xy, LIFT - 0.02); let hi = vec3f(v.c.zw, LIFT + 4.4);
    var sum = vec4f(0.0); var count = 0.0;
    for (var s = zero(); s < SS; s++) {
        let j = select((vec2f(f32(s % 2), f32(s / 2)) - 0.5) * 0.5, (f32(s) - 0.5) * vec2f(0.5, 0.3), SS == 2);
        let px = v.pos.xy + G.view.xy + select(j, vec2f(0.0), SS == 1);
        let g = vec3f((px.x - v.a.x) / v.a.z, -(px.y - v.a.y) / v.a.z, 0.0);
        let rd = normalize(g - eye);
        let b = slab(eye, rd, lo, hi);
        var hit = vec3f(-1.0, 0.0, 1.0);
        if (b.y > b.x) { hit = march(eye + rd * b.x, rd, b.y - b.x, 84); }
        // one call for the shadow on the tool and for the one it casts
        let solid = hit.x > 0.0; let obj = OBJ; let p = eye + rd * (b.x + hit.x);
        var ng = vec3f(0.0); var origin = g;
        if (solid) { ng = normal(p); origin = p + ng * 0.03; }
        var sh = 1.0;
        if (solid || ICON < 0.5) { sh = shadow(origin, KEY, select(0.02, 0.04, solid)); }
        if (solid) {
            count += 1.0;
            sum += vec4f(gam(film(shade(p, ng, obj, sh, rd, i32(hit.y + 0.5), v.a) * 0.92)), 1.0);
            if (count < 1.5 && FACING > 0.45 && ICON < 0.5) { break; }
        } else if (ICON < 0.5 && !(TOOL == 11)) {
            // cast shadow, plus the darkening right under the object
            if (sh > 0.999 && hit.z > 0.8) { return vec4f(0.0); }
            MARGIN = 0.9; let c1 = clamp(map(g + vec3f(0.0, 0.0, 0.12)).x / 0.14, 0.0, 1.0); let c2 = clamp(map(g + vec3f(0.0, 0.0, 0.5)).x / 0.6, 0.0, 1.0);
            let edge = min(min(g.x - v.c.x, v.c.z - g.x), min(g.y - v.c.y, v.c.w - g.y));
            sum += vec4f(0.0, 0.0, 0.0, (1.0 - mix(0.42, 1.0, sh) * mix(0.62, 1.0, c1) * mix(0.80, 1.0, c2)) * smoothstep(0.0, 0.6, edge));
            count += 1.0;
            if (count < 1.5 && hit.z > 0.06) { break; }
        } else { count += 1.0; }
    }
    return sum / count;
}
