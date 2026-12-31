// Nuages volumétriques de tout le ciel, calculés dans un panorama (voir `ciel_vol.rs`), une tuile par image.
// La forme vient de la météo : une carte vue de dessus donne, sous chaque nuage, sa couverture, sa base et son sommet ;
// un bruit 3D y sculpte les bourgeons. Aucune carte plate : le proche et le lointain sont le même calcul.
//
// Sources : découpe du bruit « Perlin-Worley » et pas adaptatifs, Schneider, « The real-time volumetric cloudscapes of
// Horizon Zero Dawn », SIGGRAPH 2015 ; diffusion multiple par octaves, Wrenninge et al., « Oz: the great and volumetric »,
// SIGGRAPH 2013 ; phase de Henyey-Greenstein, 1941.

struct Params {
    // xyz : caméra, relative au centre de la carte (x est, y altitude, z sud) ; w : temps (s).
    cam: vec4<f32>,
    // xyz : vers le soleil.
    soleil: vec4<f32>,
    // x : 1 / côté de la carte (1/m), y : altitude la plus basse, z : la plus haute, w : distance maximale (m).
    carte: vec4<f32>,
    // xy : dérive du bruit par le vent (m), zw : inclinaison des nuages (m vers l'est et le sud par m de hauteur).
    derive: vec4<f32>,
    // Tuile à calculer : origine (x, y) et taille (z, w) en texels.
    tuile: vec4<u32>,
    // x : pas au plus, y : pas vers le soleil, zw : taille du panorama.
    reglage: vec4<u32>,
}

@group(0) @binding(0) var sortie: texture_storage_2d<rgba16float, write>;
@group(0) @binding(1) var<uniform> p: Params;
@group(0) @binding(2) var carte_a: texture_2d<f32>;
@group(0) @binding(3) var carte_b: texture_2d<f32>;
@group(0) @binding(4) var smp_carte: sampler;
@group(0) @binding(5) var bruit: texture_3d<f32>;
@group(0) @binding(6) var smp_bruit: sampler;
// Distance de ce qui est vu. Compacte : la texture est deux fois moins large que le panorama, deux codes de 16 bits par
// mot (texel pair dans la moitié basse). Sinon le mot porte les bits d'un f32, à pleine largeur (repli `FG_CIEL_R32F`).
@group(0) @binding(7) var sortie_distance: texture_storage_2d<r32uint, write>;
// Une case par carré de 469 m, pour là et tout près (`grille_des_rayons`, `ciel_vol.rs`) : r, y a-t-il un nuage, de la
// pluie ou une enclume ? g et b, plancher et plafond de la matière des cumulus (en parts d'`ALT_SOMMET_MAX`) ; a, pluie
// ou enclume.
@group(0) @binding(8) var grille: texture_2d<f32>;

const PI: f32 = 3.14159265;
const COURBE_ELEVATION: f32 = 0.7;
// Extinction d'un cumulus dense (1/m). Valeur d'habillage, dans l'ordre de grandeur des cumulus (0,05 à 0,1).
const SIGMA: f32 = 0.045;
const ALT_BASE_MAX: f32 = 8000.0;
const ALT_SOMMET_MAX: f32 = 16000.0;
const GRILLE: i32 = 128;

fn hg(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / pow(max(1.0 + g2 - 2.0 * g * c, 1e-3), 1.5);
}

// <codec> Distance sur 16 bits en segments : pas fin près de la caméra, 2 m au loin (au plus 1 m d'erreur). Les mêmes
// lignes sont évaluées sur tous les codes par les tests (`ciel_distance.rs`).
fn code_distance(m: f32) -> u32 {
    // Pas un nombre : au plus loin, là où une distance fausse ne déplace presque rien.
    if (bitcast<u32>(m) & 0x7fffffffu) > 0x7f800000u {
        return 65504u;
    }
    let d = clamp(m, 0.0, 80000.0);
    var premier = 0u;
    var base = 0.0;
    var inverse = 64.0;
    if d > 2048.0 {
        premier = 26528u;
        base = 2048.0;
        inverse = 0.5;
    } else if d > 1120.0 {
        premier = 25600u;
        base = 1120.0;
        inverse = 1.0;
    } else if d > 560.0 {
        premier = 23360u;
        base = 560.0;
        inverse = 4.0;
    } else if d > 300.0 {
        premier = 19200u;
        base = 300.0;
        inverse = 16.0;
    }
    // Multiplication par une puissance de deux : exacte sur toute carte, contrairement à une division.
    let x = (d - base) * inverse;
    let entier = floor(x);
    return premier + u32(entier) + select(0u, 1u, x - entier >= 0.5);
}

