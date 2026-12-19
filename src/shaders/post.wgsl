// Pixel post pass: nearest upscale of the low-res frame + dithering, colour levels,
// optional palette lock, scanlines and vignette.

struct Post {
    src: vec4<f32>,  // src w, h, dst w, h
    fx: vec4<f32>,   // dither, levels, scanlines, vignette
    pal: vec4<u32>,  // palette size
    fx2: vec4<f32>,  // palette strength, saturation, contrast
    colors: array<vec4<f32>, 32>, // sRGB palette
    lab: array<vec4<f32>, 32>,    // the same palette in OKLab
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> p: Post;
@group(0) @binding(2) var hud_tex: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    let q = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(q, 0.0, 1.0);
    return o;
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// OKLab: a color space where distances match how different colors look to the eye.
fn oklab(srgb: vec3<f32>) -> vec3<f32> {
    let c = to_linear(srgb);
    let l = 0.4122214708 * c.r + 0.5363325363 * c.g + 0.0514459929 * c.b;
    let m = 0.2119034982 * c.r + 0.6806995451 * c.g + 0.1073969566 * c.b;
    let s = 0.0883024619 * c.r + 0.2817188376 * c.g + 0.6299787005 * c.b;
    let l_ = pow(max(l, 0.0), 1.0 / 3.0);
    let m_ = pow(max(m, 0.0), 1.0 / 3.0);
    let s_ = pow(max(s, 0.0), 1.0 / 3.0);
    return vec3<f32>(
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    );
}

// Nearest palette color by perceived difference. Brightness counts extra so dark stays dark and
// bright stays bright (the scene stays readable), hue and colorfulness come next.
fn nearest_pal(c: vec3<f32>) -> vec3<f32> {
    let q = oklab(c);
    var best = p.colors[0].rgb;
    var bd = 1e9;
    for (var k = 0u; k < p.pal.x; k = k + 1u) {
        let d = p.lab[k].xyz - q;
        let dist = 1.2 * d.x * d.x + 1.6 * (d.y * d.y + d.z * d.z);
        if (dist < bd) { bd = dist; best = p.colors[k].rgb; }
    }
    return best;
}

fn bayer4(p: vec2<u32>) -> f32 {
    let m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    return (m[(p.y % 4u) * 4u + (p.x % 4u)] + 0.5) / 16.0;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    let src = p.src.xy;
    let dst = p.src.zw;
    let uv = i.pos.xy / dst;
    let px = vec2<u32>(clamp(floor(uv * src), vec2<f32>(0.0), src - 1.0));
    var c = to_srgb(textureLoad(src_tex, px, 0).rgb);
    let sat = p.fx2.y;
    let con = p.fx2.z;
    if (sat != 1.0 || con != 1.0) {
        let luma = dot(c, vec3<f32>(0.299, 0.587, 0.114));
        c = mix(vec3<f32>(luma), c, sat);
        c = clamp((c - 0.5) * con + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    let dither = p.fx.x;
    let levels = p.fx.y;
    let b = bayer4(px) - 0.5;

    if (levels >= 2.0) {
        let l = levels - 1.0;
        c = floor(c * l + 0.5 + b * dither) / l;
    }
    let n = p.pal.x;
    if (n > 0u) {
        let spread = 0.35 / pow(f32(n), 0.333);
        c = mix(c, nearest_pal(c + vec3<f32>(b * dither * spread)), clamp(p.fx2.x, 0.0, 1.0));
    } else if (levels < 2.0 && dither > 0.0) {
        // Dither alone: soften banding by quantizing to 32 levels.
        c = floor(c * 31.0 + 0.5 + b * dither) / 31.0;
    }

    // HUD layer: same low resolution, never dithered, snapped to the palette.
    let hud = textureLoad(hud_tex, px, 0);
    if (hud.a > 0.001) {
        var hc = to_srgb(hud.rgb / hud.a);
        if (n > 0u) { hc = nearest_pal(hc); }
        c = mix(c, hc, clamp(hud.a, 0.0, 1.0));
    }

    // Scanlines follow the game pixels when they are big enough, else the screen rows.
    let scan = p.fx.z;
    if (scan > 0.0) {
        let scale = dst.y / src.y;
        var f = 0.0;
        if (scale >= 2.5) {
            f = fract(uv.y * src.y);
        } else {
            f = fract(i.pos.y * 0.5);
        }
        let line = smoothstep(0.55, 1.0, f) ;
        c = c * (1.0 - scan * 0.55 * line);
    }
    let vig = p.fx.w;
    if (vig > 0.0) {
        let d = uv - 0.5;
        c = c * (1.0 - vig * smoothstep(0.25, 0.75, dot(d, d) * 1.6));
    }
    return vec4<f32>(to_linear(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
