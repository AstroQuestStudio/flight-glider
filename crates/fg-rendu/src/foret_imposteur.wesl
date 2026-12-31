// Imposteurs d'arbres hémi-octaédriques : un carré instancié par arbre (voir `foret_gpu.rs`). Il fait face à la caméra ;
// chaque sommet est projeté sur les plans des trois vues cuites les plus proches de la direction de vue, mélangées au
// fragment. Les normales cuites (repère de l'arbre) sont tournées du cap de l'arbre puis éclairées par le soleil du jeu.
// Grille des vues : la même que `tools/blender/foret.py`.
import fg_rendu::eclairage_mat::eclairer_mat;
import bevy_pbr::render::{
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::{view, lights, globals},
    pbr_functions::{main_pass_post_lighting_processing, calculate_view},
    pbr_types::{pbr_input_new, STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT},
    view_transformations::position_world_to_clip,
};

struct Foret {
    // xy : vent en XZ (m/s), z : temps (s), w : vues mélangées (1 ou 3).
    vent: vec4<f32>,
    // x : rayon des maillages proches, y : leur fondu, z : portée, w : fondu lointain (m).
    portee: vec4<f32>,
    // Carte des ombres de nuages : xy centre (x, z), z : 1 / côté, w : force.
    ombre: vec4<f32>,
    // xyz : origine du rendu, à retrancher de la place des instances.
    origine: vec4<f32>,
    // x : les essences sans feuilles ce mois-ci, un bit chacune.
    nues: vec4<f32>,
}
@group(3) @binding(100) var<uniform> foret: Foret;
@group(3) @binding(112) var ombre_tex: texture_2d<f32>;
@group(3) @binding(113) var ombre_smp: sampler;

// Ombre des nuages réels (voir `ombres.rs`) : part de lumière qui reste au point `monde`.
fn ombre_nuages(monde: vec3<f32>, reglage: vec4<f32>) -> f32 {
    let uv = (monde.xz - reglage.xy) * reglage.z + vec2<f32>(0.5);
    if reglage.w <= 0.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    return 1.0 - reglage.w * textureSampleLevel(ombre_tex, ombre_smp, uv, 0.0).r;
}
@group(3) @binding(101) var couleur_tex: texture_2d<f32>;
@group(3) @binding(102) var foret_smp: sampler;
@group(3) @binding(103) var normale_tex: texture_2d<f32>;
// Rectangle occupé dans chaque vue de chaque case (u0, v0, u1, v1), voir `foret_gpu::cadres`.
@group(3) @binding(104) var<uniform> cadres: array<vec4<f32>, 1536>;

const VUES: f32 = 8.0;
const RAYON: f32 = 0.64;
// Cases de l'atlas (colonnes, rangées) : une par essence et variante (`fg_zone::arbres`).
const CASES: vec2<f32> = vec2<f32>(4.0, 6.0);

struct Sommet {
    // Coin du carré, 0 à 3.
    @builtin(vertex_index) coin: u32,
    // Pied de l'arbre, repère de rendu avant recentrage.
    @location(0) pied: vec3<f32>,
    // Normalisés : hauteur / 100 m, largeur / 8, cap / tour, case (essence + 8 × variante) / 65535.
    @location(1) arbre: vec4<f32>,
    // Teinte RVB (0,5 = 1) et graine de rendu dans l'alpha.
    @location(2) teinte: vec4<f32>,
}

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) monde: vec4<f32>,
    @location(1) uv01: vec4<f32>,
    @location(2) uv2: vec2<f32>,
    // Vues retenues, en (colonne, ligne).
    @location(3) @interpolate(flat) vues01: vec4<f32>,
    @location(4) @interpolate(flat) vue2: vec2<f32>,
    @location(5) @interpolate(flat) poids: vec3<f32>,
    // x : cap, y : case de l'atlas, z : distance à la caméra, w : nombre propre à l'arbre (fondus).
    @location(6) @interpolate(flat) infos: vec4<f32>,
    @location(7) @interpolate(flat) teinte: vec3<f32>,
    // Hauteur dans l'arbre (0 pied, 1 cime), pour l'ombre du sous-bois.
    @location(8) niveau: f32,
}

