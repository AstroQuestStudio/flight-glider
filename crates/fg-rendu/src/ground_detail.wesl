// Détail fin du sol : la photo aérienne (3 m à 0,5 m par pixel) donne la couleur et la classe du sol, ce shader ajoute les
// détails plus fins que la photo (brins d'herbe, sillons de cultures, mottes, gravillons), calculés par bruit à partir de
// la position dans le monde. Aucun octet de texture en plus. Le détail s'efface avec la distance et chaque octave
// s'efface quand sa longueur d'onde approche la taille d'un pixel (pas de scintillement).
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing};
import bevy_pbr::render::mesh_view_bindings::lights;
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::shadows::fetch_directional_shadow;
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
import bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT;
import bevy_pbr::render::mesh_view_bindings::view;

struct Detail {
    // x : force du détail (0 = coupé), y : distance (m) où il commence à s'effacer, z : distance où il a disparu, w : réservé.
    tune: vec4<f32>,
    // xy : origine de rendu en repère local (m, est puis nord), ramenée modulo 8192 ; zw : réservé.
    origin: vec4<f32>,
    // xy : direction horizontale du soleil (est, nord), de longueur 1 − sin(hauteur) (soleil bas = 1, au zénith = 0) ; zw : réservé.
    sun: vec4<f32>,
    // x : force du détail des textures libres (0 = coupé) ; y, z, w : 1 si l'herbe, la terre, le sol imperméable sont présents.
    extra: vec4<f32>,
    // x : 1 si la photo du morceau est une couche du tableau `photos` (indice dans `uv_b.x`), 0 si elle est dans la couleur de base.
    photo: vec4<f32>,
    // x : roche alpine présente, y : neige alpine présente.
    alpine: vec4<f32>,
    // Carte des ombres : xy centre en repère de rendu (x, z), z : 1 / côté, w : force.
    cloud: vec4<f32>,
    // Bande en herbe : xy milieu en repère de rendu (x, z), zw : direction de son axe (x, z).
    piste: vec4<f32>,
    // x : demi-longueur, y : demi-largeur, z : largeur d'un passage de tondeuse (m) ; w : marge de la plateforme
    // autour de la bande (m), où rien n'est labouré ; 0 sans bande.
    piste_dim: vec4<f32>,
    // Appareils imprimés sur la photo aérienne, à effacer : xy position (x, z) de rendu, z rayon (0 : case libre).
    gommes: array<vec4<f32>, 8>,
    // xy : centre de la photo fine en repère de rendu (x, z), z : 1 / côté, w : présente.
    fin: vec4<f32>,
    // x : 1 si les cartes des revêtements sont présentes.
    revet: vec4<f32>,
    // Carte des champs : xy décalage en repère de rendu (x, z), z : 1 / côté, w : 1 si elle est là.
    parc: vec4<f32>,
    // Par famille de culture : couleur du mois (linéaire) et motif (w).
    cultures: array<vec4<f32>, 12>,
    // Fenêtre nette sous la caméra : xy centre en repère de rendu (x, z), z : 1 / côté, w : présente.
    proche: vec4<f32>,
    // xy : décalage torique de la fenêtre dans ses textures (voir `fenetre_sol.rs`) ; zw : réservé.
    proche_tore: vec4<f32>,
    // Le mois : xyz teinte du sol végétalisé, w part d'herbe sèche.
    saison: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> detail: Detail;

// Matières fabriquées par le jeu (voir `fg_zone::matieres`), projetées dans le monde sur le plan (est, nord) : herbe,
// terre, enrobé, gravier, à environ un millimètre par texel. La photo donne la teinte ; la matière, le détail : on
// multiplie par `matière / moyenne`, ce qui rend 1 dès que les mipmaps ont tout moyenné (rien ne scintille au loin).
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grass_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var tex_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var soil_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var paved_tex: texture_2d<f32>;
// Reliefs (normale OpenGL en RVB, hauteur en alpha) : le sol est cuit (sans éclairage par pixel), on s'en sert pour un ombrage de relief avec la direction
// réelle du soleil (`detail.sun`). Repère local (est, nord, haut) ; « haut de l'image » = vers le sud (v croît vers le nord).
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var grass_nrm: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var soil_nrm: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var paved_nrm: texture_2d<f32>;
// Photos des morceaux lointains : un tableau de textures par taille, un seul matériau pour tous les morceaux d'une taille (228 matériaux
// séparés coûtaient environ 1,8 ms par image).
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var photos: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var photo_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var rock_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var snow_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var ombre_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var ombre_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(114) var fine_tex: texture_2d<f32>;
// Revêtements : distances signées aux bords (m × 16 + 128 : asphalte, gravier, chemin, sentier) et couleur propre.
@group(constants::MATERIAL_BIND_GROUP) @binding(120) var proche_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var occupation_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(115) var sols_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(116) var teinte_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(117) var gravel_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(118) var gravel_nrm: texture_2d<f32>;
// Champs (registre parcellaire), deux octets par case : voir `parcelle`.
@group(constants::MATERIAL_BIND_GROUP) @binding(119) var parc_tex: texture_2d<f32>;
const RELIEF_TEX_K: f32 = 0.9;
// Largeur au sol d'une tuile (m), celle de `Genre::cote_m`.
const GRASS_TEX_M: f32 = 1.5;
const SOIL_TEX_M: f32 = 2.0;
const PAVED_TEX_M: f32 = 1.2;
const GRAVEL_TEX_M: f32 = 1.0;

// Ombre des nuages réels (voir `ombres.rs`) : part de lumière qui reste au point `monde`.
fn ombre_nuages(monde: vec3<f32>, reglage: vec4<f32>) -> f32 {
    let uv = (monde.xz - reglage.xy) * reglage.z + vec2<f32>(0.5);
    if reglage.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    return 1.0 - reglage.w * textureSampleLevel(ombre_tex, ombre_smp, uv, 0.0).r;
}

fn hash12(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash12(i);
    let b = hash12(i + vec2<f32>(1.0, 0.0));
    let c = hash12(i + vec2<f32>(0.0, 1.0));
    let d = hash12(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Bruit fractal centré (environ -1 à 1) à partir de la fréquence de base `f0` (cycles par mètre) ; `fw` est la taille
// d'un pixel au sol (m) : une octave dont la fréquence dépasse 0,6 cycle par pixel est éteinte.
fn fbm(p: vec2<f32>, f0: f32, octaves: i32, fw: f32) -> f32 {
    var amp = 0.5;
    var f = f0;
    var sum = 0.0;
    var norm = 0.0;
    for (var i = 0; i < octaves; i = i + 1) {
        let w = clamp(1.0 - f * fw * 1.6, 0.0, 1.0);
        sum += (vnoise(p * f) - 0.5) * 2.0 * amp * w;
        norm += amp;
        f *= 2.03;
        amp *= 0.5;
    }
    return sum / norm;
}

// Rangs de période `periode` (m) : effacés quand elle approche deux pixels.
fn rangs(s: f32, periode: f32, fw: f32) -> f32 {
    return clamp(1.0 - 2.0 * fw / periode, 0.0, 1.0) * cos(6.2831853 * s / periode);
}

// Case de la carte des champs : deux octets lus comme un entier (voir `fg_zone::parcelles`).
// x : famille de culture, y : sens du travail (rad), z : hasard de la parcelle (0 à 1), w : distance au bord (m).
fn parcelle(t: vec4<f32>) -> vec4<f32> {
    let v = u32(t.r * 255.0 + 0.5) | (u32(t.g * 255.0 + 0.5) << 8u);
    return vec4<f32>(f32(v & 15u), f32((v >> 4u) & 31u) * (3.1415927 / 32.0), (f32((v >> 9u) & 7u) + 0.5) / 8.0, f32(v >> 12u));
}

// Bottes rondes laissées sur les chaumes, et leur ombre portée. Taille (1,5 m) et espacement à l'œil, NON VÉRIFIÉS.
fn bottes(fond: vec3<f32>, p: vec2<f32>, dir: vec2<f32>, hasard: f32, fw: f32) -> vec3<f32> {
    let pas = vec2<f32>(31.0, 21.0);
    let q = vec2<f32>(dot(p, dir), dot(p, vec2<f32>(-dir.y, dir.x))) / pas;
    let maille = floor(q);
    let h = hash12(maille + hasard * 19.0);
    if h < 0.3 {
        return fond;
    }
    let dans = (q - maille - 0.25 - 0.5 * vec2<f32>(hash12(maille + 1.7), hash12(maille + 9.2))) * pas;
    let ecart = dir * dans.x + vec2<f32>(-dir.y, dir.x) * dans.y;
    let flou = max(fw, 0.08);
    // Sous le pixel, la botte s'efface au lieu de scintiller.
    let visible = clamp((1.6 - fw) * 1.6, 0.0, 1.0);
    var c = fond;
    let sl = length(detail.sun.xy);
    if sl > 1.0e-3 {
        let sin_h = clamp(1.0 - sl, 0.12, 1.0);
        let vers = detail.sun.xy / sl;
        let long = min(1.4 * sqrt(1.0 - sin_h * sin_h) / sin_h, 6.0);
        let t = clamp(dot(ecart, -vers), 0.0, long);
        let ombre = clamp((0.72 - length(ecart + vers * t)) / flou + 0.5, 0.0, 1.0);
        c *= 1.0 - 0.55 * ombre * visible;
    }
    let disque = clamp((0.75 - length(ecart)) / flou + 0.5, 0.0, 1.0);
    let paille = vec3<f32>(0.47, 0.37, 0.19) * (0.86 + 0.28 * vnoise(p * 3.0));
    return mix(c, paille, disque * visible);
}

// Un champ vu de dessus : couleur de sa culture au mois du vol, rangs dans le sens du travail, traces du pulvérisateur,
// bordure en herbe. `p` en mètres (est, nord), `bord_m` distance à la limite de la parcelle.
fn champ(culture: vec4<f32>, p: vec2<f32>, fw: f32, angle: f32, hasard: f32, bord_m: f32) -> vec3<f32> {
    let terre = vec3<f32>(0.115, 0.078, 0.048);
    let motif = i32(culture.w + 0.5);
    let dir = vec2<f32>(cos(angle), sin(angle));
    let le_long = dot(p, dir);
    let travers = dot(p, vec2<f32>(-dir.y, dir.x));
    // Inégalités du sol : grandes taches et plus petites, propres à chaque champ.
    let taches = (vnoise(p * 0.021 + hasard * 37.0) - 0.5) + 0.5 * (vnoise(p * 0.09) - 0.5);
    var c = culture.rgb * (1.0 + 0.34 * taches + 0.20 * (hasard - 0.5));
    // Deux champs de la même culture n'ont pas la même teinte (variété, date de semis) : de l'olive à l'orangé, et
    // certains pâlis. Plus marqué sur les cultures sèches que sur le vert.
    let k = hash12(vec2<f32>(hasard * 57.0 + angle * 13.0, angle * 31.0 + 5.0));
    let k2 = hash12(vec2<f32>(angle * 71.0 + 2.0, hasard * 19.0 + 3.0));
    let sec = select(0.45, 1.0, motif == 0 || motif >= 4);
    c *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.84, 0.97, 0.88), vec3<f32>(1.14, 0.98, 0.84), k), sec);
    let pale = vec3<f32>(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722))) * vec3<f32>(1.36, 1.28, 1.06);
    c = mix(c, pale, 0.5 * sec * smoothstep(0.62, 0.95, k2));
    // Taches de sol à l'échelle du champ : en plaine calcaire la terre affleure en plus pâle. Dosage à l'œil, NON VÉRIFIÉ.
    // Le bord des taches est déchiqueté par le travail du sol : sans le bruit fin, elles se lisaient comme un flou.
    let mottes = (vnoise(p * 0.23) - 0.5) * clamp(1.0 - fw * 0.4, 0.0, 1.0);
    let affleure = smoothstep(0.60, 0.80,
        0.68 * vnoise(p * 0.011 + vec2<f32>(11.3, 4.7)) + 0.32 * vnoise(p * 0.047) + 0.16 * mottes);
    let part_craie = select(select(0.14, 0.34, motif == 4 || motif == 5), 0.45, motif == 0);
    if motif != 3 && motif != 7 {
        c = mix(c, vec3<f32>(0.300, 0.255, 0.180), affleure * part_craie);
    }
    // Tournière : au bord du champ les passages suivent la limite, puis ceux du centre changent de sens.
    let tournant = bord_m < 11.0 && motif <= 5;
    let le_rang = select(travers, bord_m, tournant);
    if tournant {
        c *= 0.93;
    }
    let grain = (vnoise(p * 2.3) - 0.5) * clamp(1.0 - fw * 3.0, 0.0, 1.0);
    if motif == 0 {
        c *= 1.0 + 0.28 * rangs(le_rang, 0.7, fw) + 0.10 * rangs(le_rang, 3.5, fw) + 0.35 * grain;
    } else if motif == 1 {
        c = mix(terre * (1.0 + 0.3 * taches), c, clamp(0.55 + 0.55 * rangs(le_rang, 0.75, fw), 0.0, 1.0));
    } else if motif == 2 {
        c *= 1.0 + 0.18 * rangs(le_rang, 0.75, fw) + 0.30 * grain;
    } else if motif == 3 {
        c = mix(vec3<f32>(0.075, 0.130, 0.030), c, clamp(0.86 + 0.6 * grain + 0.25 * taches, 0.0, 1.0));
    } else if motif == 4 {
        // Épis : grain allongé dans le sens du semis, et les ondes que le vent y laisse.
        let epis = (vnoise(vec2<f32>(le_long * 0.8, travers * 5.0)) - 0.5) * clamp(1.0 - fw * 5.0, 0.0, 1.0);
        c *= 1.0 + 0.28 * epis + 0.14 * (vnoise(p * 0.15) - 0.5);
    } else if motif == 5 {
        // Chaumes en rangs serrés et andains de paille tous les 7 m.
        c *= 1.0 + 0.22 * rangs(le_rang, 0.45, fw) + 0.30 * grain;
        let andain = 1.0 - smoothstep(0.5, 0.8 + fw, abs(fract(le_rang / 7.0) - 0.5) * 7.0);
        c = mix(c, c * 1.4, mix(0.2, andain, clamp(1.0 - fw / 3.5, 0.0, 1.0)) * 0.7);
    } else if motif == 7 {
        // Vigne : un rang tous les 2 m, l'interrang moitié terre moitié herbe ; de loin les rangs se fondent.
        let interrang = mix(terre, vec3<f32>(0.090, 0.095, 0.040), 0.5 + taches);
        c = mix(interrang, c, clamp(0.5 + 1.1 * rangs(travers, 2.0, fw), 0.0, 1.0)) * (1.0 + 0.3 * grain);
    } else {
        c *= 1.0 + 0.24 * (vnoise(p * 0.6) - 0.5) * clamp(1.0 - fw, 0.0, 1.0) + 0.3 * grain;
    }
    // Deux traces de roues dans les cultures sur pied, tous les 24 ou 36 m selon le champ.
    if motif >= 1 && motif <= 4 {
        let voie = select(24.0, 36.0, hasard > 0.5);
        let u = fract(travers / voie + hasard * 7.0) * voie;
        let d = abs(abs(select(u - 0.5 * voie, bord_m - 6.0, tournant)) - 0.9);
        let trace = (1.0 - smoothstep(0.22, 0.32 + fw, d)) * clamp(1.6 - fw, 0.0, 1.0);
        c = mix(c, terre * 1.1, trace * 0.5);
    }
    // Prés fauchés : bandes alternées, l'herbe couchée dans un sens puis dans l'autre.
    if motif == 6 && k > 0.6 {
        c *= 1.0 + 0.09 * clamp(3.0 * sin(travers * 3.14159 / 5.0), -1.0, 1.0) * clamp(1.0 - fw / 2.5, 0.0, 1.0);
    }
    if motif == 5 && k2 > 0.3 && bord_m > 12.0 && fw < 1.6 {
        c = bottes(c, p, dir, hasard, fw);
    }
    let lisiere = 1.0 - smoothstep(2.0, 3.6, bord_m + (vnoise(p * 0.4) - 0.5) * 1.4);
    let herbe = vec3<f32>(0.080, 0.105, 0.034)
        * (1.0 + 0.24 * (vnoise(p * 0.7) - 0.5) + 0.45 * (vnoise(p * 3.1) - 0.5) * clamp(1.0 - fw * 4.0, 0.0, 1.0));
    return mix(c, herbe, lisiere);
}