// Le texel pair dans la moitié basse du mot.
fn mot_des_codes(pair: u32, impair: u32) -> u32 {
    return pair | (impair << 16u);
}
// </codec>

struct Colonne {
    couverture: f32,
    base: f32,
    sommet: f32,
    vie: f32,
}

fn colonne(q: vec3<f32>) -> Colonne {
    let uv = q.xz * p.carte.x + 0.5;
    let m = textureSampleLevel(carte_a, smp_carte, uv, 0.0);
    return Colonne(m.r, m.g * ALT_BASE_MAX, m.b * ALT_SOMMET_MAX, m.a);
}

// Densité (0..1) au point `q`. `detail` ajoute les bourgeons fins ; `lod` est le niveau du bruit.
fn densite(q0: vec3<f32>, detail: bool, lod: f32) -> f32 {
    var q = q0;
    let col0 = colonne(q);
    // Le cisaillement du vent couche les tours sous le vent.
    q = vec3<f32>(q.x - p.derive.z * max(q.y - col0.base, 0.0), q.y, q.z - p.derive.w * max(q.y - col0.base, 0.0));
    let col = colonne(q);
    if col.couverture <= 0.002 || col.sommet <= col.base + 1.0 {
        return 0.0;
    }
    let h = (q.y - col.base) / (col.sommet - col.base);
    if h <= 0.0 || h >= 1.0 {
        return 0.0;
    }
    // Base plate au niveau de condensation, sommet qui se resserre en dôme.
    let profil = smoothstep(0.0, 0.05, h) * (1.0 - smoothstep(0.75, 1.0, h));
    var forme = col.couverture * profil - 0.18 * h * h;
    let w = q + vec3<f32>(-p.derive.x, -p.cam.w * 0.6, -p.derive.y);
    // Les tours ont des bourgeons de la taille d'un quartier : sans eux, leurs flancs montent tout droit.
    let tour = smoothstep(1200.0, 4000.0, col.sommet - col.base);
    if tour > 0.0 {
        let g = textureSampleLevel(bruit, smp_bruit, w * (1.0 / 3900.0), lod);
        forme += (g.r - 0.64) * 1.5 * tour * smoothstep(0.0, 0.15, h) * (1.0 - smoothstep(0.9, 1.0, h));
    }
    if forme <= 0.0 {
        return 0.0;
    }
    let n = textureSampleLevel(bruit, smp_bruit, w * (1.0 / 1000.0), lod);
    // La surface est là où la forme météo et les bourgeons dépassent ensemble le seuil : bords francs, chou-fleur.
    // Près de la base les bourgeons s'effacent : le dessous est plat, au niveau de condensation.
    let relief = mix(0.35, 1.5, smoothstep(0.02, 0.3, h));
    var d = clamp((forme * 1.15 + (n.r - 0.62) * relief - 0.34) * 2.6, 0.0, 1.0);
    if d <= 0.0 {
        return 0.0;
    }
    if detail && d < 1.0 {
        let f = textureSampleLevel(bruit, smp_bruit, w * (1.0 / 260.0), lod);
        let fin = f.g * 0.625 + f.b * 0.25 + f.a * 0.125;
        // Effiloché sous la base, bourgeonnant vers le haut.
        let ronge = mix(fin, 1.0 - fin, clamp(h * 4.0, 0.0, 1.0)) * (0.35 + 0.45 * (1.0 - col.vie))
            * mix(0.45, 1.0, smoothstep(0.02, 0.25, h));
        d = clamp((d - ronge) / max(1.0 - ronge, 0.05), 0.0, 1.0);
    }
    return d * smoothstep(0.0, 0.35, h + 0.3) * (0.35 + 0.65 * col.vie);
}

