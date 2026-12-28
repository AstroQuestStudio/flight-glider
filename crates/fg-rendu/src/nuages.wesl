// Cumulus en imposteurs (voir `nuages_view.rs` et `tools/nuages.py`). La carte fait face à la caméra ; chacun de ses
// sommets est projeté sur les plans des vues cuites voisines (2 élévations × 2 azimuts). La lumière du soleil est
// recomposée dans le repère de chaque vue à partir des six intensités cuites.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::{view, lights, globals},
    pbr_functions::main_pass_post_lighting_processing,
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};

struct Reglage {
    // x : vues mélangées (1 ou 4).
    valeurs: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> reglage: Reglage;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var lumiere_a: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var lumiere_b: texture_2d<f32>;

const RAYON: f32 = 0.64;
const COLONNES: f32 = 6.0;
const LIGNES: f32 = 16.0;
const PI: f32 = 3.14159265;

struct Sommet {
    @builtin(instance_index) instance: u32,
    @location(0) coin: vec3<f32>,
}

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) monde: vec3<f32>,
    @location(1) uv01: vec4<f32>,
    @location(2) uv23: vec4<f32>,
    // (colonne, ligne) des quatre vues.
    @location(3) @interpolate(flat) cases01: vec4<f32>,
    @location(4) @interpolate(flat) cases23: vec4<f32>,
    @location(5) @interpolate(flat) poids: vec4<f32>,
    // Soleil dans le repère du nuage (xyz), éclat (w).
    @location(6) @interpolate(flat) soleil: vec4<f32>,
    // x : fondu de proximité, y : libre, z : matière, w : vigueur (0..1).
    @location(7) @interpolate(flat) divers: vec4<f32>,
    // x : hauteur de la base, y : épaisseur du nuage (m), z : lueur d'éclair, w : graine.
    @location(8) @interpolate(flat) nuage: vec4<f32>,
    @location(9) coin: vec2<f32>,
}

const CORPS: f32 = 0.0;
const ENCLUME: f32 = 1.0;
const PLUIE: f32 = 2.0;
const POUSSIERE: f32 = 3.0;

fn alea(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn bruit(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(alea(i), alea(i + vec2<f32>(1.0, 0.0)), u.x), mix(alea(i + vec2<f32>(0.0, 1.0)), alea(i + 1.0), u.x), u.y);
}

fn tourner(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}

fn elevation(i: f32) -> f32 {
    var e = array<f32, 6>(-90.0, -50.0, -22.0, -4.0, 18.0, 55.0);
    return radians(e[u32(i)]);
}

struct Base {
    d: vec3<f32>,
    droite: vec3<f32>,
    haut: vec3<f32>,
}

fn base_vue(az: f32, el: f32) -> Base {
    var b: Base;
    b.d = vec3<f32>(sin(az) * cos(el), sin(el), cos(az) * cos(el));
    b.droite = vec3<f32>(cos(az), 0.0, -sin(az));
    b.haut = cross(b.d, b.droite);
    return b;
}

fn projeter(l: vec3<f32>, b: Base) -> vec2<f32> {
    return vec2<f32>(0.5 + dot(l, b.droite) / (2.0 * RAYON), 0.5 - dot(l, b.haut) / (2.0 * RAYON));
}