// Couverture d'un revêtement de distance signée `s` (m), bord adouci sur un pixel.
fn couvre(s: f32, fw: f32) -> f32 {
    return clamp(s / max(fw, 0.04) + 0.5, 0.0, 1.0);
}

// Une matière au point `p` (m) : écart de couleur à sa moyenne et normale (est, nord, haut).
struct Echantillon {
    ecart: vec3<f32>,
    nrm: vec3<f32>,
}

// Vue et soleil (est, nord, haut) au point traité, et force de la parallaxe (1 de près, 0 au loin).
struct Regard {
    vue: vec3<f32>,
    soleil: vec3<f32>,
    pres: f32,
}

// Hauteur (0 à 1) de la matière posée deux fois, au point `p`.
fn hauteur(n: texture_2d<f32>, p: vec2<f32>, dpx: vec2<f32>, dpy: vec2<f32>, cote: f32) -> f32 {
    let rot = mat2x2<f32>(vec2<f32>(-0.5885, 0.8085), vec2<f32>(-0.8085, -0.5885));
    let tirage = vnoise(p * (1.7 / cote)) * 1.6 - 0.8;
    let a = textureSampleGrad(n, tex_smp, p / cote, dpx / cote, dpy / cote).a;
    let b = textureSampleGrad(n, tex_smp, rot * p / (cote * 0.83) + vec2<f32>(0.37, 0.61), rot * dpx / (cote * 0.83), rot * dpy / (cote * 0.83)).a;
    return clamp(max(a + tirage, b - tirage) - abs(tirage), 0.0, 1.0);
}

