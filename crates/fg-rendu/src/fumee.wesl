// Fumée des cheminées : un ruban face à l'œil par souche, couché par le vent. Le panache d'un petit foyer monte comme
// x^(2/3) / u sous le vent (loi de Briggs) : droit par calme, couché et long quand ça souffle.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::{view, lights},
    pbr_functions::main_pass_post_lighting_processing,
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};

struct Reglage {
    // xy : direction du vent (x, z de rendu), z : chemin parcouru par l'air (m), w : vitesse (m/s).
    vent: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> reglage: Reglage;

struct Sommet {
    @builtin(instance_index) instance: u32,
    // La bouche de la cheminée.
    @location(0) source: vec3<f32>,
    // x : âge de la bouffée (0 à la sortie, 1 au bout), y : côté du ruban (-1 ou 1).
    @location(2) ruban: vec2<f32>,
    // x : tirage propre à la cheminée.
    @location(3) tirage: vec2<f32>,
}

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) monde: vec3<f32>,
    @location(1) ruban: vec2<f32>,
    // x : place dans le flux d'air (m), y : tirage.
    @location(2) flux: vec2<f32>,
}

// Durée de vie (s) d'une bouffée visible.
const VIE_S: f32 = 12.0;

@vertex
fn vertex(s: Sommet) -> Sortie {
    var out: Sortie;
    let m = mesh_functions::get_world_from_local(s.instance);
    let bouche = (m * vec4<f32>(s.source, 1.0)).xyz;
    let u = max(reglage.vent.w, 0.5);
    let dir = vec3<f32>(reglage.vent.x, 0.0, reglage.vent.y);
    let travers = vec3<f32>(-reglage.vent.y, 0.0, reglage.vent.x);
    let tau = max(s.ruban.x * VIE_S, 0.02);
    let x = u * tau;
    let z = 0.63 * pow(tau, 0.6667) * pow(u, -0.3333);
    let rayon = 0.2 + 0.55 * z + 0.045 * x;
    // La place dans le flux : les bouffées et les ondulations descendent le vent avec l'air.
    let flux = x - reglage.vent.z;
    let phase = s.tirage.x * 6.2831853;
    var centre = bouche + dir * x + vec3<f32>(0.0, z, 0.0);
    centre += travers * ((sin(flux * 0.31 + phase) * 0.8 + sin(flux * 0.83 + phase * 3.0) * 0.35) * rayon);
    centre.y += (sin(flux * 0.47 + phase * 2.0) * 0.45 + sin(flux * 1.21 + phase) * 0.2) * rayon;
    let pente = 0.42 * pow(tau, -0.3333) * pow(u, -0.3333);
    let tangente = normalize(dir * u + vec3<f32>(0.0, pente, 0.0));
    let vers = view.world_position.xyz - centre;
    let brut = cross(tangente, vers);
    let cote = brut / max(length(brut), 1.0e-4);
    let monde = centre + cote * s.ruban.y * rayon;
    out.monde = monde;
    out.ruban = s.ruban;
    out.flux = vec2<f32>(flux, s.tirage.x);
    out.position = position_world_to_clip(monde);
    return out;
}

fn alea(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Bruit dont la période en x (600 mailles) suit la boucle du chemin parcouru par l'air.
fn bruit(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = (i.x % 600.0 + 600.0) % 600.0;
    let b = (a + 1.0) % 600.0;
    return mix(mix(alea(vec2<f32>(a, i.y)), alea(vec2<f32>(b, i.y)), u.x), mix(alea(vec2<f32>(a, i.y + 1.0)), alea(vec2<f32>(b, i.y + 1.0)), u.x), u.y);
}

@fragment
fn fragment(in: Sortie) -> @location(0) vec4<f32> {
    let age = in.ruban.x;
    // Deux tailles de volutes, qui trouent le ruban : une fumée n'a pas de bord régulier.
    let decale = in.flux.y * 37.0;
    let n = bruit(vec2<f32>(in.flux.x * 0.5, in.ruban.y * 1.4 + decale)) * 0.65
        + bruit(vec2<f32>(in.flux.x * 1.5, in.ruban.y * 3.5 - decale)) * 0.35;
    let bord = 1.0 - in.ruban.y * in.ruban.y;
    let loin = 1.0 - smoothstep(1800.0, 2400.0, length(view.world_position.xyz - in.monde));
    let volute = mix(1.0, smoothstep(0.28, 0.72, n) * 1.5, smoothstep(0.0, 0.25, age));
    let a = clamp(bord * smoothstep(0.0, 0.03, age) * pow(1.0 - age, 1.2) * volute * loin, 0.0, 0.8);
    var e = vec3<f32>(100000.0);
    if lights.n_directional_lights > 0u {
        e = lights.directional_lights[0].color.rgb;
    }
    // Gris bleuté clair : la fumée d'un feu de bois sec, qui se détache sur les toits et les champs.
    let couleur = e * vec3<f32>(0.075, 0.08, 0.09) * (0.85 + 0.3 * n) * view.exposure;
    var p = pbr_input_new();
    p.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    p.frag_coord = in.position;
    p.world_position = vec4<f32>(in.monde, 1.0);
    let c = main_pass_post_lighting_processing(p, vec4<f32>(couleur, 1.0));
    return vec4<f32>(c.rgb * a, a);
}
