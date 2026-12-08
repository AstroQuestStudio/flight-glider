import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct GlassPanelUniform {
    tint: vec4<f32>,
    rim: vec4<f32>,
    // x = hover (0..1), y = elapsed_s, z = accent (0..1), w = pulse (0..1)
    state: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> panel: GlassPanelUniform;

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let half_sz = max(in.size * 0.5, vec2<f32>(1.0));
    let px_pos = (in.uv - vec2<f32>(0.5)) * in.size;
    let radius = clamp(in.border_radius_x.x, 0.0, min(half_sz.x, half_sz.y));
    let d = sd_rounded_box(px_pos, half_sz - vec2<f32>(0.5), radius);
    let aa = 1.0 - smoothstep(-0.75, 0.75, d);
    if aa <= 0.001 {
        discard;
    }

    let hover = clamp(panel.state.x, 0.0, 1.0);
    let accent = clamp(panel.state.z, 0.0, 1.0);
    let pulse = panel.state.w;

    // Frosted vertical gradient + subtle diagonal specular sheen.
    let v_grad = mix(1.06, 0.86, in.uv.y);
    let diag = in.uv.x * 0.65 + in.uv.y * 0.35;
    let sweep = exp(-pow((diag - 0.18 - 0.65 * hover) * 4.5, 2.0)) * (0.04 + 0.14 * hover);
    let top_spec = exp(-max(in.uv.y * in.size.y, 0.0) * 0.12) * (0.06 + 0.07 * hover);

    // Fine luminous edge border + hover halo.
    let rim_band = 1.0 - smoothstep(0.0, 1.8, abs(d));
    let base_rgb = panel.tint.rgb * v_grad + vec3<f32>(sweep + top_spec);
    let accent_boost = vec3<f32>(0.10, 0.06, 0.01) * accent * (0.4 + 0.6 * pulse);
    let rim_mix = rim_band * (0.35 + 0.65 * max(hover, accent));
    let final_rgb = mix(base_rgb + accent_boost, panel.rim.rgb, rim_mix * 0.72);
    let alpha = clamp((panel.tint.a + 0.14 * hover + 0.18 * rim_band) * aa, 0.0, 0.98);

    return vec4<f32>(final_rgb, alpha);
}
