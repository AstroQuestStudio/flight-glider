// Arbres proches : maillage instancié à cartes de feuillage. La teinte de chaque arbre vient de l'étiquette du maillage
// (`MeshTag`), la cime se balance avec le vent, et l'arbre s'efface par tramage au profit de son imposteur.
import fg_rendu::eclairage_mat::eclairer_mat;
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{view, lights, globals},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK,
};

struct Foret {
    vent: vec4<f32>,
    portee: vec4<f32>,
    // Carte des ombres de nuages : xy centre (x, z), z : 1 / côté, w : force.
    ombre: vec4<f32>,
    // xyz : origine du rendu, pour retrouver la place du pied dans le monde.
    origine: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> foret: Foret;
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var ombre_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var ombre_smp: sampler;

// Ombre des nuages réels (voir `ombres.rs`) : part de lumière qui reste au point `monde`.
fn ombre_nuages(monde: vec3<f32>, reglage: vec4<f32>) -> f32 {
    let uv = (monde.xz - reglage.xy) * reglage.z + vec2<f32>(0.5);
    if reglage.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    return 1.0 - reglage.w * textureSampleLevel(ombre_tex, ombre_smp, uv, 0.0).r;
}

@vertex
fn vertex(vertex_no_morph: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_no_morph, vertex_no_morph.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_no_morph.instance_index);
    var monde = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    // Balancement : nul au pied, croissant vers la cime.
    let hauteur = length(world_from_local[1].xyz);
    // Phase prise sur la place dans le monde : les vagues de vent ne sautent pas quand le repère de rendu se recentre.
    let pied = world_from_local[3].xyz + foret.origine.xyz;
    let phase = pied.x * 0.11 + pied.z * 0.17;
    let k = 0.0016 * hauteur * vertex.position.y * vertex.position.y;
    monde.x += foret.vent.x * k * sin(foret.vent.z * 1.3 + phase + vertex.position.x * 4.0);
    monde.z += foret.vent.y * k * sin(foret.vent.z * 1.1 + phase * 1.3 + vertex.position.z * 4.0);
    out.world_position = monde;
    out.position = position_world_to_clip(monde.xyz);

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;

    let tag = mesh_functions::get_tag(vertex_no_morph.instance_index);
    let teinte = vec3<f32>(f32(tag & 255u), f32((tag >> 8u) & 255u), f32((tag >> 16u) & 255u)) / 127.5;
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_no_morph.instance_index,
    );

    // Albédo d'un feuillage réel : plus sombre et plus froid que la carte de couleur. Le bois (alpha nul) garde la
    // couleur de son écorce : il ne prend que la clarté de l'arbre, et un sous-bois bien moins marqué.
    let feuille = vertex.color.a > 0.5;
    let clarte = vec3<f32>(clamp(dot(teinte, vec3<f32>(0.3333)), 0.85, 1.2));
    let albedo = select(clarte, teinte * vec3<f32>(0.50, 0.57, 0.66), feuille);
    // Même ombre de sous-bois que l'imposteur pour le feuillage.
    let ombre = mix(select(0.85, 0.45, feuille), 1.1, smoothstep(0.0, 0.9, vertex.position.y));
    out.color = vec4<f32>(vertex.color.rgb * albedo * ombre, 1.0);

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_no_morph.instance_index;

    return out;
}

// Passage du maillage à l'imposteur : chaque arbre a son propre point de bascule dans la bande, avec un fondu de 6 m
// seulement. Tramer toute la bande à la fois laissait un grain visible sur la moitié des arbres proches, même avec
// l'anticrénelage temporel. Sans lui (biais de mip nul), la bascule est nette. Ces fonctions sont les mêmes dans les deux
// programmes, qui sont complémentaires.
const FONDU: f32 = 6.0;

// Nombre propre à l'arbre, dans [0, 1[, tiré de sa graine (un octet, voir `foret_view::graine`) : il ne dépend pas du
// repère de rendu, et les deux programmes obtiennent exactement la même valeur.
fn alea_arbre(graine: u32) -> f32 {
    return f32(graine) / 256.0;
}

// Trame d'écran à gradient entrelacé, qui glisse à chaque image pour que le lissage temporel la fonde.
fn trame(pixel: vec2<f32>) -> f32 {
    let p = floor(pixel) + f32(globals.frame_count % 16u) * 5.588238;
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// Ce pixel revient-il à l'imposteur ?
fn a_l_imposteur(dist: f32, pixel: vec2<f32>, alea: f32) -> bool {
    let debut = foret.portee.x - foret.portee.y + alea * (foret.portee.y - FONDU);
    let t = clamp((dist - debut) / FONDU, 0.0, 1.0);
    return t > select(0.5, trame(pixel), view.mip_bias < 0.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(in, is_front);
    p.material.base_color = alpha_discard(p.material.flags, p.material.alpha_cutoff, p.material.base_color);

    // Complément exact de l'imposteur (même distance, même tirage).
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    {
        let pied = mesh_functions::get_world_from_local(in.instance_index)[3].xyz;
        let dist = length(view.world_position.xyz - pied);
        let alea = alea_arbre(mesh_functions::get_tag(in.instance_index) >> 24u);
        if a_l_imposteur(dist, in.position.xy, alea) {
            discard;
        }
    }

    // Lumière traversant le feuillage à contre-jour (pas le bois : seul le matériau du feuillage est double face).
    if lights.n_directional_lights > 0u && p.material.alpha_cutoff > 0.0 && (p.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK) != 0u {
        let soleil = lights.directional_lights[0].direction_to_light;
        let contre = pow(clamp(dot(-p.V, soleil), 0.0, 1.0), 3.0);
        let envers = clamp(0.5 - 0.5 * dot(p.N, soleil), 0.0, 1.0);
        let traverse = lights.directional_lights[0].color.rgb * (0.085 * contre + 0.018 * envers);
        p.material.emissive = vec4<f32>(p.material.base_color.rgb * vec3<f32>(1.15, 1.25, 0.55) * traverse, 1.0);
    }
    var out: FragmentOutput;
    out.color = eclairer_mat(p);
    out.color = vec4<f32>(out.color.rgb * ombre_nuages(p.world_position.xyz, foret.ombre), out.color.a);
    out.color = main_pass_post_lighting_processing(p, out.color);
    return out;
}
