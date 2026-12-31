// Fumée des cheminées : un chapelet de bouffées face à l'œil par souche, couché par le vent. Le panache d'un petit foyer
// monte comme x^(2/3) / u sous le vent (loi de Briggs) : droit par calme, couché et long quand ça souffle.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::{view, lights},
    pbr_functions::main_pass_post_lighting_processing,
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};

struct Reglage {
    // xy : direction du vent (x, z de rendu), z : chemin parcouru par l'air (m, en boucle de 1200 m), w : vitesse (m/s).
    vent: vec4<f32>,
    // x : temps (s, en boucle de 1200 s).
    temps: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> reglage: Reglage;

struct Sommet {
    @builtin(instance_index) instance: u32,
    // La bouche de la cheminée.
    @location(0) source: vec3<f32>,
    // Coin de la bouffée : x le long du panache, y en travers (-1 ou 1).
    @location(2) coin: vec2<f32>,
    // x : tirage propre à la cheminée, y : rang de la bouffée dans le chapelet.
    @location(3) tirage: vec2<f32>,
}

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) monde: vec3<f32>,
    @location(1) coin: vec2<f32>,
    // x : âge (0 à la sortie, 1 au bout), y : tirage de la bouffée.
    @location(2) bouffee: vec2<f32>,
}

// Durée de vie (s) d'une bouffée et nombre de bouffées par panache.
const VIE_S: f32 = 12.0;
const BOUFFEES: f32 = 26.0;

@vertex
fn vertex(s: Sommet) -> Sortie {
    var out: Sortie;
    let m = mesh_functions::get_world_from_local(s.instance);
    let bouche = (m * vec4<f32>(s.source, 1.0)).xyz;
    let u = max(reglage.vent.w, 0.5);
    let dir = vec3<f32>(reglage.vent.x, 0.0, reglage.vent.y);
    let travers = vec3<f32>(-reglage.vent.y, 0.0, reglage.vent.x);
    let rang = (s.tirage.y + s.tirage.x) / BOUFFEES + reglage.temps.x / VIE_S;
    // Un peu plus serrées près de la bouche.
    let age = pow(fract(rang), 1.25);
    let tau = max(age * VIE_S, 0.03);
    let x = u * tau;
    let z = 0.63 * pow(tau, 0.6667) * pow(u, -0.3333);
    let rayon = 0.25 + 0.55 * z + 0.05 * x;
    // La place dans l'air : les ondulations descendent le vent avec lui. Leurs pas tombent juste sur la boucle de 1200 m.
    let phase = s.tirage.x * 6.2831853;
    let flux = x - reglage.vent.z;
    var centre = bouche + dir * x + vec3<f32>(0.0, z, 0.0);
    centre += travers * ((sin(flux * 0.30892 + phase) * 0.8 + sin(flux * 0.82729 + phase * 3.0) * 0.35) * rayon);
    centre.y += (sin(flux * 0.47124 + phase * 2.0) * 0.45 + sin(flux * 1.20951 + phase) * 0.2) * rayon;
    let pente = 0.42 * pow(tau, -0.3333) * pow(u, -0.3333);
    let tangente = normalize(dir * u + vec3<f32>(0.0, pente, 0.0));
    let vers = view.world_position.xyz - centre;
    let brut = cross(tangente, vers);
    let cote = brut / max(length(brut), 1.0e-4);
    // Vu dans l'axe, le travers se perd : la bouffée reste ronde.
    let le_long = normalize(cross(cote, vers));
    // Assez longue pour recouvrir largement ses voisines : un panache n'est pas un collier de perles.
    let demi = max(rayon * 1.4, 1.7 * u * VIE_S / BOUFFEES);
    let monde = centre + le_long * s.coin.x * demi * sign(dot(le_long, tangente) + 1.0e-4) + cote * s.coin.y * rayon;
    out.monde = monde;
    out.coin = s.coin;
    out.bouffee = vec2<f32>(age, s.tirage.x * 37.0 + s.tirage.y * 7.3);
    out.position = position_world_to_clip(monde);
    return out;
}

fn alea(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn bruit(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(alea(i), alea(i + vec2<f32>(1.0, 0.0)), u.x), mix(alea(i + vec2<f32>(0.0, 1.0)), alea(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

@fragment
fn fragment(in: Sortie) -> @location(0) vec4<f32> {
    let age = in.bouffee.x;
    let r2 = dot(in.coin, in.coin);
    if r2 >= 1.0 {
        discard;
    }
    // Deux tailles de volutes, qui rongent la bouffée : une fumée n'a pas de bord régulier.
    // Le grain est étiré en travers comme la bouffée l'est en long, pour rester à peu près rond à l'écran.
    let q = in.coin * vec2<f32>(1.9, 1.0) + vec2<f32>(in.bouffee.y, age * 2.0);
    // La seconde taille est tournée : le bruit ne montre pas sa grille.
    let n = bruit(q * 2.1) * 0.62 + bruit(vec2<f32>(0.8 * q.x - 0.6 * q.y, 0.6 * q.x + 0.8 * q.y) * 4.7) * 0.38;
    let mou = (1.0 - r2) * sqrt(1.0 - r2);
    let volute = smoothstep(0.08, 0.72, n);
    let loin = 1.0 - smoothstep(1800.0, 2400.0, length(view.world_position.xyz - in.monde));
    let a = clamp(0.72 * mou * volute * smoothstep(0.0, 0.02, age) * pow(1.0 - age, 1.3) * loin, 0.0, 0.85);
    var e = vec3<f32>(100000.0);
    if lights.n_directional_lights > 0u {
        e = lights.directional_lights[0].color.rgb;
    }
    // Gris bleuté : la fumée d'un feu de bois sec, qui se détache sur les toits et les champs.
    let couleur = e * vec3<f32>(0.068, 0.076, 0.092) * (0.8 + 0.4 * n) * view.exposure;
    var p = pbr_input_new();
    p.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    p.frag_coord = in.position;
    p.world_position = vec4<f32>(in.monde, 1.0);
    let c = main_pass_post_lighting_processing(p, vec4<f32>(couleur, 1.0));
    return vec4<f32>(c.rgb * a, a);
}