fn tourner(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}

fn direction_vue(cadre: vec2<f32>) -> vec3<f32> {
    let e = cadre / (VUES - 1.0) * 2.0 - 1.0;
    let p = vec2<f32>(e.x + e.y, e.x - e.y) * 0.5;
    return normalize(vec3<f32>(p.x, 1.0 - abs(p.x) - abs(p.y), p.y));
}

// Point `l` (repère de l'arbre, hauteur 1, centré à mi-hauteur) vu par la vue `cadre`.
fn uv_vue(l: vec3<f32>, cadre: vec2<f32>) -> vec2<f32> {
    let d = direction_vue(cadre);
    let droite = normalize(vec3<f32>(d.z, 0.0, -d.x));
    let haut = cross(d, droite);
    return vec2<f32>(0.5 + dot(l, droite) / (2.0 * RAYON), 0.5 - dot(l, haut) / (2.0 * RAYON));
}

// Rectangle du plan du carré (x0, y0, x1, y1, en mètres le long de `droite` et `haut`) qui couvre la silhouette de la vue
// `cadre`. `a` et `b` : ce que valent un mètre de `droite` et de `haut` dans le repère de l'arbre.
fn emprise(a: vec3<f32>, b: vec3<f32>, cadre: vec2<f32>, cas: f32, marge_uv: f32, r: f32) -> vec4<f32> {
    let k = u32(cas) * 64u + u32(cadre.y) * 8u + u32(cadre.x);
    let c = cadres[k];
    if c.x > c.z {
        return vec4<f32>(r, r, -r, -r);
    }
    let bas = max(c.xy - marge_uv, vec2<f32>(0.0)) - 0.5;
    let haut_uv = min(c.zw + marge_uv, vec2<f32>(1.0)) - 0.5;
    let d = direction_vue(cadre);
    let droite = normalize(vec3<f32>(d.z, 0.0, -d.x));
    let haut = cross(d, droite);
    // uv - 0,5 = M × (mètres) ; on inverse M et on prend les quatre coins.
    let m00 = dot(a, droite) / (2.0 * RAYON);
    let m01 = dot(b, droite) / (2.0 * RAYON);
    let m10 = -dot(a, haut) / (2.0 * RAYON);
    let m11 = -dot(b, haut) / (2.0 * RAYON);
    let det = m00 * m11 - m01 * m10;
    if abs(det) * r * r < 1e-3 {
        return vec4<f32>(-r, -r, r, r);
    }
    let x = vec4<f32>(bas.x, haut_uv.x, bas.x, haut_uv.x);
    let y = vec4<f32>(bas.y, bas.y, haut_uv.y, haut_uv.y);
    let pa = (m11 * x - m01 * y) / det;
    let pb = (m00 * y - m10 * x) / det;
    return vec4<f32>(
        min(min(pa.x, pa.y), min(pa.z, pa.w)),
        min(min(pb.x, pb.y), min(pb.z, pb.w)),
        max(max(pa.x, pa.y), max(pa.z, pa.w)),
        max(max(pb.x, pb.y), max(pb.z, pb.w)),
    );
}

fn reunir(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(min(a.xy, b.xy), max(a.zw, b.zw));
}