// Parallaxe : le sol reste plat, mais on suit le regard dans l'épaisseur `creux` (m) de la matière jusqu'à la première
// bosse rencontrée. Les cailloux ressortent et se masquent les uns les autres quand on bouge.
fn parallaxe(n: texture_2d<f32>, p: vec2<f32>, dpx: vec2<f32>, dpy: vec2<f32>, cote: f32, creux: f32, vue: vec3<f32>) -> vec2<f32> {
    let glisse = vue.xy / max(vue.z, 0.22) * creux;
    var fond = 0.0;
    var avant = 1.0 - hauteur(n, p, dpx, dpy, cote);
    for (var i = 1; i <= 10; i = i + 1) {
        let d = f32(i) * 0.1;
        let ici = 1.0 - hauteur(n, p - glisse * d, dpx, dpy, cote) - d;
        if ici <= 0.0 {
            // Entre les deux derniers pas, là où le regard touche.
            let t = avant / max(avant - ici, 1.0e-4);
            return p - glisse * (d - 0.1 + 0.1 * t);
        }
        avant = ici;
    }
    return p - glisse;
}

// Ombre propre : depuis le point touché, on remonte vers le soleil ; une bosse sur le trajet ombre le point.
fn ombre_propre(n: texture_2d<f32>, p: vec2<f32>, dpx: vec2<f32>, dpy: vec2<f32>, cote: f32, creux: f32, soleil: vec3<f32>) -> f32 {
    if soleil.z <= 0.02 {
        return 1.0;
    }
    let h0 = hauteur(n, p, dpx, dpy, cote);
    let trajet = soleil.xy / max(soleil.z, 0.25) * creux * (1.0 - h0);
    var cache = 0.0;
    for (var i = 1; i <= 4; i = i + 1) {
        let t = f32(i) * 0.25;
        cache = max(cache, hauteur(n, p + trajet * t, dpx, dpy, cote) - (h0 + (1.0 - h0) * t));
    }
    return 1.0 - 0.55 * clamp(cache * 5.0, 0.0, 1.0);
}

