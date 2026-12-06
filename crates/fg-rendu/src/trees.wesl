// Forêts 3D : balancement au vent en vertex shader, textures de canopée feuillus/conifères,
// cartes de feuillage croisées avec découpe organique et fondu progressif anti pop-in.
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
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

@vertex
fn vertex(vertex_no_morph: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_no_morph, vertex_no_morph.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);

    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_no_morph.instance_index,
    );

    var world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );

    // Balancement au vent sur le feuillage (uv.x >= -0.5) selon la hauteur locale au-dessus du pied.
    if vertex.uv.x >= -0.5 {
        let t = tree_uni.wind_info.x;
        let phase = world_position.x * 0.13 + world_position.z * 0.17;
        let wind_mag = clamp(length(tree_uni.wind_info.yz) * 0.032, 0.07, 0.42);
        let sway = (sin(t * 1.45 + phase) + 0.45 * sin(t * 2.7 + phase * 1.7)) * wind_mag;
        let height_factor = clamp(vertex.uv.y, 0.15, 1.0);
        world_position.x += sway * height_factor;
        world_position.z += 0.6 * cos(t * 1.15 + phase * 0.9) * wind_mag * height_factor;
    }

    out.world_position = world_position;
    out.position = position_world_to_clip(world_position.xyz);
    out.uv = vertex.uv;
    out.color = vertex.color;

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_no_morph.instance_index;

    return out;
}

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
        let modulated = select(
            in.color.rgb,
            in.color.rgb * tex_col * 1.45,
            has_tex > 0.5,
        );
        pbr_input.material.base_color = vec4<f32>(modulated, 1.0);
    }

    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