// Rideau de pluie sous la base et enclume au sommet (carte B : pluie, couverture d'enclume, altitude d'enclume).
fn voiles(q: vec3<f32>) -> vec2<f32> {
    let uv = q.xz * p.carte.x + 0.5;
    let b = textureSampleLevel(carte_b, smp_carte, uv, 0.0);
    var pluie = 0.0;
    if b.r > 0.01 {
        let col = colonne(q);
        if q.y < col.base {
            let strie = textureSampleLevel(bruit, smp_bruit, vec3<f32>(q.x / 700.0, q.y / 4000.0 + p.cam.w * 0.12, q.z / 700.0), 0.0).g;
            pluie = b.r * strie * strie * 0.035;
        }
    }
    var enclume = 0.0;
    if b.g > 0.01 {
        let alt = b.b * ALT_SOMMET_MAX;
        let e = 1.0 - clamp(abs(q.y - alt) / 600.0, 0.0, 1.0);
        if e > 0.0 {
            let fibre = textureSampleLevel(bruit, smp_bruit, vec3<f32>(q.x / 5200.0, q.y / 900.0, q.z / 1400.0), 1.0).r;
            enclume = b.g * e * smoothstep(0.35, 0.8, fibre) * 0.12;
        }
    }
    return vec2<f32>(pluie, enclume);
}

// Épaisseur optique vers le soleil : échantillons de plus en plus espacés.
fn vers_soleil(q: vec3<f32>, lod: f32) -> f32 {
    var tau = 0.0;
    var avant = 0.0;
    var pas = 35.0;
    for (var i = 0u; i < p.reglage.y; i += 1u) {
        let t = avant + pas * 0.5;
        let r = q + p.soleil.xyz * t;
        tau += densite(r, i < 2u, lod + f32(i) * 0.5) * pas;
        avant += pas;
        pas *= 1.9;
    }
    return tau * SIGMA;
}

// Lumière reçue au point `q`, en trois parts que la composition colorera avec le soleil du moment :
// x soleil diffusé, y ciel par le dessus, z sol par le dessous.
fn lumiere(q: vec3<f32>, d: f32, cos_t: f32, lod: f32) -> vec3<f32> {
    let tau = vers_soleil(q, lod);
    var l = 0.0;
    var a = 1.0;
    var b = 1.0;
    var c = 1.0;
    for (var o = 0; o < 3; o += 1) {
        let phase = mix(hg(cos_t, 0.65 * c), hg(cos_t, -0.2 * c), 0.4);
        l += a * exp(-tau * b) * phase;
        a *= 0.45;
        b *= 0.35;
        c *= 0.45;
    }
    // Les bords fins diffusent moins : le dessin des bourgeons ressort.
    let poudre = 1.0 - 0.45 * exp(-d * 6.0);
    let col = colonne(q);
    let h = clamp((q.y - col.base) / max(col.sommet - col.base, 1.0), 0.0, 1.0);
    // Sous une grosse épaisseur d'eau, la base est sombre.
    let lourd = smoothstep(500.0, 4000.0, col.sommet - col.base);
    let ombre = mix(1.0 - 0.6 * lourd, 1.0, h);
    // La base reçoit moins de soleil que ne le dit la marche courte : toute l'eau du nuage est au-dessus d'elle.
    let coiffe = mix(0.26, 1.0, smoothstep(0.0, 0.55, h));
    return vec3<f32>(l * poudre * coiffe, sqrt(h) * ombre, (1.0 - sqrt(h)) * ombre);
}

struct Rayon {
    parts: vec3<f32>,
    opacite: f32,
    // Distance moyenne de ce qui est vu (m) : la composition s'en sert pour la parallaxe, le relief et la brume.
    distance: f32,
}

// La case de la grille sous le point du rayon à la distance `t`.
fn case_a(o: vec3<f32>, dir: vec3<f32>, t: f32) -> vec4<f32> {
    let echelle = p.carte.x * f32(GRILLE);
    let c = floor(o.xz * echelle + 0.5 * f32(GRILLE) + dir.xz * echelle * t);
    return textureLoad(grille, ((vec2<i32>(c) % GRILLE) + GRILLE) % GRILLE, 0);
}

