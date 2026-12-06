// Forêts 3D : textures de canopée feuillus/conifères, cartes de feuillage croisées
// avec découpe organique et fondu progressif anti pop-in.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct TreeUniforms {
    // xyz : position caméra monde rendu, w : rayon maximal d'affichage (m).
    cam_fade: vec4<f32>,
    // x : temps (s), yz : vent (m/s), w : largeur de la bande de fondu (m).
    wind_info: vec4<f32>,
    // x : texture feuillus présente, y : texture conifères présente.
    flags: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tree_uni: TreeUniforms;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var feuillus_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var tree_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var coniferes_tex: texture_2d<f32>;

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    // Fondu progressif anti pop-in par tramage stochastique à l'approche du rayon maximal.
    let dist = length(in.world_position.xz - tree_uni.cam_fade.xz);
    let band = max(tree_uni.wind_info.w, 1.0);
    let fade = clamp((tree_uni.cam_fade.w - dist) / band, 0.0, 1.0);
    if fade < 0.999 {
        let dither = fract(sin(dot(in.position.xy, vec2<f32>(12.9898, 78.233))) * 43758.5453);
        if fade <= dither {
            discard;
        }
    }

    let uv_local = fract(in.uv);
    // Échantillonnage en flot de contrôle uniforme des deux canopées.
    let feuillus_s = textureSample(feuillus_tex, tree_smp, uv_local);
    let coniferes_s = textureSample(coniferes_tex, tree_smp, uv_local);

    var pbr_input = pbr_input_from_standard_material(in, is_front);

    // Cartes 2D croisées (uv.x >= 3.5) : découpe organique de silhouette feuillue.
    if in.uv.x >= 3.5 {
        let centered = uv_local - vec2<f32>(0.5, 0.50);
        let wobble = 0.07 * sin(uv_local.x * 19.0 + uv_local.y * 13.0)
            + 0.05 * cos(uv_local.y * 23.0 - uv_local.x * 11.0);
        if length(centered) + wobble > 0.47 {
            discard;
        }
    }

    if in.uv.x < -0.5 {
        // Tronc : conserve la couleur d'écorce des sommets.
        pbr_input.material.base_color = vec4<f32>(in.color.rgb, 1.0);
    } else {
        let is_conif = (in.uv.x >= 1.5 && in.uv.x < 3.5) || (in.uv.x >= 5.5);
        let tex_col = select(feuillus_s.rgb, coniferes_s.rgb, is_conif);
        let has_tex = select(tree_uni.flags.x, tree_uni.flags.y, is_conif);
        // Normalise la teinte des sommets (évite de multiplier deux valeurs sombres -> arbres noirs).
        let max_c = max(max(in.color.r, in.color.g), max(in.color.b, 0.05));
        let tint = in.color.rgb / max_c;
        let base_green = select(
            max(in.color.rgb * 0.85, vec3<f32>(0.05, 0.10, 0.03)),
            clamp(tex_col * mix(vec3<f32>(0.65), tint, 0.55) * 1.45, vec3<f32>(0.03, 0.06, 0.02), vec3<f32>(0.20, 0.30, 0.14)),
            has_tex > 0.5,
        );
        pbr_input.material.base_color = vec4<f32>(base_green, 1.0);
        pbr_input.material.perceptual_roughness = 0.90;
        pbr_input.material.reflectance = vec3<f32>(0.03);
        // Diffusion douce du feuillage sous le ciel pour éviter les silhouettes noires de près.
        let sky_bounce = 0.14 + 0.12 * max(in.world_normal.y, 0.0);
        pbr_input.material.emissive = vec4<f32>(
            pbr_input.material.emissive.rgb + base_green * sky_bounce,
            pbr_input.material.emissive.a,
        );
    }

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
