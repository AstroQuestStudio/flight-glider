// Chaussées et chemins, entièrement calculés : enrobé (grain, rapiéçages, traces de roues, fissures), accotement qui
// s'effiloche, gravier, ornières de terre, marquage blanc. Coordonnées de texture : (écart à l'axe, abscisse) en mètres ;
// couleur de sommet : (demi-largeur, nature, marquage). Teintes et modulations d'habillage, NON VÉRIFIÉES.
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::mesh_view_bindings::view;

struct Reglage {
    valeurs: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> reglage: Reglage;

fn alea(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn bruit(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(alea(i), alea(i + vec2<f32>(1.0, 0.0)), u.x), mix(alea(i + vec2<f32>(0.0, 1.0)), alea(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// Part d'un pixel de largeur `fw` couverte par la bande |d| < demi.
fn bande(d: f32, demi: f32, fw: f32) -> f32 {
    let l = max(fw, 1.0e-4);
    return clamp((min(d + 0.5 * l, demi) - max(d - 0.5 * l, -demi)) / l, 0.0, 1.0);
}

// Part peinte d'une ligne discontinue (`plein` sur `periode`) ; au loin, sa moyenne.
fn tirets(v: f32, plein: f32, periode: f32, fw: f32) -> f32 {
    let x = (v / periode - floor(v / periode)) * periode;
    let net = bande(x - 0.5 * plein, 0.5 * plein, fw) + bande(x - periode - 0.5 * plein, 0.5 * plein, fw);
    return mix(clamp(net, 0.0, 1.0), plein / periode, smoothstep(0.25 * periode, 0.7 * periode, fw));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    var uv = vec2<f32>(0.0);
    @if(VERTEX_UVS_A)
    {
        uv = in.uv;
    }
    var code = vec4<f32>(2.0, 0.0, 0.0, 1.0);
    @if(VERTEX_COLORS)
    {
        code = in.color;
    }
    let demi = code.x;
    let nature = i32(round(code.y));
    let marquage = i32(round(code.z));
    let u = uv.x;
    let v = uv.y;
    let fw = max(fwidth(uv), vec2<f32>(1.0e-4));
    let q = vec2<f32>(u, v);
    // Le grain disparaît avant de scintiller.
    let grain_net = 1.0 - smoothstep(0.02, 0.08, max(fw.x, fw.y));
    let grain = (bruit(q * 38.0) - 0.5) * grain_net * reglage.valeurs.x;
    let taches = bruit(q * vec2<f32>(0.9, 0.35)) - 0.5;
    let frange = (bruit(q * 2.3) - 0.5) * 0.35 + (bruit(q * 8.0) - 0.5) * 0.12 * (1.0 - smoothstep(0.1, 0.4, fw.x));
    var couleur = vec3<f32>(0.0);
    var rugosite = 0.92;
    if nature == 2 {
        // Chemin : deux ornières de terre et de cailloux ; l'herbe du sol reste au milieu et sur les côtés.
        let orniere = bande(abs(u) - 0.75 + frange * 0.6, 0.36, fw.x);
        if orniere < 0.5 {
            discard;
        }
        couleur = vec3<f32>(0.20, 0.155, 0.10) * (1.0 + 0.5 * taches + 0.9 * grain);
        let cailloux = smoothstep(0.72, 0.86, bruit(q * 14.0)) * grain_net;
        couleur = mix(couleur, vec3<f32>(0.33, 0.29, 0.22), cailloux);
    } else {
        let dehors = abs(u) - demi;
        if nature == 1 {
            if dehors + frange > 0.1 {
                discard;
            }
            // Gravier : grains clairs et sombres, deux traces plus tassées.
            let grains = (bruit(q * 17.0) - 0.5) * (1.0 - smoothstep(0.04, 0.15, max(fw.x, fw.y)));
            let traces = bande(abs(u) - 0.45 * demi, 0.3, fw.x);
            couleur = vec3<f32>(0.25, 0.22, 0.175) * (1.0 + 0.3 * taches + 1.1 * grains + 0.12 * traces);
        } else if dehors > 0.02 + frange * 0.12 {
            // Accotement : gravillons et terre, mangés par l'herbe vers l'extérieur.
            if dehors + frange * 0.9 > 0.45 {
                discard;
            }
            couleur = mix(vec3<f32>(0.17, 0.155, 0.12), vec3<f32>(0.09, 0.11, 0.055), smoothstep(0.1, 0.5, dehors)) * (1.0 + 0.4 * taches + grain);
        } else {
            // Enrobé : grain, plaques rapiécées, traces de roues polies, fissures.
            let voie = 0.5 * demi;
            let traces = bande(abs(abs(u) - voie) - 0.75, 0.28, max(fw.x, 0.25)) * step(2.75, demi);
            let plaque = step(0.86, alea(floor(vec2<f32>(u * 0.55, v * 0.11))));
            var enrobe = vec3<f32>(0.070, 0.069, 0.068) * (1.0 + 0.35 * taches + 0.9 * grain);
            enrobe *= (1.0 + 0.18 * traces) * (1.0 - 0.15 * plaque);
            // Fissures en long et par bouts : des lignes fermées feraient dessin.
            let ligne = 1.0 - smoothstep(0.0, 0.022, abs(bruit(q * vec2<f32>(2.1, 0.12) + vec2<f32>(bruit(q * 1.7), 0.0)) - 0.5));
            let fissure = ligne * smoothstep(0.55, 0.75, bruit(q * vec2<f32>(0.4, 0.19))) * (1.0 - smoothstep(0.008, 0.03, fw.x));
            couleur = enrobe * (1.0 - 0.35 * fissure);
            rugosite = 0.88 - 0.14 * traces;
            var peint = 0.0;
            if marquage > 0 {
                let axe = bande(u, 0.06, fw.x);
                if marquage == 2 {
                    peint = axe * tirets(v, 1.5, 6.5, fw.y);
                } else {
                    peint = axe * tirets(v, 3.0, 13.0, fw.y);
                }
            }
            if marquage == 3 {
                peint = max(peint, bande(abs(u) - (demi - 0.2), 0.06, fw.x) * tirets(v, 3.0, 6.5, fw.y));
            }
            // La peinture s'use par plaques.
            peint *= 0.75 + 0.25 * smoothstep(0.25, 0.6, bruit(q * vec2<f32>(14.0, 5.0)));
            couleur = mix(couleur, vec3<f32>(0.58, 0.57, 0.53), peint);
            rugosite = mix(rugosite, 0.6, peint);
        }
    }
    pbr_input.material.base_color = vec4<f32>(couleur, 1.0);
    pbr_input.material.perceptual_roughness = rugosite;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