@vertex
fn vertex(s: Sommet) -> Sortie {
    var out: Sortie;
    let m = mesh_functions::get_world_from_local(s.instance);
    let tag = mesh_functions::get_tag(s.instance);
    let forme = f32(tag & 3u);
    let tour = f32((tag >> 2u) & 31u) / 32.0 * 2.0 * PI;
    let matiere = f32((tag >> 9u) & 3u);
    let vigueur = f32((tag >> 11u) & 7u) / 7.0;
    let ratio = f32((tag >> 14u) & 511u) / 16.0;
    let epaisseur = f32(tag >> 23u) * 100.0;
    let centre = m[3].xyz;
    let taille = vec3<f32>(length(m[0].xyz), length(m[1].xyz), length(m[2].xyz));
    // Cap du nuage (rotation du parent) plus rotation propre à la carte.
    let cap = atan2(-m[0].z, m[0].x) + tour;

    let vers = view.world_position.xyz - centre;
    let dist = max(length(vers), 1.0);
    let d = vers / dist;
    // Direction de vue dans l'espace du nuage non étiré.
    let dl = normalize(tourner(d, -cap) / taille);
    let az = atan2(dl.x, dl.z);
    let el = asin(clamp(dl.y, -1.0, 1.0));

    var i = 0.0;
    loop {
        if i >= 4.0 || el < elevation(i + 1.0) {
            break;
        }
        i += 1.0;
    }
    let te = clamp((el - elevation(i)) / (elevation(i + 1.0) - elevation(i)), 0.0, 1.0);
    let quart = az / (0.5 * PI);
    let k = floor(quart);
    let ta = quart - k;
    let k0 = (k + 4.0) % 4.0;
    let k1 = (k + 5.0) % 4.0;
    // Poids resserrés autour de la vue la plus proche : moins de traits doublés pendant le passage d'une vue à l'autre.
    let pe = vec2<f32>((1.0 - te) * (1.0 - te), te * te) / ((1.0 - te) * (1.0 - te) + te * te);
    let pa = vec2<f32>((1.0 - ta) * (1.0 - ta), ta * ta) / ((1.0 - ta) * (1.0 - ta) + ta * ta);
    var poids = vec4<f32>(pa.x * pe.x, pa.y * pe.x, pa.x * pe.y, pa.y * pe.y);
    if reglage.valeurs.x < 2.0 {
        let max_p = max(max(poids.x, poids.y), max(poids.z, poids.w));
        poids = select(vec4<f32>(0.0), vec4<f32>(1.0), poids >= vec4<f32>(max_p));
        poids = poids / (poids.x + poids.y + poids.z + poids.w);
    }

    var droite = vec3<f32>(d.z, 0.0, -d.x);
    droite = select(vec3<f32>(1.0, 0.0, 0.0), normalize(droite), length(droite) > 1e-4);
    var haut = cross(d, droite);
    let r = RAYON * max(taille.x, taille.y);
    var decal = (droite * s.coin.x + haut * s.coin.y) * r;
    if matiere == PLUIE {
        // Rideau vertical : il tourne vers la caméra mais reste debout, du sol à la base.
        decal = droite * s.coin.x * taille.x + vec3<f32>(0.0, s.coin.y * taille.y, 0.0);
    }
    let monde = centre + decal;
    let l = tourner(decal, -cap) / taille;

    let pas_az = 0.5 * PI;
    let b0 = base_vue(k0 * pas_az, elevation(i));
    let b1 = base_vue(k1 * pas_az, elevation(i));
    let b2 = base_vue(k0 * pas_az, elevation(i + 1.0));
    let b3 = base_vue(k1 * pas_az, elevation(i + 1.0));
    out.uv01 = vec4<f32>(projeter(l, b0), projeter(l, b1));
    out.uv23 = vec4<f32>(projeter(l, b2), projeter(l, b3));
    let ligne = forme * 4.0;
    out.cases01 = vec4<f32>(i, ligne + k0, i, ligne + k1);
    out.cases23 = vec4<f32>(i + 1.0, ligne + k0, i + 1.0, ligne + k1);
    out.poids = poids;

    // Les lumières ne sont lisibles que par pixel : le cap de la carte y sert à tourner le soleil.
    let eclat = 0.92 + 0.16 * f32((tag >> 7u) & 3u) / 3.0;
    out.soleil = vec4<f32>(cap, 0.0, 0.0, eclat);
    // Disparition douce quand la caméra entre dans la carte.
    let proche = smoothstep(0.35, 1.1, dist / max(taille.x, taille.y));
    out.divers = vec4<f32>(proche, 0.0, matiere, vigueur);
    // Éclairs : dans les nuages d'orage, une lueur brève, commune aux cartes voisines.
    var eclair = 0.0;
    if epaisseur > 6000.0 && matiere == CORPS {
        let secteur = floor(centre.xz / 5000.0);
        let instant = floor(globals.time * 9.0);
        if alea(secteur + vec2<f32>(instant, instant * 0.37)) > 0.992 {
            eclair = 0.3 + 0.7 * alea(centre.xy * 0.01 + instant);
        }
    }
    out.nuage = vec4<f32>(centre.y - ratio * taille.y, epaisseur, eclair, f32(tag & 127u));
    out.coin = s.coin.xy;
    out.monde = monde;
    out.position = position_world_to_clip(monde);
    return out;
}

