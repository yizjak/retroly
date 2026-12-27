struct BlurParams {
    bounds: vec4<f32>,
    clip: vec4<f32>,
    corner_radii: vec4<f32>,
    sample_origin: vec2<f32>,
    source_size: vec2<f32>,
    texture_size: vec2<f32>,
    direction: vec2<f32>,
    viewport: vec2<f32>,
    sigma: f32,
    factor: f32,
    opacity: f32,
    premultiplied: u32,
    pad: vec2<f32>,
}

@group(0) @binding(0) var<uniform> blur: BlurParams;
@group(1) @binding(0) var blur_source: texture_2d<f32>;
@group(1) @binding(1) var blur_sampler: sampler;

struct BlurVarying {
    @builtin(position) position: vec4<f32>,
}

struct CompositeVarying {
    @builtin(position) position: vec4<f32>,
}

@vertex
fn vs_blur_fullscreen(@builtin(vertex_index) vertex_id: u32) -> BlurVarying {
    let uv = vec2<f32>(f32((vertex_id << 1u) & 2u), f32(vertex_id & 2u));
    var out: BlurVarying;
    out.position = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    return out;
}

fn blur_load(position: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(blur.source_size) - vec2<i32>(1, 1);
    let clamped = clamp(position, vec2<i32>(0, 0), last);
    return textureLoad(blur_source, clamped, 0);
}

@fragment
fn fs_blur_downsample(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let factor = max(i32(blur.factor), 1);
    let origin = vec2<i32>(floor(position.xy)) * factor;
    var sum = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    for (var y = 0; y < factor; y = y + 1) {
        for (var x = 0; x < factor; x = x + 1) {
            sum = sum + blur_load(origin + vec2<i32>(x, y));
        }
    }
    return sum / f32(factor * factor);
}

@fragment
fn fs_blur_gaussian(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let center = vec2<i32>(floor(position.xy));
    let sigma = blur.sigma;
    if (sigma <= 0.0) {
        return blur_load(center);
    }
    let radius = min(i32(ceil(sigma * 3.0)), 48);
    let stride = vec2<i32>(blur.direction);
    let falloff = -0.5 / (sigma * sigma);
    var sum = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var weight_sum = 0.0;
    for (var offset = -radius; offset <= radius; offset = offset + 1) {
        let d = f32(offset);
        let weight = exp(d * d * falloff);
        sum = sum + blur_load(center + stride * offset) * weight;
        weight_sum = weight_sum + weight;
    }
    return sum / weight_sum;
}

@vertex
fn vs_blur_composite(@builtin(vertex_index) vertex_id: u32) -> CompositeVarying {
    let top_left = max(blur.bounds.xy, blur.clip.xy);
    let bottom_right = min(blur.bounds.xy + blur.bounds.zw, blur.clip.xy + blur.clip.zw);
    let size = max(bottom_right - top_left, vec2<f32>(0.0, 0.0));
    let unit = vec2<f32>(f32(vertex_id & 1u), 0.5 * f32(vertex_id & 2u));
    let device = top_left + unit * size;
    let ndc = device / blur.viewport * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    var out: CompositeVarying;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    return out;
}

fn blur_bounds_sdf(position: vec2<f32>) -> f32 {
    let half_size = blur.bounds.zw * 0.5;
    let center_to_point = position - (blur.bounds.xy + half_size);
    var radius: f32;
    if (center_to_point.x < 0.0) {
        radius = select(blur.corner_radii.w, blur.corner_radii.x, center_to_point.y < 0.0);
    } else {
        radius = select(blur.corner_radii.z, blur.corner_radii.y, center_to_point.y < 0.0);
    }
    let corner_center_to_point = abs(center_to_point) - half_size + vec2<f32>(radius);
    if (radius == 0.0) {
        return max(corner_center_to_point.x, corner_center_to_point.y);
    }
    let outside = length(max(vec2<f32>(0.0, 0.0), corner_center_to_point));
    let inside = min(0.0, max(corner_center_to_point.x, corner_center_to_point.y));
    return outside + inside - radius;
}

@fragment
fn fs_blur_composite(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let coverage = saturate(0.5 - blur_bounds_sdf(position.xy));
    let alpha = coverage * blur.opacity;
    if (alpha <= 0.0) {
        discard;
    }
    let texel = (position.xy - blur.sample_origin) / blur.factor;
    let clamped = clamp(
        texel,
        vec2<f32>(0.5, 0.5),
        blur.source_size - vec2<f32>(0.5, 0.5),
    );
    let color = textureSampleLevel(blur_source, blur_sampler, clamped / blur.texture_size, 0.0);
    let multiplier = select(1.0, alpha, blur.premultiplied != 0u);
    return vec4<f32>(color.rgb * multiplier, alpha);
}