// La même tuile posée deux fois (tournée, décalée, à une autre échelle) : à chaque point, c'est la plus haute des deux
// qui l'emporte, comme un caillou ou une touffe passe devant sa voisine. La répétition ne se voit plus, sans fondu flou.
fn matiere(t: texture_2d<f32>, n: texture_2d<f32>, p0: vec2<f32>, dpx: vec2<f32>, dpy: vec2<f32>, cote: f32, creux: f32, regard: Regard) -> Echantillon {
    // La dernière mipmap est la couleur moyenne telle que la carte graphique la voit : au loin le rapport vaut 1.
    let moyenne = textureSampleLevel(t, tex_smp, vec2<f32>(0.5), 20.0).rgb;
    var p = p0;
    var ombre = 1.0;
    if regard.pres > 0.0 {
        let e = creux * regard.pres;
        p = parallaxe(n, p0, dpx, dpy, cote, e, regard.vue);
        ombre = ombre_propre(n, p, dpx, dpy, cote, e, regard.soleil);
    }
    let rot = mat2x2<f32>(vec2<f32>(-0.5885, 0.8085), vec2<f32>(-0.8085, -0.5885));
    let ua = p / cote;
    let ub = rot * p / (cote * 0.83) + vec2<f32>(0.37, 0.61);
    let ax = dpx / cote;
    let ay = dpy / cote;
    let bx = rot * dpx / (cote * 0.83);
    let by = rot * dpy / (cote * 0.83);
    let na = textureSampleGrad(n, tex_smp, ua, ax, ay);
    let nb = textureSampleGrad(n, tex_smp, ub, bx, by);
    let tirage = vnoise(p * (1.7 / cote)) * 1.6 - 0.8;
    let ha = na.a + tirage;
    let hb = nb.a - tirage;
    let seuil = max(ha, hb) - 0.12;
    let pa = max(ha - seuil, 0.0);
    let pb = max(hb - seuil, 0.0);
    let wb = pb / (pa + pb);
    let c = mix(textureSampleGrad(t, tex_smp, ua, ax, ay).rgb, textureSampleGrad(t, tex_smp, ub, bx, by).rgb, wb);
    var va = na.xyz * 2.0 - vec3<f32>(1.0);
    var vb = nb.xyz * 2.0 - vec3<f32>(1.0);
    // « Haut de l'image » = vers le sud ; la seconde pose est tournée, sa normale se détourne d'autant.
    va.y = -va.y;
    vb.y = -vb.y;
    vb = vec3<f32>(transpose(rot) * vb.xy, vb.z);
    return Echantillon(c * ombre / max(moyenne, vec3<f32>(0.01)), normalize(mix(va, vb, wb)));
}

fn revetements(sol: vec3<f32>, uv: vec2<f32>, p: vec2<f32>, dpx: vec2<f32>, dpy: vec2<f32>, fw: f32, lumiere: f32, regard: Regard) -> vec3<f32> {
    let teinte = textureSampleLevel(teinte_tex, tex_smp, uv, 0.0);
    if teinte.a <= 0.01 {
        return sol;
    }
    let base = teinte.rgb / teinte.a * lumiere;
    let d = (textureSampleLevel(sols_tex, tex_smp, uv, 0.0) * 255.0 - vec4<f32>(128.0)) / 16.0;
    // Un bord n'est jamais tiré au cordeau.
    let frange = (vnoise(p * 2.3) - 0.5) * 0.22 + (vnoise(p * 9.0) - 0.5) * 0.09;
    let taches = 1.0 + 0.18 * (vnoise(p * 0.45) - 0.5);
    var rgb = sol;

    // Chemin : deux ornières de terre battue et de cailloux, l'herbe reste au milieu.
    let axe = 1.5 - d.b;
    let orniere = couvre(0.36 - abs(axe - 0.75) + frange, fw);
    let sentier = couvre(d.a + frange, fw);
    if max(orniere, sentier) > 0.0 {
        let m = matiere(soil_tex, soil_nrm, p, dpx, dpy, SOIL_TEX_M, 0.025, regard);
        // La terre tassée d'un chemin est pâle et poussiéreuse.
        let terre = mix(base * 1.45, vec3<f32>(0.36, 0.30, 0.20) * lumiere, 0.5) * m.ecart * taches;
        rgb = mix(rgb, terre, max(orniere * 0.92, sentier * 0.85));
    }
    let gravier = couvre(d.g + frange, fw);
    if gravier > 0.0 {
        let m = matiere(gravel_tex, gravel_nrm, p, dpx, dpy, GRAVEL_TEX_M, 0.018, regard);
        rgb = mix(rgb, base * mix(vec3<f32>(1.0), m.ecart, detail.alpine.z) * taches, gravier);
    }
    let asphalte = couvre(d.r + frange * 0.35, fw);
    if asphalte > 0.0 {
        let m = matiere(paved_tex, paved_nrm, p, dpx, dpy, PAVED_TEX_M, 0.004, regard);
        // L'enrobé est gris : les bleus d'ombre de la photo ne le teintent pas. Quelques fissures fines.
        let gris = mix(base, vec3<f32>(dot(base, vec3<f32>(0.2126, 0.7152, 0.0722))), 0.75);
        let fissure = (1.0 - smoothstep(0.0, 0.012, abs(vnoise(p * 0.7) - 0.5))) * clamp(1.0 - fw * 25.0, 0.0, 1.0);
        let grain = mix(vec3<f32>(1.0), m.ecart, 0.8 * detail.extra.w);
        rgb = mix(rgb, gris * grain * taches * (1.0 - 0.30 * fissure), asphalte);
    }
    return rgb;
}