struct Vue {
    // Intensité reçue du soleil, lumière du dessus, du dessous, opacité.
    soleil: f32,
    dessus: f32,
    dessous: f32,
    opacite: f32,
}

fn lire(uv: vec2<f32>, vignette: vec2<f32>, soleil: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Vue {
    let dedans = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
    let t = (vignette + clamp(uv, vec2<f32>(0.005), vec2<f32>(0.995))) / vec2<f32>(COLONNES, LIGNES);
    let a = textureSampleGrad(lumiere_a, smp, t, dx, dy);
    let b = textureSampleGrad(lumiere_b, smp, t, dx, dy);
    // Repère de la vue : même formules que la cuisson.
    let az = (vignette.y % 4.0) * 0.5 * PI;
    let base = base_vue(az, elevation(vignette.x));
    let s = vec3<f32>(dot(soleil, base.droite), dot(soleil, base.haut), dot(soleil, base.d));
    let w = s * s;
    var v: Vue;
    // Les atlas sont lus en sRGB : on revient aux valeurs cuites.
    let ca = pow(a.rgb, vec3<f32>(1.0 / 2.2));
    let cb = pow(b.rgb, vec3<f32>(1.0 / 2.2));
    v.soleil = w.x * select(cb.r, ca.r, s.x > 0.0) + w.y * select(cb.g, ca.g, s.y > 0.0) + w.z * select(ca.b, cb.b, s.z > 0.0);
    v.dessus = ca.g;
    v.dessous = cb.g;
    // Fondu au bord de la vignette : un nuage qui la remplit ne doit pas montrer un bord droit.
    let bord = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    v.opacite = select(0.0, a.a * smoothstep(0.0, 0.07, bord), dedans);
    return v;
}

@fragment
fn fragment(in: Sortie) -> @location(0) vec4<f32> {
    let echelle = vec2<f32>(1.0 / COLONNES, 1.0 / LIGNES);
    let dx = dpdx(in.uv01.xy) * echelle;
    let dy = dpdy(in.uv01.xy) * echelle;
    var vers_soleil = vec3<f32>(0.3, 0.8, 0.4);
    if lights.n_directional_lights > 0u {
        vers_soleil = lights.directional_lights[0].direction_to_light;
    }
    let soleil = tourner(vers_soleil, -in.soleil.x);
    let contre = pow(clamp(dot(normalize(in.monde - view.world_position.xyz), vers_soleil), 0.0, 1.0), 10.0);
    let matiere = in.divers.z;
    let vigueur = in.divers.w;
    var e = vec3<f32>(100000.0);
    if lights.n_directional_lights > 0u {
        e = lights.directional_lights[0].color.rgb;
    }
    let clarte = dot(e, vec3<f32>(0.2126, 0.7152, 0.0722));
    var p = pbr_input_new();
    p.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    p.frag_coord = in.position;
    p.world_position = vec4<f32>(in.monde, 1.0);
    var alpha = 0.0;
    var lum = 0.0;
    var dessus = 0.0;
    var dessous = 0.0;
    var w = in.poids;
    if w.x > 0.01 {
        let v = lire(in.uv01.xy, in.cases01.xy, soleil, dx, dy);
        let k = w.x * v.opacite;
        alpha += k;
        lum += v.soleil * k;
        dessus += v.dessus * k;
        dessous += v.dessous * k;
    }
    if w.y > 0.01 {
        let v = lire(in.uv01.zw, in.cases01.zw, soleil, dx, dy);
        let k = w.y * v.opacite;
        alpha += k;
        lum += v.soleil * k;
        dessus += v.dessus * k;
        dessous += v.dessous * k;
    }
    if w.z > 0.01 {
        let v = lire(in.uv23.xy, in.cases23.xy, soleil, dx, dy);
        let k = w.z * v.opacite;
        alpha += k;
        lum += v.soleil * k;
        dessus += v.dessus * k;
        dessous += v.dessous * k;
    }
    if w.w > 0.01 {
        let v = lire(in.uv23.zw, in.cases23.zw, soleil, dx, dy);
        let k = w.w * v.opacite;
        alpha += k;
        lum += v.soleil * k;
        dessus += v.dessus * k;
        dessous += v.dessous * k;
    }
    if matiere == PLUIE {
        // Traînées qui tombent, plus denses près de la base, bords fondus.
        let u = in.coin * vec2<f32>(14.0, 2.5) + vec2<f32>(in.nuage.w, globals.time * 2.2);
        let strie = bruit(u) * 0.6 + bruit(u * vec2<f32>(3.0, 1.0)) * 0.4;
        let bord = (1.0 - smoothstep(0.35, 1.0, abs(in.coin.x))) * (1.0 - smoothstep(0.8, 1.0, abs(in.coin.y)));
        let a = vigueur * bord * (0.12 + 0.5 * strie * strie) * (0.75 + 0.25 * in.coin.y) * in.divers.x;
        let gris = clarte * vec3<f32>(0.055, 0.066, 0.085) * view.exposure;
        let c = main_pass_post_lighting_processing(p, vec4<f32>(gris, 1.0));
        return vec4<f32>(c.rgb * a, a);
    }
    let norme = 1.0 / max(alpha, 1e-4);
    var opacite = alpha;
    if matiere == CORPS {
        // Un nuage qui meurt s'effiloche : ses parties minces s'évaporent d'abord.
        let ronge = (1.0 - vigueur) * 0.75;
        opacite = smoothstep(ronge, ronge + 0.25 + 0.75 * vigueur, alpha);
        // Base plate, nette : sous le niveau de condensation il n'y a pas d'eau.
        let mou = max(in.nuage.y * 0.015, 12.0);
        opacite *= smoothstep(in.nuage.x - mou, in.nuage.x + mou, in.monde.y);
    } else if matiere == ENCLUME {
        // Voile de glace : plus translucide, fibreux.
        let fibres = bruit(in.coin * vec2<f32>(3.0, 14.0) + in.nuage.w);
        opacite = alpha * (0.45 + 0.4 * fibres) * (0.5 + 0.5 * vigueur);
    } else {
        opacite = alpha * 0.8;
    }
    opacite *= in.divers.x;
    // Chaque vue cuite a son propre fond plat : au-dessus de la base du nuage il est fondu, sinon une tour
    // ressemblerait à une pile de galettes.
    if matiere == CORPS {
        let pres_de_la_base = 1.0 - smoothstep(0.08, 0.3, (in.monde.y - in.nuage.x) / max(in.nuage.y, 1.0));
        opacite *= max(smoothstep(-0.38, 0.06, in.coin.y), pres_de_la_base);
    }
    if opacite < 0.004 {
        discard;
    }
    lum *= norme;
    dessus *= norme;
    dessous *= norme;

    // Soleil diffusé, ciel bleuté par-dessus, sol brun-vert par-dessous, liseré d'argent sur les bords fins à contre-jour.
    var couleur = e * lum * 0.36;
    couleur += clarte * (vec3<f32>(0.085, 0.115, 0.18) * dessus + vec3<f32>(0.035, 0.035, 0.028) * dessous);
    couleur += e * contre * (1.0 - alpha) * 1.3;
    // La lumière s'épuise en traversant : plus le nuage est épais, plus sa base est sombre.
    if matiere == CORPS {
        let lourd = smoothstep(300.0, 5000.0, in.nuage.y);
        let haut = clamp((in.monde.y - in.nuage.x) / max(in.nuage.y, 1.0), 0.0, 1.0);
        couleur *= mix(1.0 - 0.78 * lourd, 1.0, smoothstep(0.0, 0.65, haut));
        // Éclair : une lueur qui passe par les creux, sans effacer le relief.
        couleur += e * in.nuage.z * alpha * (0.02 + 0.3 * dessous) * vec3<f32>(0.55, 0.6, 0.85);
    } else if matiere == ENCLUME {
        couleur = couleur * 0.75 + e * 0.07;
    } else {
        couleur *= vec3<f32>(0.34, 0.26, 0.18);
    }
    couleur *= in.soleil.w * view.exposure;

    let c = main_pass_post_lighting_processing(p, vec4<f32>(couleur, 1.0));
    return vec4<f32>(c.rgb * opacite, opacite);
}
