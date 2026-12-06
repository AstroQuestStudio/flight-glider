// Ciel atmosphérique Rayleigh + Mie + couche de cirrus haute altitude.
// Se fond exactement dans `fog_color` à l'horizon pour éviter toute ligne dure avec le terrain lointain.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct SkyParams {
    // xyz : direction vers le soleil (unitaire) ; w : temps écoulé (s).
    sun: vec4<f32>,
    // rgb : couleur linéaire du brouillard d'horizon ; a : hauteur du soleil (sin).
    fog_color: vec4<f32>,
    // x : opacité des cirrus (0..1), y : échelle UV, z : vitesse de dérive, w : intensité solaire.
    cirrus: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: SkyParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var cirrus_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var cirrus_smp: sampler;

fn phase_mie(cos_t: f32, g: f32) -> f32 {
    let g2 = g * g;
    let denom = max(1.0 + g2 - 2.0 * g * cos_t, 0.001);
    return (1.0 - g2) / (4.0 * 3.14159265 * pow(denom, 1.5));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position.xyz);
    let sun_dir = normalize(params.sun.xyz);
    let y = max(dir.y, 0.0);
    let sun_elev = clamp(sun_dir.y, 0.0, 1.0);
    let cos_t = clamp(dot(dir, sun_dir), -1.0, 1.0);

    // Rayleigh : bleu profond au zénith, diffusion plus claire et chaude vers l'horizon.
    let zenith_col = mix(vec3<f32>(0.07, 0.16, 0.42), vec3<f32>(0.08, 0.25, 0.64), smoothstep(0.05, 0.45, sun_elev));
    let horizon_ray = mix(vec3<f32>(0.58, 0.56, 0.58), vec3<f32>(0.44, 0.63, 0.88), smoothstep(0.05, 0.40, sun_elev));
    let ray_t = pow(1.0 - y, 2.8);
    var col = mix(zenith_col, horizon_ray, ray_t);

    // Teinte dorée / crépusculaire quand le soleil est bas sur l'horizon.
    let low_sun = pow(1.0 - sun_elev, 3.0);
    let sun_side = pow(max(cos_t * 0.5 + 0.5, 0.0), 2.2);
    col += vec3<f32>(0.55, 0.26, 0.08) * low_sun * sun_side * pow(1.0 - y, 1.8);

    // Diffusion de Mie (auréole solaire) + disque solaire.
    let mie = phase_mie(cos_t, 0.78);
    let mie_col = mix(vec3<f32>(1.0, 0.68, 0.40), vec3<f32>(1.0, 0.96, 0.88), smoothstep(0.05, 0.35, sun_elev));
    col += mie_col * mie * 0.055 * params.cirrus.w;

    // Disque solaire adouci.
    let sun_disc = smoothstep(0.99965, 0.99993, cos_t);
    col += mie_col * sun_disc * 4.5 * params.cirrus.w;

    // Couche de cirrus + bancs d'altocumulus haute altitude (projection planaire au-dessus de l'horizon).
    if dir.y > 0.015 && params.cirrus.x > 0.001 {
        let uv_plane = dir.xz / (dir.y + 0.14);
        let t = params.sun.w * params.cirrus.z;
        let uv1 = uv_plane * params.cirrus.y + vec2<f32>(t * 0.0035, t * 0.0015);
        let uv2 = uv_plane * (params.cirrus.y * 0.47) + vec2<f32>(-t * 0.0018, t * 0.0024);
        let c1 = textureSample(cirrus_tex, cirrus_smp, uv1).r;
        let c2 = textureSample(cirrus_tex, cirrus_smp, uv2).r;
        let wisp = clamp(c1 * 0.68 + c2 * 0.45 - 0.18, 0.0, 1.0);
        // Bancs d'altocumulus ondulés (fréquence moyenne + ombrage doux).
        let uv_alto = uv_plane * (params.cirrus.y * 1.45) + vec2<f32>(t * 0.0048, -t * 0.0012);
        let alto_raw = textureSample(cirrus_tex, cirrus_smp, uv_alto).g;
        let alto_band = smoothstep(0.46, 0.78, alto_raw * (0.65 + 0.35 * c2));
        let fade = smoothstep(0.015, 0.22, dir.y) * params.cirrus.x;
        let cirrus_lit = mix(vec3<f32>(0.85, 0.89, 0.96), vec3<f32>(1.0, 0.95, 0.88), low_sun * 0.7 + sun_side * 0.3);
        let alto_lit = mix(vec3<f32>(0.62, 0.70, 0.82), vec3<f32>(0.98, 0.94, 0.89), 0.35 + 0.65 * sun_side);
        col = mix(col, cirrus_lit, wisp * fade * 0.52);
        col = mix(col, alto_lit, alto_band * fade * 0.34);
    }

    // Fondu exact dans la couleur du brouillard à l'horizon et sous l'horizon.
    let fog_blend = smoothstep(0.14, -0.02, dir.y);
    col = mix(col, params.fog_color.rgb, fog_blend);

    return vec4<f32>(col, 1.0);
}
