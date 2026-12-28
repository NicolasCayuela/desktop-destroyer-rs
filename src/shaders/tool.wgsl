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
        case 1: { a = vec3f(-0.4, 0.0, 0.2); b = vec3f(6.8, 2.2 * PRESS, 1.0 + 1.5 * PRESS); r = 1.85; }
        case 2: { a = vec3f(0.5, -0.5, 0.75); b = a + d * 7.6; r = 2.6; }
        case 3, 4: { a = vec3f(2.75, -3.0, 0.8); b = a + d * 7.0; r = 0.9; }
        case 5: { a = vec3f(0.75, -0.75, 0.75); b = a + d * 6.2; r = 2.0; }
        case 7: { a = vec3f(-0.3, 0.0, 0.7); b = vec3f(4.7, -4.0, 1.0); r = 1.5; }
        case 8: { a = vec3f(1.1, -1.1, 0.9); b = a + d * 7.1; r = 1.4; }
        case 13: { a = vec3f(0.0, 0.0, 0.6); b = vec3f(5.4, -5.3, 1.6); r = 1.5; }
        case 14: { a = vec3f(0.35, -0.35, 0.75); b = a + d * 3.6; r = 1.7; }
        case 16: { a = vec3f(0.0); b = vec3f(3.8, -4.3, 3.8); r = 1.3; }
        case 26, 57: { a = vec3f(0.0, 0.0, 0.7); b = a + d * 7.8; r = 1.6; }
        case 27, 38, 41, 54, 55, 56, 64, 67, 70, 71, 73: { a = vec3f(-0.2, 0.2, 0.7); b = a + d * 7.6; r = 2.4; }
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
    } else if (TOOL == 1) { // chain-saw: tilts and plunges into the screen when cutting
        let shake = vec3f(sin(ANIM * 91.0), cos(ANIM * 77.0), 0.0) * (0.02 + 0.065 * PRESS);
        let q0 = p - vec3f(-0.35, 0.0, 0.25 - 0.35 * PRESS) - shake;
        let tilt = rot(q0.xy, -0.34 * PRESS);
        let q = vec3f(tilt.x, tilt.y, q0.z - tilt.x * (0.12 + 0.20 * PRESS));
        let bar = vec2f(clamp(q.x, 0.45, 4.0), 0.0); let rd = length(q.xy - bar) - 0.40;
        r = u2(r, max(rd, abs(q.z) - 0.06), 1.0);
        let tip_a = atan2(q.y, 0.45 - q.x);
        let along = select(select(q.x - 0.45, -(q.x - 0.45) - 1.2566, q.y < 0.0), -tip_a * 0.40, q.x < 0.45);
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
        let rec = vec3f(0.707, -0.707, 0.0) * (0.14 * PRESS + 0.04 * PRESS * sin(ANIM * 55.0));
        let q = aim(p - rec, vec3f(2.75, -3.0, 0.8), 0.12); OBJ = q;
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
        let rec = vec3f(0.707, -0.707, 0.0) * 0.24 * FIRE;
        let q = aim(p - rec, vec3f(2.75, -3.0, 0.8), 0.12); OBJ = q;
        r = u2(r, max(cylx(q, 0.0, 2.3, 0.25, 0.03), 0.17 - length(q.yz) - step(0.7, q.x)), 1.0);
        r = u2(r, cylx(q, 0.0, 0.28, 0.33, 0.05), 1.0);
        r = u2(r, cylx(q, 2.1, 3.5, 0.45, 0.10), 19.0);
        r = u2(r, cylx(q, 3.55, 4.9, 0.51, 0.10), 6.0);
        r = u2(r, cylx(q, 4.95, 6.6, 0.57, 0.12), 7.0);
        r = u2(r, cylx(q, 3.44, 3.6, 0.54, 0.03), 1.0);
        r = u2(r, cylx(q, 4.84, 5.0, 0.60, 0.03), 1.0);
        r = u2(r, cylx(q, 6.5, 7.0, 0.50, 0.18), 2.0);
    } else if (TOOL == 5) { // phaser
        let rec = vec3f(0.707, -0.707, 0.0) * (0.18 * FIRE + 0.03 * FIRE * sin(ANIM * 60.0));
        let q = aim(p - rec, vec3f(0.75, -0.75, 0.75), 0.15); OBJ = q;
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
    } else if (TOOL == 10) { // cream pie held & thrown by a hand! (FIRE > 0.5 = flying pie alone; PRESS = throw follow-through)
        let flying = FIRE > 0.5;
        let swing = select(PRESS, 0.0, flying || ICON > 0.5);
        // 1. Open throwing hand underneath the pie (hidden on the flying lobbed pie)
        if (!flying) {
            // Hand pushes forward & tilts up during the throw follow-through
            let hp0 = p - vec3f(-0.35 * swing, 0.55 * swing, 0.05 + 0.35 * swing);
            let hp = vec3f(hp0.x, rot(hp0.yz, -0.35 + 0.85 * swing));
            // Open palm cradling the bottom of the pie tin
            var h = ell(hp - vec3f(0.45, -1.15, 0.28), vec3f(0.95, 0.82, 0.34));
            // 4 splayed fingers supporting the tin rim (spread slightly wider on throw!)
            for (var i = 0; i < 4; i++) {
                let k = f32(i) - 1.5;
                let fa = k * (0.24 + 0.08 * swing);
                let base = vec3f(0.25 + k * 0.34, -0.58, 0.34);
                let tip = vec3f(0.05 + k * 0.44 + sin(fa) * 0.2, 0.42 + 0.25 * swing - abs(k) * 0.14, 0.46 + 0.15 * swing);
                h = smin(h, cap3(hp, base, tip, 0.17), 0.14);
            }
            // Thumb bracing the left side
            h = smin(h, cap3(hp, vec3f(-0.32, -1.15, 0.32), vec3f(-1.05, -0.35 + 0.2 * swing, 0.48), 0.19), 0.18);
            // Wrist + white shirt cuff + jacket sleeve trailing bottom-right
            h = smin(h, cap3(hp, vec3f(0.65, -1.75, 0.26), vec3f(1.35, -2.55, 0.20), 0.48), 0.22);
            r = u2(r, h * 0.90, 12.0);
            let s = aim(hp, vec3f(1.35, -2.55, 0.20), 0.05);
            r = u2(r, cylx(s, 0.0, 0.48, 0.72, 0.10), 15.0);
            r = u2(r, cylx(s, 0.42, 1.85, 0.86, 0.12), 13.0);
        }
        // 2. The cream pie itself (leaves the hand during throw follow-through swing > 0.25!)
        if (flying || swing < 0.25) {
            let a = select(-0.42, -0.55 + 2.2 * PRESS, flying);
            let q = vec3f(p.x, rot(p.yz - vec2f(0.0, select(1.18, 0.9, flying)), a)); OBJ = q;
            let h = vec3f(q.z, q.x, q.y); let rr = length(q.xy); let an = atan2(q.y, q.x);
            r = u2(r, cylx(h, -0.45, -0.12, 1.45 + 0.35 * smoothstep(-0.45, -0.1, q.z), 0.05) * 0.8, 1.0);
            r = u2(r, (length(vec2f(rr - 1.72, q.z + 0.06)) - 0.17 - 0.035 * sin(an * 26.0)) * 0.8, 23.0);
            var c = ell(q - vec3f(0.0, 0.0, -0.05), vec3f(1.62, 1.62, 0.62));
            let k = 6.2832 / 9.0; let s = (fract(an / k) - 0.5) * k; let d = vec3f(rr * cos(s) - 1.15, rr * sin(s), q.z - 0.33);
            let sw = 0.045 * sin(atan2(d.y, d.x) * 5.0 + d.z * 16.0);
            c = smin(c, ell(d, vec3f(0.36, 0.36, 0.40)) + sw, 0.12);
            let t = q - vec3f(0.0, 0.0, 0.62);
            c = smin(c, ell(t, vec3f(0.52, 0.52, 0.48)) + 0.05 * sin(atan2(t.y, t.x) * 6.0 + t.z * 14.0), 0.15);
            r = u2(r, c * 0.8, 22.0);
        }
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
        if (PRESS > 0.2) {
            let wob = 0.14 * sin(ANIM * 45.0 + q.y * 6.0);
            r = u2(r, cap3(q - vec3f(wob, 0.0, 0.0), vec3f(0.15, -0.95, 0.0), vec3f(0.15, 0.95, 0.0), 0.055 * PRESS), 40.0);
        }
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
    } else if (TOOL == 18) { // axe
        let dir = vec2f(0.8, -0.6); let hc = vec2f(0.7, 0.9); let piv = hc + dir * 6.5;
        let up = 1.0 - PRESS;
        let q = vec3f(rot(p.xy - piv, 0.65 * up) + piv, p.z - 0.55 - up * 0.9); OBJ = q;
        let l = vec3f(dot(q.xy - hc, dir), dot(q.xy - hc, vec2f(-0.6, -0.8)), q.z);
        // curved wooden handle
        let curve = 0.22 * sin(clamp(l.x / 6.5, 0.0, 1.0) * 3.14);
        let g = 0.20 + 0.08 * smoothstep(3.5, 6.4, l.x);
        r = u2(r, (length(vec2f(l.y - curve, l.z * 0.78)) - g) * 0.85 + max(0.0, max(l.x - 6.6, -0.5 - l.x)), 2.0);
        // flared bearded steel axe head
        let bw = mix(0.32, 0.04, smoothstep(0.0, 1.45, l.y));
        let flare = 0.45 + 0.55 * smoothstep(0.1, 1.45, l.y);
        var hd = box3(l - vec3f(0.0, 0.65, 0.0), vec3f(flare, 0.85, bw), 0.06) * 0.75;
        hd = max(hd, length(l.xy - vec2f(0.0, -0.25)) - 1.85);
        r = u2(r, hd, select(4.0, 1.0, l.y > 0.95));
        r = u2(r, box3(l - vec3f(0.0, -0.15, 0.0), vec3f(0.42, 0.35, 0.34), 0.07), 4.0);
    } else if (TOOL == 19) { // frying pan
        let up = 1.0 - PRESS;
        let q = vec3f(rot(p.xy - vec2f(3.8, -3.8), 0.45 * up) + vec2f(3.8, -3.8), p.z - 0.55 - up * 0.8); OBJ = q;
        let pan = q - vec3f(0.0, 0.0, 0.15);
        let rim = max(cylx(pan.zxy, -0.25, 0.25, 1.55, 0.06), -cylx(pan.zxy, -0.10, 0.45, 1.38, 0.04));
        r = u2(r, rim, 21.0);
        r = u2(r, cylx(pan.zxy, -0.22, -0.08, 1.40, 0.02), 4.0);
        let h = aim(q, vec3f(1.25, -1.25, 0.22), 0.12);
        r = u2(r, box3(h - vec3f(1.6, 0.0, 0.0), vec3f(1.65, 0.24, 0.12), 0.07), 11.0);
        r = u2(r, box3(h - vec3f(0.35, 0.0, 0.0), vec3f(0.45, 0.22, 0.10), 0.04), 1.0);
    } else if (TOOL == 20) { // boxing glove: corkscrew punch + squash-and-stretch
        let punch = PRESS * 0.85;
        let p_off = p - vec3f(0.2 - punch * 0.55, -0.2 + punch * 0.55, 0.95 - punch * 0.70);
        let q0 = aim(p_off, vec3f(0.0), 0.15);
        let cork = rot(q0.yz, 0.55 * PRESS);
        let sq = 1.0 + 0.14 * PRESS;
        let q = vec3f(q0.x * sq, cork.x / sqrt(sq), cork.y / sqrt(sq)); OBJ = q;
        var g = ell(q - vec3f(1.25, 0.05, 0.05), vec3f(1.35, 1.15, 0.95));
        g = smin(g, ell(q - vec3f(0.95, -0.95, 0.18), vec3f(0.85, 0.48, 0.55)), 0.28); // thumb
        g = smin(g, cylx(q, 2.1, 3.6, 0.78, 0.18), 0.25); // wrist cuff
        r = u2(r, g * 0.85, 3.0);
        r = u2(r, cylx(q, 2.35, 3.45, 0.82, 0.05), 15.0); // white wrist strap
        r = u2(r, box3(q - vec3f(2.9, 0.0, 0.82), vec3f(0.45, 0.28, 0.06), 0.03), 19.0); // label
    } else if (TOOL == 21) { // fly swatter
        let up = 1.0 - PRESS;
        let q = vec3f(rot(p.xy - vec2f(3.6, -3.6), 0.55 * up) + vec2f(3.6, -3.6), p.z - 0.45 - up * 0.9); OBJ = q;
        let h = aim(q, vec3f(0.0, 0.0, 0.2), 0.08);
        // perforated paddle
        var pad = box3(h - vec3f(0.0, 0.0, 0.0), vec3f(1.35, 1.15, 0.06), 0.15);
        let grid = abs(fract(h.xy * 2.4) - 0.5);
        let hole = max(max(grid.x, grid.y) - 0.34, abs(h.x) - 1.12);
        pad = max(pad, -(max(hole, abs(h.y) - 0.92)));
        r = u2(r, pad * 0.8, 14.0);
        r = u2(r, cylx(h, 1.25, 5.2, 0.09, 0.03), 1.0);
        r = u2(r, cylx(h, 4.4, 5.8, 0.22, 0.08), 3.0);
    } else if (TOOL == 22) { // grand piano
        let q = p - vec3f(0.0, 0.2, 1.4 - 1.15 * PRESS); OBJ = q;
        var body = box3(q - vec3f(0.0, 0.25, 0.0), vec3f(1.55, 0.95, 0.55), 0.12);
        body = smin(body, ell(q - vec3f(-0.45, 0.75, 0.0), vec3f(1.25, 0.85, 0.52)), 0.15);
        r = u2(r, body * 0.85, 38.0);
        // keyboard tray
        r = u2(r, box3(q - vec3f(0.0, -0.78, 0.15), vec3f(1.45, 0.22, 0.42), 0.04), 15.0);
        // black sharps
        let kx = fract((q.x + 1.3) * 3.2) - 0.5;
        let bk = box3(vec3f(kx / 3.2, q.y + 0.68, q.z - 0.42), vec3f(0.05, 0.11, 0.18), 0.01);
        r = u2(r, max(bk, abs(q.x) - 1.25), 38.0);
        // gold trim
        r = u2(r, box3(q - vec3f(0.0, -0.52, 0.56), vec3f(1.35, 0.04, 0.04), 0.01), 8.0);
    } else if (TOOL == 23) { // meteorite: tumbles in 3D while hovering
        let q0 = p - vec3f(0.0, 0.0, 1.35 - 1.1 * PRESS);
        let r1 = rot(q0.xz, ANIM * 1.4); let r2 = rot(vec2f(q0.y, r1.y), ANIM * 0.9);
        let q = vec3f(r1.x, r2.x, r2.y); OBJ = q;
        let crag = noise3(q * 2.4) * 0.35 + noise3(q * 5.8) * 0.12;
        let rock = length(q * vec3f(0.92, 1.05, 0.95)) - 1.22 + crag;
        let crack = smoothstep(0.62, 0.75, noise3(q * 4.2 + 2.0));
        r = u2(r, rock * 0.72, select(21.0, 41.0, crack > 0.5));
    } else if (TOOL == 24) { // egg: tilts & wobbles before lob
        let q0 = p - vec3f(0.0, 0.1, 0.95);
        let q = vec3f(rot(q0.xy, 0.32 * PRESS + 0.08 * sin(ANIM * 18.0) * PRESS), q0.z); OBJ = q;
        let taper = 1.0 + 0.24 * clamp(q.y / 1.15, -1.0, 1.0);
        let d = (length(vec3f(q.x * taper, q.y * 0.78, q.z * taper)) - 0.88) * 0.85;
        r = u2(r, d, 48.0);
    } else if (TOOL == 25) { // rolling snowball with coal-stone smiley face :) that grows as it rolls
        let sc = 1.0 + FIRE * 1.15;
        let q0 = (p - vec3f(0.0, 0.0, 0.95 * sc)) / sc;
        let q = vec3f(rot(q0.xy, ANIM * 0.8), q0.z); OBJ = q;
        let lum = noise3(q * 3.8) * 0.08 + noise3(q * 9.0) * 0.025;
        r = u2(r, (length(q) - 1.02 + lum) * 0.85 * sc, 46.0);
        // dark pebble eyes + curved stone smiley :)
        let sx = vec3f(abs(q.x), q.y, q.z);
        r = u2(r, (length(sx - vec3f(0.32, 0.30, 0.92)) - 0.12) * sc, 21.0);
        for (var i = 0; i < 5; i++) {
            let t = (f32(i) - 2.0) * 0.34;
            let sp = vec3f(sin(t) * 0.52, -0.18 - cos(t) * 0.28, 0.88);
            r = u2(r, (length(q - sp) - 0.085) * sc, 21.0);
        }
        // Growing orange carrot nose as the snowball evolves into a snowman!
        if (FIRE > 0.25) {
            let clen = clamp((FIRE - 0.25) * 1.1, 0.0, 0.65);
            r = u2(r, cap3(q, vec3f(0.0, 0.06, 0.95), vec3f(0.0, 0.02, 0.95 + clen), 0.085) * sc, 10.0);
        }
    } else if (TOOL == 26) { // katana: swings & slashes when held
        let q0 = vec3f(rot(p.xy, -0.38 * PRESS), p.z);
        let q = aim(q0, vec3f(0.15, -0.15, 0.65 - PRESS * 0.42), 0.08 + 0.16 * PRESS); OBJ = q;
        let curve = 0.025 * q.x * q.x;
        let blade = box3(vec3f(q.x - 2.6, q.y - curve, q.z), vec3f(2.65, 0.18 - 0.05 * smoothstep(0.0, 0.9, -q.x + 0.8), 0.035), 0.015);
        r = u2(r, blade * 0.85, 1.0);
        r = u2(r, cylx(q - vec3f(0.0, 0.025 * 5.25 * 5.25, 0.0), 5.2, 5.36, 0.46, 0.04), 8.0); // tsuba guard
        let wrap = 0.03 * sin(q.x * 16.0);
        r = u2(r, cylx(q - vec3f(0.0, 0.68, 0.0), 5.35, 7.2, 0.19 + wrap, 0.05), 11.0);
        r = u2(r, cylx(q - vec3f(0.0, 0.68, 0.0), 7.15, 7.35, 0.21, 0.04), 8.0);
    } else if (TOOL == 27) { // power drill: plunges into the screen when drilling
        let shake = vec3f(sin(ANIM * 85.0), cos(ANIM * 92.0), 0.0) * 0.05 * PRESS;
        let q = aim(p - shake, vec3f(0.25 - 0.35 * PRESS, -0.25 + 0.35 * PRESS, 0.75 - 0.45 * PRESS), 0.15 + 0.12 * PRESS); OBJ = q;
        // spiral drill bit
        let ang = atan2(q.z, q.y) + q.x * 5.5 - ANIM * (4.0 + 30.0 * PRESS);
        let flute = 0.045 * sin(ang * 2.0);
        r = u2(r, cylx(q, 0.0, 2.2, 0.14 + flute, 0.02) * 0.75, 1.0);
        r = u2(r, cylx(q, 2.1, 2.9, 0.36, 0.05), 4.0); // chuck
        r = u2(r, cylx(q, 2.85, 5.4, 0.68, 0.22), 10.0); // yellow motor body
        r = u2(r, box3(q - vec3f(4.6, -1.05, 0.0), vec3f(0.45, 0.95, 0.34), 0.14), 11.0); // grip
        r = u2(r, box3(q - vec3f(4.7, -2.0, 0.0), vec3f(0.75, 0.35, 0.52), 0.10), 4.0); // battery pack
    } else if (TOOL == 28) { // scissors: rhythmic snip-snip while held
        let snip = 0.5 + 0.5 * sin(ANIM * 26.0);
        let open = mix(0.30, 0.03 + 0.24 * snip, PRESS);
        let q = aim(p, vec3f(0.2, -0.2, 0.6 - 0.18 * PRESS), 0.08); OBJ = q;
        let piv = vec2f(2.6, 0.0);
        let b1 = vec3f(rot(q.xy - piv, open) + piv, q.z - 0.04);
        let b2 = vec3f(rot(q.xy - piv, -open) + piv, q.z + 0.04);
        r = u2(r, box3(b1 - vec3f(1.5, 0.08, 0.0), vec3f(1.65, 0.16, 0.035), 0.02), 1.0);
        r = u2(r, box3(b2 - vec3f(1.5, -0.08, 0.0), vec3f(1.65, 0.16, 0.035), 0.02), 1.0);
        r = u2(r, cylx(vec3f(q.z, q.x - 2.6, q.y), -0.1, 0.1, 0.12, 0.02), 4.0); // screw
        // twin finger rings
        r = u2(r, length(vec2f(length((b1.xy - vec2f(4.1, 0.55)) * vec2f(0.75, 1.0)) - 0.52, b1.z)) - 0.11, 3.0);
        r = u2(r, length(vec2f(length((b2.xy - vec2f(4.1, -0.55)) * vec2f(0.75, 1.0)) - 0.52, b2.z)) - 0.11, 3.0);
    } else if (TOOL == 29) { // magnifying glass: focus tremor + intense glowing sunspot
        let vib = vec3f(sin(ANIM * 42.0), cos(ANIM * 37.0), 0.0) * 0.025 * PRESS;
        let q = aim(p - vib, vec3f(0.0, 0.0, 0.85 - 0.15 * PRESS), 0.10); OBJ = q;
        let rim = length(vec2f(length(q.xy) - 1.25, q.z)) - 0.14;
        r = u2(r, rim, 8.0);
        // lens glass with pulsing focused sunspot when burning
        let spot = 0.28 + 0.09 * sin(ANIM * 24.0);
        r = u2(r, max(length(q.xy) - 1.18, abs(q.z) - 0.08), select(35.0, 43.0, PRESS > 0.5 && length(q.xy) < spot));
        r = u2(r, cylx(q, 1.32, 1.8, 0.18, 0.04), 8.0);
        r = u2(r, cylx(q, 1.75, 4.4, 0.24, 0.10), 2.0);
    } else if (TOOL == 30) { // spray paint can: shakes & presses nozzle
        let shake = vec3f(sin(ANIM * 40.0), cos(ANIM * 35.0), 0.0) * 0.03 * PRESS;
        let q = aim(p - shake, vec3f(0.9, -0.9, 0.85), 0.14); OBJ = q;
        r = u2(r, cylx(q, 0.08 * PRESS, 0.42, 0.18, 0.04), 15.0); // nozzle presses down
        r = u2(r, cylx(q, 0.40, 1.05, mix(0.26, 0.72, smoothstep(0.4, 1.05, q.x)), 0.06) * 0.85, 1.0); // dome
        r = u2(r, cylx(q, 1.0, 4.2, 0.72, 0.08), 3.0); // can body
        r = u2(r, cylx(q, 1.8, 3.1, 0.74, 0.02), 15.0); // label band
    } else if (TOOL == 31) { // paint roller: presses down onto the screen
        let q = aim(p, vec3f(0.0, 0.0, 0.85 - 0.42 * PRESS), 0.12 + 0.14 * PRESS); OBJ = q;
        // foam roller perpendicular to handle
        let rol = vec3f(q.y, q.x, q.z);
        r = u2(r, cylx(rol, -1.45, 1.45, 0.48, 0.10), 47.0);
        r = u2(r, cap3(q, vec3f(0.0, 1.55, 0.0), vec3f(1.2, 1.55, 0.0), 0.07), 1.0);
        r = u2(r, cap3(q, vec3f(1.2, 1.55, 0.0), vec3f(1.6, 0.0, 0.0), 0.07), 1.0);
        r = u2(r, cylx(q, 1.6, 2.8, 0.08, 0.02), 1.0);
        r = u2(r, cylx(q, 2.7, 4.9, 0.26, 0.10), 3.0);
    } else if (TOOL == 32) { // rainbow pen: tilts and presses onto the screen
        let q = aim(p, vec3f(0.1, -0.1, 0.75 - 0.42 * PRESS), 0.15 + 0.18 * PRESS); OBJ = q;
        let tip = mix(0.04, 0.26, clamp(q.x / 1.1, 0.0, 1.0));
        r = u2(r, cylx(q, 0.0, 1.1, tip, 0.02) * 0.85, 1.0);
        r = u2(r, cylx(q, 1.05, 5.4, 0.28, 0.06), 47.0);
        r = u2(r, cylx(q, 5.35, 5.8, 0.25, 0.08), 8.0);
        r = u2(r, box3(q - vec3f(4.6, 0.33, 0.0), vec3f(0.75, 0.05, 0.07), 0.02), 8.0); // clip
    } else if (TOOL == 33) { // ketchup squeeze bottle
        let sq = 1.0 - 0.14 * PRESS;
        let q = aim(p, vec3f(0.3, -0.3, 0.8), 0.15); OBJ = q;
        let tip = mix(0.07, 0.24, clamp(q.x / 0.85, 0.0, 1.0));
        r = u2(r, cylx(q, 0.0, 0.85, tip, 0.02) * 0.85, 19.0);
        r = u2(r, cylx(q, 0.8, 1.15, 0.42, 0.06), 19.0);
        let b = vec3f(q.x, q.y / sq, q.z * sq);
        r = u2(r, cylx(b, 1.1, 4.4, 0.72, 0.24) * 0.85, 3.0);
        r = u2(r, box3(b - vec3f(2.7, 0.0, 0.68), vec3f(0.75, 0.46, 0.08), 0.06), 15.0); // white label
    } else if (TOOL == 34) { // acid flask: tilts to pour when held
        let q0 = vec3f(rot(p.xy, 0.55 * PRESS), p.z);
        let q = aim(q0, vec3f(0.25, -0.25, 0.85 - 0.25 * PRESS), 0.15); OBJ = q;
        r = u2(r, cylx(q, 0.0, 1.4, 0.26, 0.05), 35.0); // glass neck
        r = u2(r, cylx(q, 0.0, 0.18, 0.35, 0.04), 35.0); // lip
        let bulb = length(q - vec3f(2.35, 0.0, 0.0)) - 1.15;
        r = u2(r, bulb, select(35.0, 39.0, q.x > 1.85)); // glowing green acid inside
    } else if (TOOL == 35) { // slime bucket with glossy dripping green jelly
        let tilt = 0.25 + 0.9 * PRESS;
        let q = vec3f(rot(p.xy - vec2f(1.2, 1.2), -tilt), p.z - 0.95); OBJ = q;
        let r_b = mix(0.78, 1.05, clamp((q.y + 1.0) / 2.0, 0.0, 1.0));
        let bkt = max(cylx(q.yxz, -1.0, 1.0, r_b, 0.06), -cylx(q.yxz, -0.82, 1.2, r_b - 0.10, 0.04)) * 0.85;
        r = u2(r, bkt, 1.0);
        var sl = cylx(q.yxz, 0.55, 0.98, 0.98, 0.14);
        sl = smin(sl, ell(q - vec3f(-0.98, 0.52, 0.25), vec3f(0.22, 0.42, 0.22)), 0.16);
        sl = smin(sl, ell(q - vec3f(-0.85, 0.20, 0.52), vec3f(0.16, 0.34, 0.16)), 0.12);
        r = u2(r, sl * 0.85, 39.0);
        r = u2(r, length(vec2f(length(q.xy - vec2f(0.0, 0.95)) - 1.08, q.z)) - 0.06, 4.0);
    } else if (TOOL == 36) { // freeze ray: vibrates & recoils when firing
        let rec = vec3f(0.707, -0.707, 0.0) * (0.14 * PRESS + 0.03 * PRESS * sin(ANIM * 50.0));
        let q = aim(p - rec, vec3f(0.65, -0.65, 0.8), 0.14); OBJ = q;
        r = u2(r, cylx(q, 0.0, 0.35, 0.52, 0.06), 35.0); // cryo dish
        r = u2(r, cylx(q, 0.3, 3.2, 0.32, 0.05), 1.0);
        r = u2(r, cylx(q, 1.1, 2.7, 0.48, 0.08), 40.0); // glowing ice chamber
        r = u2(r, box3(q - vec3f(4.2, 0.0, 0.0), vec3f(1.1, 0.62, 0.55), 0.18), 14.0);
        let g = vec3f(rot(q.xy - vec2f(4.8, -0.65), -0.35), q.z);
        r = u2(r, box3(g - vec3f(0.0, -0.65, 0.0), vec3f(0.28, 0.72, 0.26), 0.10), 11.0);
    } else if (TOOL == 37) { // pink-blue school eraser: rhythmic scrubbing motion
        let scrub = 0.24 * sin(ANIM * 28.0) * PRESS;
        let q = aim(p - vec3f(scrub, -scrub, 0.0), vec3f(0.0, 0.0, 0.55 - PRESS * 0.28), 0.12 + 0.10 * PRESS); OBJ = q;
        let body = box3(q - vec3f(1.1, 0.0, 0.0), vec3f(1.35, 0.68, 0.34), 0.08);
        r = u2(r, body, select(33.0, 14.0, q.x > 1.55));
        r = u2(r, box3(q - vec3f(1.25, 0.0, 0.0), vec3f(0.32, 0.71, 0.37), 0.03), 15.0); // paper sleeve
    } else if (TOOL == 38) { // recognizable wheeled canister vacuum cleaner with hose & floor nozzle
        let vib = vec3f(sin(ANIM * 75.0), cos(ANIM * 68.0), 0.0) * 0.03 * PRESS;
        let q = aim(p - vib, vec3f(0.15, -0.15, 0.72), 0.12); OBJ = q;
        // wide flat suction floor nozzle right at cursor
        r = u2(r, box3(q - vec3f(0.28, 0.0, 0.0), vec3f(0.42, 1.22, 0.22), 0.08), 4.0);
        r = u2(r, box3(q - vec3f(0.28, 0.0, 0.24), vec3f(0.25, 0.92, 0.04), 0.02), 3.0); // red bumper strip
        // telescopic chrome wand
        r = u2(r, cylx(q, 0.65, 2.75, 0.16, 0.03), 1.0);
        // flexible curved black hose connecting to wheeled canister
        let hose = cap3(q, vec3f(2.7, 0.0, 0.0), vec3f(3.8, 0.45, 0.25), 0.19);
        r = u2(r, hose, 11.0);
        // sleek glossy red canister body + top handle + 2 big side wheels
        let can = smin(ell(q - vec3f(4.85, 0.05, 0.12), vec3f(1.35, 0.92, 0.78)), box3(q - vec3f(5.1, 0.05, 0.0), vec3f(1.05, 0.72, 0.62), 0.28), 0.25);
        r = u2(r, can * 0.85, 3.0);
        r = u2(r, box3(q - vec3f(4.8, 0.05, 0.85), vec3f(0.65, 0.16, 0.10), 0.05), 4.0); // top carry handle
        r = u2(r, cylx((q - vec3f(5.15, 0.0, -0.05)).yxz, -1.05, 1.05, 0.58, 0.08), 11.0); // big rear wheels
        r = u2(r, cylx((q - vec3f(5.15, 0.0, -0.05)).yxz, -1.08, 1.08, 0.28, 0.04), 1.0); // silver wheel hubs
    } else if (TOOL == 39) { // 3D bowling pin prop (white lacquer with two iconic red neck stripes)
        let q0 = p - vec3f(0.0, 0.0, 0.95);
        let q = vec3f(rot(q0.xy, FIRE), q0.z); OBJ = q;
        // classic lathe profile along y in [-1.25 .. 1.35] (square instead of pow(neg, 2.0))
        let t = clamp((q.y + 1.25) / 2.6, 0.0, 1.0);
        let d1 = (t - 0.68) * 6.0; let d2 = (t - 0.88) * 7.5;
        let rad = 0.26 + 0.30 * sin(t * 2.8) * smoothstep(0.95, 0.25, t) - 0.16 * exp(-(d1 * d1)) + 0.12 * exp(-(d2 * d2));
        let d = max(length(q.xz) - rad, max(-q.y - 1.25, q.y - 1.35)) * 0.72;
        let stripe = (abs(q.y - 0.42) < 0.085) || (abs(q.y - 0.64) < 0.085);
        r = u2(r, d, select(15.0, 3.0, stripe));
    } else if (TOOL == 40) { // lipstick: presses tip onto the screen
        let q = aim(p, vec3f(0.15, -0.15, 0.75 - 0.42 * PRESS), 0.15 + 0.14 * PRESS); OBJ = q;
        // slanted crimson tip
        let tip = max(cylx(q, 0.0, 1.2, 0.32, 0.04), (0.35 - q.x - q.y * 0.8) * 0.7);
        r = u2(r, tip, 19.0);
        r = u2(r, cylx(q, 1.15, 2.4, 0.38, 0.04), 8.0); // gold collar
        r = u2(r, cylx(q, 2.35, 4.5, 0.44, 0.06), 38.0); // glossy black tube
    } else if (TOOL == 41) { // pump shotgun: recoil + muzzle-up pitch + pump-rack on FIRE
        let kick = FIRE;
        let rec = vec3f(0.707, -0.707, 0.0) * 0.34 * kick;
        let q0 = aim(p - rec, vec3f(0.45, -0.45, 0.75), 0.16);
        let q = vec3f(rot(q0.xy - vec2f(4.8, 0.0), -0.14 * kick) + vec2f(4.8, 0.0), q0.z); OBJ = q;
        r = u2(r, cylx(q, 0.0, 4.2, 0.20, 0.02), 4.0); // upper barrel
        r = u2(r, cylx(q - vec3f(0.0, -0.34, 0.0), 0.3, 4.0, 0.17, 0.02), 4.0); // mag tube
        let pump_x = 2.0 + 0.62 * sin(clamp(kick, 0.0, 1.0) * 3.1416);
        r = u2(r, cylx(q - vec3f(0.0, -0.34, 0.0), pump_x, pump_x + 1.35, 0.28, 0.06), 2.0); // wood forend
        r = u2(r, box3(q - vec3f(4.8, -0.12, 0.0), vec3f(1.15, 0.46, 0.36), 0.10), 4.0); // receiver
        let st = vec3f(rot(q.xy - vec2f(6.0, -0.25), -0.22), q.z);
        r = u2(r, box3(st - vec3f(1.0, -0.15, 0.0), vec3f(1.25, 0.45, 0.28), 0.14), 2.0); // wood stock
    } else if (TOOL == 42) { // nail gun: kickback on each nail
        let rec = vec3f(0.707, -0.707, 0.0) * 0.22 * PRESS * abs(sin(ANIM * 30.0));
        let q = aim(p - rec, vec3f(0.3, -0.3, 0.75), 0.15); OBJ = q;
        r = u2(r, cylx(q, 0.0, 1.3, 0.18, 0.03), 1.0); // nose
        r = u2(r, box3(q - vec3f(2.4, 0.15, 0.0), vec3f(1.25, 0.56, 0.48), 0.16), 5.0); // orange housing
        let mag = vec3f(rot(q.xy - vec2f(1.6, -0.5), 0.45), q.z);
        r = u2(r, box3(mag - vec3f(0.0, -1.1, 0.0), vec3f(0.24, 1.25, 0.16), 0.05), 4.0); // nail strip rail
        let g = vec3f(rot(q.xy - vec2f(3.2, -0.5), -0.28), q.z);
        r = u2(r, box3(g - vec3f(0.0, -0.7, 0.0), vec3f(0.28, 0.75, 0.26), 0.12), 11.0);
    } else if (TOOL == 43) { // lightning wand: vibrates with electric charge
        let shake = vec3f(sin(ANIM * 70.0), cos(ANIM * 63.0), 0.0) * 0.04 * PRESS;
        let q = aim(p - shake, vec3f(0.15, -0.15, 0.75), 0.12); OBJ = q;
        r = u2(r, length(q - vec3f(0.25, 0.0, 0.0)) - 0.44, 43.0); // electric orb
        r = u2(r, length(vec2f(length(q.yz) - 0.52, q.x - 0.25)) - 0.07, 8.0); // gold ring
        r = u2(r, cylx(q, 0.65, 5.4, mix(0.14, 0.26, clamp(q.x / 5.4, 0.0, 1.0)), 0.04) * 0.85, 2.0);
        r = u2(r, cylx(q, 0.65, 1.0, 0.25, 0.04), 8.0);
    } else if (TOOL == 44) { // firework rocket
        let q = aim(p, vec3f(0.2, -0.2, 0.8), 0.14); OBJ = q;
        let cone = mix(0.02, 0.66, clamp(q.x / 1.35, 0.0, 1.0));
        r = u2(r, cylx(q, 0.0, 1.35, cone, 0.04) * 0.82, 3.0); // red nose cone
        let stripe = step(0.0, sin(q.x * 8.0));
        r = u2(r, cylx(q, 1.3, 3.9, 0.52, 0.06), select(15.0, 3.0, stripe > 0.5)); // striped body
        r = u2(r, cylx(q - vec3f(0.0, -0.58, 0.0), 3.2, 6.2, 0.07, 0.02), 2.0); // wooden stick
        r = u2(r, length(q - vec3f(4.2, 0.0, 0.0)) - 0.14 - 0.04 * sin(ANIM * 45.0), 17.0); // lit fuse spark
    } else if (TOOL == 45) { // dynamite bundle
        let q = p - vec3f(0.0, 0.0, 0.9); OBJ = q;
        var sticks = 1e3;
        for (var i = 0; i < 3; i++) {
            let a = f32(i) * 2.094 + 0.5;
            sticks = min(sticks, cylx((q - vec3f(0.32 * cos(a), 0.0, 0.32 * sin(a))).yxz, -1.25, 1.25, 0.30, 0.05));
        }
        r = u2(r, sticks, 19.0);
        r = u2(r, cylx(q.yxz, -0.75, -0.55, 0.66, 0.03), 11.0); // black tape
        r = u2(r, cylx(q.yxz, 0.55, 0.75, 0.66, 0.03), 11.0);
        r = u2(r, cap3(q, vec3f(0.0, 1.25, 0.0), vec3f(0.25, 1.85, 0.1), 0.05), 13.0);
        r = u2(r, length(q - vec3f(0.28, 1.90, 0.1)) - 0.14 - 0.04 * sin(ANIM * 55.0), 17.0);
    } else if (TOOL == 46) { // big red button
        let q = p - vec3f(0.0, 0.0, 0.75); OBJ = q;
        let h = q.zxy;
        r = u2(r, box3(q - vec3f(0.0, 0.0, -0.28), vec3f(1.45, 1.45, 0.32), 0.14), 10.0); // hazard yellow base
        r = u2(r, cylx(h, -0.05, 0.22, 1.12, 0.06), 4.0); // collar
        let dip = 0.26 * PRESS;
        r = u2(r, cylx(h, 0.18 - dip, 0.68 - dip, 0.95, 0.22), select(3.0, 44.0, PRESS > 0.5)); // big red dome
    } else if (TOOL == 47) { // realistic multi-color chicken & rooster with flapping wings and hopping legs
        let hop = 0.22 * abs(sin(ANIM * 12.0));
        let flap = 0.55 * sin(ANIM * 22.0);
        let peck = 0.14 * sin(ANIM * 12.0);
        let q0 = p - vec3f(0.0, -0.1 + hop, 0.9);
        let q = vec3f(select(q0.x, -q0.x, PRESS < -0.05), q0.y, q0.z); OBJ = q;
        // variant from FIRE: 0 = white hen, 0.5 = brown hen, 1.0 = red-brown rooster with grand tail
        let body_m = select(select(46.0, 37.0, FIRE > 0.3), 26.0, FIRE > 0.75);
        let tail_m = select(body_m, 32.0, FIRE > 0.75);
        var b = ell(q - vec3f(0.15, -0.30, 0.0), vec3f(1.02, 0.72, 0.74)); // plump feathered body
        b = smin(b, cap3(q, vec3f(-0.42, -0.05, 0.0), vec3f(-0.68 - peck, 0.62 - abs(peck) * 0.4, 0.04), 0.36), 0.25); // bobbing neck
        b = smin(b, ell(q - vec3f(-0.76 - peck, 0.76 - abs(peck) * 0.4, 0.05), vec3f(0.42, 0.38, 0.36)), 0.18); // head
        // flapping feathered wings on both sides
        let wg = vec3f(q.x - 0.12, rot(vec2f(q.y + 0.18, abs(q.z) - 0.68), flap));
        b = smin(b, ell(wg - vec3f(0.15, 0.0, 0.24), vec3f(0.66, 0.38, 0.16)), 0.12);
        r = u2(r, b * 0.85, body_m);
        // sweeping arched tail feathers (extra grand on rooster)
        let ts = select(0.72, 1.18, FIRE > 0.75);
        let t1 = cap3(q, vec3f(0.95, 0.05, 0.0), vec3f(1.55 * ts, 0.75 * ts, 0.0), 0.24);
        let t2 = cap3(q, vec3f(1.05, -0.10, 0.0), vec3f(1.70 * ts, 0.38 * ts, 0.0), 0.20);
        r = u2(r, min(t1, t2), tail_m);
        // scalloped red comb (taller on rooster) & dangling wattle
        let ch = select(0.18, 0.32, FIRE > 0.75);
        let comb = min(
            min(ell(q - vec3f(-0.82, 1.15 + ch * 0.3, 0.04), vec3f(0.15, ch, 0.08)),
                ell(q - vec3f(-0.62, 1.12 + ch * 0.2, 0.04), vec3f(0.15, ch * 0.9, 0.08))),
            ell(q - vec3f(-0.44, 1.02 + ch * 0.1, 0.04), vec3f(0.14, ch * 0.75, 0.08))
        );
        r = u2(r, comb, 3.0);
        r = u2(r, ell(q - vec3f(-1.02, 0.44, 0.06), vec3f(0.13, 0.22, 0.09)), 3.0); // wattle
        r = u2(r, cap3(q, vec3f(-1.05, 0.74, 0.05), vec3f(-1.42, 0.66, 0.05), 0.11), 5.0); // sharp beak
        r = u2(r, length(q - vec3f(-0.90, 0.84, 0.36)) - 0.09, 38.0); // glossy eye
        r = u2(r, length(q - vec3f(-0.93, 0.87, 0.44)) - 0.03, 15.0); // eye glint
        // two yellow legs + splayed toes
        let stride = 0.24 * sin(ANIM * 12.0);
        r = u2(r, cap3(q, vec3f(-0.05, -0.92, 0.26), vec3f(-0.05 + stride, -1.42, 0.26), 0.065), 10.0);
        r = u2(r, cap3(q, vec3f(0.12, -0.92, -0.26), vec3f(0.12 - stride, -1.42, -0.26), 0.065), 10.0);
    } else if (TOOL == 48) { // BSOD USB drive: thrusts into the screen
        let q = aim(p, vec3f(0.15 - 0.35 * PRESS, -0.15 + 0.35 * PRESS, 0.75 - 0.45 * PRESS), 0.12); OBJ = q;
        r = u2(r, box3(q - vec3f(0.55, 0.0, 0.0), vec3f(0.65, 0.42, 0.16), 0.03), 1.0); // USB-A metal plug
        r = u2(r, box3(q - vec3f(2.45, 0.0, 0.0), vec3f(1.35, 0.62, 0.28), 0.10), 7.0); // BSOD blue body
        r = u2(r, box3(q - vec3f(2.6, 0.0, 0.29), vec3f(0.55, 0.22, 0.03), 0.02), 40.0); // glowing status LED
    } else if (TOOL == 49) { // steamroller: engine chug + spinning roller drum & tires
        let chug = 0.05 * sin(ANIM * 28.0);
        let q = p - vec3f(0.0, chug, 0.9); OBJ = q;
        let dr = q - vec3f(-0.95, -0.35, 0.0);
        let dr_rot = vec3f(rot(dr.xy, ANIM * 6.0), dr.z);
        let rib = 0.025 * sin(atan2(dr_rot.y, dr_rot.x) * 10.0);
        r = u2(r, cylx(dr_rot.zyx, -0.95, 0.95, 0.78 + rib, 0.06) * 0.85, 1.0); // ribbed spinning roller drum
        r = u2(r, box3(q - vec3f(0.45, -0.05, 0.0), vec3f(1.05, 0.62, 0.72), 0.12), 10.0); // yellow chassis
        r = u2(r, box3(q - vec3f(0.65, 0.85, 0.0), vec3f(0.65, 0.55, 0.62), 0.08), 10.0); // cab
        let wh = q - vec3f(1.05, -0.45, 0.0);
        let wh_rot = vec3f(rot(wh.xy, ANIM * 8.0), wh.z);
        let tread = 0.03 * sin(atan2(wh_rot.y, wh_rot.x) * 12.0);
        r = u2(r, cylx(wh_rot.zyx, -0.88, 0.88, 0.55 + tread, 0.08) * 0.85, 11.0); // rear tires
        r = u2(r, cylx((q - vec3f(-0.15, 0.85, 0.45)).yxz, 0.0, 0.75, 0.10, 0.02), 4.0); // exhaust stack
    } else if (TOOL == 50) { // Ray Gun (Call of Duty Zombies — green base / Pack-a-Punch crimson-magenta when PRESS > 0.5!)
        let rec = vec3f(0.707, -0.707, 0.0) * 0.20 * FIRE;
        let q = aim(p - rec, vec3f(0.45, -0.45, 0.82), 0.14); OBJ = q;
        let em = select(39.0, 42.0, PRESS > 0.5 && ICON < 0.5);
        r = u2(r, cylx(q, 0.0, 0.22, 0.36, 0.05), em); // glowing muzzle emitter
        r = u2(r, cylx(q, 0.15, 2.45, 0.28, 0.04), 1.0); // inner chrome barrel
        for (var i = 0; i < 3; i++) {
            let fx = 0.48 + f32(i) * 0.48; let fr = 0.46 + f32(i) * 0.08;
            r = u2(r, cylx(q, fx, fx + 0.16, fr, 0.05), 1.0); // chrome cooling rings
            r = u2(r, cylx(q, fx + 0.18, fx + 0.34, fr - 0.14, 0.03), em); // plasma rings between fins
        }
        let hull_r = 0.54 + 0.14 * smoothstep(2.2, 3.6, q.x) - 0.10 * smoothstep(4.6, 5.4, q.x);
        r = u2(r, cylx(q, 2.25, 5.45, hull_r, 0.16) * 0.85, 3.0);
        r = u2(r, box3(q - vec3f(3.7, 0.0, 0.64), vec3f(1.25, 0.12, 0.08), 0.04), 1.0);
        r = u2(r, box3(q - vec3f(3.7, 0.0, -0.64), vec3f(1.25, 0.12, 0.08), 0.04), 1.0);
        r = u2(r, box3(q - vec3f(3.35, 0.68, 0.0), vec3f(0.85, 0.22, 0.38), 0.08), 1.0);
        r = u2(r, box3(q - vec3f(3.35, 0.72, 0.0), vec3f(0.65, 0.14, 0.42), 0.04), em);
        // iconic circular top pressure dial / iron sight ring at rear
        let dial = q - vec3f(4.65, 0.86, 0.0);
        r = u2(r, cylx(dial, -0.14, 0.14, 0.38, 0.04), 8.0); // brass bezel
        r = u2(r, cylx(dial, -0.16, 0.16, 0.28, 0.02), 15.0); // white dial face
        r = u2(r, length(vec2f(length(q.yz - vec2f(0.95, 0.0)) - 0.26, q.x - 2.35)) - 0.05, 1.0); // front ring sight
        // rear round red cap & brass stud
        r = u2(r, length(q - vec3f(5.45, 0.0, 0.0)) - 0.48, 3.0);
        r = u2(r, cylx(q, 5.8, 6.08, 0.22, 0.05), 8.0);
        // curved retro ergonomic pistol grip + trigger guard
        let g = vec3f(rot(q.xy - vec2f(4.75, -0.45), -0.42), q.z);
        r = u2(r, smin(box3(g - vec3f(0.0, -0.82, 0.0), vec3f(0.34, 0.88, 0.28), 0.16), length(g - vec3f(0.1, -1.65, 0.0)) - 0.34, 0.15), 3.0);
        r = u2(r, box3(g - vec3f(0.0, -0.82, 0.0), vec3f(0.24, 0.65, 0.32), 0.08), 11.0); // dark grip panels
        r = u2(r, length(vec2f(length(q.xy - vec2f(4.05, -0.82)) - 0.36, q.z)) - 0.06, 1.0); // trigger guard
    } else if (TOOL == 51) { // Thundergun (Black Ops Zombies — heavy drum air cannon with 4 glowing bulbs)
        let rec = vec3f(0.707, -0.707, 0.0) * 0.38 * FIRE;
        let q0 = aim(p - rec, vec3f(0.35, -0.35, 0.85), 0.14);
        let q = vec3f(rot(q0.xy - vec2f(4.5, 0.0), -0.12 * FIRE) + vec2f(4.5, 0.0), q0.z); OBJ = q;
        // massive flared pressure muzzle
        let flare = 0.72 + 0.22 * smoothstep(1.2, 0.0, q.x);
        r = u2(r, max(cylx(q, 0.0, 1.35, flare, 0.06), flare - 0.18 - length(q.yz) - step(0.85, q.x)) * 0.85, 4.0);
        // heavy olive-drab main cylinder drum
        r = u2(r, cylx(q, 1.25, 4.8, 0.86, 0.14), 36.0);
        r = u2(r, cylx(q, 1.6, 1.8, 0.92, 0.04), 4.0);
        r = u2(r, cylx(q, 3.8, 4.0, 0.92, 0.04), 4.0);
        // 4 iconic glowing charge bulbs along the side (red base / Zeus Cannon cyan when Pack-a-Punch'd!)
        let bulb_m = select(44.0, 40.0, PRESS > 0.5 && ICON < 0.5);
        for (var i = 0; i < 4; i++) {
            r = u2(r, length(q - vec3f(2.05 + f32(i) * 0.45, 0.55, 0.74)) - 0.14, bulb_m);
        }
        // top carry handle & rear stock
        r = u2(r, box3(q - vec3f(3.0, 1.18, 0.0), vec3f(1.2, 0.12, 0.18), 0.04), 4.0);
        r = u2(r, box3(q - vec3f(5.4, -0.1, 0.0), vec3f(0.85, 0.55, 0.42), 0.10), 4.0);
    } else if (TOOL == 52) { // Monkey Bomb (Black Ops Zombies — cymbal monkey with fez & TNT)
        let clap = abs(sin(ANIM * (8.0 + 18.0 * PRESS))) * 0.45;
        let q = p - vec3f(0.0, -0.1, 0.9); OBJ = q;
        // brown fuzzy head & round ears
        r = u2(r, length(q - vec3f(0.0, 0.55, 0.05)) - 0.56, 37.0);
        r = u2(r, length(vec3f(abs(q.x) - 0.58, q.y - 0.58, q.z)) - 0.22, 37.0);
        r = u2(r, ell(q - vec3f(0.0, 0.42, 0.44), vec3f(0.42, 0.32, 0.24)), 48.0); // tan muzzle
        r = u2(r, length(vec3f(abs(q.x) - 0.18, q.y - 0.66, q.z - 0.50)) - 0.10, 15.0); // white eyes
        r = u2(r, length(vec3f(abs(q.x) - 0.18, q.y - 0.66, q.z - 0.59)) - 0.045, 38.0); // pupils
        // red fez hat
        r = u2(r, cylx((q - vec3f(0.0, 1.12, 0.05)).yxz, -0.18, 0.24, 0.28, 0.04), 3.0);
        // red/white vest torso
        r = u2(r, ell(q - vec3f(0.0, -0.42, 0.0), vec3f(0.56, 0.68, 0.48)), select(3.0, 15.0, abs(q.x) < 0.16));
        // arms & clapping brass cymbals
        r = u2(r, cap3(vec3f(abs(q.x), q.y, q.z), vec3f(0.45, -0.25, 0.15), vec3f(0.52 + clap, -0.35, 0.68), 0.14), 37.0);
        r = u2(r, cylx(vec3f(abs(q.x) - (0.28 + clap), q.y + 0.35, q.z - 0.78), -0.04, 0.04, 0.44, 0.02), 8.0);
    } else if (TOOL == 53) { // Portal Gun (Aperture Science — glossy white shell, glowing blue/orange core, 3 claws)
        let rec = vec3f(0.707, -0.707, 0.0) * 0.22 * FIRE;
        let q = aim(p - rec, vec3f(0.35, -0.35, 0.85), 0.14); OBJ = q;
        // glowing central plasma tube (accurately previews next Blue vs Orange portal!)
        let core_m = select(40.0, 41.0, select(PRESS > 0.5, fract(ANIM * 0.5) > 0.5, ICON > 0.5));
        r = u2(r, cylx(q, 0.35, 2.8, 0.32, 0.05), core_m);
        // dark inner mechanical chassis
        r = u2(r, cylx(q, 0.25, 4.6, 0.42, 0.06), 4.0);
        // iconic curved glossy white upper & rear Aperture shell with cut-out glowing core window
        let win = box3(q - vec3f(2.15, 0.22, 0.0), vec3f(0.75, 0.34, 1.2), 0.12);
        let shell = smin(ell(q - vec3f(3.45, 0.18, 0.0), vec3f(1.65, 0.88, 0.76)), ell(q - vec3f(1.55, 0.48, 0.0), vec3f(1.05, 0.42, 0.52)), 0.35);
        r = u2(r, max(max(shell, -(cylx(q, 0.2, 2.45, 0.44, 0.02))), -win) * 0.85, 15.0);
        r = u2(r, cylx(q, 1.35, 2.95, 0.46, 0.06), core_m); // bright glowing blue/orange core visible in window!
        // 3 articulated front emitter claws around the muzzle (spread on FIRE)
        let spread = 1.0 + 0.24 * FIRE;
        for (var i = 0; i < 3; i++) {
            let a = f32(i) * 2.094 + 0.52;
            let dir = vec3f(0.0, cos(a), sin(a));
            let c1 = cap3(q, vec3f(1.15, 0.0, 0.0) + dir * 0.55, vec3f(0.45, 0.0, 0.0) + dir * (0.82 * spread), 0.065);
            let c2 = cap3(q, vec3f(0.45, 0.0, 0.0) + dir * (0.82 * spread), vec3f(-0.15, 0.0, 0.0) + dir * (0.48 * spread), 0.055);
            r = u2(r, min(c1, c2), 4.0);
        }
        // rear handle loop
        r = u2(r, box3(q - vec3f(4.6, -0.55, 0.0), vec3f(0.45, 0.65, 0.25), 0.14), 11.0);
    } else if (TOOL == 54) { // Gravity Gun (Half-Life 2 — glowing orange zero-point core & 3 prongs)
        let rec = vec3f(0.707, -0.707, 0.0) * 0.26 * FIRE;
        let q = aim(p - rec, vec3f(0.4, -0.4, 0.85), 0.14); OBJ = q;
        // glowing orange zero-point energy sphere & tube
        r = u2(r, length(q - vec3f(1.25, 0.0, 0.0)) - 0.56 - 0.06 * sin(ANIM * 18.0), 41.0);
        r = u2(r, cylx(q, 1.5, 4.4, 0.54, 0.10), 4.0);
        r = u2(r, box3(q - vec3f(3.3, 0.35, 0.0), vec3f(1.15, 0.45, 0.58), 0.12), 5.0); // industrial orange accents
        // 3 heavy articulated steel prongs
        let spread = 0.82 + 0.16 * PRESS;
        for (var i = 0; i < 3; i++) {
            let a = f32(i) * 2.094 + 0.52;
            let dir = vec3f(0.0, cos(a), sin(a));
            let p1 = cap3(q, vec3f(1.9, 0.0, 0.0) + dir * 0.56, vec3f(0.85, 0.0, 0.0) + dir * spread, 0.09);
            let p2 = cap3(q, vec3f(0.85, 0.0, 0.0) + dir * spread, vec3f(-0.15, 0.0, 0.0) + dir * (spread * 0.62), 0.075);
            r = u2(r, min(p1, p2), 1.0);
        }
        r = u2(r, box3(q - vec3f(4.5, -0.65, 0.0), vec3f(0.42, 0.65, 0.28), 0.12), 11.0);
    } else if (TOOL == 55) { // Tool Gun (Garry's Mod — revolver with glowing blue screen on top)
        let rec = vec3f(0.707, -0.707, 0.0) * 0.22 * FIRE;
        let q = aim(p - rec, vec3f(0.5, -0.5, 0.8), 0.15); OBJ = q;
        r = u2(r, cylx(q, 0.0, 2.8, 0.22, 0.04), 1.0); // revolver barrel
        r = u2(r, cylx(q - vec3f(0.0, -0.15, 0.0), 2.7, 3.8, 0.46, 0.06), 4.0); // cylinder
        r = u2(r, box3(q - vec3f(3.6, -0.1, 0.0), vec3f(1.15, 0.42, 0.30), 0.08), 1.0); // frame
        // iconic blue glowing LCD screen & antenna on top
        r = u2(r, box3(q - vec3f(3.55, 0.72, 0.0), vec3f(0.68, 0.46, 0.42), 0.08), 4.0);
        r = u2(r, box3(q - vec3f(3.55, 0.72, 0.40), vec3f(0.52, 0.32, 0.05), 0.02), 40.0);
        r = u2(r, cap3(q, vec3f(2.9, 1.1, 0.0), vec3f(2.2, 1.65, 0.0), 0.045), 1.0);
        let g = vec3f(rot(q.xy - vec2f(4.5, -0.5), -0.38), q.z);
        r = u2(r, box3(g - vec3f(0.0, -0.78, 0.0), vec3f(0.28, 0.82, 0.24), 0.10), 2.0);
    } else if (TOOL == 56) { // Crowbar (Half-Life — real pivot swing arc + crimson shaft & bare steel claw)
        let up = 1.0 - PRESS;
        let piv = vec2f(4.4, -4.4);
        let q0 = vec3f(rot(p.xy - piv, 0.62 * up) + piv, p.z - 0.55 - up * 0.85);
        let q = aim(q0, vec3f(0.25, -0.25, 0.10), 0.12); OBJ = q;
        r = u2(r, cylx(q, 1.1, 5.6, 0.19, 0.04), 3.0); // red shaft
        // hooked steel claw at tip
        let hk = vec3f(q.x - 1.1, q.y - 0.62, q.z);
        let arc = max(length(vec2f(length(hk.xy) - 0.62, hk.z)) - 0.17, hk.x - 0.1);
        r = u2(r, arc, 1.0);
        r = u2(r, box3(q - vec3f(5.9, -0.1, 0.0), vec3f(0.55, 0.22, 0.12), 0.04), 1.0); // flat pry end
    } else if (TOOL == 57) { // Lightsaber: swings & tilts into the screen when slashing
        let q0 = vec3f(rot(p.xy, -0.36 * PRESS), p.z);
        let q = aim(q0, vec3f(0.1, -0.1, 0.72 - 0.40 * PRESS), 0.10 + 0.16 * PRESS); OBJ = q;
        // blazing plasma blade
        r = u2(r, cylx(q, -0.2, 4.6, 0.16 + 0.02 * sin(ANIM * 35.0), 0.14), 40.0);
        // chrome emitter shroud & ribbed hilt
        r = u2(r, cylx(q, 4.5, 4.95, 0.34, 0.05), 1.0);
        let grip = 0.03 * sin(q.x * 22.0);
        r = u2(r, cylx(q, 4.9, 7.1, 0.26 + grip, 0.04) * 0.85, select(1.0, 11.0, q.x > 5.75 && q.x < 6.85));
        r = u2(r, box3(q - vec3f(5.35, 0.30, 0.0), vec3f(0.28, 0.12, 0.16), 0.03), 8.0); // activation box
        r = u2(r, cylx(q, 7.05, 7.35, 0.30, 0.05), 4.0); // pommel
    } else if (TOOL == 58) { // Diamond Pickaxe (Minecraft — stepped pixelated wood handle & cyan diamond arc)
        let up = 1.0 - PRESS;
        let piv = vec2f(4.2, -4.2);
        let q0 = vec3f(rot(p.xy - piv, 0.58 * up) + piv, p.z - 0.55 - up * 0.8);
        let q = aim(q0, vec3f(0.4, -0.4, 0.0), 0.06); OBJ = q;
        // stepped wooden handle
        r = u2(r, box3(q - vec3f(3.0, 0.0, 0.0), vec3f(2.6, 0.22, 0.22), 0.02), 2.0);
        // stepped pixelated diamond curved pick head (symmetric in y)
        let py = abs(q.y);
        var head = box3(q - vec3f(0.55, 0.0, 0.0), vec3f(0.32, 0.85, 0.24), 0.02);
        head = min(head, box3(vec3f(q.x - 0.92, py - 1.15, q.z), vec3f(0.32, 0.42, 0.24), 0.02));
        head = min(head, box3(vec3f(q.x - 1.38, py - 1.65, q.z), vec3f(0.32, 0.36, 0.24), 0.02));
        r = u2(r, head, 35.0);
    } else if (TOOL == 59) { // Infinity Gauntlet (sculpted MCU golden armored bracer, articulated segmented fingers, recessed bezels & 6 glowing Infinity Stones)
        let q0 = p - vec3f(0.25, -0.20, 0.95);
        let q1 = vec3f(rot(q0.xy, -0.22 * PRESS), q0.z);
        let q = vec3f(rot(q1.xz, 0.22), q1.y).xzy; OBJ = q;
        // flared beveled golden Uru forearm bracer with articulated armor collar ribs
        let cf_r = mix(0.92, 0.66, smoothstep(-2.45, -1.05, q.y)) + 0.045 * sin(q.y * 14.0) * smoothstep(-2.4, -1.1, q.y);
        var cuff = cylx((q - vec3f(0.32, 0.0, 0.0)).yxz, -2.45, -1.02, cf_r, 0.12) * 0.80;
        // angled V-shaped golden wrist armor trim
        let palm = smin(
            ell(q - vec3f(0.30, -0.18, 0.0), vec3f(0.92, 0.96, 0.54)),
            box3(q - vec3f(0.30, 0.36, 0.05), vec3f(0.88, 0.34, 0.44), 0.16),
            0.22
        );
        var g = smin(cuff, palm, 0.18);
        // 4 articulated two-segment armored fingers curving into a clenched fist
        let flens = array<f32, 4>(0.82, 0.96, 0.90, 0.72);
        for (var i = 0; i < 4; i++) {
            let fx = -0.36 + f32(i) * 0.44;
            let fl = flens[i];
            let curl = 0.32 + 0.58 * PRESS;
            let base = vec3f(fx, 0.62, 0.04);
            let mid = vec3f(fx, 0.62 + fl * (0.58 - 0.18 * curl), 0.12 + 0.28 * curl);
            let tip = vec3f(fx, 0.62 + fl * (0.98 - 0.62 * curl), 0.06 + 0.62 * curl);
            g = smin(g, cap3(q, base, mid, 0.185), 0.06);
            g = smin(g, cap3(q, mid, tip, 0.165), 0.05);
            // knuckle armor collar ring
            g = min(g, length(q - vec3f(fx, 0.56, 0.46)) - 0.20);
        }
        // opposing articulated thumb snapping inward on PRESS
        let t_base = vec3f(-0.56, -0.34, 0.14);
        let t_mid = vec3f(-1.04 + 0.32 * PRESS, 0.08 + 0.12 * PRESS, 0.36 + 0.16 * PRESS);
        let t_tip = vec3f(-0.98 + 0.76 * PRESS, 0.52 + 0.14 * PRESS, 0.52 + 0.24 * PRESS);
        g = smin(g, cap3(q, t_base, t_mid, 0.21), 0.10);
        g = smin(g, cap3(q, t_mid, t_tip, 0.175), 0.06);
        // recessed dark-bronze bezels around the Mind Stone & 4 knuckle stones
        let mind_p = vec3f(0.30, -0.14, 0.50);
        let bezel = length(vec2f(length((q.xy - mind_p.xy) * vec2f(1.0, 0.82)) - 0.27, q.z - 0.50)) - 0.055;
        let armor_grooves = abs(sin(q.y * 10.0)) > 0.94 && q.y < -1.05;
        r = u2(r, g * 0.80, select(8.0, 21.0, armor_grooves));
        r = u2(r, bezel, 21.0);
        // 6 glowing Infinity Stones (Mind oval center + Power/Space/Reality/Soul knuckles + Time thumb)
        r = u2(r, ell(q - vec3f(0.30, -0.14, 0.52), vec3f(0.21, 0.26, 0.12)), 43.0); // Mind (yellow)
        r = u2(r, ell(q - vec3f(-0.36, 0.56, 0.54), vec3f(0.11, 0.14, 0.09)), 45.0); // Power (purple)
        r = u2(r, ell(q - vec3f(0.08, 0.60, 0.56), vec3f(0.11, 0.14, 0.09)), 40.0);  // Space (blue)
        r = u2(r, ell(q - vec3f(0.52, 0.58, 0.56), vec3f(0.11, 0.14, 0.09)), 44.0);  // Reality (red)
        r = u2(r, ell(q - vec3f(0.96, 0.52, 0.52), vec3f(0.11, 0.14, 0.09)), 41.0);  // Soul (orange)
        r = u2(r, ell(q - vec3f(-0.82 + 0.24 * PRESS, -0.06 + 0.10 * PRESS, 0.42 + 0.12 * PRESS), vec3f(0.12, 0.15, 0.10)), 39.0); // Time (green)
    } else if (TOOL == 60) { // Poké Ball (glossy red top, white bottom, black equator band, raised glowing button)
        let wob = 0.28 * sin(ANIM * 12.0) * PRESS;
        let q0 = p - vec3f(0.0, 0.0, 1.05);
        let q = vec3f(rot(q0.xy, wob), q0.z); OBJ = q;
        let sph = length(q) - 1.05;
        let band = abs(q.y) < 0.12;
        let m_ball = select(select(15.0, 3.0, q.y > 0.0), 38.0, band);
        r = u2(r, sph, m_ball);
        // black button ring + white/glowing center button
        r = u2(r, cylx(q.zxy, 0.85, 1.12, 0.34, 0.04), 38.0);
        r = u2(r, cylx(q.zxy, 0.92, 1.18, 0.22, 0.04), select(15.0, 44.0, PRESS > 0.5));
    } else if (TOOL == 61) { // Pikachu (faithful yellow body, black-tipped ears, red electric cheeks, lightning tail!)
        let hop = 0.10 * abs(sin(ANIM * 14.0));
        let q = p - vec3f(0.0, -0.15 + hop, 0.95); OBJ = q;
        let sx = vec3f(abs(q.x), q.y, q.z);
        // chubby pear-shaped torso + round head
        var body = ell(q - vec3f(0.0, -0.45, -0.05), vec3f(0.74, 0.82, 0.68));
        body = smin(body, ell(q - vec3f(0.0, 0.55, 0.06), vec3f(0.68, 0.60, 0.62)), 0.26);
        // cute stubby arms & feet
        body = smin(body, cap3(sx, vec3f(0.45, -0.20, 0.32), vec3f(0.72, -0.35, 0.56), 0.16), 0.12);
        body = smin(body, ell(sx - vec3f(0.36, -1.18, 0.22), vec3f(0.20, 0.14, 0.30)), 0.08);
        // iconic long pointed ears angled outward
        let ear_a = vec3f(0.36, 0.98, 0.02); let ear_b = vec3f(0.95, 1.88, -0.08);
        let pa = sx - ear_a; let ba = ear_b - ear_a;
        let eh = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
        let ear = length(pa - ba * eh) - mix(0.20, 0.04, eh * eh);
        body = smin(body, ear, 0.10);
        let black_tip = eh > 0.68 && ear < 0.08;
        // brown stripes on back
        let back_stripe = q.z < -0.52 && (abs(q.y + 0.25) < 0.10 || abs(q.y + 0.62) < 0.10);
        let bmat = select(select(31.0, 38.0, black_tip), 37.0, back_stripe);
        r = u2(r, body * 0.85, bmat);
        // iconic lightning-bolt zig-zag tail!
        let t1 = box3(vec3f(rot(q.xy - vec2f(0.75, -0.78), 0.55), q.z + 0.42), vec3f(0.34, 0.10, 0.06), 0.02);
        let t2 = box3(vec3f(rot(q.xy - vec2f(1.05, -0.50), -0.45), q.z + 0.42), vec3f(0.32, 0.12, 0.06), 0.02);
        let t3 = box3(vec3f(rot(q.xy - vec2f(1.38, -0.15), 0.52), q.z + 0.42), vec3f(0.46, 0.20, 0.06), 0.02);
        r = u2(r, t1, 37.0); // brown tail base
        r = u2(r, min(t2, t3), 31.0); // yellow lightning bolt
        // bright red circular cheeks (glow electric only when actively firing!)
        let cheek_m = select(3.0, 43.0, FIRE > 0.2);
        r = u2(r, length(sx - vec3f(0.46, 0.34, 0.52)) - 0.17, cheek_m);
        // glossy black eyes with white shine dots + tiny black nose + cute W-smile
        r = u2(r, length(sx - vec3f(0.28, 0.64, 0.58)) - 0.125, 38.0);
        r = u2(r, length(sx - vec3f(0.24, 0.68, 0.69)) - 0.042, 15.0);
        r = u2(r, length(q - vec3f(0.0, 0.50, 0.66)) - 0.045, 38.0);
        r = u2(r, cap3(sx, vec3f(0.0, 0.36, 0.63), vec3f(0.14, 0.32, 0.61), 0.025), 38.0);
    } else if (TOOL == 62) { // Green Shell (Mario Kart — 3/4 tilted domed emerald shell with raised hex scutes, white rim & ribbed tan belly)
        let q0 = p - vec3f(0.0, 0.05, 0.95);
        let q1 = vec3f(q0.x, rot(q0.yz, 0.62)); // 3/4 hero tilt showing dome + rim + underside
        let q = vec3f(rot(q1.xy, ANIM * (1.2 + 12.0 * PRESS)), q1.z); OBJ = q;
        let dome = max(ell(q - vec3f(0.0, 0.0, 0.08), vec3f(1.16, 1.16, 0.96)), -q.z - 0.06);
        // continuous 2D hexagonal scute grid (no vertical step discontinuities!)
        let hp = q.xy * 1.35;
        let hr = vec2f(1.0, 1.73205);
        let h1 = (hp - hr * floor(hp / hr + 0.5));
        let h2 = (hp - hr * 0.5 - hr * floor((hp - hr * 0.5) / hr + 0.5));
        let hg = select(h2, h1, dot(h1, h1) < dot(h2, h2));
        let hd = max(abs(hg.x), dot(abs(hg), normalize(hr)));
        let seam = smoothstep(0.46, 0.36, hd);
        let scute = dome - 0.045 * seam;
        r = u2(r, scute * 0.80, select(6.0, 32.0, seam > 0.35));
        // thick glossy white lower rim lip
        r = u2(r, length(vec2f(length(q.xy) - 1.12, q.z + 0.08)) - 0.18, 15.0);
        // tan ribbed underbelly plastron
        let belly = ell(q - vec3f(0.0, 0.0, -0.22), vec3f(0.98, 0.98, 0.34));
        r = u2(r, max(belly, q.z + 0.04) * 0.85, 48.0);
    } else if (TOOL == 63) { // Boomerang (Zelda — curved cerulean & gold winged boomerang with ruby jewel)
        let q0 = p - vec3f(0.0, 0.0, 0.85);
        let q = vec3f(rot(q0.xy, ANIM * (2.0 + 16.0 * PRESS)), q0.z); OBJ = q;
        let w1 = box3(vec3f(rot(q.xy - vec2f(-0.75, 0.45), -0.52), q.z), vec3f(0.95, 0.24, 0.09), 0.07);
        let w2 = box3(vec3f(rot(q.xy - vec2f(0.75, 0.45), 0.52), q.z), vec3f(0.95, 0.24, 0.09), 0.07);
        let wing = smin(w1, w2, 0.18);
        r = u2(r, wing, select(34.0, 8.0, abs(q.x) < 0.35 || abs(q.x) > 1.25));
        r = u2(r, length(q - vec3f(0.0, 0.05, 0.12)) - 0.18, 19.0); // red ruby gem
    } else if (TOOL == 64) { // Arm Cannon (Metroid — faithful Samus flared emerald forearm housing, dark cuff, cyan vents & charge core)
        let vib = vec3f(sin(ANIM * 65.0), cos(ANIM * 58.0), 0.0) * 0.03 * PRESS;
        let rec = vec3f(0.707, -0.707, 0.0) * 0.28 * FIRE;
        let q = aim(p - rec - vib, vec3f(0.35, -0.35, 0.88), 0.14); OBJ = q;
        // pulsing cyan charged beam core inside hollow barrel
        r = u2(r, length(q - vec3f(0.18, 0.0, 0.0)) - (0.30 + 0.28 * PRESS), 40.0);
        // flared dark-gunmetal muzzle ring with open bore
        let m_bore = max(cylx(q, 0.0, 0.72, 0.58 + 0.10 * smoothstep(0.55, 0.0, q.x), 0.06), 0.38 - length(q.yz) - step(0.65, q.x));
        r = u2(r, m_bore * 0.85, 4.0);
        // sculpted metallic emerald Samus forearm barrel (bulges at mid-body, tapers at wrist)
        let prof = 0.56 + 0.30 * sin(clamp((q.x - 0.5) / 3.6, 0.0, 1.0) * 3.1416);
        let ridge = 0.045 * smoothstep(0.65, 0.95, cos(atan2(q.z, q.y) * 4.0));
        r = u2(r, cylx(q, 0.65, 4.15, prof + ridge, 0.14) * 0.78, 32.0);
        // gold structural collar bands
        r = u2(r, cylx(q, 0.68, 0.92, 0.66, 0.04), 8.0);
        r = u2(r, cylx(q, 3.85, 4.18, 0.68, 0.04), 8.0);
        // dark gunmetal mechanical rear wrist cuff
        r = u2(r, cylx(q, 4.10, 5.25, 0.62, 0.10), 4.0);
        // twin angled glowing cyan visor/heat vents on upper & side housing
        let sz = vec3f(q.x, q.y, abs(q.z));
        r = u2(r, box3(q - vec3f(2.25, 0.84, 0.0), vec3f(0.95, 0.12, 0.30), 0.04), 40.0);
        r = u2(r, box3(sz - vec3f(2.25, 0.18, 0.82), vec3f(0.82, 0.16, 0.08), 0.04), 40.0);
        // raised dark armor fin on top rear
        r = u2(r, box3(q - vec3f(3.35, 0.82, 0.0), vec3f(0.55, 0.24, 0.16), 0.05), 4.0);
    } else if (TOOL == 65) { // Kirby (glossy pink puffball, big oval eyes with highlights, rosy cheeks, red shoes)
        let puff = 1.0 + 0.12 * PRESS;
        let q = p - vec3f(0.0, 0.0, 0.95); OBJ = q;
        let sx = vec3f(abs(q.x), q.y, q.z);
        var b = length(q) - 0.96 * puff;
        b = smin(b, ell(sx - vec3f(0.92 * puff, 0.12, 0.10), vec3f(0.34, 0.28, 0.28)), 0.18); // stubby arms
        r = u2(r, b * 0.88, 33.0);
        // big red oval shoes
        r = u2(r, ell(sx - vec3f(0.46, -0.92, 0.22), vec3f(0.36, 0.24, 0.48)), 3.0);
        // big oval eyes + white shine + rosy cheeks
        r = u2(r, ell(sx - vec3f(0.24, 0.20, 0.88 * puff), vec3f(0.12, 0.26, 0.10)), 38.0);
        r = u2(r, ell(sx - vec3f(0.24, 0.30, 0.96 * puff), vec3f(0.06, 0.09, 0.04)), 15.0);
        r = u2(r, ell(sx - vec3f(0.50, -0.02, 0.82 * puff), vec3f(0.16, 0.09, 0.06)), 19.0);
        // carved sucking mouth when pressed, or cute happy pink smile at rest
        if (PRESS > 0.2) {
            let m_cav = length(q - vec3f(0.0, -0.18, 0.96 * puff)) - 0.30 * PRESS;
            r.x = max(r.x, -m_cav);
            if (m_cav < 0.06) { r.y = 19.0; }
        } else {
            r = u2(r, ell(q - vec3f(0.0, -0.10, 0.92), vec3f(0.14, 0.10, 0.06)), 19.0);
        }
    } else if (TOOL == 66) { // Sackboy (LittleBigPlanet — knitted burlap doll with stitched smile, sewn ears, forehead seam, waving arms)
        let bob = 0.07 * sin(ANIM * 6.0);
        let sq = 1.0 + 0.08 * PRESS;
        let q0 = p - vec3f(0.0, -0.08 + bob, 0.92);
        let q = vec3f(q0.x * sq, q0.y / sq, q0.z); OBJ = q;
        let sx = vec3f(abs(q.x), q.y, q.z);
        var b = ell(q - vec3f(0.0, 0.52, 0.05), vec3f(0.76, 0.68, 0.66)); // oversized round head
        b = smin(b, ell(sx - vec3f(0.74, 0.56, 0.02), vec3f(0.18, 0.24, 0.14)), 0.08); // cute sewn ears
        b = smin(b, ell(q - vec3f(0.0, -0.52, 0.0), vec3f(0.56, 0.62, 0.48)), 0.22); // torso
        let wave = 0.24 * sin(ANIM * (4.0 + 14.0 * PRESS)) + 0.35 * PRESS;
        b = smin(b, cap3(sx, vec3f(0.45, -0.28, 0.05), vec3f(0.95, -0.52 + wave, 0.26), 0.17), 0.12); // waving arms
        b = smin(b, cap3(sx, vec3f(0.26, -0.95, 0.0), vec3f(0.32, -1.42, 0.12), 0.18), 0.10); // legs
        // carved cheerful dark stitched smile + center forehead seam (no red lipstick border)
        let smile_y = 0.24 + 0.34 * q.x * q.x;
        let mouth = box3(vec3f(q.x, q.y - smile_y, q.z - 0.64), vec3f(0.28, 0.065, 0.20), 0.04);
        b = max(b, -mouth);
        let inside_mouth = mouth < 0.008 && q.z > 0.45 && q.z < 0.64;
        r = u2(r, b * 0.82, select(13.0, 38.0, inside_mouth));
        if (abs(q.x) < 0.032 && q.y > 0.74 && q.z > 0.25 && abs(b) < 0.06) { r.y = 37.0; } // forehead stitch seam
        // shiny black button eyes with white highlights
        r = u2(r, cylx((sx - vec3f(0.29, 0.58, 0.64)).zxy, -0.06, 0.10, 0.15, 0.03), 38.0);
        r = u2(r, length(sx - vec3f(0.24, 0.63, 0.75)) - 0.035, 15.0);
        // silver zipper & pull down front of torso + glowing pink Popit orb when aiming!
        r = u2(r, box3(q - vec3f(0.0, -0.48, 0.46), vec3f(0.06, 0.46, 0.06), 0.02), 1.0);
        r = u2(r, box3(q - vec3f(0.0, -0.10, 0.54), vec3f(0.10, 0.16, 0.04), 0.02), 1.0);
        if (FIRE > 0.5 && ICON < 0.5) {
            r = u2(r, length(q - vec3f(0.95, -0.08, 0.34)) - 0.16, 42.0);
        }
    } else if (TOOL == 67) { // Blades of Chaos (God of War — wide jagged notched curved cleaver, barb hook, glowing runes, horned bronze skull guard)
        let q0 = vec3f(rot(p.xy, -0.42 * PRESS), p.z);
        let q = aim(q0, vec3f(0.2, -0.2, 0.75 - 0.42 * PRESS), 0.10 + 0.16 * PRESS); OBJ = q;
        let curve = 0.095 * (q.x - 1.6) * (q.x - 1.6) - 0.22;
        let yrel = q.y - curve;
        // broad brutal cleaver blade that flares wide toward the hooked tip
        let w = 0.22 + 0.62 * smoothstep(3.5, 0.65, q.x) * smoothstep(0.0, 0.55, q.x);
        var bl = box3(vec3f(q.x - 1.85, yrel, q.z), vec3f(1.88, w, 0.09), 0.035) * 0.72;
        // vicious upper spine barb notches & cutout near tip
        let n1 = length(vec2f(q.x - 1.35, yrel - w - 0.05)) - 0.22;
        let n2 = length(vec2f(q.x - 2.25, yrel - w - 0.05)) - 0.20;
        let n3 = length(vec2f(q.x - 0.35, yrel + w * 0.55)) - 0.38;
        bl = max(bl, -min(min(n1, n2), n3));
        // glowing molten runic etchings along the fuller + silver sharpened lower edge
        let rune = abs(yrel) < 0.24 && q.x > 0.65 && q.x < 3.15 && sin(q.x * 9.0 + sin(yrel * 12.0)) > 0.72;
        let edge = yrel < -w * 0.62;
        r = u2(r, bl, select(select(21.0, 1.0, edge), 41.0, rune));
        // ornate horned bronze skull crossguard
        let gd = q - vec3f(3.75, 0.18, 0.0);
        let skull = smin(box3(gd, vec3f(0.32, 0.68, 0.24), 0.08), cap3(vec3f(gd.x, abs(gd.y), gd.z), vec3f(0.0, 0.55, 0.0), vec3f(-0.45, 1.08, 0.0), 0.10), 0.08);
        r = u2(r, skull * 0.85, 8.0);
        // chain-wrapped dark hilt + bronze pommel ring
        let wrap = 0.035 * sin(q.x * 16.0);
        r = u2(r, cylx(q - vec3f(0.0, 0.18, 0.0), 4.05, 5.55, 0.20 + wrap, 0.05) * 0.85, 11.0);
        r = u2(r, length(vec2f(length((q - vec3f(5.78, 0.18, 0.0)).xy) - 0.24, q.z)) - 0.07, 8.0);
    } else if (TOOL == 68) { // Keyblade (Kingdom Hearts — thick silver shaft, 3-prong crown teeth, hollow golden D-guard, blue grip, Mickey charm)
        let q0 = vec3f(rot(p.xy, -0.35 * PRESS), p.z);
        let q = aim(q0, vec3f(0.2, -0.2, 0.75 - 0.35 * PRESS), 0.10); OBJ = q;
        // thick silver key shaft + chamfered collar ring
        r = u2(r, cylx(q, 0.05, 4.35, 0.20, 0.04), 1.0);
        r = u2(r, cylx(q, 4.15, 4.42, 0.34, 0.05), 1.0);
        // iconic 3-prong crown key teeth with genuine cut-outs
        var teeth = box3(q - vec3f(0.82, -0.66, 0.0), vec3f(0.76, 0.56, 0.10), 0.03);
        teeth = max(teeth, -box3(q - vec3f(0.56, -0.78, 0.0), vec3f(0.14, 0.42, 0.20), 0.01));
        teeth = max(teeth, -box3(q - vec3f(1.08, -0.78, 0.0), vec3f(0.14, 0.42, 0.20), 0.01));
        teeth = max(teeth, -box3(q - vec3f(0.82, -0.52, 0.0), vec3f(0.42, 0.18, 0.20), 0.01));
        r = u2(r, teeth, 1.0);
        // hollow golden rectangular D-guard frame around the blue grip!
        let guard_outer = box3(q - vec3f(5.25, 0.0, 0.0), vec3f(0.95, 0.96, 0.16), 0.10);
        let guard_hole = box3(q - vec3f(5.25, 0.0, 0.0), vec3f(0.62, 0.62, 0.30), 0.06);
        r = u2(r, max(guard_outer, -guard_hole), 8.0);
        // ribbed royal-blue handle grip inside the hollow D-guard
        r = u2(r, cylx(q, 4.48, 5.95, 0.21, 0.05), 34.0);
        // silver chain + iconic 3-circle charm dangling at pommel
        r = u2(r, cylx(q, 6.20, 6.55, 0.07, 0.02), 1.0);
        let ch = q - vec3f(6.82, 0.0, 0.0);
        let charm = min(length(ch) - 0.22, length(vec3f(ch.x - 0.18, abs(ch.y) - 0.22, ch.z)) - 0.13);
        r = u2(r, charm, 1.0);
    } else if (TOOL == 69) { // TNT Crate (Crash Bandicoot — bright crimson slatted crate, wood corner posts, sculpted T-N-T front!)
        let shake = vec3f(sin(ANIM * 40.0), cos(ANIM * 45.0), 0.0) * 0.06 * PRESS;
        let q0 = p - vec3f(0.0, 0.0, 0.95) - shake;
        let q1 = vec3f(rot(q0.xz, 0.28), q0.y);
        let q = vec3f(q1.x, q1.z, q1.y); OBJ = q;
        // slatted red crate body with plank grooves
        let plank = 0.018 * abs(sin(q.y * 12.0));
        let body = box3(q, vec3f(1.02, 1.02, 1.02), 0.05) + plank;
        // thin wooden corner frame edges (only outermost 0.14 border so red dominates!)
        let ax = abs(q.x); let ay = abs(q.y); let az = abs(q.z);
        let edge_xy = (ax > 0.88 && ay > 0.88) || (ax > 0.88 && az > 0.88) || (ay > 0.88 && az > 0.88);
        let frame_bar = (ax > 0.88 || ay > 0.88) && az > 0.88;
        r = u2(r, body * 0.85, select(3.0, 2.0, edge_xy || frame_bar));
        // dark iron corner brackets
        let corner_iron = ax > 0.82 && ay > 0.82 && az > 0.82;
        if (corner_iron) { r.y = 4.0; }
        // sculpted crisp white "T N T" letters embossed on the front face (z > 0.98)
        let fz = q.z - 1.04;
        let t_left = min(box3(vec3f(q.x + 0.56, q.y - 0.22, fz), vec3f(0.20, 0.06, 0.05), 0.01),
                         box3(vec3f(q.x + 0.56, q.y, fz), vec3f(0.06, 0.26, 0.05), 0.01));
        let n_mid = min(min(box3(vec3f(q.x + 0.14, q.y, fz), vec3f(0.055, 0.26, 0.05), 0.01),
                            box3(vec3f(q.x - 0.14, q.y, fz), vec3f(0.055, 0.26, 0.05), 0.01)),
                        cap3(vec3f(q.x, q.y, fz), vec3f(-0.14, 0.22, 0.0), vec3f(0.14, -0.22, 0.0), 0.055));
        let t_right = min(box3(vec3f(q.x - 0.56, q.y - 0.22, fz), vec3f(0.20, 0.06, 0.05), 0.01),
                          box3(vec3f(q.x - 0.56, q.y, fz), vec3f(0.06, 0.26, 0.05), 0.01));
        r = u2(r, min(min(t_left, n_mid), t_right), 15.0);
    } else if (TOOL == 70) { // Energy Sword (Halo — razor-sharp twin curved plasma crescents + Covenant emitter hilt)
        let q0 = vec3f(rot(p.xy, -0.36 * PRESS), p.z);
        let q = aim(q0, vec3f(0.15 - 0.30 * PRESS, -0.15 + 0.30 * PRESS, 0.75 - 0.40 * PRESS), 0.10 + 0.14 * PRESS); OBJ = q;
        let sy = vec3f(q.x, abs(q.y), q.z);
        // twin swept curved plasma blades tapering to needle points
        let t = clamp(sy.x / 4.4, 0.0, 1.0);
        let arch = 0.68 * sin(t * 2.85) + 0.18 * (1.0 - t);
        let b_w = 0.22 * smoothstep(0.0, 0.65, sy.x) * smoothstep(4.5, 3.3, sy.x);
        let blade = box3(vec3f(sy.x - 2.2, sy.y - arch, sy.z), vec3f(2.25, b_w + 0.04, 0.045), 0.025) * 0.76;
        let core = abs(sy.y - arch) < b_w * 0.42;
        r = u2(r, blade, select(40.0, 15.0, core && sy.x > 0.6 && sy.x < 3.8));
        // Covenant gunmetal dual-emitter hilt with purple accents
        r = u2(r, box3(q - vec3f(4.25, 0.0, 0.0), vec3f(0.32, 0.88, 0.26), 0.09), 4.0);
        r = u2(r, box3(sy - vec3f(3.85, 0.62, 0.0), vec3f(0.45, 0.18, 0.22), 0.06), 9.0);
    } else if (TOOL == 71) { // Needler (Halo — twin-forked Covenant curved carapace, open magenta cavity, 12 sharp crystal needles)
        let rec = vec3f(0.707, -0.707, 0.0) * 0.18 * PRESS * abs(sin(ANIM * 40.0));
        let q = aim(p - rec, vec3f(0.38, -0.38, 0.85), 0.15); OBJ = q;
        let sz = vec3f(q.x, q.y, abs(q.z));
        // sleek curved Covenant violet upper & lower forked carapace with open middle barrel gap
        let upper = ell(q - vec3f(2.35, 0.35, 0.0), vec3f(2.15, 0.56, 0.58));
        let lower = ell(q - vec3f(1.85, -0.32, 0.0), vec3f(1.65, 0.34, 0.42));
        let cavity = box3(q - vec3f(2.05, 0.42, 0.0), vec3f(1.35, 0.38, 0.24), 0.08);
        let hull = max(smin(upper, lower, 0.22), -cavity);
        r = u2(r, hull * 0.80, 9.0);
        // glowing pink plasma energy core inside the forked cavity
        r = u2(r, cylx(q - vec3f(0.0, 0.18, 0.0), 0.65, 3.15, 0.22, 0.05), 42.0);
        // twin silver muzzle fork tips
        r = u2(r, cap3(q, vec3f(0.75, 0.38, 0.0), vec3f(0.05, 0.22, 0.0), 0.11), 4.0);
        r = u2(r, cap3(q, vec3f(0.75, -0.26, 0.0), vec3f(0.15, -0.18, 0.0), 0.10), 4.0);
        // 12 sharp tapered crystalline neon-pink needles bristling in two swept-back rows!
        for (var i = 0; i < 6; i++) {
            let fi = f32(i);
            let nx = 1.05 + fi * 0.38;
            let pa = sz - vec3f(nx, 0.42, 0.16);
            let ba = vec3f(0.28, 1.05 + 0.14 * sin(fi * 0.9), 0.26);
            let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
            let ndl = length(pa - ba * h) - mix(0.075, 0.015, h);
            r = u2(r, ndl * 0.85, 42.0);
        }
        // ergonomic Covenant curved pistol grip (solidly attached to lower carapace)
        let g = vec3f(rot(q.xy - vec2f(3.25, -0.32), -0.38), q.z);
        r = u2(r, box3(g - vec3f(0.0, -0.68, 0.0), vec3f(0.28, 0.84, 0.26), 0.12), 4.0);
    } else if (TOOL == 72) { // Creeper (Minecraft — iconic blocky green head & body with recessed dark face)
        let swell = 1.0 + 0.16 * PRESS * abs(sin(ANIM * 20.0));
        let q = (p - vec3f(0.0, 0.0, 0.95)) / swell; OBJ = q;
        var b = box3(q - vec3f(0.0, 0.58, 0.0), vec3f(0.68, 0.68, 0.68), 0.03); // cube head
        b = min(b, box3(q - vec3f(0.0, -0.58, 0.0), vec3f(0.45, 0.58, 0.38), 0.03)); // torso
        b = min(b, box3(vec3f(abs(q.x) - 0.32, q.y + 1.25, abs(q.z) - 0.30), vec3f(0.22, 0.24, 0.22), 0.02)); // 4 blocky feet
        // iconic Creeper face (recessed dark squares on z > 0.62)
        let sx = abs(q.x);
        let eye = sx > 0.14 && sx < 0.48 && q.y > 0.56 && q.y < 0.88;
        let mouth = (sx < 0.18 && q.y > 0.24 && q.y < 0.58) || (sx < 0.34 && q.y > 0.10 && q.y < 0.38 && !(sx < 0.14 && q.y < 0.24));
        let face = q.z > 0.63 && (eye || mouth);
        let cmat = select(select(32.0, 38.0, face), 46.0, PRESS > 0.5 && sin(ANIM * 35.0) > 0.3);
        r = u2(r, b * swell, cmat);
        if (FIRE > 0.5 && ICON < 0.5) {
            // Charged Creeper electric cyan aura!
            let aura = abs(b * swell - 0.08) - 0.025 + 0.02 * sin(ANIM * 24.0 + q.y * 8.0);
            r = u2(r, aura, 40.0);
        }
    } else if (TOOL == 73) { // BFG 9000 (held cannon, OR pulsing emerald plasma sphere projectile when LIFT > 2.0!)
        if (LIFT > 2.0 && ICON < 0.5) {
            let q = p - vec3f(0.0, 0.0, 1.0); OBJ = q;
            let rad = 0.78 + 0.08 * sin(ANIM * 28.0) + 0.05 * sin(q.x * 10.0 + ANIM * 18.0) * cos(q.y * 10.0);
            r = u2(r, length(q) - rad, 39.0);
        } else {
        let rec = vec3f(0.707, -0.707, 0.0) * 0.38 * FIRE;
        let q0 = aim(p - rec, vec3f(0.30, -0.30, 0.92), 0.14);
        let q = vec3f(rot(q0.xy - vec2f(4.2, 0.0), -0.10 * FIRE) + vec2f(4.2, 0.0), q0.z); OBJ = q;
        let sz = vec3f(q.x, q.y, abs(q.z));
        // wide flared twin-jaw cannon muzzle with hollow emitter bore
        let m_outer = box3(q - vec3f(0.65, 0.0, 0.0), vec3f(0.72, 0.82, 0.88), 0.14);
        let m_bore = cylx(q, -0.2, 1.35, 0.50, 0.04);
        r = u2(r, max(m_outer, -m_bore) * 0.85, 4.0);
        // brushed steel top & bottom accelerator rails flanking the barrel
        r = u2(r, box3(vec3f(q.x - 1.15, abs(q.y) - 0.78, q.z), vec3f(1.15, 0.18, 0.56), 0.06), 1.0);
        // massive chunky bullpup main armor shroud with carved-out central plasma bay
        let shroud = box3(q - vec3f(3.05, 0.06, 0.0), vec3f(1.95, 1.04, 0.98), 0.22);
        let bay = box3(q - vec3f(2.45, 0.18, 0.0), vec3f(0.92, 0.72, 1.25), 0.12);
        r = u2(r, max(shroud, -bay) * 0.85, 4.0);
        // recessed giant pulsing emerald BFG plasma sphere + glowing barrel core!
        let pulse = 0.06 * sin(ANIM * 20.0) + 0.10 * FIRE;
        r = u2(r, length(q - vec3f(2.45, 0.14, 0.0)) - (0.68 + pulse), 39.0);
        r = u2(r, cylx(q, 0.15, 2.25, 0.34 + 0.05 * FIRE, 0.06), 39.0);
        // 3 dark armored containment ribs arching over the glowing plasma orb
        for (var i = 0; i < 3; i++) {
            let rx = 1.98 + f32(i) * 0.46;
            r = u2(r, box3(q - vec3f(rx, 0.18, 0.0), vec3f(0.08, 0.92, 0.96), 0.03), 1.0);
        }
        // twin angled cooling vents on rear hull + top carry handle + bullpup grip
        r = u2(r, box3(sz - vec3f(4.05, 0.28, 0.96), vec3f(0.62, 0.36, 0.10), 0.05), 1.0);
        r = u2(r, box3(q - vec3f(3.75, 1.24, 0.0), vec3f(0.95, 0.14, 0.26), 0.05), 4.0);
        r = u2(r, box3(q - vec3f(4.55, -0.92, 0.0), vec3f(0.42, 0.62, 0.30), 0.10), 11.0);
        }
    } else if (TOOL == 74) { // C4 Bomb (Counter-Strike — accelerating LED blink & urgent red LCD near detonation!)
        let q = p - vec3f(0.0, 0.0, 0.78); OBJ = q;
        r = u2(r, box3(q, vec3f(1.28, 0.86, 0.38), 0.09), 36.0); // C4 brick
        r = u2(r, box3(q - vec3f(-0.48, 0.0, 0.0), vec3f(0.14, 0.90, 0.41), 0.02), 11.0); // black straps
        r = u2(r, box3(q - vec3f(0.48, 0.0, 0.0), vec3f(0.14, 0.90, 0.41), 0.02), 11.0);
        let lcd_m = select(39.0, 44.0, FIRE > 0.78 && ICON < 0.5);
        r = u2(r, box3(q - vec3f(0.0, 0.24, 0.40), vec3f(0.48, 0.22, 0.05), 0.02), lcd_m); // backlit LCD
        r = u2(r, box3(q - vec3f(0.0, -0.26, 0.40), vec3f(0.44, 0.26, 0.04), 0.02), 4.0); // keypad
        // colored detonator wires arching over top
        r = u2(r, cap3(q, vec3f(-0.22, 0.44, 0.36), vec3f(-0.78, 0.88, 0.22), 0.045), 3.0); // red wire
        r = u2(r, cap3(q, vec3f(0.18, 0.44, 0.36), vec3f(0.76, 0.86, 0.22), 0.045), 10.0); // yellow wire
        let blink = sin(ANIM * mix(10.0, 62.0, FIRE)) > 0.0;
        r = u2(r, length(q - vec3f(0.82, 0.46, 0.42)) - 0.11, select(4.0, 44.0, blink)); // blinking red LED
    } else if (TOOL == 75) { // Holy Hand Grenade (Worms — levitation bob, Y-spin, armed countdown tremble & glowing golden halo!)
        let bob = 0.10 * sin(ANIM * 4.5);
        let treb = vec3f(sin(ANIM * 55.0), cos(ANIM * 48.0), 0.0) * 0.045 * PRESS;
        let q0 = p - vec3f(0.0, -0.15 + bob, 0.95) - treb;
        let xz = rot(q0.xz, ANIM * (0.9 + 5.0 * PRESS));
        let q = vec3f(xz.x, q0.y, xz.y); OBJ = q;
        r = u2(r, length(q) - 0.92, 8.0); // golden orb
        r = u2(r, length(vec2f(length(q.xz) - 0.92, q.y)) - 0.09, 19.0); // crimson jeweled equator
        r = u2(r, length(vec2f(length(q.yz) - 0.92, q.x)) - 0.06, 8.0); // meridian gold band
        // ornate golden cross on top (glows heavenly yellow when armed)
        let cross_m = select(8.0, 43.0, PRESS > 0.5);
        r = u2(r, box3(q - vec3f(0.0, 1.32, 0.0), vec3f(0.14, 0.54, 0.12), 0.03), cross_m);
        r = u2(r, box3(q - vec3f(0.0, 1.44, 0.0), vec3f(0.46, 0.14, 0.12), 0.03), cross_m);
        if (FIRE > 0.1 && ICON < 0.5) {
            let hr = 0.72 + 0.55 * FIRE;
            r = u2(r, length(vec2f(length((q0 - vec3f(0.0, 1.55, 0.0)).xz) - hr, q0.y - 1.55)) - 0.07, 43.0);
        }
    } else if (TOOL == 76) { // Super Sheep (Worms — fluffy white wool sheep, black head & floppy ears, hooves, billowing red superhero cape)
        let bob = 0.12 * sin(ANIM * 10.0);
        let q = p - vec3f(0.0, bob, 0.9); OBJ = q;
        // fluffy cloud wool body
        var wool = ell(q - vec3f(0.1, -0.1, 0.0), vec3f(0.95, 0.72, 0.72));
        wool = smin(wool, length(q - vec3f(-0.35, 0.32, 0.22)) - 0.48, 0.18);
        wool = smin(wool, length(q - vec3f(0.52, 0.28, -0.15)) - 0.48, 0.18);
        wool = smin(wool, length(q - vec3f(0.35, -0.42, 0.28)) - 0.42, 0.18);
        r = u2(r, wool * 0.85, 46.0);
        // black sheep face, floppy ear, expressive eye + pupil
        r = u2(r, ell(q - vec3f(-0.85, 0.22, 0.22), vec3f(0.42, 0.36, 0.36)), 38.0);
        r = u2(r, ell(q - vec3f(-0.68, 0.02, 0.54), vec3f(0.14, 0.24, 0.09)), 38.0);
        r = u2(r, length(q - vec3f(-1.06, 0.34, 0.48)) - 0.11, 15.0);
        r = u2(r, length(q - vec3f(-1.14, 0.35, 0.56)) - 0.05, 38.0);
        // little black hooves
        r = u2(r, cap3(q, vec3f(-0.35, -0.68, 0.26), vec3f(-0.42, -1.05, 0.28), 0.09), 38.0);
        r = u2(r, cap3(q, vec3f(0.45, -0.68, 0.26), vec3f(0.52, -1.05, 0.28), 0.09), 38.0);
        // red superhero cape fluttering behind!
        let flap = 0.14 * sin(ANIM * 18.0 + q.x * 3.0);
        r = u2(r, box3(q - vec3f(0.88, 0.38 + flap, 0.0), vec3f(0.88, 0.12, 0.58), 0.06), 3.0);
    } else if (TOOL == 77) { // Sonic (royal-blue hedgehog: 6 swept pointed quills, inner peach ears, green eyes, gold shoe buckles, Spin Dash ball on PRESS!)
        let hop = 0.08 * abs(sin(ANIM * 12.0));
        let q = p - vec3f(0.0, -0.10 + hop, 0.95); OBJ = q;
        if (PRESS > 0.5 && ICON < 0.5) {
            // supersonic spinning blue Spin Dash ball (never shown in menu icons)
            let sp = vec3f(rot(q.xy, ANIM * 24.0), q.z);
            let saw = fract(atan2(sp.y, sp.x) * 0.955);
            let spikes = 0.16 * smoothstep(0.0, 0.78, saw) * smoothstep(1.0, 0.78, saw) * smoothstep(0.0, 0.85, length(sp.xy));
            r = u2(r, (length(sp) - 0.92 - spikes) * 0.65, select(34.0, 40.0, saw > 0.72 && length(sp.xy) > 0.55));
        } else {
            let sx = vec3f(abs(q.x), q.y, q.z);
            // royal blue head, pointed triangular ears & 6 swept-back tapered quills
            var b = length(q - vec3f(0.0, 0.56, 0.06)) - 0.60;
            let ear_d = cap3(sx, vec3f(0.32, 0.98, 0.05), vec3f(0.52, 1.44, 0.02), 0.11);
            b = smin(b, ear_d, 0.07);
            // 6 swept pointed quills (top, mid, lower, mirrored & rear)
            for (var i = 0; i < 3; i++) {
                let fi = f32(i);
                let qa = vec3f(0.18, 0.78 - fi * 0.26, -0.08);
                let qb = vec3f(1.22 - fi * 0.08, 0.96 - fi * 0.44, -0.48);
                let pa = q - qa; let ba = qb - qa; let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
                b = smin(b, length(pa - ba * h) - mix(0.24, 0.04, h * h), 0.12);
                let qc = vec3f(-0.18, 0.74 - fi * 0.26, -0.18);
                let qd = vec3f(-0.98 + fi * 0.06, 0.88 - fi * 0.42, -0.56);
                let pc = q - qc; let bc = qd - qc; let hc = clamp(dot(pc, bc) / dot(bc, bc), 0.0, 1.0);
                b = smin(b, length(pc - bc * hc) - mix(0.20, 0.04, hc * hc), 0.12);
            }
            b = smin(b, ell(q - vec3f(0.0, -0.42, 0.0), vec3f(0.46, 0.56, 0.44)), 0.16); // torso
            b = smin(b, cap3(sx, vec3f(0.28, -0.78, 0.05), vec3f(0.36, -1.08, 0.12), 0.10), 0.06); // legs
            r = u2(r, b * 0.82, 34.0);
            // peach inner ears, muzzle, arms & belly + shiny black nose
            r = u2(r, ell(sx - vec3f(0.40, 1.15, 0.14), vec3f(0.09, 0.16, 0.05)), 48.0);
            r = u2(r, ell(q - vec3f(-0.14, 0.38, 0.52), vec3f(0.42, 0.23, 0.25)), 48.0);
            r = u2(r, ell(q - vec3f(-0.34, 0.47, 0.76), vec3f(0.11, 0.07, 0.09)), 38.0);
            r = u2(r, ell(q - vec3f(0.0, -0.42, 0.34), vec3f(0.30, 0.38, 0.18)), 48.0);
            r = u2(r, cap3(sx, vec3f(0.38, -0.22, 0.08), vec3f(0.68, -0.35, 0.32), 0.10), 48.0);
            // iconic joined white eyes with emerald irises & black pupils
            r = u2(r, ell(sx - vec3f(0.17, 0.66, 0.56), vec3f(0.21, 0.27, 0.14)), 15.0);
            r = u2(r, ell(sx - vec3f(0.15, 0.66, 0.67), vec3f(0.085, 0.13, 0.05)), 32.0);
            r = u2(r, length(sx - vec3f(0.15, 0.66, 0.72)) - 0.05, 38.0);
            // white gloves & iconic red sneakers with white strap + gold buckle
            r = u2(r, length(sx - vec3f(0.68, -0.35, 0.35)) - 0.22, 15.0);
            r = u2(r, ell(sx - vec3f(0.36, -1.14, 0.18), vec3f(0.26, 0.22, 0.48)), select(3.0, 15.0, abs(q.z - 0.22) < 0.08));
            r = u2(r, box3(sx - vec3f(0.58, -1.12, 0.22), vec3f(0.05, 0.08, 0.09), 0.01), 8.0); // gold shoe buckle
        }
    } else if (TOOL == 78) { // Pac-Man (velocity-aligned chomping yellow sphere!)
        let chomp = 0.18 + 0.48 * abs(sin(ANIM * (8.0 + 16.0 * PRESS)));
        let q0 = p - vec3f(0.0, 0.0, 1.0);
        let ang = select(0.0, FIRE, ICON < 0.5 && PRESS > 0.5);
        var q = vec3f(rot(q0.xy, -ang), q0.z);
        if (ICON < 0.5 && PRESS > 0.5 && cos(ang) > 0.0) { q.y = -q.y; }
        OBJ = q;
        let sph = length(q) - 1.02;
        let jc = vec2f(cos(chomp), sin(chomp));
        let mouth = max(dot(vec2f(-q.x, abs(q.y)), vec2f(jc.y, -jc.x)), q.x + 0.15);
        r = u2(r, max(sph, -mouth) * 0.90, 31.0);
        r = u2(r, length(q - vec3f(-0.22, 0.58, 0.82)) - 0.13, 38.0); // glossy black eye
    } else if (TOOL == 79) { // Tetromino (shape-matched falling 3D piece T/O/I/L/J!)
        let q0 = p - vec3f(0.0, 0.0, 0.85);
        if (ICON < 0.5 && PRESS > 0.5) {
            let q = q0; OBJ = q;
            let sh = i32(FIRE + 0.5) % 5;
            if (sh == 1) { // O yellow
                r = u2(r, box3(q - vec3f(0.0, -0.38, 0.0), vec3f(0.36), 0.06), 31.0);
                r = u2(r, box3(q - vec3f(0.78, -0.38, 0.0), vec3f(0.36), 0.06), 31.0);
                r = u2(r, box3(q - vec3f(0.0, 0.40, 0.0), vec3f(0.36), 0.06), 31.0);
                r = u2(r, box3(q - vec3f(0.78, 0.40, 0.0), vec3f(0.36), 0.06), 31.0);
            } else if (sh == 2) { // I cyan
                r = u2(r, box3(q - vec3f(-0.78, 0.0, 0.0), vec3f(0.36), 0.06), 35.0);
                r = u2(r, box3(q - vec3f(0.0, 0.0, 0.0), vec3f(0.36), 0.06), 35.0);
                r = u2(r, box3(q - vec3f(0.78, 0.0, 0.0), vec3f(0.36), 0.06), 35.0);
                r = u2(r, box3(q - vec3f(1.56, 0.0, 0.0), vec3f(0.36), 0.06), 35.0);
            } else if (sh == 3) { // L orange
                r = u2(r, box3(q - vec3f(-0.78, -0.38, 0.0), vec3f(0.36), 0.06), 5.0);
                r = u2(r, box3(q - vec3f(0.0, -0.38, 0.0), vec3f(0.36), 0.06), 5.0);
                r = u2(r, box3(q - vec3f(0.78, -0.38, 0.0), vec3f(0.36), 0.06), 5.0);
                r = u2(r, box3(q - vec3f(0.78, 0.40, 0.0), vec3f(0.36), 0.06), 5.0);
            } else if (sh == 4) { // J blue
                r = u2(r, box3(q - vec3f(-0.78, -0.38, 0.0), vec3f(0.36), 0.06), 34.0);
                r = u2(r, box3(q - vec3f(0.0, -0.38, 0.0), vec3f(0.36), 0.06), 34.0);
                r = u2(r, box3(q - vec3f(0.78, -0.38, 0.0), vec3f(0.36), 0.06), 34.0);
                r = u2(r, box3(q - vec3f(-0.78, 0.40, 0.0), vec3f(0.36), 0.06), 34.0);
            } else { // T purple
                r = u2(r, box3(q - vec3f(-0.78, -0.38, 0.0), vec3f(0.36), 0.06), 9.0);
                r = u2(r, box3(q - vec3f(0.0, -0.38, 0.0), vec3f(0.36), 0.06), 9.0);
                r = u2(r, box3(q - vec3f(0.78, -0.38, 0.0), vec3f(0.36), 0.06), 9.0);
                r = u2(r, box3(q - vec3f(0.0, 0.40, 0.0), vec3f(0.36), 0.06), 9.0);
            }
        } else {
            let q = vec3f(rot(q0.xy, floor(ANIM * 1.5) * 1.5708), q0.z); OBJ = q;
            let b1 = box3(q - vec3f(-0.78, -0.38, 0.0), vec3f(0.36, 0.36, 0.36), 0.06);
            let b2 = box3(q - vec3f(0.0, -0.38, 0.0), vec3f(0.36, 0.36, 0.36), 0.06);
            let b3 = box3(q - vec3f(0.78, -0.38, 0.0), vec3f(0.36, 0.36, 0.36), 0.06);
            let b4 = box3(q - vec3f(0.0, 0.40, 0.0), vec3f(0.36, 0.36, 0.36), 0.06);
            r = u2(r, b1, 9.0); r = u2(r, b2, 35.0); r = u2(r, b3, 31.0); r = u2(r, b4, 3.0);
        }
    } else if (TOOL == 80) { // Tortoise (heading-aligned, never moonwalks!)
        let walk = abs(PRESS) * (1.0 - FIRE * 0.85);
        let w1 = sin(ANIM * 4.8) * 0.20 * walk;
        let w2 = -w1;
        let bob = 0.04 * abs(sin(ANIM * 4.8)) * walk;
        let q0 = p - vec3f(0.05, 0.0, 0.16 + bob);
        let q = vec3f(select(q0.x, -q0.x, PRESS < -0.05), q0.y, q0.z); OBJ = q;
        // Domed carapace with sculpted hexagonal scute plates & warm rim
        let sh_rad = length(q.xy * vec2f(0.86, 1.08));
        let scute = 0.055 * cos(atan2(q.y, q.x) * 6.0) * smoothstep(0.18, 0.92, sh_rad)
                  + 0.038 * sin(sh_rad * 7.8) * smoothstep(0.10, 0.85, sh_rad);
        let dome = max(ell(q - vec3f(0.0, 0.0, 0.66), vec3f(1.18, 0.92, 0.78)) - scute, -(q.z - 0.34));
        let rim = ell(q - vec3f(0.0, 0.0, 0.36), vec3f(1.26, 0.98, 0.15));
        let shell_d = smin(dome, rim, 0.06);
        let shell_mat = select(50.0, 23.0, q.z < 0.44 || abs(scute) < 0.018);
        r = u2(r, shell_d * 0.85, shell_mat);
        // Extending neck & chomping head facing -x (dips and opens beak when FIRE > 0)
        let ext = 0.28 * FIRE;
        let dip = 0.22 * FIRE * (0.5 + 0.5 * sin(ANIM * 11.0));
        let jaw = 0.14 * FIRE * abs(sin(ANIM * 11.0));
        let neck_end = vec3f(-1.44 - ext, 0.0, 0.56 - dip);
        var skin = cap3(q, vec3f(-0.78, 0.0, 0.44), neck_end, 0.22);
        skin = smin(skin, ell(q - (neck_end + vec3f(-0.22, 0.0, 0.08)), vec3f(0.38, 0.27, 0.24)), 0.10);
        // Lower chomping jaw
        skin = smin(skin, ell(q - (neck_end + vec3f(-0.26, 0.0, -0.08 - jaw)), vec3f(0.28, 0.20, 0.11)), 0.05);
        // 4 sturdy scaly walking legs
        let fl = cap3(q, vec3f(-0.62, -0.58, 0.36), vec3f(-0.82 + w1, -0.82, 0.06), 0.20);
        let fr = cap3(q, vec3f(-0.62, 0.58, 0.36), vec3f(-0.82 + w2, 0.82, 0.06), 0.20);
        let bl = cap3(q, vec3f(0.68, -0.56, 0.36), vec3f(0.84 + w2, -0.78, 0.06), 0.20);
        let br = cap3(q, vec3f(0.68, 0.56, 0.36), vec3f(0.84 + w1, 0.78, 0.06), 0.20);
        // Tiny pointed tail
        let tail = cap3(q, vec3f(1.05, 0.0, 0.36), vec3f(1.42, 0.0, 0.26), 0.10);
        skin = min(skin, min(min(fl, fr), min(min(bl, br), tail)));
        r = u2(r, skin * 0.90, 51.0);
        // Glossy dark eyes on head
        let head_c = neck_end + vec3f(-0.34, 0.0, 0.16);
        r = u2(r, length(vec3f(q.x - head_c.x, abs(q.y) - 0.20, q.z - head_c.z)) - 0.065, 38.0);
        // Little cream claws on front feet
        let claw_l = length(q - vec3f(-0.98 + w1, -0.88, 0.03)) - 0.065;
        let claw_r = length(q - vec3f(-0.98 + w2, 0.88, 0.03)) - 0.065;
        r = u2(r, min(claw_l, claw_r), 22.0);
    } else if (TOOL == 81) { // Garden Snail (heading-aligned, never moonwalks!)
        let retract = clamp(FIRE, 0.0, 1.0);
        let ext = 1.0 - retract;
        let q0 = p - vec3f(0.0, 0.0, 0.10);
        let q = vec3f(select(q0.x, -q0.x, PRESS < -0.05), q0.y, q0.z); OBJ = q;
        // Coiled spiral garden snail shell (overlapping whorls tilted slightly)
        let sp = q - vec3f(0.24, 0.0, 0.82);
        var sh = ell(sp, vec3f(0.76, 0.62, 0.72));
        sh = smin(sh, ell(sp - vec3f(0.16, 0.26, 0.06), vec3f(0.54, 0.44, 0.52)), 0.10);
        sh = smin(sh, ell(sp - vec3f(0.22, 0.46, 0.04), vec3f(0.32, 0.28, 0.32)), 0.08);
        sh = smin(sh, ell(sp - vec3f(0.22, 0.60, 0.02), vec3f(0.16, 0.15, 0.16)), 0.05);
        sh = smin(sh, ell(sp - vec3f(-0.36, -0.14, -0.34), vec3f(0.42, 0.38, 0.36)), 0.12);
        // Spiral shell stripe band
        let ang = atan2(sp.z, sp.x);
        let spiral_band = sin(ang * 2.0 + length(sp.xz) * 7.5);
        r = u2(r, sh * 0.85, select(23.0, 16.0, spiral_band > 0.32));
        // Soft glistening slug body & eye-stalks (retract smoothly into shell when startled!)
        if (ext > 0.06) {
            let ripple = 0.03 * sin(q.x * 8.0 - ANIM * 5.5) * PRESS;
            let body_a = vec3f(0.95 * ext, 0.0, 0.16);
            let body_b = vec3f(-1.05 * ext, 0.0, 0.26 + ripple);
            var body = cap3(q, body_a, body_b, 0.24 * (0.45 + 0.55 * ext));
            body = smin(body, ell(q - vec3f(-0.98 * ext, 0.0, 0.34), vec3f(0.34 * ext, 0.26 * ext, 0.24 * ext)), 0.12);
            // Swaying upper optical eye-stalks & lower feelers
            let sway = 0.08 * sin(ANIM * 3.2) * ext;
            let stalk_base = vec3f(-1.08 * ext, 0.13 * ext, 0.44 * ext);
            let stalk_tip = vec3f(-1.38 * ext, (0.28 + sway) * ext, 0.96 * ext);
            let sq = vec3f(q.x, abs(q.y), q.z);
            let upper_stalk = cap3(sq, stalk_base, stalk_tip, 0.048 * ext);
            let lower_feeler = cap3(sq, vec3f(-1.14 * ext, 0.12 * ext, 0.24 * ext), vec3f(-1.38 * ext, 0.22 * ext, 0.16 * ext), 0.036 * ext);
            body = smin(body, min(upper_stalk, lower_feeler), 0.04);
            r = u2(r, body * 0.88, 52.0);
            // Tiny glossy black eyes at tips of optical stalks
            r = u2(r, length(sq - stalk_tip) - 0.065 * ext, 38.0);
        }
    } else { // washing gun: vibrates & pushes back slightly under water pressure
        let rec = vec3f(0.707, -0.707, 0.0) * (0.14 * PRESS + 0.03 * PRESS * sin(ANIM * 50.0));
        let q = aim(p - rec, vec3f(1.1, -1.1, 0.9), 0.12); OBJ = q;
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
        case 31: { k.base = vec3f(1.0, 0.82, 0.03); k.rough = 0.38; k.coat = 0.55; k.sss = vec3f(0.28, 0.18, 0.0); }
        case 32: { k.base = vec3f(0.04, 0.62, 0.11); k.rough = 0.35; k.coat = 0.85; }
        case 33: { k.base = vec3f(0.98, 0.44, 0.62); k.rough = 0.42; k.coat = 0.45; k.sss = vec3f(0.35, 0.10, 0.16); }
        case 34: { k.base = vec3f(0.03, 0.22, 0.88); k.rough = 0.34; k.coat = 0.85; }
        case 35: { k.base = vec3f(0.12, 0.84, 0.96); k.rough = 0.14; k.coat = 1.0; k.sss = vec3f(0.08, 0.28, 0.35); }
        case 36: { k.base = vec3f(0.20, 0.26, 0.14) * (0.85 + 0.3 * n); k.rough = 0.52; k.metal = 0.4; k.bump = 0.012; k.freq = 32.0; }
        case 37: { k.base = vec3f(0.34, 0.18, 0.08) * (0.8 + 0.4 * n); k.rough = 0.85; k.bump = 0.03; k.freq = 28.0; }
        case 38: { k.base = vec3f(0.018, 0.018, 0.024); k.rough = 0.12; k.coat = 1.0; }
        case 46: { k.base = vec3f(0.94, 0.94, 0.96); k.rough = 0.78; k.bump = 0.035; k.freq = 16.0; k.sss = vec3f(0.2, 0.2, 0.22); }
        case 47: { k.base = hue(q.x * 0.25 + q.y * 0.25 + ANIM * 0.4) * 0.85 + 0.05; k.rough = 0.32; k.coat = 0.9; }
        case 48: { k.base = vec3f(0.94, 0.76, 0.55); k.rough = 0.46; k.coat = 0.25; k.sss = vec3f(0.28, 0.14, 0.08); }
        case 50: { // tortoise domed carapace: olive-moss & warm amber keratin scutes
            let g = noise3(q * 9.0);
            k.base = mix(vec3f(0.24, 0.34, 0.12), vec3f(0.46, 0.38, 0.14), smoothstep(0.35, 0.78, g));
            k.rough = 0.42; k.coat = 0.55; k.bump = 0.022; k.freq = 22.0;
        }
        case 51: { // tortoise scaly forest-sage skin
            let sc = noise3(q * 18.0);
            k.base = mix(vec3f(0.22, 0.40, 0.16), vec3f(0.36, 0.54, 0.22), sc);
            k.rough = 0.62; k.coat = 0.18; k.bump = 0.028; k.freq = 30.0; k.sss = vec3f(0.10, 0.16, 0.05);
        }
        case 52: { // garden snail soft glistening cream-tan body
            k.base = mix(vec3f(0.76, 0.66, 0.48), vec3f(0.58, 0.48, 0.34), n);
            k.rough = 0.22; k.coat = 0.92; k.bump = 0.012; k.freq = 24.0; k.sss = vec3f(0.26, 0.20, 0.12);
        }
        default: {}
    }
    return k;
}
fn glow(m: i32) -> vec3f { // self-lit parts; negative when the material is not one
    if (m == 17) { return select(vec3f(1.0, 0.50, 0.10) * 3.0, vec3f(0.50, 0.13, 1.0) * (0.35 + 3.0 * FIRE), TOOL == 5); }
    if (m == 25) { let r = length(OBJ.xy); return mix(vec3f(3.2, 2.0, 1.1), vec3f(1.6, 0.30, 0.05), smoothstep(0.6, 1.1, r)) * (0.5 + 0.9 * vnoise(vec2f(atan2(OBJ.y, OBJ.x) * 4.0 - ANIM * 8.0, r * 9.0))); }
    if (m == 39) { return vec3f(0.15, 1.0, 0.25) * (1.2 + 2.2 * FIRE + 0.25 * sin(ANIM * 12.0)); }
    if (m == 40) { return vec3f(0.12, 0.72, 1.0) * (1.4 + 2.0 * FIRE + 0.2 * sin(ANIM * 16.0)); }
    if (m == 41) { return vec3f(1.0, 0.42, 0.06) * (1.4 + 2.0 * FIRE + 0.2 * sin(ANIM * 14.0)); }
    if (m == 42) { return vec3f(1.0, 0.18, 0.72) * (1.3 + 2.0 * FIRE); }
    if (m == 43) { return vec3f(1.0, 0.88, 0.12) * (1.5 + 2.2 * FIRE); }
    if (m == 44) { return vec3f(1.0, 0.14, 0.08) * (1.3 + 2.2 * FIRE); }
    if (m == 45) { return vec3f(0.68, 0.16, 1.0) * (1.4 + 2.0 * FIRE); }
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
    if (ICON < 0.5 && (k.metal > 0.5 || k.coat > 0.75) && rough < 0.45) {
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
            if (count < 0.5 && sh > 0.999 && hit.z > 0.8) { return vec4f(0.0); }
            if (sh > 0.999 && hit.z > 0.8) { count += 1.0; continue; }
            MARGIN = 0.9; let c1 = clamp(map(g + vec3f(0.0, 0.0, 0.12)).x / 0.14, 0.0, 1.0); let c2 = clamp(map(g + vec3f(0.0, 0.0, 0.5)).x / 0.6, 0.0, 1.0);
            let edge = min(min(g.x - v.c.x, v.c.z - g.x), min(g.y - v.c.y, v.c.w - g.y));
            sum += vec4f(0.0, 0.0, 0.0, (1.0 - mix(0.42, 1.0, sh) * mix(0.62, 1.0, c1) * mix(0.80, 1.0, c2)) * smoothstep(0.0, 0.6, edge));
            count += 1.0;
            if (count < 1.5 && hit.z > 0.06) { break; }
        } else { count += 1.0; }
    }
    return sum / count;
}
