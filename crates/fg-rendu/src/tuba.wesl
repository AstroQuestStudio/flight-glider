// Tube de condensation d'une tornade : voile gris parcouru de stries qui tournent et montent.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::{view, lights, globals},
    pbr_functions::main_pass_post_lighting_processing,
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};

struct Reglage {
    valeurs: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> reglage: Reglage;

struct Sommet {
    @builtin(instance_index) instance: u32,
    @location(0) place: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) monde: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

@vertex
fn vertex(s: Sommet) -> Sortie {
    var out: Sortie;
    let m = mesh_functions::get_world_from_local(s.instance);
    let monde = (m * vec4<f32>(s.place, 1.0)).xyz;
    out.monde = monde;
    out.normale = s.normale;
    out.uv = s.uv;
    out.position = position_world_to_clip(monde);
    return out;
}

fn alea(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Bruit périodique en x (le tube se referme sans couture).
fn bruit(p: vec2<f32>, tour: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = (i.x % tour + tour) % tour;
    let b = (a + 1.0) % tour;
    return mix(mix(alea(vec2<f32>(a, i.y)), alea(vec2<f32>(b, i.y)), u.x), mix(alea(vec2<f32>(a, i.y + 1.0)), alea(vec2<f32>(b, i.y + 1.0)), u.x), u.y);
}

// Tourbillon de poussière : terre claire, dense au pied, qui se dissipe en montant.
fn poussiere(in: Sortie) -> vec4<f32> {
    let t = globals.time;
    let spire = in.uv.x - t * 0.6 + in.uv.y * 2.2;
    let n = bruit(vec2<f32>(spire * 7.0, in.uv.y * 18.0 - t * 2.5), 7.0) * 0.6
        + bruit(vec2<f32>(spire * 23.0, in.uv.y * 55.0 - t * 6.0), 23.0) * 0.4;
    // Bouffées qui montent : la colonne n'est jamais pleine.
    let bouffee = bruit(vec2<f32>(spire * 3.0, in.uv.y * 7.0 - t * 0.9), 3.0);
    let vers = normalize(view.world_position.xyz - in.monde);
    let face = abs(dot(normalize(vec3<f32>(in.normale.x, 0.0, in.normale.z)), vers));
    let pied = 1.0 - smoothstep(0.015, 0.14, in.uv.y);
    let densite = mix(0.42, 0.85, pied) * (1.0 - smoothstep(0.3, 1.0, in.uv.y + (n - 0.5) * 0.4)) * mix(0.35 + 1.3 * bouffee, 1.0, pied);
    let a = clamp(smoothstep(0.1, 0.8, face + (n - 0.5) * 1.3) * densite * (0.3 + 1.4 * n), 0.0, 0.85);
    var e = vec3<f32>(100000.0);
    if lights.n_directional_lights > 0u {
        e = lights.directional_lights[0].color.rgb;
    }
    let couleur = e * vec3<f32>(0.085, 0.058, 0.034) * (0.75 + 0.5 * n) * view.exposure;
    var p = pbr_input_new();
    p.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    p.frag_coord = in.position;
    p.world_position = vec4<f32>(in.monde, 1.0);
    let c = main_pass_post_lighting_processing(p, vec4<f32>(couleur, 1.0));
    return vec4<f32>(c.rgb * a, a);
}

@fragment
fn fragment(in: Sortie) -> @location(0) vec4<f32> {
    if reglage.valeurs.x > 0.5 {
        return poussiere(in);
    }
    let t = globals.time;
    let spire = in.uv.x - t * 0.35 + in.uv.y * 1.3;
    let n = bruit(vec2<f32>(spire * 9.0, in.uv.y * 14.0 - t * 0.8), 9.0) * 0.6
        + bruit(vec2<f32>(spire * 27.0, in.uv.y * 40.0 - t * 2.0), 27.0) * 0.4;
    let vers = normalize(view.world_position.xyz - in.monde);
    let face = abs(dot(normalize(vec3<f32>(in.normale.x, 0.0, in.normale.z)), vers));
    // Bords fondus et déchiquetés, pied qui s'effiloche.
    let a = clamp(smoothstep(0.0, 0.55, face + (n - 0.5) * 0.7) * (0.72 + 0.4 * n), 0.0, 1.0) * smoothstep(0.0, 0.06, in.uv.y + 0.03 * n)
        * (1.0 - smoothstep(0.82, 1.0, in.uv.y));
    var e = vec3<f32>(100000.0);
    var soleil = vec3<f32>(0.3, 0.8, 0.4);
    if lights.n_directional_lights > 0u {
        e = lights.directional_lights[0].color.rgb;
        soleil = lights.directional_lights[0].direction_to_light;
    }
    let jour = max(dot(in.normale, soleil) * 0.5 + 0.5, 0.0);
    // Poussière brunâtre au pied, gris du nuage en haut.
    let gris = mix(vec3<f32>(0.065, 0.058, 0.05), vec3<f32>(0.04, 0.045, 0.055), smoothstep(0.0, 0.5, in.uv.y));
    let couleur = e * gris * (0.35 + 0.65 * jour) * (0.7 + 0.6 * n) * view.exposure;
    var p = pbr_input_new();
    p.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    p.frag_coord = in.position;
    p.world_position = vec4<f32>(in.monde, 1.0);
    let c = main_pass_post_lighting_processing(p, vec4<f32>(couleur, 1.0));
    return vec4<f32>(c.rgb * a, a);
}
