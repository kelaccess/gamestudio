// GameStudio scene shader. One path with dials (see `look`): lighting per vertex <-> per pixel,
// sharp <-> filtered textures, shine, shadow strength / softness, tonemap, PS1 wobble and warp.

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    cam_pos: vec4<f32>,     // xyz, w = time
    sun_dir: vec4<f32>,     // xyz points at the sun, w = shadow strength (0 = off)
    sun_col: vec4<f32>,     // rgb premultiplied by strength
    amb_sky: vec4<f32>,
    amb_ground: vec4<f32>,
    fog_col: vec4<f32>,
    fog: vec4<f32>,         // start, end, jitter, affine
    screen: vec4<f32>,      // w, h, 1/w, 1/h
    sky_top: vec4<f32>,
    sky_bot: vec4<f32>,
    lpos: array<vec4<f32>, 8>, // xyz, range
    lcol: array<vec4<f32>, 8>, // rgb * intensity
    nlights: vec4<u32>,
    look: vec4<f32>,        // smooth light, smooth textures, shine, tonemap
    look2: vec4<f32>,       // shadow softness
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_samp: sampler_comparison;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp_near: sampler;
@group(1) @binding(2) var samp_lin: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) col: vec4<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) n0: vec4<f32>,
    @location(9) n1: vec4<f32>,
    @location(10) n2: vec4<f32>,
    @location(11) tint: vec4<f32>,
    @location(12) params: vec4<f32>, // x unlit, y emissive, z uv tiling
};

fn model(v: VIn) -> mat4x4<f32> { return mat4x4<f32>(v.m0, v.m1, v.m2, v.m3); }
fn nmat(v: VIn) -> mat3x3<f32> { return mat3x3<f32>(v.n0.xyz, v.n1.xyz, v.n2.xyz); }

fn hemi(n: vec3<f32>) -> vec3<f32> {
    return mix(g.amb_ground.rgb, g.amb_sky.rgb, n.y * 0.5 + 0.5);
}

fn point_lights(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    for (var i = 0u; i < g.nlights.x; i = i + 1u) {
        let d = g.lpos[i].xyz - p;
        let dist = length(d);
        let range = g.lpos[i].w;
        let att = clamp(1.0 - dist / range, 0.0, 1.0);
        let l = d / max(dist, 0.0001);
        acc = acc + g.lcol[i].rgb * att * att * max(dot(n, l), 0.0);
    }
    return acc;
}

fn fog_amount(p: vec3<f32>) -> f32 {
    let d = distance(p, g.cam_pos.xyz);
    return clamp((d - g.fog.x) / max(g.fog.y - g.fog.x, 0.001), 0.0, 1.0);
}

// ---------------------------------------------------------------- scene

struct SceneOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv_p: vec2<f32>,
    @location(1) @interpolate(linear) uv_a: vec2<f32>,
    @location(2) vlight: vec3<f32>,  // per-vertex ambient + point lights
    @location(3) col: vec4<f32>,
    @location(4) wpos: vec3<f32>,
    @location(5) nrm: vec3<f32>,
    @location(6) params: vec4<f32>,
    @location(7) vsun: f32,          // per-vertex sun amount
};

@vertex
fn vs_scene(v: VIn) -> SceneOut {
    var o: SceneOut;
    let wp = model(v) * vec4<f32>(v.pos, 1.0);
    let n = normalize(nmat(v) * v.nrm);
    var clip = g.view_proj * wp;
    // PS1-style vertex snapping to a coarse screen grid.
    let jit = g.fog.z;
    if (jit > 0.0 && clip.w > 0.0) {
        let grid = g.screen.xy * 0.5 / (1.0 + jit * 5.0);
        let ndc = clip.xy / clip.w;
        clip = vec4<f32>(round(ndc * grid) / grid * clip.w, clip.z, clip.w);
    }
    o.clip = clip;
    let uv = v.uv * v.params.z;
    o.uv_p = uv;
    o.uv_a = uv;
    o.vlight = vec3<f32>(0.0);
    o.vsun = 0.0;
    if (v.params.x < 0.5 && g.look.x < 0.999) {
        o.vsun = max(dot(n, normalize(g.sun_dir.xyz)), 0.0);
        o.vlight = hemi(n) + point_lights(wp.xyz, n);
    }
    o.col = v.col * v.tint;
    o.wpos = wp.xyz;
    o.nrm = n;
    o.params = v.params;
    return o;
}