@vertex
fn vertex(s: Sommet) -> Sortie {
    var out: Sortie;
    let cas = round(s.arbre.w * 65535.0);
    let cx = select(-1.0, 1.0, s.coin == 1u || s.coin == 2u);
    let cy = select(-1.0, 1.0, s.coin >= 2u);
    let h = s.arbre.x * 100.0;
    let l = s.arbre.y * 8.0;
    let cap = s.arbre.z * 6.2831853;

    let pied = s.pied - foret.origine.xyz;
    let centre = pied + vec3<f32>(0.0, 0.5 * h, 0.0);
    let vers = view.world_position.xyz - centre;
    let dist = max(length(vers), 0.01);
    let d = vers / dist;

    // Direction de vue dans le repère de l'arbre, repliée sur la demi-sphère, puis case de la grille.
    var dl = tourner(d, -cap);
    dl.y = max(dl.y, 0.02);
    dl = dl / (abs(dl.x) + abs(dl.y) + abs(dl.z));
    let grille = clamp((vec2<f32>(dl.x + dl.z, dl.x - dl.z) * 0.5 + 0.5) * (VUES - 1.0), vec2<f32>(0.0), vec2<f32>(VUES - 1.001));
    let c0 = floor(grille);
    let f = grille - c0;
    var c1 = c0 + vec2<f32>(1.0, 0.0);
    var poids = vec3<f32>(1.0 - f.x, f.x - f.y, f.y);
    if f.y > f.x {
        c1 = c0 + vec2<f32>(0.0, 1.0);
        poids = vec3<f32>(1.0 - f.y, f.y - f.x, f.x);
    }
    let c2 = c0 + vec2<f32>(1.0, 1.0);

    var droite = vec3<f32>(d.z, 0.0, -d.x);
    droite = select(vec3<f32>(1.0, 0.0, 0.0), normalize(droite), length(droite) > 1e-4);
    let haut = cross(d, droite);
    let r = RAYON * h * max(l, 1.0);
    // Le carré est avancé vers la caméra pour que le sol ne mange pas le bas du houppier, et réduit d'autant.
    let avance = min(0.4 * h * max(l, 1.0), 0.5 * dist);
    // Le carré est rogné à la silhouette des vues mélangées : les pixels retirés étaient transparents de toute façon.
    // Marge : le grain de feuillage (0,04) et un pixel et demi, pour les mipmaps et le filtrage.
    let pixel = 2.0 * dist / (view.clip_from_view[1][1] * view.viewport.w);
    let marge_uv = 0.04 + 1.5 * pixel / (2.0 * RAYON * h * clamp(l, 0.1, 1.0));
    let echelle_arbre = vec3<f32>(h * l, h, h * l);
    let axe_x = tourner(droite, -cap) / echelle_arbre;
    let axe_y = tourner(haut, -cap) / echelle_arbre;
    var boite = vec4<f32>(r, r, -r, -r);
    if poids.x > 0.01 {
        boite = reunir(boite, emprise(axe_x, axe_y, c0, cas, marge_uv, r));
    }
    if poids.y > 0.01 {
        boite = reunir(boite, emprise(axe_x, axe_y, c1, cas, marge_uv, r));
    }
    if poids.z > 0.01 {
        boite = reunir(boite, emprise(axe_x, axe_y, c2, cas, marge_uv, r));
    }
    boite = clamp(boite, vec4<f32>(-r), vec4<f32>(r));
    let px = select(boite.x, max(boite.z, boite.x), cx > 0.0);
    let py = select(boite.y, max(boite.w, boite.y), cy > 0.0);
    let decal = droite * px + haut * py;
    var monde = centre + d * avance + decal * ((dist - avance) / dist);
    // Balancement de la cime.
    // `s.pied` n'est pas recentré : la phase ne saute pas au recentrage (voir `foret_proche.wesl`).
    let phase = s.pied.x * 0.11 + s.pied.z * 0.17;
    let force = 0.0016 * h * clamp(0.5 + 0.5 * py / r, 0.0, 1.0);
    monde.x += foret.vent.x * force * sin(foret.vent.z * 1.3 + phase);
    monde.z += foret.vent.y * force * sin(foret.vent.z * 1.1 + phase * 1.3);

    let local = tourner(decal, -cap) / vec3<f32>(h * l, h, h * l);
    out.uv01 = vec4<f32>(uv_vue(local, c0), uv_vue(local, c1));
    out.uv2 = uv_vue(local, c2);
    out.vues01 = vec4<f32>(c0, c1);
    out.vue2 = c2;
    out.poids = poids;
    let alea = alea_arbre(u32(round(s.teinte.a * 255.0)));
    out.infos = vec4<f32>(cap, cas, length(view.world_position.xyz - pied), alea);
    out.teinte = s.teinte.rgb * 2.0;
    out.niveau = 0.5 + local.y;
    out.monde = vec4<f32>(monde, 1.0);
    out.position = position_world_to_clip(monde);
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

// Bruit de valeur, deux canaux indépendants dans [-0.5, 0.5] : les paquets de feuilles que l'atlas est trop petit pour
// garder.
fn feuilles(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let h = hache(i);
    let hx = hache(i + vec2<f32>(1.0, 0.0));
    let hy = hache(i + vec2<f32>(0.0, 1.0));
    let hxy = hache(i + vec2<f32>(1.0, 1.0));
    return mix(mix(h, hx, u.x), mix(hy, hxy, u.x), u.y) - 0.5;
}

fn hache(p: vec2<f32>) -> vec2<f32> {
    let q = fract(vec3<f32>(p.x, p.y, p.x) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.xx + r.yz) * r.zy);
}

