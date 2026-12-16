//! Генератор «шум»: fbm с доменным искажением, палитра из ключа.
//!
//! Общая раскладка uniform-структуры для всех генераторов описана в
//! `crates/gfx/src/lib.rs`: поля `p` и `q` каждый шейдер толкует по-своему.

struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    seed: f32,
    smoothness: f32,
    reserved: f32,
    pad: vec2<f32>,
    p: vec4<f32>,
    q: vec4<f32>,
    c0: vec4<f32>,
    c1: vec4<f32>,
    c2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(positions[index], 0.0, 1.0);
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

fn fbm(origin: vec2<f32>, octaves: f32) -> f32 {
    var p = origin;
    var amplitude = 0.5;
    var sum = 0.0;
    var norm = 0.0;
    let count = u32(max(octaves, 1.0));
    for (var i = 0u; i < count; i += 1u) {
        sum += value_noise(p) * amplitude;
        norm += amplitude;
        p *= 2.03;
        amplitude *= 0.5;
    }
    return sum / max(norm, 0.0001);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / u.resolution;
    let aspect = u.resolution.x / u.resolution.y;
    let t = u.time * u.p.z;
    let offset = vec2<f32>(u.seed * 0.017, u.seed * 0.029);

    var p = vec2<f32>(uv.x * aspect, uv.y) * u.p.x + offset;

    let qx = fbm(p + vec2<f32>(0.0, t), u.q.x);
    let qy = fbm(p + vec2<f32>(5.2, 1.3) - vec2<f32>(t, 0.0), u.q.x);
    let warped = p + vec2<f32>(qx, qy) * u.p.y * 2.0;

    var n = fbm(warped + vec2<f32>(t * 0.3, 0.0), u.q.x);
    n = clamp((n - 0.5) * u.p.w + 0.5, 0.0, 1.0);

    // Гладкость: подмешиваем низкочастотный слой, чтобы соседние пиксели
    // отличались меньше.
    let low = fbm(warped * 0.5 + vec2<f32>(t * 0.1), 2.0);
    n = clamp(mix(n, low, u.smoothness * 0.65), 0.0, 1.0);

    var color = mix(u.c0.rgb, u.c1.rgb, smoothstep(0.15, 0.60, n));
    color = mix(color, u.c2.rgb, smoothstep(0.55, 0.95, n));

    let centered = uv * 2.0 - vec2<f32>(1.0);
    let vignette = clamp(1.0 - 0.35 * dot(centered, centered), 0.4, 1.0);
    color *= vignette;

    let grain = (hash21(frag.xy + vec2<f32>(t * 60.0)) - 0.5) * mix(0.05, 0.0, u.smoothness);
    color += vec3<f32>(grain);

    // reserved хранит прозрачность слоя при смешивании.
    return vec4<f32>(color, clamp(u.reserved, 0.0, 1.0));
}