// La photo `t` (de `cote` texels) lue pas plus finement que son niveau `niveau` : la finesse de la photo du morceau
// de terrain, à comparer à la lecture normale. Un simple décalage de niveau ne suffit pas : de près, la photo est
// agrandie, les deux lectures retombent au niveau 0 et leur rapport vaut toujours un. `uv` donne les dérivées,
// `adresse` le point lu (elles diffèrent pour une texture torique).
fn a_la_finesse(t: texture_2d<f32>, uv: vec2<f32>, adresse: vec2<f32>, cote: f32, niveau: f32) -> vec3<f32> {
    let x = dpdx(uv) * cote;
    let y = dpdy(uv) * cote;
    let grand = max(dot(x, x), dot(y, y));
    // Le filtrage anisotrope lit au niveau du petit côté de l'empreinte, jusqu'à huit fois plus petit que le grand.
    let lu = 0.5 * log2(max(min(dot(x, x), dot(y, y)), grand / 64.0));
    return textureSampleLevel(t, tex_smp, adresse, max(lu, niveau)).rgb;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // Photos rangées en tableau : seuls les sommets de ces morceaux portent `uv_b` (indice de couche).
@if(VERTEX_UVS_B)
    {
        // Dérivées hors de tout branchement sur une valeur par pixel ; la branche ne dépend que d'un uniforme.
        let photo_dx = dpdx(in.uv);
        let photo_dy = dpdy(in.uv);
        if detail.photo.x > 0.5 {
            let layer = i32(round(in.uv_b.x));
            var photo = textureSampleGrad(photos, photo_smp, in.uv, layer, photo_dx, photo_dy).rgb;
            var efface = 0.0;
            for (var k = 0; k < 8; k = k + 1) {
                let g = detail.gommes[k];
                if g.z > 0.0 {
                    efface = max(efface, 1.0 - smoothstep(g.z * 0.75, g.z, distance(in.world_position.xz, g.xy)));
                }
            }
            if efface > 0.0 {
                // Seuls les pixels plus clairs que leur voisinage disparaissent : l'herbe reste telle quelle.
                let autour = textureSampleLevel(photos, photo_smp, in.uv, layer, 6.0).rgb;
                photo = mix(photo, min(photo, autour), efface);
            }
            pbr_input.material.base_color = vec4<f32>(pbr_input.material.base_color.rgb * photo, pbr_input.material.base_color.a);
        }
    }
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    var rgb = pbr_input.material.base_color.rgb;
    let world = in.world_position.xyz;
    let dist = distance(world, view.world_position);
    let fade = 1.0 - smoothstep(detail.tune.y, detail.tune.z, dist);
    let p_t = vec2<f32>(world.x + detail.origin.x, -world.z + detail.origin.y);
    let dpx = dpdx(p_t);
    let dpy = dpdy(p_t);
    let lum_w = vec3<f32>(0.2126, 0.7152, 0.0722);
    // Regard et soleil dans le repère du sol, pour la parallaxe des matières ; au-delà de 14 m elle ne se voit plus.
    let vers_oeil = normalize(view.world_position - world);
    let sl_h = length(detail.sun.xy);
    let sin_s = clamp(1.0 - sl_h, 0.0, 1.0);
    let soleil = vec3<f32>(detail.sun.xy / max(sl_h, 1.0e-4) * sqrt(1.0 - sin_s * sin_s), sin_s * step(1.0e-4, sl_h));
    let regard = Regard(vec3<f32>(vers_oeil.x, -vers_oeil.z, vers_oeil.y), soleil, 1.0 - smoothstep(7.0, 14.0, dist));
    // Photo à 25 cm autour du terrain : on n'en garde que le détail (rapport à elle-même deux niveaux plus floue, soit
    // la finesse de la photo du morceau), pour garder ses couleurs et ses ombres. L'écart s'annule de lui-même au loin.
    let uv_f = (world.xz - detail.fin.xy) * detail.fin.z + vec2<f32>(0.5);
    let net = textureSample(fine_tex, tex_smp, uv_f).rgb;
    let flou = a_la_finesse(fine_tex, uv_f, uv_f, 4096.0, 2.0);
    let bord = max(abs(uv_f.x - 0.5), abs(uv_f.y - 0.5));
    var w_fin = detail.fin.w * (1.0 - smoothstep(0.40, 0.49, bord));
    for (var k = 0; k < 8; k = k + 1) {
        let g = detail.gommes[k];
        if g.z > 0.0 {
            w_fin *= smoothstep(g.z * 0.75, g.z, distance(world.xz, g.xy));
        }
    }
    let ecart = clamp(net / max(flou, vec3<f32>(0.01)), vec3<f32>(0.5), vec3<f32>(1.8));
    // De tout près, les taches de la photo à 25 cm ne sont que du flou : la matière les remplace en partie.
    rgb *= mix(vec3<f32>(1.0), ecart, w_fin * mix(0.25, 1.0, smoothstep(6.0, 60.0, dist)));
    // Ailleurs qu'au terrain, la fenêtre à 50 cm qui suit la caméra : même principe, à un niveau de flou (1 m, la
    // finesse de la photo du morceau le plus proche).
    let uv_nette = (world.xz - detail.proche.xy) * detail.proche.z + vec2<f32>(0.5);
    // Ses textures sont toriques : le coin nord-ouest de la fenêtre n'est pas le leur. Les dérivées se prennent sur les
    // coordonnées de la fenêtre, continues ; `fract` ne sert qu'à l'adresse (la couture n'a ainsi ni saut de niveau, ni
    // dépendance au mode de répétition de l'échantillonneur, à un demi-texel près).
    let adresse_nette = fract(uv_nette + detail.proche_tore.xy);
    let net_nette = textureSampleGrad(proche_tex, tex_smp, adresse_nette, dpdx(uv_nette), dpdy(uv_nette)).rgb;
    let flou_nette = a_la_finesse(proche_tex, uv_nette, adresse_nette, 2048.0, 1.0);
    let bord_nette = max(abs(uv_nette.x - 0.5), abs(uv_nette.y - 0.5));
    let w_nette = detail.proche.w * (1.0 - smoothstep(0.36, 0.48, bord_nette))
        * (1.0 - detail.fin.w * (1.0 - smoothstep(0.40, 0.49, bord)));
    let ecart_nette = clamp(net_nette / max(flou_nette, vec3<f32>(0.01)), vec3<f32>(0.55), vec3<f32>(1.7));
    // Accentué : la photo arrive adoucie par sa compression et son rééchantillonnage.
    // De tout près, à 50 cm par pixel, une voiture ou une ombre n'est plus qu'une tache : les matières prennent le relais.
    rgb *= mix(vec3<f32>(1.0), pow(ecart_nette, vec3<f32>(1.35)), w_nette * mix(0.2, 1.0, smoothstep(8.0, 70.0, dist)));
    // Occupation du sol (IGN) sous la caméra : enrobé, minéral, arbres, herbe au mètre près. Le bord est un peu tordu par un
    // bruit, pour ne pas montrer la grille.
    let tordu = vec2<f32>(vnoise(world.xz * 0.9), vnoise(world.xz * 0.9 + vec2<f32>(37.0, 11.0))) - vec2<f32>(0.5);
    let occ = textureSampleLevel(occupation_tex, tex_smp, fract(uv_nette + tordu * (0.8 / 1024.0) + detail.proche_tore.xy), 0.0)
        * detail.proche.w * (1.0 - smoothstep(0.36, 0.48, bord_nette));
    // Sous les arbres, la photo montre leur feuillage vu de haut : de la litière et de l'herbe rase à la place.
    let sous_bois = vec3<f32>(0.060, 0.066, 0.030) * clamp(0.55 + 4.0 * dot(rgb, lum_w), 0.7, 1.5);
    rgb = mix(rgb, sous_bois, 0.75 * occ.b);
    // L'enrobé est gris : la photo le teinte de bleu ou de brun.
    rgb = mix(rgb, vec3<f32>(0.98, 0.99, 1.02) * dot(rgb, lum_w), 0.7 * occ.r);
    let connu = clamp(occ.r + occ.g + occ.b + occ.a, 0.0, 1.0);
    // Lumière cuite du sol (la photo divisée par elle-même), pour éclairer les revêtements comme le reste.
    let lumiere = clamp(dot(rgb, lum_w) / max(dot(net, lum_w), 0.01), 0.3, 1.8);
    // De tout près, à 50 cm par pixel, la photo n'est qu'une bouillie de taches (ombres, voitures, toits débordants). La
    // carte d'occupation dit ce qu'il y a au sol : on peint cette matière, et la photo ne garde que sa lumière à 1 m.
    // Au terrain, sa photo à 25 cm reste meilleure.
    let su = occ.r + occ.g + occ.a;
    let de_pres = (1.0 - smoothstep(60.0, 260.0, dist)) * (1.0 - detail.fin.w * (1.0 - smoothstep(0.40, 0.49, bord)));
    if su > 0.01 && de_pres > 0.0 {
        // Le « imperméable » de la carte, ce sont surtout des trottoirs, des cours et des abords : gris clair et chaud,
        // les chaussées elles-mêmes ont leur ruban (`route.wesl`).
        let matiere_nue = (occ.r * vec3<f32>(0.125, 0.118, 0.105) + occ.g * vec3<f32>(0.215, 0.180, 0.128)
            + occ.a * vec3<f32>(0.072, 0.112, 0.030)) / su;
        let clarte = clamp(sqrt(dot(flou_nette, lum_w) / dot(matiere_nue, lum_w)), 0.75, 1.3);
        rgb = mix(rgb, matiere_nue * clarte, 0.85 * de_pres * min(su, 1.0));
    }
    // La photo aérienne est voilée et grise : de près, l'herbe retrouve le vert des brins posés dessus
    // (voir `herbe_gpu.wesl`, même dosage).
    let srvb = pow(net, vec3<f32>(1.0 / 2.2)) * 255.0;
    let vert = smoothstep(3.0, 11.0, srvb.g - 0.5 * (srvb.r + srvb.b)) * smoothstep(-9.0, -1.0, srvb.g - srvb.r);
    let pre = detail.fin.w * vert * (1.0 - smoothstep(30.0, 110.0, dist)) * (1.0 - smoothstep(0.40, 0.49, bord));
    rgb = mix(rgb, vec3<f32>(0.72, 1.22, 0.30) * dot(rgb, lum_w), 0.5 * pre * (1.0 - detail.saison.w));
    // Bande en herbe tondue : la photo y ressemble à un champ, elle doit se lire comme une pelouse.
    var tondu = 0.0;
    var plateforme = 0.0;
    if detail.piste_dim.w > 0.0 {
        let q = world.xz - detail.piste.xy;
        let le_long = dot(q, detail.piste.zw);
        let en_travers = dot(q, vec2<f32>(-detail.piste.w, detail.piste.z));
        let fw_travers = fwidth(en_travers);
        tondu = (1.0 - smoothstep(detail.piste_dim.x - 3.0, detail.piste_dim.x + 3.0, abs(le_long)))
            * (1.0 - smoothstep(detail.piste_dim.y - 3.0, detail.piste_dim.y + 3.0, abs(en_travers)));
        plateforme = (1.0 - smoothstep(0.0, 30.0, abs(le_long) - detail.piste_dim.x - detail.piste_dim.w))
            * (1.0 - smoothstep(0.0, 30.0, abs(en_travers) - detail.piste_dim.y - detail.piste_dim.w));
        // Passages de tondeuse dans le sens de la piste ; ils s'éteignent quand un passage approche la taille d'un pixel.
        let net = clamp(1.0 - 1.5 * fw_travers / detail.piste_dim.z, 0.0, 1.0);
        let bande = clamp(sin(en_travers * 3.14159 / detail.piste_dim.z) * 4.0, -1.0, 1.0);
        let pas_blanc = 1.0 - smoothstep(0.35, 0.50, min(rgb.r, min(rgb.g, rgb.b)));
        rgb = mix(rgb, rgb * vec3<f32>(0.86, 1.07, 0.70), 0.7 * tondu * pas_blanc) * (1.0 + 0.055 * tondu * net * bande);
    }
    // Champs : la culture réelle de chaque parcelle remplace la teinte voilée de la photo, dont on garde la lumière.
    var champ_part = 0.0;
    var champ_nu = 0.0;
    let uv_p = (world.xz - detail.parc.xy) * detail.parc.z + vec2<f32>(0.5);
    let parcelles_connues = detail.parc.w > 0.0 && all(uv_p > vec2<f32>(0.0)) && all(uv_p < vec2<f32>(1.0));
    if parcelles_connues {
        let taille = vec2<f32>(textureDimensions(parc_tex));
        // Quatre cases voisines, pondérées : le bord entre champ et non-champ ne fait pas d'escalier.
        let case_f = uv_p * taille - vec2<f32>(0.5);
        let coin = vec2<i32>(floor(case_f));
        let t = case_f - floor(case_f);
        var couvert = 0.0;
        var meilleur = 0.0;
        var texel = vec4<f32>(0.0);
        // La distance au bord se filtre à la main : les bits d'une case ne supportent pas le filtrage de la carte.
        var bord_m = 0.0;
        for (var k = 0; k < 4; k = k + 1) {
            let o = vec2<i32>(k & 1, k >> 1);
            let voisin = textureLoad(parc_tex, clamp(coin + o, vec2<i32>(0), vec2<i32>(taille) - 1), 0);
            let poids = select(1.0 - t.x, t.x, o.x == 1) * select(1.0 - t.y, t.y, o.y == 1);
            let info = parcelle(voisin);
            bord_m += poids * info.w;
            if info.x > 0.5 {
                couvert += poids;
                if poids >= meilleur {
                    meilleur = poids;
                    texel = info;
                }
            }
        }
        let famille = i32(texel.x);
        if famille > 0 {
            let culture = detail.cultures[min(famille, 11)];
            let fw_c = max(length(vec2<f32>(length(dpx), length(dpy))) * 0.5, 1.0e-4);
            let sol = champ(culture, p_t, fw_c, texel.y, texel.z, bord_m);
            let lumiere_photo = clamp(dot(rgb, lum_w) / 0.11, 0.45, 1.5);
            champ_part = (1.0 - tondu) * (1.0 - plateforme) * smoothstep(0.2, 0.8, couvert);
            rgb = mix(rgb, sol * (0.72 + 0.28 * lumiere_photo), 0.86 * champ_part);
            champ_nu = f32(culture.w < 0.5 || abs(culture.w - 5.0) < 0.5);
        }
    }
    if detail.tune.x > 0.0 && fade > 0.0 {
        // Repère local (est, nord) : indépendant de l'origine flottante du rendu.
        let p = vec2<f32>(world.x + detail.origin.x, -world.z + detail.origin.y);
        let fw = max(length(fwidth(p)), 1.0e-4);

        // Classe du sol d'après la couleur (linéaire) : verdeur, saturation, luminance.
        let lum = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        let mx = max(rgb.r, max(rgb.g, rgb.b));
        let mn = min(rgb.r, min(rgb.g, rgb.b));
        let sat = (mx - mn) / max(mx, 1.0e-4);
        let green = rgb.g - 0.5 * (rgb.r + rgb.b);
        // Dans un champ, la classe (herbe ou terre nue) vient de la culture et non de la couleur.
        let vert_photo = mix(mix(smoothstep(0.0, 0.04 * max(lum * 4.0, 0.2), green), 1.0, tondu), 1.0 - champ_nu, champ_part);
        let gris_photo = (1.0 - smoothstep(0.05, 0.16, sat)) * (1.0 - tondu) * (1.0 - champ_part);
        // La carte d'occupation l'emporte sur la couleur, hors des champs et de la bande, mieux connus.
        let carte = connu * (1.0 - champ_part) * (1.0 - tondu);
        let w_green = mix(vert_photo, occ.a + 0.4 * occ.b, carte);
        let w_grey = mix(gris_photo, occ.r, carte);
        let w_bare = mix((1.0 - vert_photo) * (1.0 - gris_photo), occ.g + 0.6 * occ.b, carte);
        let w_dark = 1.0 - smoothstep(0.015, 0.06, lum);

        // Seules les classes présentes sont calculées (les classes de sol sont groupées dans l'espace : les branches
        // restent cohérentes d'un pixel à l'autre, et le coût tombe à celui d'une ou deux classes au lieu de quatre).
        var m = 0.0;

        // Herbe et cultures : brins fins et ondulations. Sans registre des parcelles, des sillons orientés par carré de 80 m
        // suggèrent des cultures ; avec lui, les champs sont peints par leur culture et un pré n'a pas de sillons.
        if w_green > 0.01 {
            let blades = fbm(p, 6.0, 3, fw);
            let swell = fbm(p, 0.35, 2, fw);
            let cell = floor(p / 80.0);
            let ang = hash12(cell) * 3.14159;
            let dir = vec2<f32>(cos(ang), sin(ang));
            let rows_on = step(0.45, hash12(cell + vec2<f32>(17.0, 3.0)));
            let rows_w = clamp(1.0 - fw * 2.5, 0.0, 1.0) * select(1.0, 0.0, parcelles_connues);
            let rows = sin(dot(p, dir) * 8.37758) * rows_on * rows_w * (1.0 - plateforme);
            // Touffes d'environ 70 cm, entre les brins et les ondulations.
            let touffes = fbm(p, 1.4, 3, fw) * (1.0 - tondu) * (1.0 - champ_part);
            m += w_green * (0.20 * blades + 0.14 * swell + 0.12 * touffes + 0.07 * rows);
        }

        // Sol nu et chaumes : mottes et grains.
        if w_bare > 0.01 {
            let clods = fbm(p, 2.2, 3, fw);
            let grain = (hash12(floor(p * 28.0)) - 0.5) * clamp(1.0 - fw * 9.0, 0.0, 1.0);
            m += w_bare * (0.22 * clods + 0.16 * grain);
        }

        // Bitume, béton, toits : gravillons et taches.
        if w_grey > 0.01 {
            let gravel = (hash12(floor(p * 45.0)) - 0.5) * clamp(1.0 - fw * 14.0, 0.0, 1.0);
            let stains = fbm(p, 0.7, 2, fw);
            m += w_grey * (0.20 * gravel + 0.10 * stains);
        }

        // Sous-bois et eau sombre : peu de relief, grandes taches.
        var m_all = m;
        if w_dark > 0.01 {
            m_all = mix(m, 0.10 * fbm(p, 1.1, 2, fw), w_dark);
        }
        rgb = rgb * (1.0 + detail.tune.x * fade * m_all);

        // Matières : moyenne des écarts de couleur de celles présentes, pondérée par leur classe de sol. Leurs tuiles font
        // 1 à 2 m : quand un pixel en couvre une bonne part, elles n'apportent plus de détail visible (captures de loin
        // avant et après identiques). Elles s'éteignent donc avant, et ne sont plus lues.
        let pres_matiere = 1.0 - smoothstep(0.12, 0.40, fw);
        if detail.extra.x > 0.0 && pres_matiere > 0.0 {
            let wg = w_green * detail.extra.y;
            let wb = w_bare * detail.extra.z;
            let wp = w_grey * detail.extra.w;
            let wsum = wg + wb + wp;
            if wsum > 0.001 {
                var e = vec3<f32>(0.0);
                var tn = vec3<f32>(0.0);
                if wg > 0.01 {
                    let m_g = matiere(grass_tex, grass_nrm, p, dpx, dpy, GRASS_TEX_M, 0.035, regard);
                    e += wg * m_g.ecart;
                    tn += wg * m_g.nrm;
                }
                if wb > 0.01 {
                    let m_s = matiere(soil_tex, soil_nrm, p, dpx, dpy, SOIL_TEX_M, 0.025, regard);
                    e += wb * m_s.ecart;
                    tn += wb * m_s.nrm;
                }
                if wp > 0.01 {
                    let m_p = matiere(paved_tex, paved_nrm, p, dpx, dpy, PAVED_TEX_M, 0.004, regard);
                    e += wp * m_p.ecart;
                    tn += wp * m_p.nrm;
                }
                let poids = step(0.01, wg) * wg + step(0.01, wb) * wb + step(0.01, wp) * wp;
                let force = detail.extra.x * min(wsum, 1.0) * pres_matiere;
                if poids > 0.0 {
                    rgb = rgb * mix(vec3<f32>(1.0), clamp(e / poids, vec3<f32>(0.25), vec3<f32>(2.4)), min(force * 0.85, 1.0));

                    // Ombrage de relief par les normales : éclairement de la normale perturbée moins celui du sol plat, rapporté à
                    // ce dernier. `detail.sun.xy` a pour longueur 1 − sin(hauteur) (nulle au zénith et sous l'horizon : rien alors).
                    let sl = length(detail.sun.xy);
                    if sl > 1.0e-4 {
                        let sin_h = clamp(1.0 - sl, 0.0, 1.0);
                        let sd = vec3<f32>(detail.sun.xy / sl * sqrt(1.0 - sin_h * sin_h), sin_h);
                        let rel = (dot(normalize(tn), sd) - sin_h) / max(sin_h, 0.3);
                        rgb = rgb * (1.0 + RELIEF_TEX_K * force * clamp(rel, -0.6, 0.6));
                    }
                }
            }
        }

        // Ombrage de relief rapide (dérivée directionnelle 2 points au lieu de 4 : 2x plus rapide sur GPU).
        if detail.tune.w > 0.0 && dot(detail.sun.xy, detail.sun.xy) > 1.0e-6 {
            let e = max(fw * 2.0, 0.14);
            let s_dir = normalize(detail.sun.xy);
            let s_len = length(detail.sun.xy);
            let h0 = fbm(p, 2.5, 2, fw);
            let h1 = fbm(p + s_dir * e, 2.5, 2, fw);
            let slope = -(h1 - h0) / e * s_len;
            rgb = rgb * (1.0 + detail.tune.w * fade * clamp(slope * 0.22, -0.5, 0.5));
        }
    }

    // Routes, chemins, parkings : la carte de distances donne leur bord exact, la carte de teintes leur couleur, le grain
    // est calculé. De loin la photo les montre déjà : ils s'effacent avant qu'un pixel couvre deux texels.
    let fw_m = max(length(fwidth(p_t)), 1.0e-3);
    let w_sols = detail.revet.x * (1.0 - smoothstep(0.7, 1.8, fw_m)) * (1.0 - step(0.49, bord));
    if w_sols > 0.0 {
        rgb = mix(rgb, revetements(rgb, uv_f, p_t, dpx, dpy, fw_m, lumiere, regard), w_sols);
    }

    // La saison fane ce qui est vert, hors des champs (leur culture a déjà la couleur du mois) : herbe terne et plaques
    // de paille, à toute distance.
    let verdure = smoothstep(0.0, 0.22, (rgb.g - 0.5 * (rgb.r + rgb.b)) / max(rgb.g, 1.0e-4)) * (1.0 - champ_part);
    if verdure > 0.01 {
        let plaques = 0.65 * vnoise(p_t * 0.19) + 0.35 * vnoise(p_t * 1.3);
        let paille = smoothstep(0.75 - 0.45 * detail.saison.w, 0.9 - 0.3 * detail.saison.w, plaques) * detail.saison.w;
        let fane = mix(rgb * detail.saison.xyz, vec3<f32>(1.35, 1.05, 0.55) * dot(rgb, lum_w), paille);
        rgb = mix(rgb, fane, verdure);
    }

    // Détail rocheux triplanaire sur pentes fortes (falaises alpines / crêtes). Lu seulement là où il sert : les
    // dérivées se prennent ici, hors des branches.
    let tri_n = abs(in.world_normal);
    let tri_p = pow(tri_n, vec3<f32>(4.0));
    let tri_w = tri_p / max(tri_p.x + tri_p.y + tri_p.z, 1e-4);
    let haut_dx = dpdx(world.y);
    let haut_dy = dpdy(world.y);

    let slope_rock = smoothstep(0.84, 0.56, abs(in.world_normal.y)) * (1.0 - smoothstep(6000.0, 22000.0, dist));
    if slope_rock > 0.01 {
        let strata = vnoise(vec2<f32>(p_t.x * 0.08 + p_t.y * 0.05, world.y * 0.28));
        let crags = vnoise(vec2<f32>(p_t.x * 0.35 - p_t.y * 0.22, world.y * 0.65));
        let proc_rock = mix(vec3<f32>(0.18, 0.19, 0.21), vec3<f32>(0.36, 0.35, 0.33), strata) * (0.72 + 0.56 * crags);
        var rock_mod = proc_rock;
        if detail.alpine.x > 0.5 {
            let e = 0.038;
            let r_xy = textureSampleGrad(rock_tex, tex_smp, vec2<f32>(p_t.x, world.y) * e,
                vec2<f32>(dpx.x, haut_dx) * e, vec2<f32>(dpy.x, haut_dy) * e).rgb;
            let r_zy = textureSampleGrad(rock_tex, tex_smp, vec2<f32>(p_t.y, world.y) * e,
                vec2<f32>(dpx.y, haut_dx) * e, vec2<f32>(dpy.y, haut_dy) * e).rgb;
            let r_xz = textureSampleGrad(rock_tex, tex_smp, p_t * e, dpx * e, dpy * e).rgb;
            rock_mod = mix(proc_rock, r_xy * tri_w.z + r_zy * tri_w.x + r_xz * tri_w.y, 0.72);
        }
        rgb = mix(rgb, mix(rgb * 0.85, rock_mod, 0.65), slope_rock);
    }

    // Neige d'altitude & névé alpin (> 1950 m, adouci par le bruit et découvert sur les falaises abruptes).
    if world.y > 1800.0 {
        let snow_noise = vnoise(p_t * 0.0045) * 320.0 - 160.0;
        let alt_snow = smoothstep(1950.0, 2480.0, world.y + snow_noise);
        let slope_keep = smoothstep(0.58, 0.78, abs(in.world_normal.y));
        var snow_w = alt_snow * slope_keep * 0.88;
        // Sur une photo, la neige ne s'ajoute que là où l'image est déjà blanche : sinon l'altitude seule
        // recouvrirait de neige des versants verts ou rocheux, quelle que soit la saison ou la latitude.
        if detail.photo.x > 0.5 || (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT) != 0u {
            snow_w *= smoothstep(0.30, 0.60, min(rgb.r, min(rgb.g, rgb.b)));
        }
        if snow_w > 0.01 {
            let sastrugi = 0.94 + 0.08 * vnoise(p_t * 0.12);
            let proc_snow = vec3<f32>(0.85, 0.90, 0.96) * sastrugi;
            var snow_col = proc_snow;
            if detail.alpine.y > 0.5 {
                let neige = textureSampleGrad(snow_tex, tex_smp, p_t * 0.025, dpx * 0.025, dpy * 0.025).rgb;
                snow_col = mix(proc_snow, neige * 1.05, 0.65);
            }
            rgb = mix(rgb, snow_col, snow_w);
        }
    }

    // Contraste organique moyenne altitude (300 m - 4 km) : évite les aplats dans les plaines et forêts.
    let mid_fade = (1.0 - smoothstep(1800.0, 5500.0, dist)) * smoothstep(80.0, 350.0, dist);
    if mid_fade > 0.01 {
        let macro_n = vnoise(p_t * 0.028) - 0.5;
        rgb = rgb * (1.0 + 0.10 * mid_fade * macro_n);
    }

    // Soleil rasant : le sol, cuit sans couleur de soleil, prend la lumière dorée que les arbres et le bâti reçoivent.
    // `detail.sun.xy` a pour longueur 1 − sin(hauteur) ; le plein effet vers 8°, rien au-dessus de 25°.
    let sin_bas = clamp(1.0 - length(detail.sun.xy), 0.0, 1.0);
    let dore = (1.0 - smoothstep(0.14, 0.42, sin_bas)) * step(1.0e-4, length(detail.sun.xy));
    rgb = rgb * mix(vec3<f32>(1.0), vec3<f32>(1.20, 1.0, 0.74), dore);

    // Ombres portées des nuages, là où le soleil les place.
    rgb = rgb * ombre_nuages(world.xyz, detail.cloud);

    pbr_input.material.base_color = vec4<f32>(rgb, pbr_input.material.base_color.a);
    var out: FragmentOutput;
    // Sol cuit (par défaut) : sans éclairage par pixel ; avec `--sol-pbr`, éclairage complet.
@if(SOL_PBR)
    { out.color = apply_pbr_lighting(pbr_input); }
@if(!SOL_PBR)
    {
        out.color = pbr_input.material.base_color;
        // Le sol est cuit, mais les hangars, les arbres et le planeur doivent y poser leur ombre : on lit la carte d'ombres
        // du soleil, sans le reste de l'éclairage.
        if lights.n_directional_lights > 0u
            && (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            let view_z = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z,
                view.view_from_world[3].z), in.world_position);
            let au_soleil = fetch_directional_shadow(0u, in.world_position, in.world_normal, view_z, in.position.xy);
            // Une ombre reste éclairée par le ciel : plus sombre et plus bleue, jamais noire. NON VÉRIFIÉ : dosage à l'œil.
            out.color = vec4<f32>(out.color.rgb * mix(vec3<f32>(0.36, 0.43, 0.58), vec3<f32>(1.0), au_soleil), out.color.a);
        }
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