struct Vue {
    couleur: vec4<f32>,
    // Place dans l'atlas des normales, dont la marge de bord dépend de sa définition.
    atlas: vec2<f32>,
}

// Marge (part d'une vue) gardée au bord : un peu plus d'un texel de l'atlas lu, pour ne pas lire la vue voisine.
fn marge(largeur: u32) -> f32 {
    return 1.024 * CASES.x * VUES / f32(largeur);
}

fn lire(uv: vec2<f32>, cadre: vec2<f32>, cas: f32, dx: vec2<f32>, dy: vec2<f32>) -> Vue {
    let tuile = vec2<f32>(cas % CASES.x, floor(cas / CASES.x));
    let dedans = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
    if !dedans {
        return Vue(vec4<f32>(0.0), vec2<f32>(0.0));
    }
    let mc = marge(textureDimensions(couleur_tex).x);
    let a = (tuile + (cadre + clamp(uv, vec2<f32>(mc), vec2<f32>(1.0 - mc))) / VUES) / CASES;
    // Les normales peuvent être à une définition plus basse : mêmes coordonnées, marge recalculée.
    let mn = marge(textureDimensions(normale_tex).x);
    let an = (tuile + (cadre + clamp(uv, vec2<f32>(mn), vec2<f32>(1.0 - mn))) / VUES) / CASES;
    return Vue(textureSampleGrad(couleur_tex, foret_smp, a, dx, dy), an);
}

// xy dans l'atlas, z = poids × alpha. Garder les gradients calculés avant les branches.
fn normale_ponderee(v: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    if v.z <= 0.0 {
        return vec2<f32>(0.0);
    }
    return textureSampleGrad(normale_tex, foret_smp, v.xy, dx, dy).rg * v.z;
}

