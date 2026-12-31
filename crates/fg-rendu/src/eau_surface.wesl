// Surface de l'eau : vagues (pente du plan d'eau calculée par quatre sinusoïdes qui avancent), ciel réfléchi (même dégradé que le
// dôme de `sky.rs`, pondéré par Fresnel) et reflet du soleil. Aucune texture, aucune carte d'environnement. La photo aérienne
// reste visible dessous (l'eau est translucide). Les vagues dont la longueur d'onde approche la taille d'un pixel sont éteintes
// (pas de scintillement). Les constantes des vagues sont celles de `eau_surface.rs::tests::wave_gradient` (testées).
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::mesh_view_bindings::view;

struct Water {
    // x : temps (s), y : pente des vagues (1 nominale, 0 eau plate), z : force du reflet (0 = ancien rendu),
    // w : angle (rad) vers où souffle le vent, dans le plan (est, nord).
    params: vec4<f32>,
    // xy : origine de rendu en repère local (m, est puis nord), ramenée modulo 8192 ; z : force du vent (0 à 1).
    origin: vec4<f32>,
    // xyz : direction du soleil (repère de rendu : x est, y haut, z sud) ; w : 1 s'il est au-dessus de l'horizon, sinon 0.
    sun: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: Water;

// Gradient (pente est, pente nord) d'une onde plane : direction `angle`, longueur d'onde `wl` (m), pente maximale `slope`,
// vitesse de phase `speed` (m/s). Éteinte quand un pixel (`fw` m) approche le tiers de sa longueur d'onde.
fn wave(p: vec2<f32>, t: f32, angle: f32, wl: f32, slope: f32, speed: f32, fw: f32) -> vec2<f32> {
    let d = vec2<f32>(cos(angle), sin(angle));
    let k = 6.2831853 / wl;
    let w = clamp(1.0 - fw / wl * 3.0, 0.0, 1.0);
    return d * slope * w * cos(k * (dot(d, p) - speed * t));
}

fn wave_gradient(p: vec2<f32>, t: f32, fw: f32) -> vec2<f32> {
    var g = vec2<f32>(0.0);
    let vent = water.params.w;
    g += wave(p, t, vent + 0.15, 3.1, 0.040, 1.1, fw);
    g += wave(p, t, vent - 0.55, 1.7, 0.030, 0.8, fw);
    g += wave(p, t, vent + 0.75, 0.9, 0.020, 0.6, fw);
    g += wave(p, t, vent - 0.2, 0.5, 0.010, 0.5, fw);
    return g;
}

// Couleur du ciel (linéaire) dans la direction `d`, mêmes teintes que `sky.rs::sky_color` (sRGB → linéaire par la puissance 2,2).
fn sky(d: vec3<f32>, sun: vec3<f32>, sun_up: f32) -> vec3<f32> {
    let horizon = vec3<f32>(0.70, 0.80, 0.92);
    let mid = vec3<f32>(0.38, 0.60, 0.90);
    let zenith = vec3<f32>(0.15, 0.34, 0.76);
    let e = max(d.y, 0.0);
    let base = mix(mix(horizon, mid, sqrt(e / 0.22)), zenith, sqrt(max((e - 0.2) / 0.8, 0.0)));
    let c = clamp(dot(d, sun), -1.0, 1.0);
    let glow = (exp(-(1.0 - c) * 60.0) * 0.55 + exp(-(1.0 - c) * 6.0) * 0.12) * sun_up;
    let col = mix(base, vec3<f32>(1.0, 0.96, 0.85), min(glow, 0.95));
    return pow(col, vec3<f32>(2.2));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    var out: FragmentOutput;

    // Réglage « eau simple » : rendu d'origine (éclairage standard, aucune vague ni reflet).
    if water.params.y <= 0.0 && water.params.z <= 0.0 {
        out.color = apply_pbr_lighting(pbr_input);
        out.color = main_pass_post_lighting_processing(pbr_input, out.color);
        return out;
    }

    let base = pbr_input.material.base_color;
    let world = in.world_position.xyz;
    let to_eye = view.world_position - world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1.0e-4);
    let p = vec2<f32>(world.x + water.origin.x, -world.z + water.origin.y);
    let fw = max(length(fwidth(p)), 1.0e-4);

    // Normale perturbée : pente (est, nord) + rides capillaires haute fréquence, fondues avec la distance.
    let far = 1.0 - smoothstep(300.0, 1500.0, dist);
    let capillary = wave(p, water.params.x, 5.4, 0.28, 0.008, 0.35, fw)
        + wave(p, water.params.x, 0.95, 0.19, 0.006, 0.28, fw);
    // Par calme l'eau fait miroir ; le vent la ride et la creuse (NON VÉRIFIÉ : réglage).
    let houle = water.params.y * (0.3 + 1.6 * water.origin.z);
    let g = (wave_gradient(p, water.params.x, fw) + capillary) * houle * far;
    let n = normalize(vec3<f32>(-g.x, 1.0, g.y));

    var r = reflect(-v, n);
    r.y = max(r.y, 0.0);
    let sun = water.sun.xyz;
    let up = water.sun.w;
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    let k = clamp(fresnel * water.params.z, 0.0, 1.0);

    // Eau profonde teintée émeraude/bleu alpin + variation hauts-fonds + reflet du ciel et scintillement solaire.
    let daylight = 0.35 + 0.65 * clamp(sun.y * 2.0, 0.0, 1.0);
    let emerald = vec3<f32>(0.018, 0.092, 0.135);
    let shallow = mix(base.rgb, vec3<f32>(0.09, 0.24, 0.26), 0.25);
    let deep_tint = mix(shallow, emerald, smoothstep(0.02, 0.65, fresnel + (1.0 - daylight) * 0.25));
    let sun_tint = mix(vec3<f32>(1.0, 0.76, 0.50), vec3<f32>(1.0, 0.97, 0.88), clamp(sun.y * 3.0, 0.0, 1.0));
    var rgb = mix(deep_tint * daylight, sky(r, sun, up), k);
    let c = max(dot(r, sun), 0.0);
    let glint = (pow(c, 840.0) * 8.2 + pow(c, 48.0) * 0.32) * up * water.params.z;
    rgb += sun_tint * glint;
    let alpha = clamp(base.a + k * 0.58 + glint * 0.5, 0.0, 1.0);

    out.color = vec4<f32>(rgb, alpha);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