// La distance à laquelle le rayon sort de la case où il est à la distance `t`. Parcours exact, case après case : aucun
// nuage ne peut être enjambé.
fn sortie_de_case(o: vec3<f32>, dir: vec3<f32>, t: f32) -> f32 {
    let echelle = p.carte.x * f32(GRILLE);
    let u0 = o.xz * echelle + 0.5 * f32(GRILLE);
    let du = dir.xz * echelle;
    let c = floor(u0 + du * t);
    var bord = vec2<f32>(1.0e9);
    if abs(du.x) > 1.0e-7 {
        bord.x = (c.x + select(0.0, 1.0, du.x > 0.0) - u0.x) / du.x;
    }
    if abs(du.y) > 1.0e-7 {
        bord.y = (c.y + select(0.0, 1.0, du.y > 0.0) - u0.y) / du.y;
    }
    return max(min(bord.x, bord.y), t) + 2.0;
}

fn marcher(o: vec3<f32>, dir: vec3<f32>, alea: f32) -> Rayon {
    // Là où il n'y a rien, la distance reste celle du milieu de la couche, pour que les bords se déplacent juste.
    let milieu = (mix(p.carte.y, p.carte.z, 0.25) - o.y) / (select(-1.0, 1.0, dir.y >= 0.0) * max(abs(dir.y), 0.02));
    var r = Rayon(vec3<f32>(0.0), 0.0, clamp(milieu, 200.0, p.carte.w));
    // Tranche d'altitude qui contient des nuages.
    let dy = select(dir.y, select(-1e-4, 1e-4, dir.y >= 0.0), abs(dir.y) < 1e-4);
    let ta = (p.carte.y - o.y) / dy;
    let tb = (p.carte.z - o.y) / dy;
    let t0 = max(min(ta, tb), 0.0);
    let t1 = min(max(ta, tb), p.carte.w);
    if t1 <= t0 {
        // Le rayon ne croise jamais la couche (sous l'horizon, vu d'en dessous) : rien, très loin.
        return Rayon(vec3<f32>(0.0), 0.0, p.carte.w);
    }
    let cos_t = dot(dir, p.soleil.xyz);
    // Croissance des pas avec la distance, proportionnée au budget, qui ne compte que les pas dans les cases occupées.
    let croissance = 1.1 / f32(p.reglage.x);
    var t = t0 + max(35.0, t0 * croissance) * alea;
    var trans = 1.0;
    var somme_t = 0.0;
    var somme_w = 0.0;
    var dedans = false;
    var saut = 0.0;
    var pleins = 0u;
    // Au plus une case vide tous les 469 m sur la portée : 180 tours suffisent en plus du budget.
    for (var i = 0u; i < p.reglage.x + 180u; i += 1u) {
        if t >= t1 || trans < 0.012 || pleins >= p.reglage.x {
            break;
        }
        let ici = case_a(o, dir, t);
        if !dedans && ici.r <= 0.0 {
            let dehors = sortie_de_case(o, dir, t);
            // Décalage propre au texel, pour que le bord des cases ne se voie pas.
            t = dehors + max(35.0, dehors * croissance) * alea * 0.5;
            saut = 0.0;
            continue;
        }
        pleins += 1u;
        // Pas fin près de la caméra, plus long au loin, où un texel du panorama couvre des dizaines de mètres.
        let fin = max(35.0, t * croissance);
        let q = o + dir * t;
        // Le bruit est lu d'autant plus flou que les pas sont longs : sans cela, le lointain fourmille.
        let lod = clamp(log2(fin / 45.0), 0.0, 2.2);
        // Sous le plancher ou au-dessus du plafond de la case la densité est nulle, et sans pluie ni enclume les voiles
        // aussi : le pas est le même, sans lire la carte. L'image ne change pas d'un bit (`ciel_marche.rs`).
        var d = 0.0;
        if q.y > ici.g * ALT_SOMMET_MAX && q.y < ici.b * ALT_SOMMET_MAX {
            d = densite(q, t < 25000.0, lod);
        }
        var v = vec2<f32>(0.0);
        if ici.a > 0.0 {
            v = voiles(q);
        }
        if d > 0.001 {
            if !dedans {
                // Entrée dans un nuage après un grand pas : on recule pour ne pas rater son bord.
                dedans = true;
                if saut > fin {
                    t = max(t - saut + fin, t0);
                    continue;
                }
            }
            let ext = d * SIGMA * fin;
            let a = 1.0 - exp(-ext);
            r.parts += trans * a * lumiere(q, d, cos_t, lod);
            somme_t += trans * a * t;
            somme_w += trans * a;
            trans *= 1.0 - a;
        } else {
            dedans = false;
        }
        if v.x + v.y > 0.0001 {
            let a = 1.0 - exp(-(v.x + v.y) * SIGMA * fin * 4.0);
            // La pluie est un voile sombre, la glace de l'enclume est claire.
            let glace = v.y / (v.x + v.y);
            r.parts += trans * a * mix(vec3<f32>(0.0, 0.35, 0.2), vec3<f32>(0.35, 0.9, 0.1), glace);
            somme_t += trans * a * t;
            somme_w += trans * a;
            trans *= 1.0 - a;
        }
        // Entre deux nuages d'une case occupée on allonge un peu le pas, jamais au-delà de la taille d'un petit cumulus.
        saut = fin;
        if !dedans {
            saut = min(fin * 1.6, max(fin, 260.0));
        }
        t += saut;
    }
    if somme_w <= 0.0 {
        return r;
    }
    let loin = somme_t / somme_w;
    // Les derniers kilomètres s'effacent : aucun bord franc au fond.
    let fondu = 1.0 - smoothstep(p.carte.w * 0.7, p.carte.w, loin);
    return Rayon(r.parts * fondu, (1.0 - trans) * fondu, loin);
}