@fragment
fn fragment(in: Sortie) -> @location(0) vec4<f32> {
    let cas = round(in.infos.y);
    // Dérivées prises sur la première vue (continue sur tout le carré) : pas de couture de mipmap.
    let echelle = 1.0 / (VUES * CASES);
    let dx = dpdx(in.uv01.xy) * echelle;
    let dy = dpdy(in.uv01.xy) * echelle;

    let dist = in.infos.z;
    // Complément du maillage proche (`foret_proche.wesl`), puis effacement à la portée maximale.
    let alea = in.infos.w;
    if foret.portee.x > 0.0 && !a_l_imposteur(dist, in.position.xy, alea) {
        discard;
    }
    let bruit = select(alea, trame(in.position.xy), view.mip_bias < 0.0);
    if (foret.portee.z - dist) / max(foret.portee.w, 1.0) <= bruit {
        discard;
    }

    var w = in.poids;
    if foret.vent.w < 2.0 {
        // Réglage léger : la vue la plus proche seulement.
        let m = max(w.x, max(w.y, w.z));
        w = select(vec3<f32>(0.0), vec3<f32>(1.0), w >= vec3<f32>(m));
        w = w / (w.x + w.y + w.z);
    }
    // Grain de feuillage : bords déchiquetés et taches claires et sombres, tant qu'une case couvre plus d'un pixel.
    let cases = in.uv01.xy * 17.0 + vec2<f32>(cas * 7.3, in.teinte.g * 41.0);
    let par_pixel = fwidth(in.uv01.x + in.uv01.y) * 17.0;
    // Sur un arbre nu, ce grain ferait onduler les troncs et les branches : il ne sert qu'aux feuilles.
    let nu = f32((u32(foret.nues.x) >> (u32(cas) % 8u)) & 1u);
    let net = (1.0 - smoothstep(0.45, 1.1, par_pixel)) * (1.0 - nu);
    // Le bruit n'est calculé que s'il se voit : de loin, `net` est nul et le résultat le même.
    var grain = vec2<f32>(0.0);
    if net > 0.0 {
        grain = (feuilles(cases) + 0.5 * feuilles(cases * 2.7 + 11.0)) * net;
    }
    let tremble = grain * 0.045;
    var a = 0.0;
    var rgb = vec3<f32>(0.0);
    var vue0 = vec3<f32>(0.0);
    var vue1 = vec3<f32>(0.0);
    var vue2 = vec3<f32>(0.0);
    if w.x > 0.01 {
        let v = lire(in.uv01.xy + tremble, in.vues01.xy, cas, dx, dy);
        let k = w.x * v.couleur.a;
        a += k;
        rgb += v.couleur.rgb * k;
        vue0 = vec3<f32>(v.atlas, k);
    }
    if w.y > 0.01 {
        let v = lire(in.uv01.zw + tremble, in.vues01.zw, cas, dx, dy);
        let k = w.y * v.couleur.a;
        a += k;
        rgb += v.couleur.rgb * k;
        vue1 = vec3<f32>(v.atlas, k);
    }
    if w.z > 0.01 {
        let v = lire(in.uv2 + tremble, in.vue2, cas, dx, dy);
        let k = w.z * v.couleur.a;
        a += k;
        rgb += v.couleur.rgb * k;
        vue2 = vec3<f32>(v.atlas, k);
    }
    if a < 0.42 {
        discard;
    }
    // Seules les vues qui contribuent à un fragment conservé ont besoin de leur normale.
    let nxz = normale_ponderee(vue0, dx, dy)
        + normale_ponderee(vue1, dx, dy)
        + normale_ponderee(vue2, dx, dy);
    // Les arbres voisins masquent le ciel en bas des houppiers.
    // Même ombre de sous-bois et même albédo que les arbres proches.
    let albedo = rgb / a * in.teinte * mix(0.45, 1.1, smoothstep(0.0, 0.9, in.niveau)) * vec3<f32>(0.50, 0.57, 0.66)
        * (1.0 + 0.55 * (grain.x + grain.y));
    let c = nxz / a * 2.0 - 1.0;
    let n_arbre = vec3<f32>(c.x, sqrt(max(0.0, 1.0 - dot(c, c))), c.y);
    let n = normalize(tourner(n_arbre, in.infos.x));

    var p = pbr_input_new();
    p.material.base_color = vec4<f32>(albedo, 1.0);
    p.material.perceptual_roughness = 0.92;
    p.material.reflectance = vec3<f32>(0.04);
    p.material.flags |= STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    p.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    p.frag_coord = in.position;
    p.world_position = in.monde;
    p.world_normal = n;
    p.N = n;
    p.V = calculate_view(in.monde, false);
    // Lumière traversant le feuillage à contre-jour.
    if lights.n_directional_lights > 0u {
        let soleil = lights.directional_lights[0].direction_to_light;
        let contre = pow(clamp(dot(-p.V, soleil), 0.0, 1.0), 3.0);
        let envers = clamp(0.5 - 0.5 * dot(n, soleil), 0.0, 1.0);
        let traverse = lights.directional_lights[0].color.rgb * (0.085 * contre + 0.018 * envers);
        p.material.emissive = vec4<f32>(albedo * vec3<f32>(1.15, 1.25, 0.55) * traverse, 1.0);
    }
    var out = eclairer_mat(p);
    out = vec4<f32>(out.rgb * ombre_nuages(p.world_position.xyz, foret.ombre), out.a);
    out = main_pass_post_lighting_processing(p, out);
    return out;
}
