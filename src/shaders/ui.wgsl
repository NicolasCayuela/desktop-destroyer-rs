// a = rect px, b = uv rect (zw = 0 for a flat colour), c = colour, or x = 1 for a premultiplied texture
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) c: vec4f, @location(2) @interpolate(flat) tex: f32 }
@vertex fn vs(@builtin(vertex_index) i: u32, in: Inst) -> V {
    let q = corner(i) * 0.5 + 0.5;
    return V(to_clip(in.a.xy + q * in.a.zw), in.b.xy + q * in.b.zw, in.c, in.b.z);
}
@fragment fn fs(v: V) -> @location(0) vec4f {
    let c = select(v.c, textureSampleLevel(t_extra, smp, v.uv, 0.0), v.tex > 0.0);
    if (v.tex > 0.0 && v.c.x > 0.5) { return c; }
    return vec4f(c.rgb * c.a, c.a);
}
