//! Генератор «фракталы»: Мандельброт и Жюлиа с плавной раскраской.
//!
//! `p` = [центр_x, центр_y, зум, фаза], `q` = [вид, итерации, 0, 0].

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

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / u.resolution;
    let aspect = u.resolution.x / u.resolution.y;
    let view = vec2<f32>((uv.x - 0.5) * aspect, 0.5 - uv.y);
    let zoom = max(u.p.z, 0.2);
    let center = vec2<f32>(u.p.x, u.p.y);

    // Медленное дыхание зума, чтобы кадр жил.
    let t = u.time * 0.05;
    let scale = (2.6 / zoom) * (1.0 + 0.12 * sin(t + u.p.w));

    let julia_c = vec2<f32>(cos(u.p.w), sin(u.p.w))
        * (0.42 + 0.30 * fract(u.seed * 0.0173));

    var z: vec2<f32>;
    var c: vec2<f32>;
    if (u.q.x < 1.5) {
        z = view * scale + center;
        c = julia_c;
    } else {
        z = vec2<f32>(0.0, 0.0);
        c = view * scale + center;
    }

    let iterations = u32(clamp(u.q.y, 24.0, 192.0));
    var steps = 0.0;
    for (var i = 0u; i < iterations; i += 1u) {
        z = vec2<f32>(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
        if (dot(z, z) > 64.0) {
            break;
        }
        steps += 1.0;
    }

    var k = clamp(steps / f32(iterations), 0.0, 1.0);
    // Гладкость сжимает полосы к непрерывной шкале.
    k = pow(k, mix(0.55, 1.45, u.smoothness));

    var color = mix(u.c0.rgb, u.c1.rgb, smoothstep(0.0, 0.5, k));
    color = mix(color, u.c2.rgb, smoothstep(0.45, 0.92, k));

    let ramp = mix(u.c0.rgb, u.c2.rgb, k);
    color = mix(color, ramp, u.smoothness * 0.30);

    let centered = uv * 2.0 - vec2<f32>(1.0);
    color *= clamp(1.0 - 0.25 * dot(centered, centered), 0.5, 1.0);

    // reserved хранит прозрачность слоя при смешивании.
    return vec4<f32>(color, clamp(u.reserved, 0.0, 1.0));
}
