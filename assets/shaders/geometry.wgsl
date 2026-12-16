//! Генератор «геометрия»: калейдоскопическая решётка из секторов и колец.
//!
//! `p` = [симметрия, кольца, вращение, вес линий], `q.x` = свечение.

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

const TAU: f32 = 6.28318530718;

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
    var p = vec2<f32>((uv.x - 0.5) * aspect, 0.5 - uv.y) * 2.4;

    let t = u.time * u.p.z;
    let spin = t * 0.35 + fract(u.seed * 0.013) * TAU;
    let cs = cos(spin);
    let sn = sin(spin);
    p = vec2<f32>(p.x * cs - p.y * sn, p.x * sn + p.y * cs);

    let symmetry = max(u.p.x, 2.0);
    let sector = TAU / symmetry;
    let angle = atan2(p.y, p.x);
    let folded = (fract(angle / sector + 0.5) - 0.5) * sector;
    let radius = length(p);
    let q = vec2<f32>(cos(folded), sin(folded)) * radius;

    let rings = max(u.p.y, 1.0);
    let drift = q * rings + vec2<f32>(t * 0.12, -t * 0.09);
    let cells = fract(drift);
    let edge = mix(0.012, 0.085, u.smoothness) + u.p.w * 0.03;
    let d = min(min(cells.x, 1.0 - cells.x), min(cells.y, 1.0 - cells.y));
    let line = 1.0 - smoothstep(0.0, edge, d);

    let pulse = 0.5 + 0.5 * sin(radius * 7.0 - t * 1.6);
    var color = mix(
        u.c0.rgb,
        u.c1.rgb,
        clamp(radius * 0.7 + pulse * 0.25, 0.0, 1.0),
    );
    color = mix(color, u.c2.rgb, line * clamp(u.q.x, 0.0, 1.0));

    // Гладкость: расширяем цветовой переход, чтобы линии не были резкими.
    let wash = mix(u.c0.rgb, u.c1.rgb, 0.55);
    color = mix(color, wash, u.smoothness * 0.30);

    let centered = uv * 2.0 - vec2<f32>(1.0);
    color *= clamp(1.0 - 0.28 * dot(centered, centered), 0.45, 1.0);

    // reserved хранит прозрачность слоя при смешивании.
    return vec4<f32>(color, clamp(u.reserved, 0.0, 1.0));
}
