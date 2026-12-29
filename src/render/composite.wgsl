// Paints the finished stage at its slot in the window.
struct Place { rect: vec4<f32>, viewport: vec2<f32>, encoded: f32, pad: f32 }
var<immediate> place: Place;
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;

struct Varying { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Varying {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let at = (place.rect.xy + corner * place.rect.zw) / place.viewport * 2.0 - 1.0;
    return Varying(vec4<f32>(at.x, -at.y, 0.0, 1.0), corner);
}

@fragment
fn fs(in: Varying) -> @location(0) vec4<f32> {
    // Premultiplied and sRGB-encoded; a linear frame's target encodes on write.
    let c = textureSample(image, filtering, in.uv);
    let linear = pow(c.rgb / max(c.a, 1e-4), vec3<f32>(2.2)) * c.a;
    return vec4<f32>(select(linear, c.rgb, place.encoded > 0.5), c.a);
}
