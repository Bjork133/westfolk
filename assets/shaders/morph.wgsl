//! Генератор «полиморфизм»: плавающие капли, которые меняют форму и сливаются.
//!
//! `p` = [число фигур, скорость, искажение, свечение].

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
    var p = vec2<f32>((uv.x - 0.5) * aspect, 0.5 - uv.y) * 2.2;

    let t = u.time * u.p.y;
    let warp = u.p.z;
    p += vec2<f32>(sin(p.y * 3.1 + t), cos(p.x * 2.7 - t)) * warp * 0.16;

    let count = clamp(u.p.x, 2.0, 8.0);
    let edge = mix(0.006, 0.05, u.smoothness);
    let spread = mix(0.62, 1.0, clamp(u.p.w, 0.0, 1.0));

    var best = 1e9;
    var best_index = 0.0;
    for (var i = 0.0; i < 8.0; i += 1.0) {
        if (i >= count) {
            break;
        }
        let angle = i * 2.399963 + t * 0.7;
        let orbit = (0.30 + 0.22 * sin(i * 1.7 + t * 0.6)) * spread;
        let center = vec2<f32>(cos(angle), sin(angle)) * orbit;
        let radius = (0.18 + 0.10 * sin(i * 2.3 - t * 1.1)) * mix(0.7, 1.3, spread);
        let d = length(p - center) - radius;
        if (d < best) {
            best = d;
            best_index = i;
        }
    }

    let inside = 1.0 - smoothstep(-edge, edge, best);
    let rim = exp(-max(best, 0.0) * mix(16.0, 46.0, u.smoothness));

    var color = mix(
        u.c0.rgb,
        u.c1.rgb,
        clamp(best_index / max(count - 1.0, 1.0), 0.0, 1.0),
    );
    color = mix(color, u.c2.rgb, inside * 0.55);
    color += u.c2.rgb * rim * clamp(u.p.w, 0.0, 1.0) * 0.9;

    // Внутренний градиент, чтобы заливка не была плоской.
    let shade = clamp(0.65 + best * 0.6, 0.35, 1.25);
    color *= shade;

    let centered = uv * 2.0 - vec2<f32>(1.0);
    color *= clamp(1.0 - 0.30 * dot(centered, centered), 0.4, 1.0);

    // reserved хранит прозрачность слоя при смешивании.
    return vec4<f32>(color, clamp(u.reserved, 0.0, 1.0));
}