fn direction(texel: vec2<f32>) -> vec3<f32> {
    let uv = texel / vec2<f32>(p.reglage.zw);
    let az = (uv.x - 0.5) * 2.0 * PI;
    let s = 1.0 - 2.0 * uv.y;
    // Plus de texels près de l'horizon, où les nuages se tassent.
    let el = sign(s) * pow(abs(s), 1.0 / COURBE_ELEVATION) * 0.5 * PI;
    return vec3<f32>(cos(el) * sin(az), sin(el), cos(el) * cos(az));
}

// Les codes d'un groupe, pour que chaque mot n'ait qu'un seul écrivain.
var<workgroup> codes: array<u32, 64>;

@compute @workgroup_size(8, 8, 1)
fn calculer(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
    @builtin(local_invocation_index) rang: u32,
) {
    // Pas de sortie anticipée : la barrière plus bas doit être atteinte par tout le groupe.
    let utile = id.x < p.tuile.z && id.y < p.tuile.w;
    let pix = p.tuile.xy + id.xy;
    var distance = 0.0;
    if utile {
        let dir = direction(vec2<f32>(pix) + 0.5);
        // Décalage du premier pas : bruit « bleu » approché (R2), stable d'une image à l'autre.
        let alea = fract(dot(vec2<f32>(pix), vec2<f32>(0.7548776662, 0.5698402909)));
        let r = marcher(p.cam.xyz, dir, alea);
        textureStore(sortie, vec2<i32>(pix), vec4<f32>(r.parts, r.opacite));
        distance = r.distance;
    }
    let compacte = textureDimensions(sortie_distance).x < p.reglage.z;
    codes[rang] = code_distance(distance);
    workgroupBarrier();
    if !utile {
        return;
    }
    if !compacte {
        textureStore(sortie_distance, vec2<i32>(pix), vec4<u32>(bitcast<u32>(distance), 0u, 0u, 0u));
    } else if (local.x & 1u) == 0u {
        // Les bandes ont une largeur et une origine paires : le texel voisin est dans le même groupe.
        let mot = mot_des_codes(codes[rang], codes[rang + 1u]);
        textureStore(sortie_distance, vec2<i32>(i32(pix.x / 2u), i32(pix.y)), vec4<u32>(mot, 0u, 0u, 0u));
    }
}