fn shadow_factor(wp: vec3<f32>, n: vec3<f32>) -> f32 {
    if (g.sun_dir.w <= 0.0) { return 1.0; }
    let biased = wp + n * 0.04;
    let lp = g.light_vp * vec4<f32>(biased, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z > 1.0) { return 1.0; }
    let soft = g.look2.x;
    var s = 0.0;
    if (soft <= 0.01) {
        s = textureSampleCompareLevel(shadow_map, shadow_samp, uv, ndc.z - 0.0015);
    } else {
        let texel = (0.5 + soft * 2.5) / 2048.0;
        for (var y = -1; y <= 1; y = y + 1) {
            for (var x = -1; x <= 1; x = x + 1) {
                s = s + textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2<f32>(f32(x), f32(y)) * texel, ndc.z - 0.0015);
            }
        }
        s = s / 9.0;
    }
    return 1.0 - g.sun_dir.w * (1.0 - s);
}

@fragment
fn fs_scene(i: SceneOut) -> @location(0) vec4<f32> {
    let uv = mix(i.uv_p, i.uv_a, g.fog.w);
    var t: vec4<f32>;
    let ts = g.look.y;
    if (ts <= 0.001) {
        t = textureSample(tex, samp_near, uv);
    } else if (ts >= 0.999) {
        t = textureSample(tex, samp_lin, uv);
    } else {
        t = mix(textureSample(tex, samp_near, uv), textureSample(tex, samp_lin, uv), ts);
    }
    let base = t * i.col;
    if (base.a < 0.02) { discard; }
    var c = base.rgb;
    if (i.params.x < 0.5) {
        let n = normalize(i.nrm);
        let sh = shadow_factor(i.wpos, n);
        let sl = g.look.x;
        var lit = vec3<f32>(0.0);
        if (sl < 0.999) {
            lit = i.vlight + g.sun_col.rgb * i.vsun * sh;
        }
        if (sl > 0.001) {
            let ndl = max(dot(n, normalize(g.sun_dir.xyz)), 0.0);
            let pix = hemi(n) + g.sun_col.rgb * ndl * sh + point_lights(i.wpos, n);
            lit = mix(lit, pix, sl);
        }
        c = base.rgb * lit;
        let shine = g.look.z;
        if (shine > 0.001) {
            let l = normalize(g.sun_dir.xyz);
            let v = normalize(g.cam_pos.xyz - i.wpos);
            let h = normalize(l + v);
            let ndl = max(dot(n, l), 0.0);
            let spec = pow(max(dot(n, h), 0.0), 48.0) * 0.35 * ndl;
            let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.12;
            c = c + (g.sun_col.rgb * spec * sh + hemi(n) * rim) * shine;
        }
    }
    c = c + base.rgb * i.params.y;
    c = mix(c, g.fog_col.rgb, fog_amount(i.wpos));
    // Gentle filmic tonemap so bright lights roll off instead of clipping.
    c = mix(c, c / (1.0 + c * 0.15), g.look.w);
    return vec4<f32>(c, base.a);
}

// ---------------------------------------------------------------- shadow

@vertex
fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    return g.light_vp * model(v) * vec4<f32>(v.pos, 1.0);
}

// ---------------------------------------------------------------- sky

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> SkyOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    var o: SkyOut;
    o.clip = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4<f32>(i.ndc, 1.0, 1.0);
    let near = g.inv_view_proj * vec4<f32>(i.ndc, 0.0, 1.0);
    let dir = normalize(far.xyz / far.w - near.xyz / near.w);
    let t = clamp(dir.y * 1.4 + 0.15, 0.0, 1.0);
    var c = mix(g.sky_bot.rgb, g.sky_top.rgb, sqrt(t));
    let sd = max(dot(dir, normalize(g.sun_dir.xyz)), 0.0);
    c = c + g.sun_col.rgb * (pow(sd, 600.0) * 2.0 + pow(sd, 12.0) * 0.12);
    return vec4<f32>(c, 1.0);
}
