// Pose à l'écran le panorama des nuages (`ciel_nuages.wesl`). Chaque pixel est replacé à sa distance : la vue bouge
// juste (parallaxe) même si le panorama a été calculé quelques images plus tôt, et le terrain, le planeur et le cockpit
// masquent les nuages à la bonne profondeur.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, lights};
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_pbr::render::pbr_functions::main_pass_post_lighting_processing;
import bevy_pbr::render::pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT};

struct Vue {
    // xyz : point d'où l'ancien panorama a été calculé (repère de rendu) ; w : part du nouveau (0..1).
    ancien: vec4<f32>,
    // xyz : point de calcul du nouveau panorama ; w : inutilisé.
    nouveau: vec4<f32>,
    // xyz : lueur d'éclair (repère de rendu) ; w : intensité.
    eclair: vec4<f32>,
    // xyz : décalage qui fixe le grain fin au monde (vent et origine de rendu compris) ; w : inutilisé.
    ancre: vec4<f32>,
    // rgb : éclairement du soleil, teinté par son élévation.
    soleil: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> vue: Vue;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var couleur_ancienne: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var couleur_nouvelle: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var distance_ancienne: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var distance_nouvelle: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var bruit: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(7) var smp_bruit: sampler;

const PI: f32 = 3.14159265;
const COURBE_ELEVATION: f32 = 0.7;

fn uv_de(d: vec3<f32>) -> vec2<f32> {
    let el = asin(clamp(d.y, -1.0, 1.0));
    let s = sign(el) * pow(abs(el) / (0.5 * PI), COURBE_ELEVATION);
    return vec2<f32>(atan2(d.x, d.z) / (2.0 * PI) + 0.5, 0.5 - 0.5 * s);
}

fn distance_en(t: texture_2d<f32>, d: vec3<f32>) -> f32 {
    let dims = vec2<i32>(textureDimensions(t));
    let pix = vec2<i32>(floor(uv_de(d) * vec2<f32>(dims)));
    return textureLoad(t, vec2<i32>((pix.x + dims.x) % dims.x, clamp(pix.y, 0, dims.y - 1)), 0).r;
}

struct Lu {
    parts: vec4<f32>,
    distance: f32,
}

// Cherche dans un panorama calculé depuis `centre` ce que voit le rayon `d` parti de la caméra.
fn lire(c: texture_2d<f32>, dist: texture_2d<f32>, centre: vec3<f32>, d: vec3<f32>) -> Lu {
    let ecart = view.world_position.xyz - centre;
    var t = distance_en(dist, d);
    var d0 = d;
    for (var i = 0; i < 2; i += 1) {
        d0 = normalize(ecart + d * t);
        let z = distance_en(dist, d0);
        t = max(dot(d0 * z - ecart, d), 1.0);
    }
    // Grain fin ajouté à la résolution de l'écran, accroché au point visé : des bords nets sans bouillonnement.
    let point = view.world_position.xyz + d * t + vue.ancre.xyz;
    let n = textureSampleLevel(bruit, smp_bruit, point / 310.0, 0.0);
    let deplace = normalize(d0 + (n.gba - 0.5) * (55.0 / max(t, 1800.0)));
    return Lu(textureSampleLevel(c, smp, uv_de(deplace), 0.0), t);
}

struct Sortie {
    @location(0) couleur: vec4<f32>,
    @builtin(frag_depth) profondeur: f32,
}

@fragment
fn fragment(in: VertexOutput) -> Sortie {
    let d = normalize(in.world_position.xyz - view.world_position.xyz);
    let nouveau = lire(couleur_nouvelle, distance_nouvelle, vue.nouveau.xyz, d);
    var parts = nouveau.parts;
    var t = nouveau.distance;
    let k = vue.ancien.w;
    if k < 0.999 {
        let ancien = lire(couleur_ancienne, distance_ancienne, vue.ancien.xyz, d);
        parts = mix(ancien.parts, nouveau.parts, k);
        let poids = mix(ancien.parts.a, nouveau.parts.a, k);
        if poids > 0.001 {
            t = mix(ancien.distance * ancien.parts.a, nouveau.distance * nouveau.parts.a, k) / poids;
        }
    }
    let alpha = parts.a;
    if alpha < 0.004 {
        discard;
    }
    let part = parts.rgb / alpha;
    var vers_soleil = vec3<f32>(0.3, 0.8, 0.4);
    if lights.n_directional_lights > 0u {
        vers_soleil = lights.directional_lights[0].direction_to_light;
    }
    let e = vue.soleil.rgb;
    let clarte = dot(e, vec3<f32>(0.2126, 0.7152, 0.0722));
    // Soleil diffusé, ciel bleuté par-dessus, sol brun-vert par-dessous.
    var couleur = e * part.x * 0.42;
    couleur += clarte * (vec3<f32>(0.085, 0.115, 0.18) * part.y + vec3<f32>(0.035, 0.035, 0.028) * part.z);
    // Liseré d'argent : bords fins à contre-jour.
    let contre = pow(clamp(dot(d, vers_soleil), 0.0, 1.0), 12.0);
    couleur += e * contre * (1.0 - alpha) * 0.9;
    let lieu = view.world_position.xyz + d * t;
    if vue.eclair.w > 0.0 {
        let r = distance(lieu, vue.eclair.xyz) / 2500.0;
        couleur += e * vue.eclair.w * exp(-r * r) * vec3<f32>(0.55, 0.6, 0.85) * 0.35;
    }
    couleur *= view.exposure;

    var p = pbr_input_new();
    p.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    p.frag_coord = in.position;
    p.world_position = vec4<f32>(lieu, 1.0);
    let c = main_pass_post_lighting_processing(p, vec4<f32>(couleur, 1.0));
    let clip = position_world_to_clip(lieu);
    // Perspective aérienne : au loin le nuage se fond dans le ciel qui est derrière lui, dans sa direction.
    let voile = exp(-pow(t / 55000.0, 1.5));
    // Le disque solaire, des millions de fois plus clair que le ciel, perçait le moindre reste de transparence : là, et là
    // seulement, un nuage un peu épais est opaque.
    let devant = smoothstep(cos(0.016), cos(0.009), dot(d, vers_soleil)) * smoothstep(0.1, 0.45, alpha);
    let sortie = mix(vec4<f32>(c.rgb * alpha, alpha) * voile, vec4<f32>(c.rgb, 1.0), devant);
    return Sortie(sortie, clamp(clip.z / clip.w, 0.0, 1.0));
}
